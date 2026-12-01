//! One attempt, from a started attempt to a result bit: the confirm and run
//! steps, natively shaped like `JoinedAttempt::confirm_over` →
//! `ConfirmedSession::run`, with whatever carries the Sounding's lifecycle
//! watched throughout — the socket's handlers stay live while the engine
//! works, expressed as a `select` between the step and the link.
//!
//! What the attempt needs from that carrier is a [`RunLink`]: something
//! that says when the attempt must stop, hears the confirmation outcome,
//! and settles the result. The paid client's session implements it over
//! relayd's channel (`sounding-web-session`'s `attempt::RelayLink`); the
//! steps here are the same whoever carries them.

use futures_util::future::{Either, select};
use sounding_core::{
    CoreError, ReleaseObserver, SealedTransport, TraceObserver, Transport, circuit_variant,
    run_handshake_traced, run_sounding_guarded,
};
use sounding_protocol_core::{
    Code, PAKE_CONFIRM_SEQ, Party, Role, Sas, SessionKeys, TranscriptHash,
};
use sounding_web_driver::clock::Clock;

use crate::ChannelError;
use crate::lockout::Lockout;
use crate::recorded::Recorded;
use crate::release::ReleaseGuard;
use crate::stall::StallBounded;

/// Why a step stopped short of its result — the session loop's routing
/// vocabulary, the twin of the native `Ended` with the channel's fate
/// made explicit (the loop retries a live channel by waiting for the next
/// announcement and a dead one by reconnecting).
#[derive(Debug)]
pub enum AttemptEnd {
    /// The relay named a new attempt; this one and everything it computed
    /// are dead. The channel lives; the loop waits for the
    /// next `RUNNING`.
    Superseded,
    /// The channel died. The reconnect loop decides what happens next
    /// (never this step).
    ChannelDead(ChannelError),
    /// The Sounding stopped (a terminal state, `PARTIAL`, or a relay
    /// error): the bookkeeping holds the state the outcome is read from.
    SoundingOver,
    /// Key confirmation failed — the two sides hold different codes.
    /// Never retried by this client on its own: what is owed is a human,
    /// and past the cap not even that.
    Mismatch { hard_locked: bool },
    /// The counterparty deviated from the protocol. Terminal, never
    /// retried.
    Deviation(String),
    /// The two sides run different circuits (the engine's circuit check).
    /// Terminal and never retried: the same two builds would disagree again;
    /// what is owed is a reload, not a reconnect.
    OutOfDate,
    /// Our bug or an unclassifiable failure. Terminal.
    Fatal(String),
    /// The 2PC ran but the Sounding settled `PARTIAL` — this party holds
    /// the bit. `PARTIAL` is final: nothing is retried.
    PartialWithResult(bool),
    /// This side released its share of the result (the Respondent's
    /// output-wire shares, the Initiator's `lambda`) in an earlier attempt, and
    /// another attempt was started instead of that one finishing: the other
    /// side may hold the result, and a second comparison could hand it one
    /// more bit about this side's Bound ([`crate::release`]). Terminal: never
    /// retried.
    Withheld,
}

/// What the link saw that ends a step.
pub enum Disruption {
    /// The attempt this step belongs to was superseded.
    Superseded,
    /// Whatever carries the lifecycle died.
    ChannelDead(ChannelError),
}

impl From<Disruption> for AttemptEnd {
    fn from(disruption: Disruption) -> AttemptEnd {
        match disruption {
            Disruption::Superseded => AttemptEnd::Superseded,
            Disruption::ChannelDead(e) => AttemptEnd::ChannelDead(e),
        }
    }
}

/// What an attempt needs from whatever carries the Sounding's lifecycle.
#[allow(async_fn_in_trait)]
pub trait RunLink {
    /// Resolves only when the attempt must stop: superseded, or the
    /// carrier gone. Never while the attempt is healthy — it is raced
    /// against each step, and the loser of that race is dropped before
    /// the step's result is used, so an implementation may hold borrows
    /// for as long as it is pending.
    async fn disrupted(&self, attempt: u32) -> Disruption;

    /// The counterparty proved it holds the same code. Best
    /// effort: a carrier that will not take it is not this attempt's
    /// problem.
    fn confirmed(&self, attempt: u32);

    /// The two sides hold different codes. Best effort, as above;
    /// the lockout counts the failure whatever the carrier does with it.
    fn mismatched(&self, attempt: u32);

