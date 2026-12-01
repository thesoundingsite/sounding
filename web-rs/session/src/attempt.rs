//! The relay's side of an attempt: [`RelayLink`], the [`RunLink`] the
//! session hands each attempt (`sounding-web-run`'s `attempt`, which holds
//! the confirm and run steps). It pumps the relay channel throughout —
//! the channel's handling stays live while the engine works — volunteers
//! the confirmation outcome, and settles the result with the relay.
//!
//! The pump is what keeps the channel honest mid-step: it routes
//! envelope frames to the engine's recv queues (the channel's contract),
//! runs the attempt/presence bookkeeping on every announcement, and ends
//! the step early when the attempt it belongs to is superseded (whatever
//! the step was computing no longer applies) or the channel
//! dies. Presence flips (`PeerLeft`) pass through it without disturbing
//! the step.

use std::cell::RefCell;
use std::rc::Rc;

use futures_util::future::{Either, select};
use sounding_protocol::{
    ACK_GRACE_SECONDS, ClientMsg, ServerMsg, SoundingState, TranscriptHash, result_ack_mac,
};
use sounding_web_driver::clock::Clock;
use sounding_web_driver::socket::WsSocket;
use sounding_web_run::ChannelError;
use sounding_web_run::attempt::{AttemptEnd, Disruption, RunLink};

use crate::bookkeeping::Bookkeeping;
use crate::channel::RelayChannel;

/// Drive the channel until something disrupts the current attempt:
/// envelopes route as a side effect, announcements run the bookkeeping,
/// presence passes through. Never returns while the
/// attempt is healthy — and a state announcement alone is not a
/// disruption: only a superseding attempt or the socket dying ends a
/// step. A mid-run `COMPLETED` or `PARTIAL` is recorded, and the relay's
/// own close of a stopped Sounding does the unwinding.
async fn pump_until_disruption<S: WsSocket>(
    channel: &RelayChannel<S>,
    books: &RefCell<Bookkeeping>,
    attempt: u32,
) -> Disruption {
    loop {
        match channel.next_control().await {
            Ok(msg) => match msg {
                ServerMsg::Welcome {
                    state,
                    attempt: announced,
                    peer_present,
                    expires_in_seconds,
                    ..
                } => {
                    // A Welcome mid-attempt cannot happen on one socket —
                    // binds welcome once — but the bookkeeping rule is the
                    // same if it ever did.
                    let update = books.borrow_mut().on_welcome(
                        state,
                        announced,
                        peer_present,
                        expires_in_seconds,
                    );
                    if update.new_attempt || announced != attempt {
                        channel.discard_attempt();
                        return Disruption::Superseded;
                    }
                }
                ServerMsg::State {
                    state,
                    attempt: announced,
                } => {
                    let update = books.borrow_mut().on_state(state, announced);
                    if update.new_attempt || announced != attempt {
                        // A new attempt: the previous attempt's claim on the
                        // socket is released so the next one starts clean.
                        channel.discard_attempt();
                        return Disruption::Superseded;
                    }
                }
                ServerMsg::PeerJoined => books.borrow_mut().on_peer_joined(),
                // Non-terminal: the peer may come back into this
                // same attempt; the step keeps waiting.
                ServerMsg::PeerLeft => books.borrow_mut().on_peer_left(),
                ServerMsg::Error { code, message } => {
                    // Metadata only; fatal for the session, but the
                    // engine is not killed by an announcement — the
                    // close relayd sends after it is what unwinds.
                    books.borrow_mut().record_fatal();
                    let _ = (code, message);
                }
            },
            Err(error) => return Disruption::ChannelDead(error),
        }
    }
}

/// The relay channel as an attempt's [`RunLink`]: the channel, the shared
/// bookkeeping, and this party's token, which MACs the result ack.
pub struct RelayLink<S: WsSocket> {
    pub channel: Rc<RelayChannel<S>>,
    pub books: Rc<RefCell<Bookkeeping>>,
    pub token: String,
}

