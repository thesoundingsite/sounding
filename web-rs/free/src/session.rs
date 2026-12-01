//! The free page's driver: pairing, then the run, emitting one
//! [`FreeScreen`] on every visible change, with the human gates as
//! [`FreeInputs`]. The twin of the paid session's interactive driver over
//! another pipe, and much smaller: no reconnect, no lobby, no rerun. A
//! dropped channel ends the Sounding, and a new link is a new Sounding.
//!
//! The lockout is in memory, as long as the page lives: reloading a free
//! page abandons its Sounding, and the joiner's other guard, the attempt
//! cap, is per channel.

use std::cell::{Cell, RefCell};
use std::future::Future;
use std::rc::Rc;

use futures_util::future::{Either, select};
use sounding_core::TraceObserver;
use sounding_protocol_core::{Code, Party};
use sounding_web_driver::DriverError;
use sounding_web_driver::clock::Clock;
use sounding_web_driver::peer::{Messages, PeerEvent, PeerFactory, PeerLink};
use sounding_web_run::attempt::AttemptEnd;
use sounding_web_run::lockout::Lockout;
use sounding_web_run::release::ReleaseGuard;
use sounding_web_run::screen::{RunFlags, RunScreen};
use sounding_web_run::trace::{BusObserver, TraceBus, TracedPipe};
use tokio::sync::mpsc;

use crate::derpmap::DerpMap;
use crate::pairing::{
    Deployment, Derived, PairError, Paired, Progress, SocketOpener, choose_server, initiate, join,
};
use crate::report::ConnectionReport;
use crate::run::FreeRun;
use crate::signal::SignalEnv;
use sounding_protocol_core::Role;

/// Where pairing stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairingScreen {
    WaitingForJoiner,
    JoinerArrived,
    Connecting,
    StillWaiting,
}

/// How a free Sounding failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// ICE found no path.
    NoPath,
    /// No signaling relay could be reached.
    NoRelay,
    /// The other party aborted before the comparison.
    Left,
    /// The channel dropped before the comparison.
    Dropped,
    /// The channel ended, or the other party left, during the comparison:
    /// they may hold the result.
    EndedComparing,
    /// The same, after this side released its share of the result (the
    /// joiner's output-wire shares, the creator's `lambda`): the other side
    /// may hold the result and this side does not, whichever side this is.
    EndedAfterRelease,
    /// A failure with no more specific screen.
    Fatal,
}

/// Exactly one screen to render.
#[derive(Debug, Clone, PartialEq)]
pub enum FreeScreen {
    Pairing(PairingScreen),
    Run(RunScreen),
    Failed(Failure),
}

/// The decision, first match wins: the run's terminal screens outrank a
/// failure, and a failure outranks the attempt's own outcomes, in the
/// paid table's order.
pub fn free_screen(flags: &RunFlags, failure: Option<Failure>) -> FreeScreen {
    if let Some(run) = flags.terminal() {
        return FreeScreen::Run(run);
    }
    if let Some(failure) = failure {
        return FreeScreen::Failed(failure);
    }
    if let Some(run) = flags.outcome() {
        return FreeScreen::Run(run);
    }
    flags.gate().map_or(
        FreeScreen::Pairing(PairingScreen::Connecting),
        FreeScreen::Run,
    )
}

/// One human press.
#[derive(Debug, Clone)]
enum Input {
    Confirm(Code),
    Retry(Code),
    Bound(u64),
}

/// The page's half of the input channel.
#[derive(Clone)]
pub struct FreeInputs {
    tx: mpsc::UnboundedSender<Input>,
}

impl FreeInputs {
    /// Step 1's press. An empty box does not confirm.
    pub fn confirm_code(&self, box_contents: &str) {
        if let Ok(code) = Code::new(box_contents) {
            let _ = self.tx.send(Input::Confirm(code));
        }
    }

    /// The mismatch screen's retry, with whatever the box now holds.
    pub fn retry_code(&self, box_contents: &str) {
        if let Ok(code) = Code::new(box_contents) {
            let _ = self.tx.send(Input::Retry(code));
        }
    }

    /// Step 2's submit; the page validates first.
    pub fn submit_bound(&self, bound: u64) {
        let _ = self.tx.send(Input::Bound(bound));
    }
}

/// The driver's half of the input channel.
pub struct InputQueue(RefCell<mpsc::UnboundedReceiver<Input>>);

/// A connected pair of input halves.
pub fn free_inputs() -> (FreeInputs, InputQueue) {
    let (tx, rx) = mpsc::unbounded_channel();
    (FreeInputs { tx }, InputQueue(RefCell::new(rx)))
}

/// Who is watching this Sounding: the drawer's two feeds. Empty is an
/// unwatched Sounding, exactly the same run.
#[derive(Clone, Default)]
pub struct Watch {
    pub trace: Option<Rc<TraceBus>>,
    pub report: Option<Rc<ConnectionReport>>,
}

impl Watch {
    /// Hands what pairing said to the report.
    fn hear(&self, progress: &Progress) {
        let Some(report) = &self.report else { return };
        match progress {
            Progress::Exchanged {
                kind,
                flow,
                sealed_bytes,
            } => report.exchanged(*kind, *flow, *sealed_bytes),
            Progress::Shared(candidates) => report.shared(candidates),
            Progress::Received(candidates) => report.received(candidates),
            Progress::JoinerArrived | Progress::StillWaiting => {}
        }
    }
}

/// The initiator's whole Sounding. The server comes first, because the link
/// names it: `on_server` hears its host before anything is emitted, or
/// hears `None` when no server answered and the Sounding has ended. `map`
/// is what the initiator chose: a DERP map, or one host. `secure`: whether
/// the page is HTTPS.
#[allow(clippy::too_many_arguments)]
pub async fn run_initiator<
    M: DerpMap,
    O: SocketOpener,
    P: PeerFactory,
    C: Clock + Clone,
    E: SignalEnv,
>(
    token: &str,
    role: Role,
    map: &M,
    secure: bool,
    deployment: &Deployment,
    opener: &O,
    peers: &P,
    clock: C,
    env: &E,
    inputs: &InputQueue,
    emit: &dyn Fn(FreeScreen),
    watch: &Watch,
    on_server: &dyn Fn(Option<&str>),
) {
    let chosen = match choose_server(map, secure, opener, &clock, watch.report.as_ref()).await {
        Ok(chosen) => chosen,
        Err(error) => {
            on_server(None);
            let paired: Result<Paired<P::Link>, PairError> = Err(error.into());
            finish(token, Party::Initiator, paired, clock, inputs, emit, watch).await;
            return;
        }
    };
    on_server(Some(&chosen.host));
    emit(FreeScreen::Pairing(PairingScreen::WaitingForJoiner));
    let report = |progress: Progress| {
        watch.hear(&progress);
        if progress == Progress::JoinerArrived {
            emit(FreeScreen::Pairing(PairingScreen::JoinerArrived));
        }
    };
    let paired = initiate(
        token,
        role,
        chosen,
        deployment,
        peers,
        &clock,
        env,
        watch.report.as_ref(),
        &report,
    )
    .await;
    finish(token, Party::Initiator, paired, clock, inputs, emit, watch).await;
}

