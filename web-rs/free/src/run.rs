//! The free run over the data channel: the initiator orders the attempts, and
//! the joiner's own client guards the joiner.
//!
//! The control lane carries two messages. The initiator sends
//! `start { attempt }` before each attempt's first frame; either side
//! sends `abort` when it gives up. The joiner takes an attempt only if it
//! is the next number, within the cap, and its own lockout has not
//! fallen; anything else is answered with `abort` and ends the Sounding
//! as a deviation.
//!
//! A new attempt follows only a mismatch: once this side's check words have
//! matched, a `start` is out of protocol and ends the Sounding as a deviation,
//! because a second run after a confirmed one would be a second comparison
//! against the joiner's Bound: the initiator, which learns first, could
//! change its number and search for the joiner's.
//!
//! The cap is [`PAKE_MAX_FAILURES_PER_SOUNDING`] attempts. In free a new
//! attempt follows a mismatch (a dead channel ends the Sounding), so the
//! cap matches the failure budget; it also bounds what an initiator could
//! learn by starting attempts and abandoning each before the joiner sees
//! the mismatch, which the joiner's failure count alone would not see.
//!
//! [`FreeLink`] is the free tier's [`RunLink`]: there is no server to tell a
//! confirmation, a mismatch or a result to, so those are no-ops, and the settle
//! returns at once — each side's bit is its own, and the result SAS is the
//! cross-check. It ends an attempt when the channel closes, the other side
//! aborts, or the initiator starts a newer attempt.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use serde::{Deserialize, Serialize};
use sounding_protocol_core::{PAKE_MAX_FAILURES_PER_SOUNDING, Party, Role, TranscriptHash};
use sounding_web_driver::clock::Clock;
use sounding_web_driver::peer::Messages;
use sounding_web_driver::transport::RtcTransport;
use sounding_web_run::ChannelError;
use sounding_web_run::attempt::{AttemptEnd, Disruption, JoinedAttempt, RunLink};
use sounding_web_run::lockout::Lockout;
use sounding_web_run::trace::{TraceBus, TraceDir, TraceSignal};

use crate::mux::{EngineLane, Mux, engine_transport};

/// One control-lane message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Control {
    /// Initiator to joiner: attempt `attempt` begins now.
    Start { attempt: u32 },
    /// Either way: this side has given up on the Sounding.
    Abort,
}

/// What both sides' handles share: the channel and what the control lane
/// has said so far.
struct Shared<M: Messages> {
    mux: Rc<Mux<M>>,
    party: Party,
    /// The latest attempt the initiator started that this side has heard
    /// and not yet taken (the joiner's only).
    heard_start: Cell<Option<u32>>,
    /// Why the Sounding is over, once the other side aborted or said
    /// something this side cannot read.
    ended: RefCell<Option<String>>,
    /// The other side sent `abort`, as opposed to the channel going away.
    they_left: Cell<bool>,
    /// The other side spoke out of protocol on the control lane.
    violated: Cell<bool>,
    /// This side's check words matched on some attempt. In free a new
    /// attempt follows only a mismatch, so a `start` heard after this is out
    /// of protocol: the joiner's Bound may already be in play.
    confirmed: Cell<bool>,
    /// Where the control lane's messages are described, if anyone asked.
    trace: Option<Rc<TraceBus>>,
}

impl<M: Messages> Shared<M> {
    /// Reads one control message and records what it says. `false` once
    /// the channel is gone.
    async fn hear(&self) -> bool {
        let Some(bytes) = self.mux.read_control().await else {
            return false;
        };
        match (serde_json::from_slice::<Control>(&bytes), self.party) {
            (Ok(Control::Start { attempt }), Party::Respondent) if self.confirmed.get() => {
                self.describe(TraceDir::Recv, "start");
                self.violated.set(true);
                self.end(&format!(
                    "the other party started attempt {attempt} after the check words matched"
                ));
            }
            (Ok(Control::Start { attempt }), Party::Respondent) => {
                self.heard_start.set(Some(attempt));
                self.describe(TraceDir::Recv, "start");
            }
            (Ok(Control::Abort), _) => {
                self.describe(TraceDir::Recv, "abort");
                self.they_left.set(true);
                self.end("the other party ended the Sounding");
            }
            // The joiner never starts an attempt, and a message this side
            // cannot read is not this protocol.
            (Ok(Control::Start { .. }), Party::Initiator) | (Err(_), _) => {
                self.violated.set(true);
                self.end("the other party sent a control message out of protocol");
            }
        }
        true
    }