impl<S: WsSocket> RunLink for RelayLink<S> {
    async fn disrupted(&self, attempt: u32) -> Disruption {
        pump_until_disruption(&self.channel, &self.books, attempt).await
    }

    /// `Confirmed { attempt }`, volunteered best effort: a relay that will
    /// not take it has an accounting problem, not this client.
    fn confirmed(&self, attempt: u32) {
        let _ = self.channel.send_control(&ClientMsg::Confirmed { attempt });
    }

    /// `HandshakeFailed { attempt }` — the attempt and nothing else —
    /// volunteered best effort, as above.
    fn mismatched(&self, attempt: u32) {
        let _ = self
            .channel
            .send_control(&ClientMsg::HandshakeFailed { attempt });
    }

    /// `OutputReleased { attempt }`, just before the Respondent's shares frame:
    /// both go out on this one socket, text first, so the relay records the
    /// release before it forwards the frame. Best effort: the release guard
    /// has already refused any later attempt, whatever the relay does.
    fn released(&self, attempt: u32) {
        let _ = self
            .channel
            .send_control(&ClientMsg::OutputReleased { attempt });
    }

    /// The ack, built from the transcript the attempt hands over and MAC'd
    /// with this party's own token, then the wait for `COMPLETED`, then
    /// the bit into the books.
    async fn settle<C: Clock>(
        &self,
        sounding_id: &str,
        attempt: u32,
        transcript_hash: &TranscriptHash,
        deal_possible: bool,
        clock: &C,
    ) -> Result<(), AttemptEnd> {
        let mac = result_ack_mac(&self.token, sounding_id, attempt, transcript_hash);
        self.channel
            .send_control(&ClientMsg::ResultAck {
                attempt,
                transcript_hash: *transcript_hash,
                mac,
            })
            .map_err(AttemptEnd::ChannelDead)?;

        await_completed(&self.channel, &self.books, clock, deal_possible).await?;

        books_result(&self.books, deal_possible);
        Ok(())
    }
}

/// Record the bit so the reconnect machinery knows the session is done.
fn books_result(books: &RefCell<Bookkeeping>, deal_possible: bool) {
    books.borrow_mut().record_result(deal_possible);
}

/// Wait out the ack grace for `COMPLETED`. `PARTIAL` — announced,
/// or inferred from a grace that expires with no announcement (the local
/// timer is only the belt to relayd's braces) — is partial-*with*-result:
/// this side acked and holds the bit. `ABANDONED` and a dead channel are
/// transport-shaped; the loop classifies them against the books.
///
/// Classification reads the *books*, refilled from the wire: the
/// settling announcement may already have been consumed by the run-phase
/// pump, so the recorded state is the truth and the wire is only how it
/// keeps arriving.
pub(crate) async fn await_completed<S: WsSocket, C: Clock>(
    channel: &RelayChannel<S>,
    books: &RefCell<Bookkeeping>,
    clock: &C,
    deal_possible: bool,
) -> Result<(), AttemptEnd> {
    let classifying = std::pin::pin!(async {
        loop {
            match books.borrow().state() {
                Some(SoundingState::Completed) => return Ok(()),
                Some(SoundingState::Partial) => {
                    return Err(AttemptEnd::PartialWithResult(deal_possible));
                }
                Some(SoundingState::Abandoned) => {
                    return Err(AttemptEnd::ChannelDead(ChannelError(
                        "the Sounding was abandoned before both parties acked".into(),
                    )));
                }
                _ => {}
            }
            match channel.next_control().await {
                Ok(ServerMsg::State { state, attempt: a }) => {
                    books.borrow_mut().on_state(state, a);
                }
                Ok(ServerMsg::Error { .. }) => {
                    books.borrow_mut().record_fatal();
                    return Err(AttemptEnd::SoundingOver);
                }
                // Presence during the wait changes nothing we act on
                // (native await_completed reads past these too).
                Ok(ServerMsg::PeerJoined) => books.borrow_mut().on_peer_joined(),
                Ok(ServerMsg::PeerLeft) => books.borrow_mut().on_peer_left(),
                Ok(ServerMsg::Welcome { .. }) => {}
                Err(e) => return Err(AttemptEnd::ChannelDead(e)),
            }
        }
    });
    let grace = std::pin::pin!(clock.sleep_ms((ACK_GRACE_SECONDS * 1000) as f64));
    match select(classifying, grace).await {
        Either::Left((verdict, _)) => verdict,
        Either::Right(((), _)) => Err(AttemptEnd::PartialWithResult(deal_possible)),
    }
}