/// The joiner's whole Sounding, from the press that consents, over the
/// server its link names (`host`).
#[allow(clippy::too_many_arguments)]
pub async fn run_joiner<O: SocketOpener, P: PeerFactory, C: Clock + Clone, E: SignalEnv>(
    token: &str,
    host: &str,
    secure: bool,
    consent: impl Future<Output = ()>,
    deployment: &Deployment,
    opener: &O,
    peers: &P,
    clock: C,
    env: &E,
    inputs: &InputQueue,
    emit: &dyn Fn(FreeScreen),
    watch: &Watch,
) {
    let consent = async {
        consent.await;
        emit(FreeScreen::Pairing(PairingScreen::Connecting));
    };
    let report = |progress: Progress| {
        watch.hear(&progress);
        if progress == Progress::StillWaiting {
            emit(FreeScreen::Pairing(PairingScreen::StillWaiting));
        }
    };
    let paired = join(
        token,
        host,
        secure,
        consent,
        deployment,
        opener,
        peers,
        &clock,
        env,
        watch.report.as_ref(),
        &report,
    )
    .await;
    finish(token, Party::Respondent, paired, clock, inputs, emit, watch).await;
}

/// An open data channel that also listens to its connection: once the
/// browser says the connection failed, a read answers `Ok(0)`, which is what
/// a closed channel says, because a data channel whose peer has died does not
/// close by itself. `disconnected` is not a failure; it can recover.
///
/// No task is spawned: the mux's pumper is the one reader, and both queues
/// lose nothing when the race drops the loser.
pub struct ListeningChannel<'l, L: PeerLink> {
    channel: L::Channel,
    link: &'l L,
}

impl<'l, L: PeerLink> ListeningChannel<'l, L> {
    pub fn new(channel: L::Channel, link: &'l L) -> ListeningChannel<'l, L> {
        ListeningChannel { channel, link }
    }

    async fn failed(&self) {
        while !matches!(self.link.next_event().await, PeerEvent::IceFailed) {}
    }
}

impl<L: PeerLink> Messages for ListeningChannel<'_, L> {
    async fn write(&self, message: Vec<u8>) -> Result<(), DriverError> {
        self.channel.write(message).await
    }

    async fn read(&self, buffer: &mut [u8]) -> Result<usize, DriverError> {
        // `select` polls the channel first: what arrived before the failure
        // is read before the failure is believed.
        let reading = std::pin::pin!(self.channel.read(buffer));
        let failing = std::pin::pin!(self.failed());
        match select(reading, failing).await {
            Either::Left((read, _)) => read,
            Either::Right(((), _)) => Ok(0),
        }
    }
}

async fn finish<L: PeerLink, C: Clock + Clone>(
    token: &str,
    party: Party,
    paired: Result<Paired<L>, PairError>,
    clock: C,
    inputs: &InputQueue,
    emit: &dyn Fn(FreeScreen),
    watch: &Watch,
) {
    let paired = match paired {
        Ok(paired) => paired,
        Err(error) => {
            emit(match error {
                PairError::IceFailed => FreeScreen::Failed(Failure::NoPath),
                PairError::Signal(_) => FreeScreen::Failed(Failure::NoRelay),
                PairError::OutOfDate { .. } => FreeScreen::Run(RunScreen::OutOfDate),
                PairError::Peer(_) => FreeScreen::Failed(Failure::Fatal),
            });
            return;
        }
    };
    // Held for the whole run, then closed (`linger`): the link owns the
    // connection, and the channel dies with it.
    let Paired {
        link,
        channel,
        peer_max_message_bytes,
        role,
    } = paired;
    let sounding_id = Derived::from_token(token).sounding_id;
    report_path(&link, watch).await;
    let channel = ListeningChannel::new(channel, &link);
    let run = FreeRun::new(channel, peer_max_message_bytes, party, role, sounding_id);
    let run = match &watch.trace {
        Some(bus) => run.traced(Rc::clone(bus)),
        None => run,
    };
    drive_run(&run, role, clock.clone(), inputs, emit).await;
    // Again at the end: the pair in use can change during a run.
    report_path(&link, watch).await;
    linger(&run, &clock).await;
    link.close();
}

/// How long a side whose run has ended keeps its connection open for the
/// other side to close first.
const LINGER_MS: f64 = 5_000.0;

/// However a run ended, its connection is closed, so ICE stops and the
/// other side stops seeing this side's address as live. Not at once:
/// closing a connection does not wait for what this side wrote last (an
/// `abort`, its last engine frame) to leave the browser, so the side waits
/// until the other side's channel closes, or [`LINGER_MS`] pass. A channel
/// already gone ends the wait at once.
async fn linger<M: Messages, C: Clock>(run: &FreeRun<M>, clock: &C) {
    let gone = std::pin::pin!(run.until_gone());
    let bound = std::pin::pin!(clock.sleep_ms(LINGER_MS));
    let _ = select(gone, bound).await;
}

/// Reads the path off the connection, keeping what the report has if the
/// browser now says nothing (a closed connection reports no pair).
async fn report_path<L: PeerLink>(link: &L, watch: &Watch) {
    if let Some(report) = &watch.report {
        report.connected();
        if let Some(detail) = link.path_detail().await {
            report.path(Some(detail));
        }
    }
}

/// The view: the flags and the failure, emitted when the screen changes.
struct View<'a> {
    flags: RefCell<RunFlags>,
    failure: Cell<Option<Failure>>,
    last: RefCell<Option<FreeScreen>>,
    emit: &'a dyn Fn(FreeScreen),
}

impl View<'_> {
    fn refresh(&self) {
        let screen = free_screen(&self.flags.borrow(), self.failure.get());
        let mut last = self.last.borrow_mut();
        if last.as_ref() != Some(&screen) {
            (self.emit)(screen.clone());
            *last = Some(screen);
        }
    }

    fn update(&self, mutate: impl FnOnce(&mut RunFlags)) {
        mutate(&mut self.flags.borrow_mut());
        self.refresh();
    }
}