    /// This side is about to send the frame that lets the counterparty open
    /// the result: the Respondent's output-wire shares
    /// ([`sounding_core::OUTPUT_RELEASE_PHASE`]). Only the Respondent's release
    /// is announced; the Initiator's `lambda` guards its own client only. Best effort, as above, and
    /// synchronous: called just before that frame is handed over, so a carrier
    /// that queues what it is given keeps this in front of the frame. A
    /// carrier with nobody to tell (free: no relay) leaves the default.
    fn released(&self, _attempt: u32) {}

    /// The run produced its bit: record it and acknowledge it, and return
    /// once the Sounding has settled. The clock is for any
    /// grace the settling waits out.
    async fn settle<C: Clock>(
        &self,
        sounding_id: &str,
        attempt: u32,
        transcript_hash: &TranscriptHash,
        deal_possible: bool,
        clock: &C,
    ) -> Result<(), AttemptEnd>;
}

/// The engine's release observer for one attempt: the guard records the
/// release (and persists it, for the paid browser), then the carrier is told
/// ([`RunLink::released`]), both before the frame they are about is handed
/// over.
struct Announced<'r, 'g, L: RunLink> {
    guard: &'r ReleaseGuard<'g>,
    link: &'r L,
    party: Party,
    attempt: u32,
}

impl<L: RunLink> ReleaseObserver for Announced<'_, '_, L> {
    fn on_output_release(&self) {
        self.guard.on_output_release();
        // The relay decides `PARTIAL` on the Respondent's release alone
        // (`docs/protocol.md` §7); the Initiator's guards this client only.
        if self.party == Party::Respondent {
            self.link.released(self.attempt);
        }
    }
}

/// A bound slot on an attempt that has started: everything before the
/// first frame, holding the link, this client's party and Role, and the
/// numbers the handshake and the transcript bind.
pub struct JoinedAttempt<L: RunLink> {
    pub link: L,
    pub sounding_id: String,
    pub party: Party,
    pub role: Role,
    pub attempt: u32,
}

impl<L: RunLink> JoinedAttempt<L> {
    /// Step 1: the PAKE over the attempt's pipe. On success the
    /// link hears `confirmed`; on a mismatch it hears `mismatched`
    /// — the attempt and nothing else — and the failure is recorded
    /// against the lockout.
    ///
    /// The link is watched throughout, so a superseding announcement or a
    /// dead carrier unwinds the handshake instead of leaving it parked.
    pub async fn confirm<T: Transport>(
        self,
        code: &Code,
        pipe: T,
        lockout: &Lockout,
    ) -> Result<ConfirmedAttempt<L, T>, AttemptEnd>
    where
        T::Error: std::fmt::Display,
    {
        self.confirm_traced(code, pipe, lockout, None).await
    }

    /// [`confirm`](Self::confirm) with the display observer passed through to
    /// the core (the pass-through seam, grown beside the untraced spelling
    /// exactly as the core grew its own — `run_handshake` delegates here with
    /// `None`, and an unwatched confirm is what it always was).
    pub async fn confirm_traced<T: Transport>(
        self,
        code: &Code,
        pipe: T,
        lockout: &Lockout,
        trace: Option<&dyn TraceObserver>,
    ) -> Result<ConfirmedAttempt<L, T>, AttemptEnd>
    where
        T::Error: std::fmt::Display,
    {
        let frames = Recorded::new(pipe, self.party);
        // Scoped so the selected futures' borrows of `frames` and `self`
        // end before either moves into the confirmed session below.
        let keys = {
            let handshaking = std::pin::pin!(run_handshake_traced(
                self.party,
                &self.sounding_id,
                self.attempt,
                code,
                &frames,
                trace,
            ));
            let watching = std::pin::pin!(self.link.disrupted(self.attempt));
            let outcome = match select(handshaking, watching).await {
                Either::Left((Ok(keys), _)) => Ok(keys),
                Either::Left((Err(CoreError::CodeMismatch), _)) => {
                    self.link.mismatched(self.attempt);
                    let status = lockout.record_failure();
                    return Err(AttemptEnd::Mismatch {
                        hard_locked: status.hard_locked,
                    });
                }
                Either::Left((Err(e), _)) => Err(classify_core(e)),
                Either::Right((disruption, _)) => Err(disruption.into()),
            };
            match outcome {
                Ok(keys) => keys,
                Err(ended) => {
                    // Our confirmation tag is send seq 1. Once it may have
                    // gone, the other end can test a guess at the words
                    // against it offline and then simply not answer, so any
                    // ending short of a confirmed channel spends one of the
                    // Sounding's guesses — though it ends as what it looks
                    // like, not as a mismatch.
                    if frames.sent() > PAKE_CONFIRM_SEQ {
                        lockout.record_failure();
                    }
                    return Err(ended);
                }
            }
        };
        self.link.confirmed(self.attempt);
        Ok(ConfirmedAttempt {
            joined: self,
            frames,
            keys: Some(keys),
        })
    }
}