#[cfg(test)]
mod tests {
    use futures_util::FutureExt;
    use futures_util::future::join;
    use sounding_protocol::{Envelope, Opaque, PAKE_MAX_FAILURES_PER_SOUNDING};
    use sounding_web_driver::fakes::{FakeClock, FakeSocket};
    use sounding_web_driver::socket::SocketEvent;

    use super::*;
    use sounding_core::{CoreError, SealedTransport, circuit_variant, run_handshake, run_sounding};
    use sounding_protocol::{Code, Party, Role, Sas};
    use sounding_web_run::attempt::JoinedAttempt;
    use sounding_web_run::lockout::Lockout;
    use sounding_web_run::recorded::Recorded;

    use sounding_web_run::test_pair::{PairEnd, pair};

    fn state(state: SoundingState, attempt: u32) -> SocketEvent {
        SocketEvent::Text(serde_json::to_string(&ServerMsg::State { state, attempt }).unwrap())
    }

    /// A welcomed channel (Initiator, RUNNING attempt 1) plus its books.
    async fn joined(
        socket: &Rc<FakeSocket>,
    ) -> (Rc<RelayChannel<Rc<FakeSocket>>>, Rc<RefCell<Bookkeeping>>) {
        socket.script(SocketEvent::Open);
        let channel = RelayChannel::bind(Rc::clone(socket), "token-i")
            .await
            .expect("binds");
        socket.script(SocketEvent::Text(
            serde_json::to_string(&ServerMsg::Welcome {
                party: Party::Initiator,
                state: SoundingState::Running,
                peer_present: true,
                role: Role::Ceiling,
                attempt: 1,
                expires_in_seconds: 300,
            })
            .unwrap(),
        ));
        channel.next_control().await.expect("the welcome");
        let books = Rc::new(RefCell::new(Bookkeeping::new()));
        books
            .borrow_mut()
            .on_welcome(SoundingState::Running, 1, true, 300);
        (Rc::new(channel), books)
    }

    fn attempt_over(
        channel: &Rc<RelayChannel<Rc<FakeSocket>>>,
        books: &Rc<RefCell<Bookkeeping>>,
        role: Role,
    ) -> JoinedAttempt<RelayLink<Rc<FakeSocket>>> {
        JoinedAttempt {
            link: RelayLink {
                channel: Rc::clone(channel),
                books: Rc::clone(books),
                token: "token-i".into(),
            },
            sounding_id: "snd_1".into(),
            party: Party::Initiator,
            role,
            attempt: 1,
        }
    }

    /// The peer's half of a confirm, over the pair's other end.
    async fn peer_confirms(pipe: &PairEnd, code: &str) -> Result<(), CoreError> {
        let code = Code::new(code).expect("a test code parses");
        run_handshake(Party::Respondent, "snd_1", 1, &code, pipe)
            .await
            .map(|_| ())
    }