/// From an open channel to the end of the Sounding.
pub async fn drive_run<M: Messages, C: Clock + Clone>(
    run: &FreeRun<M>,
    role: Role,
    clock: C,
    inputs: &InputQueue,
    emit: &dyn Fn(FreeScreen),
) {
    let view = View {
        flags: RefCell::new(RunFlags {
            role: Some(role),
            ..RunFlags::default()
        }),
        failure: Cell::new(None),
        last: RefCell::new(None),
        emit,
    };
    let trace = run.trace();
    let observer = trace.clone().map(BusObserver);
    let observer: Option<&dyn TraceObserver> = observer.as_ref().map(|o| o as _);
    let lockout = Lockout::new();
    // In memory: a free Sounding does not outlive its page.
    let release = ReleaseGuard::new();
    let mut owed_code: Option<Code> = None;
    loop {
        // Once this side has released its share of the result, a new attempt
        // would be a second comparison against its Bound: refuse it
        // (`sounding_web_run::release`).
        if release.released() {
            return ended(run, &view, AttemptEnd::Withheld).await;
        }
        // Step 1's code: a retry's, an owed silent re-confirm's, or a press.
        let code = match owed_code.take() {
            Some(code) => code,
            None => match gate(run, &view, inputs, confirm_press, |_| {}).await {
                Some(code) => code,
                None => return gone(run, &view).await,
            },
        };
        view.update(|f| {
            f.confirming = true;
            f.code_mismatch = false;
        });
        let attempt = async {
            let (joined, transport) = run.begin(&lockout, clock.clone()).await?;
            // Numbering restarts with each attempt's handshake, as the
            // envelopes' does.
            let traced = TracedPipe::new(transport, trace.clone());
            joined
                .confirm_traced(&code, traced, &lockout, observer)
                .await
        };
        let confirmed = match attempt.await {
            Ok(confirmed) => confirmed,
            Err(AttemptEnd::Mismatch { hard_locked }) => {
                let mismatched = |f: &mut RunFlags| {
                    f.confirming = false;
                    f.code_mismatch = true;
                    f.hard_locked = hard_locked;
                };
                if hard_locked {
                    view.update(mismatched);
                    run.abort().await;
                    return;
                }
                match gate(run, &view, inputs, retry_press, mismatched).await {
                    Some(code) => {
                        view.update(|f| {
                            f.on_new_attempt();
                        });
                        owed_code = Some(code);
                        continue;
                    }
                    None => return gone(run, &view).await,
                }
            }
            Err(AttemptEnd::Superseded) => {
                let owed = view.flags.borrow_mut().on_new_attempt();
                view.refresh();
                if owed {
                    owed_code = Some(code.clone());
                }
                continue;
            }
            Err(end) => return ended(run, &view, end).await,
        };
        let became_confirmed = |f: &mut RunFlags| {
            f.confirming = false;
            f.confirmed = true;
        };
        let Some(bound) = gate(run, &view, inputs, bound_press, became_confirmed).await else {
            return gone(run, &view).await;
        };
        view.update(|f| f.bound_submitted = true);
        run.begin_comparison();
        match confirmed
            .run_traced(bound, &clock, observer, &release)
            .await
        {
            Ok(outcome) => {
                return view.update(|f| {
                    f.result = Some(outcome.deal_possible);
                    f.result_sas = Some(outcome.sas);
                });
            }
            Err(AttemptEnd::Superseded) => {
                let owed = view.flags.borrow_mut().on_new_attempt();
                view.refresh();
                if owed {
                    owed_code = Some(code.clone());
                }
                continue;
            }
            // After the release the other side may hold the result, so that
            // outranks a deviation: the deviation screen says no result was
            // produced, which is no longer this side's to promise.
            Err(_) if release.released() => {
                return ended(run, &view, AttemptEnd::Withheld).await;
            }
            Err(end) => return ended(run, &view, end).await,
        }
    }
}

fn confirm_press(input: Input) -> Option<Code> {
    match input {
        Input::Confirm(code) => Some(code),
        _ => None,
    }
}

fn retry_press(input: Input) -> Option<Code> {
    match input {
        Input::Retry(code) => Some(code),
        _ => None,
    }
}

fn bound_press(input: Input) -> Option<u64> {
    match input {
        Input::Bound(bound) => Some(bound),
        _ => None,
    }
}

/// A human gate: stale presses are dropped, `arrive` changes the flags and
/// the screen is shown (in that order, so a press can only be made against
/// this screen), and the next press of the right kind is taken, unless the Sounding ends first.
// One reader of the queue at a time: the driver is one task, and a gate
// is the only place it reads.
#[allow(clippy::await_holding_refcell_ref)]
async fn gate<M: Messages, T>(
    run: &FreeRun<M>,
    view: &View<'_>,
    inputs: &InputQueue,
    wanted: fn(Input) -> Option<T>,
    arrive: impl FnOnce(&mut RunFlags),
) -> Option<T> {
    let mut queue = inputs.0.borrow_mut();
    while queue.try_recv().is_ok() {}
    view.update(arrive);
    let pressing = std::pin::pin!(async {
        loop {
            match queue.recv().await {
                Some(input) => {
                    if let Some(value) = wanted(input) {
                        return Some(value);
                    }
                }
                // The page went away: nothing will press this.
                None => return None,
            }
        }
    });
    let watching = std::pin::pin!(run.until_gone());
    match select(pressing, watching).await {
        Either::Left((pressed, _)) => pressed,
        Either::Right(((), _)) => None,
    }
}

/// The Sounding ended at a human gate, before any comparison: or at any
/// point, by the other side breaking the protocol, which is said as that.
async fn gone<M: Messages>(run: &FreeRun<M>, view: &View<'_>) {
    if run.other_side_deviated() {
        view.update(|f| f.deviation = true);
        run.abort().await;
        return;
    }
    view.failure.set(Some(if run.other_party_left() {
        Failure::Left
    } else {
        Failure::Dropped
    }));
    view.refresh();
}