/// An attempt whose counterparty has proved it holds the same code — the
/// native `ConfirmedSession`'s twin. Owns the recorded pipe the handshake
/// ran over, which is what keeps one attempt's transcript and AEAD
/// numbering continuous across the two steps. Dropping it
/// drops the key material with it — abandonment is a drop.
pub struct ConfirmedAttempt<L: RunLink, T: Transport> {
    joined: JoinedAttempt<L>,
    frames: Recorded<T>,
    /// `Some` until `run` consumes it.
    keys: Option<SessionKeys>,
}

/// A completed run: the bit, and the SAS both parties can read to each
/// other, derived from the transcript the ack MAC'd.
pub struct RunOutcome {
    pub deal_possible: bool,
    pub sas: Sas,
}

impl<L: RunLink, T: Transport> ConfirmedAttempt<L, T>
where
    T::Error: std::fmt::Display,
{
    /// Step 2: the 2PC over the sealed channel, then the link's settle.
    /// Consumes the session — a failed run is not retryable on this
    /// channel; what is owed is a fresh attempt, which means a fresh
    /// confirm.
    ///
    /// `bound` is not range-checked here: this is not the user-facing
    /// boundary, and a caller that is must validate first. The 2PC
    /// itself is deliberately not bounded by the session deadline;
    /// the clock only times the settle's grace.
    ///
    /// `release` hears this side release its share of the result (either
    /// party: the Respondent's output-wire shares, the Initiator's `lambda`);
    /// the session checks it before any later attempt.
    pub async fn run<C: Clock>(
        self,
        bound: u64,
        clock: &C,
        release: &ReleaseGuard<'_>,
    ) -> Result<RunOutcome, AttemptEnd> {
        self.run_traced(bound, clock, None, release).await
    }

    /// [`run`](Self::run) with the display observer passed through to the core
    /// — the other half of the pass-through seam, same delegating shape as
    /// [`confirm_traced`](JoinedAttempt::confirm_traced).
    pub async fn run_traced<C: Clock>(
        mut self,
        bound: u64,
        clock: &C,
        trace: Option<&dyn TraceObserver>,
        release: &ReleaseGuard<'_>,
    ) -> Result<RunOutcome, AttemptEnd> {
        let keys = self.keys.take().expect("run is called once; it consumes");
        // Every frame from here on is sealed to the counterparty the code
        // pinned; the numbering picks up where the handshake left it.
        // Once the other side's first frame of the run is in, a quiet pipe
        // is a stall, not a person typing (`crate::stall`).
        let stalled = StallBounded::new(&self.frames, clock);
        let sealed = SealedTransport::new(&stalled, keys);
        // Scoped so the select's *loser* is dropped before the settle below
        // reads the carrier again: a suspended-but-alive watch still holds
        // whatever its next read was borrowing (the browser socket's event
        // queue), and only the drop lets go. The fakes never catch this —
        // they release before parking — which is exactly why the probe
        // walk exists.
        // The guard records the release first, then the carrier is told, both
        // before the frame they are about goes.
        let announced = Announced {
            guard: release,
            link: &self.joined.link,
            party: self.joined.party,
            attempt: self.joined.attempt,
        };
        let deal_possible = {
            let running = std::pin::pin!(run_sounding_guarded(
                self.joined.party,
                circuit_variant(self.joined.party, self.joined.role),
                bound,
                &sealed,
                trace,
                Some(&announced),
            ));
            let watching = std::pin::pin!(self.joined.link.disrupted(self.joined.attempt));
            match select(running, watching).await {
                Either::Left((Ok(bit), _)) => bit,
                // A frame that would not open is the relay or the peer
                // deviating, not a flake.
                Either::Left((Err(e), _)) => return Err(classify_core(sealed.attribute(e))),
                Either::Right((disruption, _)) => return Err(disruption.into()),
            }
        };

        // The transcript is complete the moment the engine returns — the
        // wrapper saw every frame in both directions, handshake included —
        // and the settle is handed it here, by the layer that ran
        // the protocol.
        let transcript_hash = self
            .frames
            .transcript_hash(&self.joined.sounding_id, self.joined.attempt);
        // The bit is computed and this side's last frame has gone, so the
        // other side can open it too: whatever the settle reports, the bit
        // stays, and nothing past this point may start another comparison.
        // A settle that fails ends with the result in hand, never a retry.
        self.joined
            .link
            .settle(
                &self.joined.sounding_id,
                self.joined.attempt,
                &transcript_hash,
                deal_possible,
                clock,
            )
            .await
            .map_err(|_| AttemptEnd::PartialWithResult(deal_possible))?;

        Ok(RunOutcome {
            deal_possible,
            sas: Sas::for_result(&transcript_hash),
        })
    }
}