    fn end(&self, why: &str) {
        self.ended
            .borrow_mut()
            .get_or_insert_with(|| why.to_string());
    }

    fn gone(&self) -> ChannelError {
        if let Some(why) = self.ended.borrow().clone() {
            return ChannelError(why);
        }
        ChannelError(
            self.mux
                .closed()
                .unwrap_or_else(|| "the data channel closed".into()),
        )
    }

    async fn send(&self, message: &Control) {
        let bytes = serde_json::to_vec(message).expect("a control message serializes");
        // Best effort: a channel that will not take it is already ending
        // the Sounding on its own. Described only once it is committed.
        if self.mux.write_control(&bytes).await.is_ok() {
            self.describe(
                TraceDir::Send,
                match message {
                    Control::Start { .. } => "start",
                    Control::Abort => "abort",
                },
            );
        }
    }

    /// The message's kind and nothing else of it.
    fn describe(&self, dir: TraceDir, kind: &str) {
        if let Some(bus) = &self.trace {
            bus.push(TraceSignal::Control { dir, kind });
        }
    }
}

/// The free tier's [`RunLink`]: a handle on the shared channel.
pub struct FreeLink<M: Messages> {
    shared: Rc<Shared<M>>,
}

impl<M: Messages> RunLink for FreeLink<M> {
    async fn disrupted(&self, attempt: u32) -> Disruption {
        loop {
            if self.shared.heard_start.get().is_some_and(|n| n > attempt) {
                return Disruption::Superseded;
            }
            if self.shared.ended.borrow().is_some() {
                return Disruption::ChannelDead(self.shared.gone());
            }
            if !self.shared.hear().await {
                return Disruption::ChannelDead(self.shared.gone());
            }
        }
    }

    fn confirmed(&self, _attempt: u32) {
        self.shared.confirmed.set(true);
    }

    fn mismatched(&self, _attempt: u32) {}

    async fn settle<C: Clock>(
        &self,
        _sounding_id: &str,
        _attempt: u32,
        _transcript_hash: &TranscriptHash,
        _deal_possible: bool,
        _clock: &C,
    ) -> Result<(), AttemptEnd> {
        Ok(())
    }
}

/// One party's side of a free Sounding over an open data channel: the
/// identity the pairing fixed, and the attempts so far.
pub struct FreeRun<M: Messages> {
    shared: Rc<Shared<M>>,
    sounding_id: String,
    role: Role,
    peer_max_message_bytes: usize,
    /// The next attempt number this side expects to run.
    next: Cell<u32>,
}

impl<M: Messages> FreeRun<M> {
    /// A run over `channel`, for a peer that advertised
    /// `peer_max_message_bytes`. Party, Role and the Sounding id come from
    /// the pairing.
    pub fn new(
        channel: M,
        peer_max_message_bytes: usize,
        party: Party,
        role: Role,
        sounding_id: String,
    ) -> FreeRun<M> {
        FreeRun {
            shared: Rc::new(Shared {
                mux: Mux::new(channel),
                party,
                heard_start: Cell::new(None),
                ended: RefCell::new(None),
                they_left: Cell::new(false),
                violated: Cell::new(false),
                confirmed: Cell::new(false),
                trace: None,
            }),
            sounding_id,
            role,
            peer_max_message_bytes,
            next: Cell::new(1),
        }
    }