/// An attempt ended short of a result.
async fn ended<M: Messages>(run: &FreeRun<M>, view: &View<'_>, end: AttemptEnd) {
    match end {
        AttemptEnd::Deviation(_) => {
            view.update(|f| f.deviation = true);
            run.abort().await;
        }
        AttemptEnd::OutOfDate => {
            view.update(|f| f.out_of_date = true);
            run.abort().await;
        }
        AttemptEnd::Fatal(_) => {
            view.failure.set(Some(Failure::Fatal));
            view.refresh();
            run.abort().await;
        }
        // The other side started another attempt after this side released:
        // it may hold the result, and this side has not got it.
        AttemptEnd::Withheld => {
            view.failure.set(Some(Failure::EndedAfterRelease));
            view.refresh();
            run.abort().await;
        }
        AttemptEnd::PartialWithResult(deal_possible) => {
            view.update(|f| f.result = Some(deal_possible));
        }
        // Handled by the caller; here only so the match is total.
        AttemptEnd::Mismatch { hard_locked } => {
            view.update(|f| {
                f.code_mismatch = true;
                f.hard_locked = hard_locked;
            });
        }
        AttemptEnd::ChannelDead(_) | AttemptEnd::SoundingOver | AttemptEnd::Superseded => {
            if view.flags.borrow().bound_submitted && !run.other_side_deviated() {
                view.failure.set(Some(Failure::EndedComparing));
                view.refresh();
            } else {
                gone(run, view).await;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::time::Duration;

    use futures_util::future::join;
    use sounding_peer::SignalPayload;
    use sounding_protocol_core::Role;
    use sounding_web_driver::fakes::PatientClock;

    use super::*;
    use crate::test_channel::{ChannelEnd, channel_pair};

    const MAX: usize = 262_144;

    /// One side's run, which presses whatever its `script` says the moment
    /// a screen asks.
    struct Side {
        run: FreeRun<ChannelEnd>,
        role: Role,
        screens: Rc<RefCell<Vec<FreeScreen>>>,
        inputs: InputQueue,
        sender: FreeInputs,
        codes: RefCell<Vec<&'static str>>,
        bound: Option<u64>,
    }

    fn side(
        end: ChannelEnd,
        party: Party,
        role: Role,
        codes: &[&'static str],
        bound: Option<u64>,
    ) -> Side {
        side_in("free_1", end, party, role, codes, bound)
    }

    /// [`side`], in the Sounding `sounding_id` names.
    fn side_in(
        sounding_id: &str,
        end: ChannelEnd,
        party: Party,
        role: Role,
        codes: &[&'static str],
        bound: Option<u64>,
    ) -> Side {
        let (sender, inputs) = free_inputs();
        Side {
            run: FreeRun::new(end, MAX, party, role, sounding_id.into()),
            role,
            screens: Rc::default(),
            inputs,
            sender,
            codes: RefCell::new(codes.iter().rev().copied().collect()),
            bound,
        }
    }

    impl Side {
        async fn play(&self) {
            let emit = |screen: FreeScreen| {
                self.screens.borrow_mut().push(screen.clone());
                match screen {
                    FreeScreen::Run(RunScreen::ConfirmEntry) => {
                        if let Some(code) = self.codes.borrow_mut().pop() {
                            self.sender.confirm_code(code);
                        }
                    }
                    FreeScreen::Run(RunScreen::CodeMismatch { .. }) => {
                        if let Some(code) = self.codes.borrow_mut().pop() {
                            self.sender.retry_code(code);
                        }
                    }
                    FreeScreen::Run(RunScreen::BoundEntry { .. }) => {
                        if let Some(bound) = self.bound {
                            self.sender.submit_bound(bound);
                        }
                    }
                    _ => {}
                }
            };
            drive_run(&self.run, self.role, PatientClock, &self.inputs, &emit).await;
        }

        fn last(&self) -> FreeScreen {
            self.screens.borrow().last().unwrap().clone()
        }
    }

    fn pair_of(
        i_codes: &[&'static str],
        i_bound: u64,
        j_codes: &[&'static str],
        j_bound: u64,
    ) -> (Side, Side) {
        let (a, b) = channel_pair();
        (
            side(a, Party::Initiator, Role::Ceiling, i_codes, Some(i_bound)),
            side(b, Party::Respondent, Role::Floor, j_codes, Some(j_bound)),
        )
    }

    fn result_of(screen: FreeScreen) -> (bool, sounding_protocol_core::Sas) {
        match screen {
            FreeScreen::Run(RunScreen::Result { deal_possible, sas }) => {
                (deal_possible, sas.expect("the words are in hand"))
            }
            other => panic!("not a result: {other:?}"),
        }
    }

    #[tokio::test]
    async fn both_sides_walk_the_screens_to_the_same_result() {
        let (i, j) = pair_of(&["745 219"], 60, &["745 219"], 40);
        join(i.play(), j.play()).await;
        let (i_bit, i_sas) = result_of(i.last());
        let (j_bit, j_sas) = result_of(j.last());
        assert!(i_bit && j_bit);
        assert_eq!(i_sas, j_sas);
        assert_eq!(
            j.screens
                .borrow()
                .iter()
                .take(3)
                .cloned()
                .collect::<Vec<_>>(),
            vec![
                FreeScreen::Run(RunScreen::ConfirmEntry),
                FreeScreen::Run(RunScreen::ConfirmWaiting),
                FreeScreen::Run(RunScreen::BoundEntry {
                    role: Role::Floor,
                    retried: false
                }),
            ]
        );
    }

    #[tokio::test]
    async fn a_mismatch_shows_retry_and_the_retry_runs_to_a_result() {
        let (i, j) = pair_of(&["745 219", "745 219"], 30, &["745 218", "745 219"], 40);
        join(i.play(), j.play()).await;
        let (i_bit, i_sas) = result_of(i.last());
        let (j_bit, j_sas) = result_of(j.last());
        assert!(!i_bit && !j_bit);
        assert_eq!(i_sas, j_sas);
        assert!(
            i.screens
                .borrow()
                .contains(&FreeScreen::Run(RunScreen::CodeMismatch {
                    can_retry: true
                }))
        );
    }

    /// A traced run describes the wire, the engine and the control lane,
    /// and the control rows carry the message's kind and nothing else.
    #[tokio::test]
    async fn a_traced_run_describes_all_three_layers() {
        use sounding_web_run::trace::{TraceBus, TraceDir, TraceRecord};
        let (mut i, mut j) = pair_of(&["745 219"], 60, &["745 219"], 40);
        let (i_bus, j_bus) = (
            Rc::new(TraceBus::new(|| 0.0)),
            Rc::new(TraceBus::new(|| 0.0)),
        );
        i.run = i.run.traced(Rc::clone(&i_bus));
        j.run = j.run.traced(Rc::clone(&j_bus));
        join(i.play(), j.play()).await;
        let (sent, heard) = (i_bus.snapshot(), j_bus.snapshot());
        let control = |records: &[TraceRecord]| {
            records
                .iter()
                .filter_map(|r| match r {
                    TraceRecord::Control { dir, kind, .. } => Some((*dir, kind.clone())),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(control(&sent), vec![(TraceDir::Send, "start".to_string())]);
        assert_eq!(control(&heard), vec![(TraceDir::Recv, "start".to_string())]);
        let wire = |dir| {
            sent.iter()
                .filter(|r| matches!(r, TraceRecord::Wire { dir: d, .. } if *d == dir))
                .count()
        };
        assert!(wire(TraceDir::Send) > 2 && wire(TraceDir::Recv) > 2);
        assert!(sent.iter().any(|r| matches!(r, TraceRecord::Engine { .. })));
    }

    /// A gate does not wait for a press on a Sounding that has ended, and
    /// says which way it ended.
    #[tokio::test]
    async fn the_other_party_leaving_at_a_gate_says_so() {
        let (a, b) = channel_pair();
        let i = side(a, Party::Initiator, Role::Ceiling, &[], None);
        let other = FreeRun::new(b, MAX, Party::Respondent, Role::Floor, "free_1".to_string());
        other.abort().await;
        i.play().await;
        assert_eq!(i.last(), FreeScreen::Failed(Failure::Left));
    }

    #[tokio::test]
    async fn a_channel_dropped_at_a_gate_says_so() {
        let (a, b) = channel_pair();
        let i = side(a, Party::Initiator, Role::Ceiling, &[], None);
        drop(b);
        i.play().await;
        assert_eq!(i.last(), FreeScreen::Failed(Failure::Dropped));
    }

    /// The channel going away after this side submitted its Bound is the
    /// honest "they may have seen the result", never "no numbers compared".
    #[tokio::test]
    async fn a_channel_ending_during_the_comparison_says_they_may_have_the_result() {
        let (a, b) = channel_pair();
        let j = side(b, Party::Respondent, Role::Floor, &["745 219"], Some(40));
        let other = FreeRun::new(
            a,
            MAX,
            Party::Initiator,
            Role::Ceiling,
            "free_1".to_string(),
        );
        let lockout = Lockout::new();
        let confirming_then_leaving = async {
            let (joined, transport) = other.begin(&lockout, PatientClock).await.unwrap();
            let code = Code::new("745 219").unwrap();
            let confirmed = joined.confirm(&code, transport, &lockout).await;
            assert!(confirmed.is_ok());
            // Gives up before running: the joiner has submitted by now.
            for _ in 0..20 {
                tokio::task::yield_now().await;
            }
            other.abort().await;
            drop(confirmed);
        };
        join(j.play(), confirming_then_leaving).await;
        assert_eq!(j.last(), FreeScreen::Failed(Failure::EndedComparing));
    }

    /// The side that spoke out of protocol, reduced to its raw channel.
    fn raw_other() -> (Rc<crate::mux::Mux<ChannelEnd>>, ChannelEnd) {
        let (a, b) = channel_pair();
        (crate::mux::Mux::new(a), b)
    }

    const ABORT: &[u8] = br#"{"type":"abort"}"#;

    /// A control message this side cannot read is the other side breaking
    /// the protocol: named as that, and answered with `abort`.
    #[tokio::test]
    async fn an_unreadable_control_message_at_a_gate_is_a_deviation() {
        let (other, ours) = raw_other();
        other.write_control(b"not json").await.unwrap();
        let j = side(ours, Party::Respondent, Role::Floor, &[], None);
        j.play().await;
        assert_eq!(j.last(), FreeScreen::Run(RunScreen::Deviation));
        assert_eq!(other.read_control().await.as_deref(), Some(ABORT));
    }

    /// The joiner never starts an attempt.
    #[tokio::test]
    async fn a_start_from_the_joiner_is_a_deviation() {
        let (other, ours) = raw_other();
        let start = serde_json::to_vec(&crate::run::Control::Start { attempt: 1 }).unwrap();
        other.write_control(&start).await.unwrap();
        let i = side(ours, Party::Initiator, Role::Ceiling, &[], None);
        i.play().await;
        assert_eq!(i.last(), FreeScreen::Run(RunScreen::Deviation));
        assert_eq!(other.read_control().await.as_deref(), Some(ABORT));
    }

    /// A message on no lane this protocol has.
    #[tokio::test]
    async fn a_message_on_no_known_lane_is_a_deviation() {
        let (a, b) = channel_pair();
        a.write(vec![7, 1, 2, 3]).await.unwrap();
        let j = side(b, Party::Respondent, Role::Floor, &[], None);
        j.play().await;
        assert_eq!(j.last(), FreeScreen::Run(RunScreen::Deviation));
        let other = crate::mux::Mux::new(a);
        assert_eq!(other.read_control().await.as_deref(), Some(ABORT));
    }

    /// The same after this side submitted outranks "they may have the
    /// result": the other side is not following the protocol.
    #[tokio::test]
    async fn a_violation_during_the_comparison_is_a_deviation() {
        let (a, b) = channel_pair();
        let j = side(b, Party::Respondent, Role::Floor, &["745 219"], Some(40));
        let other = FreeRun::new(
            a,
            MAX,
            Party::Initiator,
            Role::Ceiling,
            "free_1".to_string(),
        );
        let lockout = Lockout::new();
        let confirming_then_breaking = async {
            let (joined, transport) = other.begin(&lockout, PatientClock).await.unwrap();
            let code = Code::new("745 219").unwrap();
            let confirmed = joined.confirm(&code, transport, &lockout).await;
            assert!(confirmed.is_ok());
            for _ in 0..20 {
                tokio::task::yield_now().await;
            }
            other.send_for_test(b"not json").await;
            drop(confirmed);
        };
        join(j.play(), confirming_then_breaking).await;
        assert_eq!(j.last(), FreeScreen::Run(RunScreen::Deviation));
    }

    /// A start after the check words matched is not a retry (free retries only
    /// after a mismatch): the joiner at its number ends the Sounding as a
    /// deviation instead of asking for a number again.
    #[tokio::test]
    async fn a_start_after_the_check_words_matched_is_a_deviation() {
        let (a, b) = channel_pair();
        let j = side(b, Party::Respondent, Role::Floor, &["745 219"], None);
        let other = FreeRun::new(
            a,
            MAX,
            Party::Initiator,
            Role::Ceiling,
            "free_1".to_string(),
        );
        let lockout = Lockout::new();
        let confirming_then_restarting = async {
            let (joined, transport) = other.begin(&lockout, PatientClock).await.unwrap();
            let code = Code::new("745 219").unwrap();
            let confirmed = joined.confirm(&code, transport, &lockout).await;
            assert!(confirmed.is_ok());
            for _ in 0..20 {
                tokio::task::yield_now().await;
            }
            drop(confirmed);
            let _ = other.begin(&lockout, PatientClock).await;
            // Hears the joiner's answer, then stays until it is done.
            other.until_gone().await;
        };
        join(j.play(), confirming_then_restarting).await;
        assert_eq!(j.last(), FreeScreen::Run(RunScreen::Deviation));
        let confirm_entries = j
            .screens
            .borrow()
            .iter()
            .filter(|s| matches!(s, FreeScreen::Run(RunScreen::ConfirmEntry)))
            .count();
        assert_eq!(confirm_entries, 1, "never asked to confirm again");
    }

    /// The other side's own `abort` stays what it was: leaving, not cheating.
    #[tokio::test]
    async fn an_abort_is_not_a_deviation() {
        let (other, ours) = raw_other();
        other.write_control(ABORT).await.unwrap();
        let j = side(ours, Party::Respondent, Role::Floor, &[], None);
        j.play().await;
        assert_eq!(j.last(), FreeScreen::Failed(Failure::Left));
        drop(other);
    }

    /// A link whose events the test sends while the run goes on, over a
    /// channel that stays open and silent, as a dead peer's does. (The
    /// driver's `FakeChannel` reads as closed when empty, which would pass
    /// these for the wrong reason.)
    struct ScriptedLink {
        events: RefCell<mpsc::UnboundedReceiver<PeerEvent<ChannelEnd>>>,
        closed: Rc<Cell<bool>>,
    }

    fn scripted_link() -> (ScriptedLink, mpsc::UnboundedSender<PeerEvent<ChannelEnd>>) {
        let (tx, rx) = mpsc::unbounded_channel();
        (
            ScriptedLink {
                events: RefCell::new(rx),
                closed: Rc::default(),
            },
            tx,
        )
    }

    impl PeerLink for ScriptedLink {
        type Channel = ChannelEnd;
        async fn offer(&self) -> Result<String, DriverError> {
            Ok(String::new())
        }
        async fn answer(&self, _offer: &str) -> Result<String, DriverError> {
            Ok(String::new())
        }
        async fn accept_answer(&self, _answer: &str) -> Result<(), DriverError> {
            Ok(())
        }
        async fn add_candidate(&self, _c: String, _m: Option<String>, _i: Option<u16>) {}
        // One reader of the events at a time: the mux's pumper.
        #[allow(clippy::await_holding_refcell_ref)]
        async fn next_event(&self) -> PeerEvent<ChannelEnd> {
            match self.events.borrow_mut().recv().await {
                Some(event) => event,
                None => std::future::pending().await,
            }
        }
        async fn selected_path(&self) -> Option<sounding_peer::TransportPath> {
            None
        }
        fn close(&self) {
            self.closed.set(true);
        }
    }

    /// Runs [`finish`] over `channel` and `link`, pressing the code and
    /// `bound` when asked, and returns every screen. However it ended, the
    /// connection is closed.
    async fn finished(
        channel: ChannelEnd,
        link: ScriptedLink,
        bound: Option<u64>,
    ) -> Vec<FreeScreen> {
        finished_on(channel, link, bound, PatientClock).await
    }

    async fn finished_on<C: Clock + Clone>(
        channel: ChannelEnd,
        link: ScriptedLink,
        bound: Option<u64>,
        clock: C,
    ) -> Vec<FreeScreen> {
        let closed = Rc::clone(&link.closed);
        let screens = RefCell::new(Vec::new());
        let (sender, inputs) = free_inputs();
        let emit = |screen: FreeScreen| {
            match screen {
                FreeScreen::Run(RunScreen::ConfirmEntry) if bound.is_some() => {
                    sender.confirm_code("745 219")
                }
                FreeScreen::Run(RunScreen::BoundEntry { .. }) => {
                    if let Some(bound) = bound {
                        sender.submit_bound(bound);
                    }
                }
                _ => {}
            }
            screens.borrow_mut().push(screen);
        };
        let paired = Paired {
            link,
            channel,
            peer_max_message_bytes: MAX,
            role: Role::Floor,
        };
        let watch = Watch::default();
        let finishing = finish(
            "abc123",
            Party::Respondent,
            Ok(paired),
            clock,
            &inputs,
            &emit,
            &watch,
        );
        tokio::time::timeout(Duration::from_secs(5), finishing)
            .await
            .expect("the Sounding ends");
        assert!(closed.get(), "every ending closes the connection");
        screens.into_inner()
    }

    /// A result closes the connection too, once the other side has closed
    /// its own: what this side wrote last has had time to arrive.
    #[tokio::test]
    async fn a_result_closes_the_connection_once_the_other_side_closes() {
        let (theirs, ours) = channel_pair();
        let (link, _events) = scripted_link();
        let other = side_in(
            &Derived::from_token("abc123").sounding_id,
            theirs,
            Party::Initiator,
            Role::Ceiling,
            &["745 219"],
            Some(60),
        );
        let playing_then_closing = async move {
            other.play().await;
            let last = other.last();
            drop(other);
            last
        };
        let (screens, their_last) =
            join(finished(ours, link, Some(40)), playing_then_closing).await;
        assert!(result_of(screens.last().unwrap().clone()).0, "{screens:?}");
        assert!(result_of(their_last).0);
    }

    /// The other side's `abort` ends this side's Sounding, and the
    /// connection is closed.
    #[tokio::test]
    async fn an_abort_closes_the_connection() {
        let (other, ours) = raw_other();
        other.write_control(ABORT).await.unwrap();
        let (link, _events) = scripted_link();
        let screens = finished(ours, link, None).await;
        assert_eq!(screens.last(), Some(&FreeScreen::Failed(Failure::Left)));
        drop(other);
    }

    /// A clock whose sleeps of `ends` ms end at once and whose others never
    /// do, writing each down.
    #[derive(Clone, Default)]
    struct EndsOnly {
        ends: f64,
        slept: Rc<RefCell<Vec<f64>>>,
    }

    impl Clock for EndsOnly {
        fn now_ms(&self) -> f64 {
            0.0
        }
        async fn sleep_ms(&self, ms: f64) {
            self.slept.borrow_mut().push(ms);
            if ms != self.ends {
                std::future::pending::<()>().await
            }
        }
    }

    /// The wait for the other side to close is bounded: a side that keeps
    /// its channel open still has this side's connection closed at 5 s.
    #[tokio::test]
    async fn the_wait_for_the_other_side_to_close_is_bounded() {
        let (theirs, ours) = channel_pair();
        let (link, _events) = scripted_link();
        let other = side_in(
            &Derived::from_token("abc123").sounding_id,
            theirs,
            Party::Initiator,
            Role::Ceiling,
            &["745 219"],
            Some(60),
        );
        let clock = EndsOnly {
            ends: 5_000.0,
            ..EndsOnly::default()
        };
        let slept = Rc::clone(&clock.slept);
        // The other side reaches its result and keeps its channel open.
        // Boxed: the two futures' types together outgrow the compiler's
        // query depth.
        let (screens, ()) = join(
            Box::pin(finished_on(ours, link, Some(40), clock)),
            Box::pin(other.play()),
        )
        .await;
        assert!(result_of(screens.last().unwrap().clone()).0, "{screens:?}");
        assert!(slept.borrow().contains(&5_000.0), "{:?}", slept.borrow());
    }

    /// A browser that says the connection failed ends a Sounding waiting at
    /// a gate, though the data channel never closed.
    #[tokio::test]
    async fn a_connection_failing_at_a_gate_says_dropped() {
        let (ours, _open) = channel_pair();
        let (link, events) = scripted_link();
        events
            .send(PeerEvent::Local(SignalPayload::EndOfCandidates))
            .unwrap();
        events.send(PeerEvent::IceFailed).unwrap();
        let screens = finished(ours, link, None).await;
        assert_eq!(
            screens.last(),
            Some(&FreeScreen::Failed(Failure::Dropped)),
            "{screens:?}"
        );
    }

    /// The same failure after this side submitted is "they may have the
    /// result", never "no numbers compared".
    #[tokio::test]
    async fn a_connection_failing_during_the_comparison_says_so() {
        let (theirs, ours) = channel_pair();
        let (link, events) = scripted_link();
        let other = FreeRun::new(
            theirs,
            MAX,
            Party::Initiator,
            Role::Ceiling,
            Derived::from_token("abc123").sounding_id,
        );
        let lockout = Lockout::new();
        let confirming_then_failing = async {
            let (joined, transport) = other.begin(&lockout, PatientClock).await.unwrap();
            let code = Code::new("745 219").unwrap();
            let confirmed = joined.confirm(&code, transport, &lockout).await;
            assert!(confirmed.is_ok());
            for _ in 0..20 {
                tokio::task::yield_now().await;
            }
            events.send(PeerEvent::IceFailed).unwrap();
        };
        let (screens, ()) = join(finished(ours, link, Some(40)), confirming_then_failing).await;
        assert_eq!(
            screens.last(),
            Some(&FreeScreen::Failed(Failure::EndedComparing)),
            "{screens:?}"
        );
    }

    /// What the peer sent before the connection failed is still read, so
    /// a result already on the wire is not thrown away.
    #[tokio::test]
    async fn frames_that_arrived_before_the_failure_are_read_first() {
        let (ours, theirs) = channel_pair();
        let (link, events) = scripted_link();
        theirs.write(b"last words".to_vec()).await.unwrap();
        events.send(PeerEvent::IceFailed).unwrap();
        let listening = ListeningChannel::new(ours, &link);
        let mut buffer = [0u8; 16];
        let read = listening.read(&mut buffer).await.unwrap();
        assert_eq!(&buffer[..read], b"last words");
        assert_eq!(listening.read(&mut buffer).await.unwrap(), 0);
    }

    /// A late candidate is not a failure: the read goes on waiting, and
    /// takes the frame that comes.
    #[tokio::test]
    async fn a_late_candidate_does_not_end_the_read() {
        let (ours, theirs) = channel_pair();
        let (link, events) = scripted_link();
        events
            .send(PeerEvent::Local(SignalPayload::EndOfCandidates))
            .unwrap();
        let listening = ListeningChannel::new(ours, &link);
        let mut buffer = [0u8; 16];
        let (read, ()) = join(listening.read(&mut buffer), async {
            for _ in 0..20 {
                tokio::task::yield_now().await;
            }
            theirs.write(b"frame".to_vec()).await.unwrap();
        })
        .await;
        assert_eq!(read.unwrap(), 5);
    }

    /// What pairing says reaches the report, and the path is read off the
    /// connection when it opens.
    #[tokio::test]
    async fn pairing_and_the_open_connection_feed_the_report() {
        use sounding_peer::SignalPayload;
        use sounding_web_driver::fakes::{FakeChannel, FakePeer};
        use sounding_web_driver::path::PathDetail;
        use sounding_web_driver::peer::{IceServers, PeerEvent, PeerLink};

        use crate::pairing::Deployment;
        use crate::report::{ExchangeKind, Flow};

        struct Pathed(FakePeer);
        impl PeerLink for Pathed {
            type Channel = FakeChannel;
            async fn offer(&self) -> Result<String, sounding_web_driver::DriverError> {
                self.0.offer().await
            }
            async fn answer(&self, o: &str) -> Result<String, sounding_web_driver::DriverError> {
                self.0.answer(o).await
            }
            async fn accept_answer(&self, a: &str) -> Result<(), sounding_web_driver::DriverError> {
                self.0.accept_answer(a).await
            }
            async fn add_candidate(&self, c: String, m: Option<String>, i: Option<u16>) {
                self.0.add_candidate(c, m, i).await
            }
            async fn next_event(&self) -> PeerEvent<FakeChannel> {
                self.0.next_event().await
            }
            async fn selected_path(&self) -> Option<sounding_peer::TransportPath> {
                None
            }
            async fn path_detail(&self) -> Option<PathDetail> {
                Some(PathDetail {
                    local_type: "srflx".into(),
                    remote_type: "host".into(),
                    family: None,
                    protocol: Some("udp".into()),
                    stun_answered: vec!["stun:s:1".into()],
                })
            }
            fn close(&self) {}
        }

        let report = Rc::new(ConnectionReport::for_deployment(&Deployment {
            ice: IceServers::default(),
            ..Deployment::default()
        }));
        let watch = Watch {
            trace: None,
            report: Some(Rc::clone(&report)),
        };
        watch.hear(&Progress::Exchanged {
            kind: ExchangeKind::Offer,
            flow: Flow::Sent,
            sealed_bytes: 900,
        });
        watch.hear(&Progress::Shared(vec![SignalPayload::Candidate {
            candidate: "candidate:1 1 udp 1 192.0.2.1 5 typ host".into(),
            sdp_mid: None,
            sdp_m_line_index: None,
        }]));
        let (_sender, inputs) = free_inputs();
        let paired = Paired {
            link: Pathed(FakePeer::new()),
            channel: FakeChannel::default(),
            peer_max_message_bytes: MAX,
            role: Role::Floor,
        };
        // Bounded, like the other finish tests, so a session that never
        // ends fails here instead of hanging.
        tokio::time::timeout(
            Duration::from_secs(5),
            finish(
                "abc123",
                Party::Respondent,
                Ok(paired),
                PatientClock,
                &inputs,
                &|_| {},
                &watch,
            ),
        )
        .await
        .expect("the session ends");
        let state = report.snapshot();
        assert_eq!(state.exchange[0].sealed_bytes, 900);
        assert_eq!(state.shared[0].address, "192.0.2.1");
        assert!(state.connected);
        assert_eq!(state.path.unwrap().stun_answered, vec!["stun:s:1"]);
    }

    /// Opens fake sockets that open at once: enough to watch the initiator
    /// reach its first wait.
    struct OpenAtOnce(RefCell<Vec<String>>);

    impl SocketOpener for OpenAtOnce {
        type Socket = Rc<sounding_web_driver::fakes::FakeSocket>;
        fn open(&self, url: &str, _protocol: Option<&str>) -> Result<Self::Socket, DriverError> {
            self.0.borrow_mut().push(url.to_string());
            let socket = Rc::new(sounding_web_driver::fakes::FakeSocket::new());
            socket.script(sounding_web_driver::socket::SocketEvent::Open);
            Ok(socket)
        }
    }

    struct Counter(std::cell::Cell<u8>);

    impl SignalEnv for Counter {
        fn fill(&self, bytes: &mut [u8]) {
            for b in bytes {
                self.0.set(self.0.get().wrapping_add(1));
                *b = self.0.get();
            }
        }
    }

    /// The link names the server, so the page hears it before any screen;
    /// with no server to choose, it hears `None` and the Sounding ends
    /// with the servers unreachable.
    #[tokio::test]
    async fn the_initiator_names_its_server_before_anything_else() {
        use sounding_web_driver::fakes::{FakePeer, FakePeerFactory};

        let watch = Watch::default();
        let (_sender, inputs) = free_inputs();
        let env = Counter(std::cell::Cell::new(0));
        let events = RefCell::new(Vec::new());
        let opener = OpenAtOnce(RefCell::new(Vec::new()));
        let peers = FakePeerFactory::handing_over(FakePeer::new());
        let screen = |screen: FreeScreen| events.borrow_mut().push(format!("{screen:?}"));
        let server = |host: Option<&str>| events.borrow_mut().push(format!("server {host:?}"));

        run_initiator(
            "abc123",
            Role::Ceiling,
            &Vec::<String>::new(),
            true,
            &Deployment::default(),
            &opener,
            &peers,
            PatientClock,
            &env,
            &inputs,
            &screen,
            &watch,
            &server,
        )
        .await;
        assert_eq!(
            *events.borrow(),
            vec![
                "server None".to_string(),
                format!("{:?}", FreeScreen::Failed(Failure::NoRelay)),
            ]
        );
        assert!(opener.0.borrow().is_empty());

        events.borrow_mut().clear();
        let map = vec!["g.example".to_string()];
        let deployment = Deployment::default();
        let running = run_initiator(
            "abc123",
            Role::Ceiling,
            &map,
            true,
            &deployment,
            &opener,
            &peers,
            PatientClock,
            &env,
            &inputs,
            &screen,
            &watch,
            &server,
        );
        let checking = async {
            for _ in 0..20 {
                tokio::task::yield_now().await;
            }
        };
        let _ = select(std::pin::pin!(running), std::pin::pin!(checking)).await;
        assert_eq!(
            *events.borrow(),
            vec![
                "server Some(\"g.example\")".to_string(),
                format!("{:?}", FreeScreen::Pairing(PairingScreen::WaitingForJoiner)),
            ]
        );
    }

    #[test]
    fn the_order_of_the_table() {
        let locked = RunFlags {
            hard_locked: true,
            ..RunFlags::default()
        };
        assert_eq!(
            free_screen(&locked, Some(Failure::Dropped)),
            FreeScreen::Run(RunScreen::CodeLocked)
        );
        let mismatch = RunFlags {
            code_mismatch: true,
            ..RunFlags::default()
        };
        assert_eq!(
            free_screen(&mismatch, Some(Failure::Dropped)),
            FreeScreen::Failed(Failure::Dropped)
        );
        assert_eq!(
            free_screen(&RunFlags::default(), None),
            FreeScreen::Run(RunScreen::ConfirmEntry)
        );
    }

    /// The attack the release guard exists for, in free: the initiator
    /// learns the bit by withholding its last engine frame, then starts
    /// attempt 2. The joiner must not be asked for its number again: it ends
    /// on "they may have seen the result".
    #[tokio::test]
    async fn a_joiner_that_released_refuses_the_next_attempt() {
        use sounding_core::{SealedTransport, circuit_variant, run_handshake, run_sounding};
        use sounding_web_run::recorded::Recorded;
        use sounding_web_run::test_pair::{WithholdOne, initiator_engine_frames};

        let frames = initiator_engine_frames(Role::Ceiling).await;
        let (a, b) = channel_pair();
        let j = side(b, Party::Respondent, Role::Floor, &["745 219"], Some(40));
        let other = FreeRun::new(
            a,
            MAX,
            Party::Initiator,
            Role::Ceiling,
            "free_1".to_string(),
        );
        let lockout = Lockout::new();
        let dropped = Cell::new(false);
        let withholding_then_restarting = async {
            let (_joined, transport) = other.begin(&lockout, PatientClock).await.unwrap();
            let code = Code::new("745 219").unwrap();
            let recorded = Recorded::new(transport, Party::Initiator);
            let keys = run_handshake(Party::Initiator, "free_1", 1, &code, &recorded)
                .await
                .expect("the handshake confirms");
            let sealed = SealedTransport::new(&recorded, keys);
            let withholding = WithholdOne::new(&sealed, frames - 1, &dropped);
            let bit = run_sounding(
                Party::Initiator,
                circuit_variant(Party::Initiator, Role::Ceiling),
                60,
                &withholding,
            )
            .await
            .expect("the initiator computes the bit without its last frame");
            assert!(bit);
            assert!(dropped.get());
            // Attempt 2: the joiner's answer is an abort, never a second run.
            let next = other.begin(&lockout, PatientClock).await;
            assert!(next.is_ok(), "the initiator's own side starts it");
        };
        join(j.play(), withholding_then_restarting).await;

        assert_eq!(j.last(), FreeScreen::Failed(Failure::EndedAfterRelease));
        let bound_entries = j
            .screens
            .borrow()
            .iter()
            .filter(|s| matches!(s, FreeScreen::Run(RunScreen::BoundEntry { .. })))
            .count();
        assert_eq!(bound_entries, 1, "asked for its number once, never again");
    }
}