    /// A matching code confirms over the pipe and volunteers
    /// `Confirmed { attempt }` — the attempt and nothing else — on the
    /// relay channel.
    #[tokio::test]
    async fn a_matching_code_confirms_and_volunteers() {
        let socket = Rc::new(FakeSocket::new());
        let (channel, books) = joined(&socket).await;
        let (ours, theirs) = pair();
        let code = Code::new("745 219").expect("parses");
        let lockout = Lockout::new();

        let (confirmed, peer) = join(
            attempt_over(&channel, &books, Role::Ceiling).confirm(&code, ours, &lockout),
            peer_confirms(&theirs, "745 219"),
        )
        .await;
        peer.expect("the peer's handshake succeeds too");
        assert!(confirmed.is_ok(), "our handshake confirms");
        assert!(
            socket
                .sent()
                .iter()
                .any(|s| s == r#"{"type":"confirmed","attempt":1}"#),
            "the confirmation was volunteered"
        );
        assert_eq!(lockout.status().failures_total, 0);
    }

    /// A mismatch volunteers `HandshakeFailed`, records the lockout,
    /// and ends the attempt without a retry.
    #[tokio::test]
    async fn a_mismatch_volunteers_the_failure_and_counts_it() {
        let socket = Rc::new(FakeSocket::new());
        let (channel, books) = joined(&socket).await;
        let (ours, theirs) = pair();
        let code = Code::new("745 219").expect("parses");
        let lockout = Lockout::new();

        let (confirmed, _peer) = join(
            attempt_over(&channel, &books, Role::Ceiling).confirm(&code, ours, &lockout),
            peer_confirms(&theirs, "111 111"),
        )
        .await;
        let Err(AttemptEnd::Mismatch { hard_locked }) = confirmed else {
            panic!("different codes must not confirm");
        };
        assert!(!hard_locked, "one failure is not the cap");
        assert_eq!(lockout.status().failures_total, 1);
        assert!(
            socket
                .sent()
                .iter()
                .any(|s| s == r#"{"type":"handshake_failed","attempt":1}"#),
            "the failure was volunteered"
        );
    }

    /// Through the step, failures accumulate to the hard lock.
    #[tokio::test]
    async fn repeated_mismatches_reach_the_hard_lock() {
        let lockout = Lockout::new();
        let code = Code::new("745 219").expect("parses");
        for i in 1..=PAKE_MAX_FAILURES_PER_SOUNDING {
            let socket = Rc::new(FakeSocket::new());
            let (channel, books) = joined(&socket).await;
            let (ours, theirs) = pair();
            let (confirmed, _peer) = join(
                attempt_over(&channel, &books, Role::Ceiling).confirm(&code, ours, &lockout),
                peer_confirms(&theirs, "111 111"),
            )
            .await;
            let Err(AttemptEnd::Mismatch { hard_locked }) = confirmed else {
                panic!("different codes must not confirm");
            };
            assert_eq!(hard_locked, i == PAKE_MAX_FAILURES_PER_SOUNDING);
        }
    }

    /// The pump unwinds a confirm whose attempt is superseded: the
    /// peer never answers, the relay names attempt 2, the step ends
    /// `Superseded` instead of parking forever.
    #[tokio::test]
    async fn a_superseding_announcement_unwinds_the_confirm() {
        let socket = Rc::new(FakeSocket::new());
        let (channel, books) = joined(&socket).await;
        let (ours, _theirs) = pair(); // the peer never speaks
        let code = Code::new("745 219").expect("parses");
        let lockout = Lockout::new();

        socket.script(state(SoundingState::Lobby, 2));
        let confirmed = attempt_over(&channel, &books, Role::Ceiling)
            .confirm(&code, ours, &lockout)
            .await;
        assert!(matches!(confirmed, Err(AttemptEnd::Superseded)));
        assert_eq!(
            books.borrow().attempt(),
            2,
            "the books moved with the relay"
        );
    }

    /// A dead channel unwinds the confirm the same way: the socket
    /// closes, the step reports it, and nothing calls it fatal.
    #[tokio::test]
    async fn a_dead_channel_unwinds_the_confirm() {
        let socket = Rc::new(FakeSocket::new());
        let (channel, books) = joined(&socket).await;
        let (ours, _theirs) = pair();
        let code = Code::new("745 219").expect("parses");
        let lockout = Lockout::new();

        socket.script(SocketEvent::Closed {
            code: 1006,
            reason: "gone".into(),
        });
        let confirmed = attempt_over(&channel, &books, Role::Ceiling)
            .confirm(&code, ours, &lockout)
            .await;
        assert!(matches!(confirmed, Err(AttemptEnd::ChannelDead(_))));
    }

    /// Through the step, a PeerLeft mid-confirm disturbs nothing —
    /// the peer may come back — and the handshake completes when they do.
    #[tokio::test]
    async fn peer_left_does_not_end_the_confirm() {
        let socket = Rc::new(FakeSocket::new());
        let (channel, books) = joined(&socket).await;
        let (ours, theirs) = pair();
        let code = Code::new("745 219").expect("parses");
        let lockout = Lockout::new();

        socket.script(SocketEvent::Text(
            serde_json::to_string(&ServerMsg::PeerLeft).unwrap(),
        ));
        let (confirmed, peer) = join(
            attempt_over(&channel, &books, Role::Ceiling).confirm(&code, ours, &lockout),
            peer_confirms(&theirs, "745 219"),
        )
        .await;
        peer.expect("the peer confirms");
        assert!(confirmed.is_ok(), "PeerLeft is presence, not termination");
        assert!(!books.borrow().peer_present());
    }

    /// The full two steps against a live counterparty: handshake, 2PC,
    /// ack, COMPLETED — the whole attempt, both parties in one process,
    /// with the ack's MAC verifiable by the relay's own check and the SAS
    /// derived from the same transcript.
    /// The relay link tells the relay about a release with the typed wire
    /// message, carrying the attempt and nothing else, on the one socket the
    /// shares frame then rides.
    #[tokio::test]
    async fn the_relay_link_reports_a_release_on_the_socket() {
        let socket = Rc::new(FakeSocket::new());
        let (channel, books) = joined(&socket).await;
        let link = attempt_over(&channel, &books, Role::Floor).link;
        link.released(1);
        assert_eq!(
            socket.sent().last().map(String::as_str),
            Some(r#"{"type":"output_released","attempt":1}"#)
        );
    }

    #[tokio::test]
    async fn the_whole_attempt_confirm_run_ack_completed() {
        let socket = Rc::new(FakeSocket::new());
        let (channel, books) = joined(&socket).await;
        let (ours, theirs) = pair();
        let code = Code::new("745 219").expect("parses");
        let lockout = Lockout::new();
        let clock = FakeClock::new();

        // The peer plays both steps over the bare pair end: handshake,
        // then the 2PC as the Floor-first side.
        let peer = async {
            let peer_code = Code::new("745 219").expect("parses");
            let frames = Recorded::new(theirs, Party::Respondent);
            let keys = run_handshake(Party::Respondent, "snd_1", 1, &peer_code, &frames)
                .await
                .expect("the peer confirms");
            let sealed = SealedTransport::new(&frames, keys);
            let bit = run_sounding(
                Party::Respondent,
                circuit_variant(Party::Respondent, Role::Floor),
                40,
                &sealed,
            )
            .await
            .expect("the peer's 2PC completes");
            (bit, frames.transcript_hash("snd_1", 1))
        };

        let ours = async {
            let confirmed = attempt_over(&channel, &books, Role::Ceiling)
                .confirm(&code, ours, &lockout)
                .await
                .map_err(|e| format!("{e:?}"))
                .expect("confirm succeeds");
            // The relay answers the ack with COMPLETED; scripted after the
            // confirm so the pump reads it during await_completed.
            socket.script(state(SoundingState::Completed, 1));
            confirmed
                .run(60, &clock, &sounding_web_run::release::ReleaseGuard::new())
                .await
                .map_err(|e| format!("{e:?}"))
                .expect("run completes")
        };

        let (outcome, (peer_bit, peer_hash)) = join(ours, peer).await;
        assert_eq!(
            outcome.deal_possible, peer_bit,
            "both parties read the same bit"
        );
        assert!(outcome.deal_possible, "ceiling 60 ≥ floor 40");

        // The ack this side sent: pinned to the same transcript the peer
        // computed, MAC'd with this party's token, verifiable by the
        // relay's own check.
        let ack = socket
            .sent()
            .iter()
            .find_map(|s| match serde_json::from_str::<ClientMsg>(s) {
                Ok(ClientMsg::ResultAck {
                    attempt,
                    transcript_hash,
                    mac,
                }) => Some((attempt, transcript_hash, mac)),
                _ => None,
            })
            .expect("the ack rode the relay channel");
        assert_eq!(ack.0, 1);
        assert_eq!(ack.1, peer_hash, "both transcripts agree");
        assert!(sounding_protocol::verify_result_ack_mac(
            "token-i", "snd_1", 1, &ack.1, &ack.2
        ));
        assert_eq!(
            outcome.sas.words(),
            Sas::for_result(&peer_hash).words(),
            "the SAS both humans read comes from the same transcript"
        );
        assert!(
            !books.borrow().should_reconnect(),
            "a session with a result is done reconnecting"
        );
    }

    /// The ack wait's classifications, on the standalone wait: PARTIAL
    /// announced is partial-with-result; a grace that expires silently is
    /// the same; ABANDONED is transport-shaped.
    #[tokio::test]
    async fn await_completed_classifies_partial_timeout_and_abandoned() {
        for (script, expect_partial) in [
            (Some(SoundingState::Partial), true),
            (None, true),
            (Some(SoundingState::Abandoned), false),
        ] {
            let socket = Rc::new(FakeSocket::new());
            let (channel, books) = joined(&socket).await;
            let clock = FakeClock::new();
            if let Some(s) = script {
                socket.script(state(s, 1));
            }
            let verdict = await_completed(&channel, &books, &clock, true).await;
            match verdict {
                Err(AttemptEnd::PartialWithResult(bit)) => {
                    assert!(expect_partial, "unexpected partial for {script:?}");
                    assert!(bit, "the bit rides the classification");
                }
                Err(AttemptEnd::ChannelDead(e)) => {
                    assert!(!expect_partial, "unexpected transport end for {script:?}");
                    assert!(e.0.contains("abandoned"), "{e}");
                }
                other => panic!("unexpected verdict {other:?} for {script:?}"),
            }
        }
    }

    /// The frame path proof for the relay pipe: a confirm whose frames
    /// ride the *relay channel itself* parks on the router and is fed by
    /// the pump — no second socket reader anywhere.
    #[tokio::test]
    async fn confirm_over_the_relay_pipe_parks_and_pumps_one_socket() {
        let socket = Rc::new(FakeSocket::new());
        let (channel, books) = joined(&socket).await;
        let relay_pipe = crate::transport::RelayTransport::new(Rc::clone(&channel));
        let code = Code::new("745 219").expect("parses");
        let lockout = Lockout::new();

        // No peer frames scripted: the handshake sends its PAKE frame and
        // parks on recv; the pump then reads the superseding announcement.
        socket.script(state(SoundingState::Lobby, 2));
        let mut confirming = Box::pin(
            attempt_over(&channel, &books, Role::Ceiling).confirm(&code, relay_pipe, &lockout),
        );
        let verdict = (&mut confirming)
            .now_or_never()
            .expect("the scripted disruption resolves the step in one poll chain");
        assert!(matches!(verdict, Err(AttemptEnd::Superseded)));

        // The PAKE frame did go out, as this connection's envelope 0 —
        // frames only after RUNNING, never before (the silent re-confirm's
        // wire rule).
        let sent = socket.sent_bytes();
        assert_eq!(sent.len(), 1);
        let envelope = Envelope::decode(&sent[0]).expect("decodes");
        assert_eq!((envelope.seq, envelope.from), (0, Party::Initiator));
        assert!(matches!(envelope.payload, Opaque(ref p) if !p.is_empty()));
    }
}