/// The core's verdicts, in the loop's vocabulary.
fn classify_core(e: CoreError) -> AttemptEnd {
    match e {
        CoreError::CodeMismatch => {
            // confirm() handles the mismatch before classifying; reaching
            // here means the engine reported one mid-2PC, which the sealed
            // layer attributes as deviation territory — but honor the
            // variant anyway.
            AttemptEnd::Mismatch { hard_locked: false }
        }
        CoreError::CounterpartyDeviation { detail } => AttemptEnd::Deviation(detail),
        CoreError::Transport { detail } => AttemptEnd::ChannelDead(ChannelError(detail)),
        CoreError::CircuitMismatch => AttemptEnd::OutOfDate,
        CoreError::Internal { detail } => AttemptEnd::Fatal(detail),
        CoreError::Partial { deal_possible } => match deal_possible {
            Some(bit) => AttemptEnd::PartialWithResult(bit),
            None => AttemptEnd::SoundingOver,
        },
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use futures_util::future::join;
    use sounding_core::{run_handshake, run_sounding};
    use sounding_web_driver::fakes::FakeClock;

    use super::*;
    use crate::test_pair::{PairEnd, pair};

    /// What the attempt told the link, in order.
    #[derive(Debug, Clone, PartialEq)]
    enum Heard {
        Confirmed(u32),
        Mismatched(u32),
        Released(u32),
        Settled {
            attempt: u32,
            transcript_hash: TranscriptHash,
            deal_possible: bool,
        },
    }

    /// A link with no carrier: it records what it hears, and its
    /// `disrupted` stays pending unless told to end the step on a given
    /// call (1 = the confirm, 2 = the run).
    struct FakeLink {
        heard: RefCell<Vec<Heard>>,
        calls: Cell<u32>,
        disrupt_on_call: Option<u32>,
        settle_with: Option<fn() -> AttemptEnd>,
    }

    impl FakeLink {
        fn quiet() -> FakeLink {
            FakeLink {
                heard: RefCell::new(Vec::new()),
                calls: Cell::new(0),
                disrupt_on_call: None,
                settle_with: None,
            }
        }

        fn heard(&self) -> Vec<Heard> {
            self.heard.borrow().clone()
        }
    }

    impl RunLink for &FakeLink {
        async fn disrupted(&self, _attempt: u32) -> Disruption {
            let call = self.calls.get() + 1;
            self.calls.set(call);
            if self.disrupt_on_call == Some(call) {
                return Disruption::ChannelDead(ChannelError("the carrier went away".into()));
            }
            std::future::pending().await
        }

        fn confirmed(&self, attempt: u32) {
            self.heard.borrow_mut().push(Heard::Confirmed(attempt));
        }

        fn mismatched(&self, attempt: u32) {
            self.heard.borrow_mut().push(Heard::Mismatched(attempt));
        }

        fn released(&self, attempt: u32) {
            self.heard.borrow_mut().push(Heard::Released(attempt));
        }

        async fn settle<C: Clock>(
            &self,
            sounding_id: &str,
            attempt: u32,
            transcript_hash: &TranscriptHash,
            deal_possible: bool,
            _clock: &C,
        ) -> Result<(), AttemptEnd> {
            assert_eq!(sounding_id, "snd_1", "the attempt's own sounding id");
            self.heard.borrow_mut().push(Heard::Settled {
                attempt,
                transcript_hash: *transcript_hash,
                deal_possible,
            });
            match self.settle_with {
                Some(end) => Err(end()),
                None => Ok(()),
            }
        }
    }

    fn attempt_over(link: &FakeLink) -> JoinedAttempt<&FakeLink> {
        JoinedAttempt {
            link,
            sounding_id: "snd_1".into(),
            party: Party::Initiator,
            role: Role::Ceiling,
            attempt: 1,
        }
    }

    /// The peer's whole attempt over the pair's other end: the handshake
    /// with `code`, then (if it confirms) the 2PC as the Floor side with
    /// floor 40, returning the bit and the transcript hash it computed.
    async fn peer(theirs: PairEnd, code: &str) -> Option<(bool, TranscriptHash)> {
        let code = Code::new(code).expect("a test code parses");
        let frames = Recorded::new(theirs, Party::Respondent);
        let keys = run_handshake(Party::Respondent, "snd_1", 1, &code, &frames)
            .await
            .ok()?;
        let sealed = SealedTransport::new(&frames, keys);
        let bit = run_sounding(
            Party::Respondent,
            circuit_variant(Party::Respondent, Role::Floor),
            40,
            &sealed,
        )
        .await
        .ok()?;
        Some((bit, frames.transcript_hash("snd_1", 1)))
    }

    /// A circuit mismatch is its own end: never a code mismatch (the lockout
    /// must not count it), never a deviation, never a reconnect.
    #[test]
    fn a_circuit_mismatch_ends_the_attempt_as_out_of_date() {
        assert!(matches!(
            classify_core(CoreError::CircuitMismatch),
            AttemptEnd::OutOfDate
        ));
    }

    /// The whole attempt over a link with no carrier: the link hears the
    /// confirmation, then one settle carrying the bit and the transcript
    /// the peer computed too; the outcome's SAS comes from that transcript.
    #[tokio::test]
    async fn the_link_hears_confirmed_then_one_settle_with_the_peers_transcript() {
        let link = FakeLink::quiet();
        let (ours, theirs) = pair();
        let lockout = Lockout::new();
        let clock = FakeClock::new();
        let code = Code::new("745 219").expect("parses");

        let ours = async {
            let confirmed = attempt_over(&link)
                .confirm(&code, ours, &lockout)
                .await
                .map_err(|e| format!("{e:?}"))
                .expect("confirm succeeds");
            assert_eq!(link.heard(), vec![Heard::Confirmed(1)], "before the run");
            confirmed
                .run(60, &clock, &ReleaseGuard::new())
                .await
                .map_err(|e| format!("{e:?}"))
                .expect("run completes")
        };
        let (outcome, peer) = join(ours, peer(theirs, "745 219")).await;
        let (peer_bit, peer_hash) = peer.expect("the peer completes");

        assert!(outcome.deal_possible, "ceiling 60 >= floor 40");
        assert_eq!(outcome.deal_possible, peer_bit, "one bit, both sides");
        assert_eq!(
            link.heard(),
            vec![
                Heard::Confirmed(1),
                Heard::Settled {
                    attempt: 1,
                    transcript_hash: peer_hash,
                    deal_possible: true,
                },
            ]
        );
        assert_eq!(
            outcome.sas.words(),
            Sas::for_result(&peer_hash).words(),
            "the SAS comes from the transcript the settle was handed"
        );
        assert_eq!(lockout.status().failures_total, 0);
    }

    /// Different codes: the link hears `mismatched` and nothing else, the
    /// lockout counts it, and the attempt ends as a mismatch.
    #[tokio::test]
    async fn a_mismatch_is_heard_and_counted_and_nothing_is_settled() {
        let link = FakeLink::quiet();
        let (ours, theirs) = pair();
        let lockout = Lockout::new();
        let code = Code::new("745 219").expect("parses");

        let (ended, peer) = join(
            attempt_over(&link).confirm(&code, ours, &lockout),
            peer(theirs, "745 220"),
        )
        .await;
        assert!(peer.is_none(), "the peer's confirm fails too");
        assert!(matches!(
            ended.err().expect("a mismatch ends the attempt"),
            AttemptEnd::Mismatch { hard_locked: false }
        ));
        assert_eq!(link.heard(), vec![Heard::Mismatched(1)]);
        assert_eq!(lockout.status().failures_total, 1);
    }

    /// The link ends the confirm: the handshake is abandoned where it
    /// stood, and the link hears neither outcome.
    #[tokio::test]
    async fn a_disruption_during_the_confirm_ends_it_unheard() {
        let link = FakeLink {
            disrupt_on_call: Some(1),
            ..FakeLink::quiet()
        };
        // Nobody answers on the other end: only the link can end this.
        let (ours, _theirs) = pair();
        let lockout = Lockout::new();
        let code = Code::new("745 219").expect("parses");

        let ended = attempt_over(&link).confirm(&code, ours, &lockout).await;
        assert!(matches!(
            ended.err().expect("the link ended it"),
            AttemptEnd::ChannelDead(_)
        ));
        assert!(link.heard().is_empty());
        assert_eq!(
            lockout.status().failures_total,
            0,
            "a dead carrier is no mismatch"
        );
    }

    /// A counterparty that has our confirmation tag can test a guess at the
    /// words against it offline, then withhold its own tag and hang up. That
    /// is a guess as surely as a wrong tag is, so it is counted, though it
    /// ends as the dead carrier it looks like rather than as a mismatch.
    #[tokio::test]
    async fn a_handshake_that_ends_after_our_tag_went_out_is_a_counted_guess() {
        let link = FakeLink::quiet();
        let (ours, theirs) = pair();
        let lockout = Lockout::new();
        let code = Code::new("745 219").expect("parses");

        let guesser = async {
            let dropped = Cell::new(false);
            // The guesser's frames: 0 is its PAKE message, 1 its tag.
            let withholding = crate::test_pair::WithholdOne::new(&theirs, 1, &dropped);
            let guess = Code::new("745 220").expect("parses");
            let outcome = run_handshake(Party::Respondent, "snd_1", 1, &guess, &withholding).await;
            assert!(dropped.get(), "the guesser withheld its tag");
            assert!(
                matches!(outcome, Err(CoreError::CodeMismatch)),
                "the guesser checked its guess against our tag"
            );
            drop(theirs);
        };
        let (ended, ()) = join(attempt_over(&link).confirm(&code, ours, &lockout), guesser).await;

        let ended = ended.err().expect("the attempt ends");
        assert!(
            !matches!(ended, AttemptEnd::Mismatch { .. }),
            "no wrong tag arrived, so no mismatch is shown: {ended:?}"
        );
        assert!(link.heard().is_empty());
        assert_eq!(
            lockout.status().failures_total,
            1,
            "our tag went out, so the guess it allowed is counted"
        );
    }

    /// A pipe that carries the first `left` sends and then never another:
    /// a peer that went quiet mid-comparison.
    struct SilentAfter<'a> {
        inner: &'a PairEnd,
        left: Cell<usize>,
    }

    impl sounding_core::Transport for SilentAfter<'_> {
        type Error = ChannelError;

        async fn send(&self, to: Party, frame: Vec<u8>) -> Result<(), ChannelError> {
            if self.left.get() == 0 {
                std::future::pending::<()>().await;
            }
            self.left.set(self.left.get() - 1);
            self.inner.send(to, frame).await
        }

        async fn recv(&self, from: Party) -> Result<Vec<u8>, ChannelError> {
            self.inner.recv(from).await
        }
    }

    /// Once the other side's first frame of the run has come, the
    /// comparison is machine speed, and a peer that then goes quiet ends
    /// the attempt as a dead connection instead of holding this side on
    /// "Computing" for ever. (The first frame's wait is a person typing,
    /// and stays unbounded.)
    #[tokio::test]
    async fn a_peer_that_goes_quiet_mid_comparison_ends_the_attempt() {
        let link = FakeLink::quiet();
        let (ours, theirs) = pair();
        let lockout = Lockout::new();
        let clock = FakeClock::with_stalls();
        let code = Code::new("745 219").expect("parses");

        let ours = std::pin::pin!(async {
            attempt_over(&link)
                .confirm(&code, ours, &lockout)
                .await
                .map_err(|e| format!("{e:?}"))
                .expect("confirm succeeds")
                .run(60, &clock, &ReleaseGuard::new())
                .await
        });
        let quiet = async {
            // Its PAKE message and tag, its circuit check, two engine frames.
            let silent = SilentAfter {
                inner: &theirs,
                left: Cell::new(5),
            };
            let frames = Recorded::new(silent, Party::Respondent);
            let code = Code::new("745 219").expect("parses");
            let keys = run_handshake(Party::Respondent, "snd_1", 1, &code, &frames)
                .await
                .expect("the handshake confirms");
            let sealed = SealedTransport::new(&frames, keys);
            let _ = run_sounding(
                Party::Respondent,
                circuit_variant(Party::Respondent, Role::Floor),
                40,
                &sealed,
            )
            .await;
            std::future::pending::<()>().await
        };
        let budget = async {
            for _ in 0..100_000 {
                tokio::task::yield_now().await;
            }
        };
        // The quiet peer never finishes; the budget bounds how long this
        // side may take to notice.
        let quiet = std::pin::pin!(quiet);
        let budget = std::pin::pin!(budget);
        let quiet_or_budget = futures_util::future::select(quiet, budget);
        let ended = match futures_util::future::select(ours, quiet_or_budget).await {
            Either::Left((ended, _)) => ended,
            Either::Right(_) => panic!("the quiet peer held this side for ever"),
        };
        let ended = ended.err().expect("a quiet peer ends the attempt");
        assert!(
            matches!(&ended, AttemptEnd::ChannelDead(e) if e.0.contains("sent nothing")),
            "{ended:?}"
        );
    }

    /// The link ends the run: the 2PC is abandoned and nothing is settled,
    /// because there is no bit to settle.
    #[tokio::test]
    async fn a_disruption_during_the_run_ends_it_and_settles_nothing() {
        let link = FakeLink {
            disrupt_on_call: Some(2),
            ..FakeLink::quiet()
        };
        let (ours, theirs) = pair();
        let lockout = Lockout::new();
        let clock = FakeClock::new();
        let code = Code::new("745 219").expect("parses");

        let ours = async {
            let confirmed = attempt_over(&link)
                .confirm(&code, ours, &lockout)
                .await
                .map_err(|e| format!("{e:?}"))
                .expect("confirm succeeds");
            confirmed.run(60, &clock, &ReleaseGuard::new()).await
        };
        // Raced, not joined: once our side abandons the run, the peer's
        // 2PC waits for frames that never come, and is dropped here.
        let peer = std::pin::pin!(peer(theirs, "745 219"));
        let ended = match select(std::pin::pin!(ours), peer).await {
            Either::Left((ended, _)) => ended,
            Either::Right(_) => panic!("the peer cannot finish a 2PC our side abandoned"),
        };
        assert!(matches!(
            ended.err().expect("the link ended the run"),
            AttemptEnd::ChannelDead(_)
        ));
        assert_eq!(link.heard(), vec![Heard::Confirmed(1)], "no settle");
    }

    /// A settle that fails after the bit was computed cannot take the bit
    /// back: a dead carrier, a relay error, an abandoned Sounding or a
    /// superseding attempt all end with the result in hand, never as a
    /// retry. Following the relay into another attempt would be a second
    /// comparison, and this side's last frame already let the other side
    /// open the first.
    #[tokio::test]
    async fn a_failed_settle_keeps_the_bit() {
        fn dead() -> AttemptEnd {
            AttemptEnd::ChannelDead(ChannelError("gone during the ack wait".into()))
        }
        fn superseded() -> AttemptEnd {
            AttemptEnd::Superseded
        }
        fn over() -> AttemptEnd {
            AttemptEnd::SoundingOver
        }
        for settle_with in [dead as fn() -> AttemptEnd, superseded, over] {
            let link = FakeLink {
                settle_with: Some(settle_with),
                ..FakeLink::quiet()
            };
            let (ours, theirs) = pair();
            let lockout = Lockout::new();
            let clock = FakeClock::new();
            let code = Code::new("745 219").expect("parses");

            let ours = async {
                attempt_over(&link)
                    .confirm(&code, ours, &lockout)
                    .await
                    .map_err(|e| format!("{e:?}"))
                    .expect("confirm succeeds")
                    .run(60, &clock, &ReleaseGuard::new())
                    .await
            };
            let (ended, _) = join(ours, peer(theirs, "745 219")).await;
            let ended = ended.err().expect("the settle failed");
            assert!(
                matches!(ended, AttemptEnd::PartialWithResult(true)),
                "{:?} lost the bit: {ended:?}",
                settle_with()
            );
        }
    }

    /// A settle that reports a partial is passed on as is: the bit was
    /// computed, and the Sounding ended without the other side's ack.
    #[tokio::test]
    async fn the_settles_verdict_is_the_attempts() {
        let link = FakeLink {
            settle_with: Some(|| AttemptEnd::PartialWithResult(true)),
            ..FakeLink::quiet()
        };
        let (ours, theirs) = pair();
        let lockout = Lockout::new();
        let clock = FakeClock::new();
        let code = Code::new("745 219").expect("parses");

        let ours = async {
            attempt_over(&link)
                .confirm(&code, ours, &lockout)
                .await
                .map_err(|e| format!("{e:?}"))
                .expect("confirm succeeds")
                .run(60, &clock, &ReleaseGuard::new())
                .await
        };
        let (ended, _) = join(ours, peer(theirs, "745 219")).await;
        assert!(matches!(
            ended.err().expect("the settle's verdict"),
            AttemptEnd::PartialWithResult(true)
        ));
        assert_eq!(link.heard().len(), 2, "confirmed, then the one settle");
    }

    /// The Initiator's whole attempt over the pair's other end, as the
    /// Ceiling side with ceiling 60: the counterpart to [`peer`] for a test
    /// whose own side is the Respondent.
    async fn initiator_peer(theirs: PairEnd, code: &str) -> Option<bool> {
        let code = Code::new(code).expect("a test code parses");
        let frames = Recorded::new(theirs, Party::Initiator);
        let keys = run_handshake(Party::Initiator, "snd_1", 1, &code, &frames)
            .await
            .ok()?;
        let sealed = SealedTransport::new(&frames, keys);
        run_sounding(
            Party::Initiator,
            circuit_variant(Party::Initiator, Role::Ceiling),
            60,
            &sealed,
        )
        .await
        .ok()
    }

    /// A Respondent's run releases its output-wire shares, and its guard
    /// records that before the run is over: from then on no further attempt
    /// may run in this Sounding.
    #[tokio::test]
    async fn a_respondents_run_marks_its_guard_released() {
        let link = FakeLink::quiet();
        let (ours, theirs) = pair();
        let lockout = Lockout::new();
        let release = ReleaseGuard::new();
        let clock = FakeClock::new();
        let code = Code::new("745 219").expect("parses");

        let ours = async {
            JoinedAttempt {
                link: &link,
                sounding_id: "snd_1".into(),
                party: Party::Respondent,
                role: Role::Floor,
                attempt: 1,
            }
            .confirm(&code, ours, &lockout)
            .await
            .map_err(|e| format!("{e:?}"))
            .expect("confirm succeeds")
            .run(40, &clock, &release)
            .await
            .map_err(|e| format!("{e:?}"))
            .expect("run completes")
        };
        let (outcome, peer_bit) = join(ours, initiator_peer(theirs, "745 219")).await;
        assert!(outcome.deal_possible && peer_bit == Some(true));
        assert!(release.released(), "the Respondent released, and says so");
        assert_eq!(
            link.heard()
                .iter()
                .filter(|h| matches!(h, Heard::Released(1)))
                .count(),
            1,
            "the carrier is told once, for this attempt: {:?}",
            link.heard()
        );
    }

    /// The Initiator's `lambda` lets the Respondent open the result, so its
    /// guard fires too: a later attempt would be a second comparison. Only
    /// the Respondent's release is the relay's business (it decides
    /// `PARTIAL` on it), so the Initiator tells the carrier nothing.
    #[tokio::test]
    async fn an_initiators_run_marks_its_guard_and_tells_the_carrier_nothing() {
        let link = FakeLink::quiet();
        let (ours, theirs) = pair();
        let lockout = Lockout::new();
        let release = ReleaseGuard::new();
        let clock = FakeClock::new();
        let code = Code::new("745 219").expect("parses");

        let ours = async {
            attempt_over(&link)
                .confirm(&code, ours, &lockout)
                .await
                .map_err(|e| format!("{e:?}"))
                .expect("confirm succeeds")
                .run(60, &clock, &release)
                .await
                .map_err(|e| format!("{e:?}"))
                .expect("run completes")
        };
        let (outcome, _) = join(ours, peer(theirs, "745 219")).await;
        assert!(outcome.deal_possible);
        assert!(release.released(), "the Initiator released its lambda");
        assert!(
            !link.heard().iter().any(|h| matches!(h, Heard::Released(_))),
            "the Initiator tells the carrier nothing"
        );
    }
}