    /// The next attempt, ready to confirm over the transport returned with
    /// it. The initiator starts it; the joiner waits for the initiator to,
    /// and refuses an attempt out of order, past the cap, or after its own
    /// lockout fell.
    pub async fn begin<C: Clock + Clone>(
        &self,
        lockout: &Lockout,
        clock: C,
    ) -> Result<
        (
            JoinedAttempt<FreeLink<M>>,
            RtcTransport<EngineLane<M, C>, C>,
        ),
        AttemptEnd,
    > {
        if lockout.status().hard_locked {
            self.abort().await;
            return Err(AttemptEnd::Mismatch { hard_locked: true });
        }
        let attempt = match self.shared.party {
            Party::Initiator => {
                let attempt = self.next.get();
                self.shared.send(&Control::Start { attempt }).await;
                attempt
            }
            Party::Respondent => self.await_start().await?,
        };
        self.next.set(attempt + 1);
        self.shared.mux.new_attempt();
        let joined = JoinedAttempt {
            link: FreeLink {
                shared: self.shared.clone(),
            },
            sounding_id: self.sounding_id.clone(),
            party: self.shared.party,
            role: self.role,
            attempt,
        };
        let transport = engine_transport(
            self.shared.mux.clone(),
            attempt,
            clock,
            self.shared.party,
            self.peer_max_message_bytes,
        );
        Ok((joined, transport))
    }

    /// Describes this run on `bus`. Observational: nothing about the run
    /// changes.
    pub fn traced(mut self, bus: Rc<TraceBus>) -> FreeRun<M> {
        Rc::get_mut(&mut self.shared)
            .expect("traced is called before the run begins")
            .trace = Some(bus);
        self
    }

    /// The bus this run describes itself on, if any.
    pub fn trace(&self) -> Option<Rc<TraceBus>> {
        self.shared.trace.clone()
    }

    /// Whether the other side sent `abort`, for the page to tell that
    /// apart from a dropped channel.
    pub fn other_party_left(&self) -> bool {
        self.shared.they_left.get()
    }

    /// Whether the other side broke the protocol, on the control lane or
    /// by speaking no lane at all: a deviation, not a dropped connection.
    pub fn other_side_deviated(&self) -> bool {
        self.shared.violated.get() || self.shared.mux.violated()
    }

    /// Resolves once the Sounding is over (the channel gone, or the other
    /// side aborted): what a human gate races, so a person is not left at
    /// a form for a Sounding that has ended.
    pub async fn until_gone(&self) {
        while self.shared.ended.borrow().is_none() && self.shared.hear().await {}
    }

    /// This side has submitted its Bound: once the other side's first
    /// frame arrives, a comparison that stops moving is an error.
    pub fn begin_comparison(&self) {
        self.shared.mux.begin_comparison();
    }

    /// Writes a raw control message, for a test of what a peer that breaks
    /// the protocol does.
    #[cfg(test)]
    pub(crate) async fn send_for_test(&self, message: &[u8]) {
        let _ = self.shared.mux.write_control(message).await;
    }

    /// Tells the other side this side has given up. Best effort.
    pub async fn abort(&self) {
        self.shared.send(&Control::Abort).await;
    }

    /// The joiner's wait for the next `start`, and its guard.
    async fn await_start(&self) -> Result<u32, AttemptEnd> {
        let attempt = loop {
            if let Some(attempt) = self.shared.heard_start.take() {
                break attempt;
            }
            if self.shared.ended.borrow().is_some() || !self.shared.hear().await {
                return Err(AttemptEnd::ChannelDead(self.shared.gone()));
            }
        };
        let due = self.next.get();
        let refusal = if attempt != due {
            Some(format!(
                "the other party started attempt {attempt} where {due} was due"
            ))
        } else if attempt > PAKE_MAX_FAILURES_PER_SOUNDING {
            Some(format!(
                "the other party started attempt {attempt}, past the cap of {PAKE_MAX_FAILURES_PER_SOUNDING}"
            ))
        } else {
            None
        };
        match refusal {
            Some(why) => {
                self.abort().await;
                Err(AttemptEnd::Deviation(why))
            }
            None => Ok(attempt),
        }
    }
}

#[cfg(test)]
mod tests {
    use futures_util::future::join;
    use sounding_protocol_core::Code;
    use sounding_web_driver::fakes::PatientClock;
    use sounding_web_run::attempt::RunOutcome;

    use super::*;
    use crate::test_channel::{ChannelEnd, channel_pair};

    const MAX: usize = 262_144;

    fn sides() -> (FreeRun<ChannelEnd>, FreeRun<ChannelEnd>) {
        let (a, b) = channel_pair();
        (
            FreeRun::new(a, MAX, Party::Initiator, Role::Ceiling, "free_1".into()),
            FreeRun::new(b, MAX, Party::Respondent, Role::Floor, "free_1".into()),
        )
    }

    /// One whole attempt for one side: begin, confirm with `code`, run
    /// with `bound`.
    async fn attempt(
        run: &FreeRun<ChannelEnd>,
        lockout: &Lockout,
        code: &str,
        bound: u64,
    ) -> Result<RunOutcome, AttemptEnd> {
        let code = Code::new(code).expect("a test code parses");
        let clock = PatientClock;
        let (joined, transport) = run.begin(lockout, PatientClock).await?;
        let confirmed = joined.confirm(&code, transport, lockout).await?;
        confirmed
            .run(
                bound,
                &clock,
                &sounding_web_run::release::ReleaseGuard::new(),
            )
            .await
    }

    fn outcome(result: Result<RunOutcome, AttemptEnd>) -> RunOutcome {
        result.unwrap_or_else(|e| panic!("the attempt ended: {e:?}"))
    }

    /// A whole free Sounding with no network: both sides learn the same
    /// bit and read the same SAS.
    #[tokio::test]
    async fn a_whole_sounding_runs_over_one_channel() {
        let (initiator, joiner) = sides();
        let (li, lj) = (Lockout::new(), Lockout::new());
        // Ceiling 60 over floor 40: a deal is possible.
        let (i, j) = join(
            attempt(&initiator, &li, "745 219", 60),
            attempt(&joiner, &lj, "745 219", 40),
        )
        .await;
        let (i, j) = (outcome(i), outcome(j));
        assert!(i.deal_possible && j.deal_possible);
        assert_eq!(i.sas, j.sas, "the cross-check agrees");
    }

    /// A mismatch costs both budgets one failure, and the next attempt
    /// over the same channel runs to a result: stale frames of attempt 1
    /// cannot leak into attempt 2.
    #[tokio::test]
    async fn a_mismatch_then_a_retry_over_the_same_channel() {
        let (initiator, joiner) = sides();
        let (li, lj) = (Lockout::new(), Lockout::new());
        let (i, j) = join(
            attempt(&initiator, &li, "745 219", 30),
            attempt(&joiner, &lj, "745 218", 40),
        )
        .await;
        assert!(matches!(
            i,
            Err(AttemptEnd::Mismatch { hard_locked: false })
        ));
        assert!(matches!(
            j,
            Err(AttemptEnd::Mismatch { hard_locked: false })
        ));
        assert_eq!(li.status().failures_total, 1);
        assert_eq!(lj.status().failures_total, 1);
        // Ceiling 30 under floor 40: no deal.
        let (i, j) = join(
            attempt(&initiator, &li, "745 219", 30),
            attempt(&joiner, &lj, "745 219", 40),
        )
        .await;
        let (i, j) = (outcome(i), outcome(j));
        assert!(!i.deal_possible && !j.deal_possible);
        assert_eq!(i.sas, j.sas);
    }

    /// The joiner refuses an attempt that is not the next one, says so on
    /// the control lane, and ends as a deviation.
    #[tokio::test]
    async fn the_joiner_refuses_an_attempt_out_of_order() {
        let (raw, theirs) = channel_pair();
        let joiner = FreeRun::new(theirs, MAX, Party::Respondent, Role::Floor, "free_1".into());
        let initiator = Mux::new(raw);
        initiator
            .write_control(br#"{"type":"start","attempt":2}"#)
            .await
            .unwrap();
        let refused = joiner.begin(&Lockout::new(), PatientClock).await;
        let Err(AttemptEnd::Deviation(why)) = refused else {
            panic!("an out-of-order start is a deviation");
        };
        assert!(why.contains("attempt 2 where 1 was due"), "{why}");
        assert_eq!(
            initiator.read_control().await.as_deref(),
            Some(&br#"{"type":"abort"}"#[..])
        );
    }

    /// Past the cap, the joiner refuses even the next number.
    #[tokio::test]
    async fn the_joiner_refuses_an_attempt_past_the_cap() {
        let (raw, theirs) = channel_pair();
        let joiner = FreeRun::new(theirs, MAX, Party::Respondent, Role::Floor, "free_1".into());
        let past = PAKE_MAX_FAILURES_PER_SOUNDING + 1;
        joiner.next.set(past);
        let initiator = Mux::new(raw);
        let start = serde_json::to_vec(&Control::Start { attempt: past }).unwrap();
        initiator.write_control(&start).await.unwrap();
        let refused = joiner.begin(&Lockout::new(), PatientClock).await;
        let Err(AttemptEnd::Deviation(why)) = refused else {
            panic!("an attempt past the cap is a deviation");
        };
        assert!(why.contains("past the cap"), "{why}");
    }

    /// A joiner whose lockout fell takes no further attempt, and tells
    /// the initiator.
    #[tokio::test]
    async fn a_locked_joiner_takes_no_attempt() {
        let (raw, theirs) = channel_pair();
        let joiner = FreeRun::new(theirs, MAX, Party::Respondent, Role::Floor, "free_1".into());
        let lockout = Lockout::new();
        while !lockout.record_failure().hard_locked {}
        let refused = joiner.begin(&lockout, PatientClock).await;
        assert!(matches!(
            refused,
            Err(AttemptEnd::Mismatch { hard_locked: true })
        ));
        assert_eq!(
            Mux::new(raw).read_control().await.as_deref(),
            Some(&br#"{"type":"abort"}"#[..])
        );
    }

    /// An abort ends the other side's attempt mid-confirm, saying why.
    #[tokio::test]
    async fn an_abort_ends_the_other_sides_attempt() {
        let (initiator, joiner) = sides();
        let lockout = Lockout::new();
        let code = Code::new("745 219").unwrap();
        let (joined, transport) = initiator.begin(&lockout, PatientClock).await.unwrap();
        // The joiner hears the start, then gives up instead of confirming.
        let (_attempt, _transport) = joiner.begin(&Lockout::new(), PatientClock).await.unwrap();
        joiner.abort().await;
        let ended = joined.confirm(&code, transport, &lockout).await;
        let Err(AttemptEnd::ChannelDead(why)) = ended else {
            panic!("the abort ends the attempt");
        };
        assert!(why.0.contains("ended the Sounding"), "{why}");
        assert_eq!(lockout.status().failures_total, 0, "no failure counted");
    }

    /// A superseding attempt starts with a handshake, where a person may
    /// be the wait: the comparison's bound does not carry over.
    #[tokio::test]
    async fn a_new_attempt_lifts_the_comparisons_bound() {
        use sounding_core::Transport;
        use sounding_web_driver::fakes::FakeClock;

        let (raw, theirs) = channel_pair();
        let joiner = FreeRun::new(theirs, MAX, Party::Respondent, Role::Floor, "free_1".into());
        let initiator = Mux::new(raw);
        let start = |attempt| serde_json::to_vec(&Control::Start { attempt }).unwrap();
        let sender = |attempt| {
            engine_transport(
                initiator.clone(),
                attempt,
                PatientClock,
                Party::Initiator,
                MAX,
            )
        };
        let lockout = Lockout::new();
        initiator.write_control(&start(1)).await.unwrap();
        let (_joined, first) = joiner
            .begin(&lockout, Rc::new(FakeClock::new()))
            .await
            .unwrap();
        joiner.begin_comparison();
        sender(1).send(Party::Respondent, vec![1]).await.unwrap();
        first.recv(Party::Initiator).await.unwrap();

        initiator.write_control(&start(2)).await.unwrap();
        let (_joined, second) = joiner
            .begin(&lockout, Rc::new(FakeClock::new()))
            .await
            .unwrap();
        let later = sender(2);
        let (received, ()) = join(second.recv(Party::Initiator), async {
            for _ in 0..20 {
                tokio::task::yield_now().await;
            }
            later.send(Party::Respondent, vec![2]).await.unwrap();
        })
        .await;
        assert_eq!(received.expect("a handshake is not bounded"), vec![2]);
    }

    /// A newer start supersedes the joiner's live attempt.
    #[tokio::test]
    async fn a_newer_start_supersedes_the_joiners_attempt() {
        let (raw, theirs) = channel_pair();
        let joiner = FreeRun::new(theirs, MAX, Party::Respondent, Role::Floor, "free_1".into());
        let initiator = Mux::new(raw);
        for attempt in [1, 2] {
            let start = serde_json::to_vec(&Control::Start { attempt }).unwrap();
            initiator.write_control(&start).await.unwrap();
        }
        let lockout = Lockout::new();
        // Taking attempt 1 reads only the first start.
        let (joined, transport) = joiner.begin(&lockout, PatientClock).await.unwrap();
        let ended = joined
            .confirm(&Code::new("745 219").unwrap(), transport, &lockout)
            .await;
        assert!(matches!(ended, Err(AttemptEnd::Superseded)));
        // And attempt 2 is the next one taken.
        let (joined, _) = joiner.begin(&lockout, PatientClock).await.unwrap();
        assert_eq!(joined.attempt, 2);
    }

    /// Once the check words matched, a newer start is not a retry: in free a
    /// new attempt follows only a mismatch, so the joiner refuses it as out of
    /// protocol, tells the initiator, and takes no second attempt.
    #[tokio::test]
    async fn the_joiner_refuses_a_start_after_its_check_words_matched() {
        let (initiator, joiner) = sides();
        let (li, lj) = (Lockout::new(), Lockout::new());
        let code = Code::new("745 219").unwrap();
        let ((ji, ti), (jj, tj)) = join(
            async { initiator.begin(&li, PatientClock).await.unwrap() },
            async { joiner.begin(&lj, PatientClock).await.unwrap() },
        )
        .await;
        let (ci, cj) = join(ji.confirm(&code, ti, &li), jj.confirm(&code, tj, &lj)).await;
        assert!(ci.is_ok() && cj.is_ok(), "the check words match");

        // The initiator starts attempt 2 anyway.
        let (_again, _) = initiator.begin(&li, PatientClock).await.unwrap();
        let refused = joiner.begin(&lj, PatientClock).await;
        let Err(AttemptEnd::ChannelDead(why)) = refused else {
            panic!("a start after a match ends the Sounding");
        };
        assert!(why.0.contains("after the check words matched"), "{why}");
        assert!(joiner.other_side_deviated(), "named as a deviation");
    }

    /// The initiator's own control messages are not the joiner's to send.
    #[tokio::test]
    async fn the_initiator_hears_a_start_as_out_of_protocol() {
        let (ours, raw) = channel_pair();
        let initiator = FreeRun::new(ours, MAX, Party::Initiator, Role::Ceiling, "free_1".into());
        let joiner = Mux::new(raw);
        let start = serde_json::to_vec(&Control::Start { attempt: 1 }).unwrap();
        joiner.write_control(&start).await.unwrap();
        let lockout = Lockout::new();
        let (joined, transport) = initiator.begin(&lockout, PatientClock).await.unwrap();
        let ended = joined
            .confirm(&Code::new("745 219").unwrap(), transport, &lockout)
            .await;
        let Err(AttemptEnd::ChannelDead(why)) = ended else {
            panic!("out of protocol ends the attempt");
        };
        assert!(why.0.contains("out of protocol"), "{why}");
    }
}
