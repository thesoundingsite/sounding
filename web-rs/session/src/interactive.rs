//! The interactive session driver: the same pieces
//! [`crate::session::play`] composes — [`RelayChannel`], the
//! running-wait, [`JoinedAttempt::confirm`], `ConfirmedAttempt::run`,
//! [`Reconnector`], [`Bookkeeping`], [`Lockout`] — re-orchestrated around the
//! two human gates (confirm pressed with whatever the box holds,
//! `docs/product.md` §2.6; Bound submitted after step 1, §2.8), emitting a
//! [`Screen`] on every visible change. A shell only renders the stream and
//! feeds gate presses back in; every transition is a native test over the
//! fakes.
//!
//! What differs from `play()` and why:
//!
//! - **No deadline.** The interactive session is human-bounded — the
//!   expiry countdown and the relay's own expiry close the session, never
//!   a local timer.
//! - **Gates instead of parameters.** The code and the Bound arrive as
//!   [`Input`]s when a human presses; stale presses die with the screen
//!   they were made against (the queue is drained at every gate entry).
//! - **The lockout budget is seeded and persisted** through the
//!   [`LockoutStore`] seam: checked on session start, saved on
//!   every failure.
//!
//! Silent re-confirm is by construction, as in `play()`: the loop
//! confirms the next named attempt with the last code a gate delivered,
//! never before `RUNNING`. That is what the box holds, because the box is
//! only editable on the gate screens.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use futures_util::future::{Either, select};
use sounding_core::TraceObserver;
use sounding_protocol::{Code, MAX_ATTEMPTS, Party, Role, ServerMsg, SoundingState};
use sounding_web_driver::clock::Clock;
use sounding_web_driver::socket::WsSocket;
use tokio::sync::mpsc;

use crate::attempt::RelayLink;
use crate::bookkeeping::Bookkeeping;
use crate::channel::RelayChannel;
use crate::reconnect::Reconnector;
use crate::screen::{RunFlags, Screen, ScreenState, compute_screen};
use crate::session::SessionOutcome;
use crate::transport::RelayTransport;
use sounding_web_run::ChannelError;
use sounding_web_run::attempt::{AttemptEnd, JoinedAttempt};
use sounding_web_run::lockout::Lockout;
use sounding_web_run::lockout_store::{LockoutStore, seeded_lockout, seeded_release};
use sounding_web_run::release::ReleaseGuard;
use sounding_web_run::trace::{BusObserver, TraceBus, TracedPipe};

/// One human gate press, delivered from the shell. The [`InputSender`] methods
/// are the shell's whole surface; stale inputs are dropped at gate entry, so a
/// press only ever acts on the screen it was made against.
#[derive(Debug, Clone)]
pub enum Input {
    /// Confirm pressed with the box's contents at that moment.
    ConfirmCode(Code),
    /// Retry pressed on the mismatch screen, box re-read.
    RetryCode(Code),
    /// A validated Bound submitted. Validation is the shell's; the
    /// driver only guards the step order.
    SubmitBound(u64),
}

/// The shell's half of the input channel. `Clone` so every gate control
/// can hold its own handle (the underlying sender is a cheap clone).
#[derive(Clone)]
pub struct InputSender {
    tx: mpsc::UnboundedSender<Input>,
}

impl InputSender {
    /// Step 1's press. An empty box does not confirm (the non-empty-code
    /// gate, enforced UI-side and again here).
    pub fn confirm_code(&self, box_contents: &str) {
        if let Ok(code) = Code::new(box_contents) {
            let _ = self.tx.send(Input::ConfirmCode(code));
        }
    }

    /// The mismatch screen's retry, with whatever the box now holds.
    pub fn retry_code(&self, box_contents: &str) {
        if let Ok(code) = Code::new(box_contents) {
            let _ = self.tx.send(Input::RetryCode(code));
        }
    }

    /// Step 2's submit. The shell validates first;
    /// the driver refuses only a bound out of step order.
    pub fn submit_bound(&self, bound: u64) {
        let _ = self.tx.send(Input::SubmitBound(bound));
    }
}

/// The input channel: the shell holds the sender, [`run_session`] the
/// receiver. Dropping the sender is teardown — the driver returns.
pub fn session_inputs() -> (InputSender, mpsc::UnboundedReceiver<Input>) {
    let (tx, rx) = mpsc::unbounded_channel();
    (InputSender { tx }, rx)
}

/// One side's identity: everything the session needs before any human
/// acts. No code, no bound — those are the gates' — and no deadline
/// (the shell is human-bounded).
pub struct InteractiveParams {
    pub sounding_id: String,
    pub token: String,
    /// Which slot this token is expected to bind.
    pub party: Party,
    /// The role this side chose, when it chose one: `Some` for the
    /// Initiator, who picked it on the create form, `None` for the
    /// Respondent, who learns it from the relay. A `Welcome` naming any
    /// other role ends the session (`docs/protocol.md` §5).
    pub expected_role: Option<Role>,
}

/// The driver's screen-facing state: the books plus the flags the books
/// don't carry, snapshotted into a [`ScreenState`] and emitted whenever
/// the computed [`Screen`] changes.
struct View<'a> {
    books: Rc<RefCell<Bookkeeping>>,
    flags: RefCell<Flags>,
    /// The release guard, read live: what a screen may say after a failure
    /// depends on whether this side has released.
    release: &'a ReleaseGuard<'a>,
    emit: &'a dyn Fn(Screen),
    last: RefCell<Option<Screen>>,
}

#[derive(Default)]
struct Flags {
    connected: bool,
    reconnecting: bool,
    run: RunFlags,
    fatal: bool,
    withheld: bool,
}

impl<'a> View<'a> {
    fn new(
        books: Rc<RefCell<Bookkeeping>>,
        release: &'a ReleaseGuard<'a>,
        emit: &'a dyn Fn(Screen),
    ) -> View<'a> {
        View {
            books,
            flags: RefCell::new(Flags::default()),
            release,
            emit,
            last: RefCell::new(None),
        }
    }

    fn snapshot(&self) -> ScreenState {
        let books = self.books.borrow();
        let flags = self.flags.borrow();
        ScreenState {
            connected: flags.connected,
            reconnecting: flags.reconnecting,
            sounding_state: books.state(),
            peer_present: books.peer_present(),
            run: flags.run.clone(),
            fatal_error: flags.fatal,
            expires_in_seconds: books.expires_in_seconds(),
            withheld: flags.withheld,
            released: self.release.released(),
        }
    }

    /// Recompute and emit if the screen changed.
    fn refresh(&self) {
        let screen = compute_screen(&self.snapshot());
        let mut last = self.last.borrow_mut();
        if last.as_ref() != Some(&screen) {
            (self.emit)(screen.clone());
            *last = Some(screen);
        }
    }

    /// Mutate the flags, then refresh.
    fn update(&self, mutate: impl FnOnce(&mut Flags)) {
        mutate(&mut self.flags.borrow_mut());
        self.refresh();
    }

    /// The new-attempt reset's flag half, run when a new attempt is
    /// detected: everything the dead attempt computed no longer applies.
    /// Never the hard lock, never the fatal flag. Returns whether a
    /// silent re-confirm is owed (the dead attempt had confirmed).
    fn on_new_attempt(&self) -> bool {
        let owed = self.flags.borrow_mut().run.on_new_attempt();
        self.refresh();
        owed
    }
}

/// What one control message meant, interpreted against the phase reading
/// it — the shared announcement handler behind both the lobby wait and
/// the gates.
enum Heard {
    /// Nothing that changes the phase; the view was refreshed.
    Nothing,
    /// The relay named this attempt running — from the explicit
    /// `State {{ RUNNING }}`, or from the `Welcome` a start read
    /// ahead of it was held for.
    Running { attempt: u32 },
    /// The current attempt is dead; the channel's claim was released.
    /// The silent re-confirm's verdict rides the driver's `silent_owed`
    /// cell, set at the reset.
    NewAttempt,
    /// The Sounding stopped, or the session is locally over — the books
    /// hold the verdict.
    Stopped,
    /// A relay error frame or a party-mismatched Welcome.
    Fatal(String),
}

struct Driver<'a, S: WsSocket, L: LockoutStore> {
    view: View<'a>,
    books: Rc<RefCell<Bookkeeping>>,
    lockout: Lockout,
    /// Whether this tab released its share of the result in this Sounding:
    /// checked before every attempt, like the lockout. The view reads the
    /// same guard.
    release: &'a ReleaseGuard<'a>,
    store: &'a L,
    params: &'a InteractiveParams,
    /// The last code a gate delivered and step 1 accepted — what a
    /// silent re-confirm re-uses.
    last_code: RefCell<Option<Code>>,
    /// The silent re-confirm's pending flag, set at the new-attempt reset,
    /// consumed at the next `RUNNING`.
    silent_owed: Cell<bool>,
    /// Whether this connection has had its `Welcome`. Reset with
    /// the connection.
    welcomed: Cell<bool>,
    /// A `State {{ RUNNING }}` read before this connection's `Welcome`:
    /// the attempt it named, held until the `Welcome` — which carries the
    /// Role — arrives, or a later state supersedes it.
    started_before_welcome: Cell<Option<u32>>,
    /// The role this side holds for the whole Sounding: the one it chose
    /// (`InteractiveParams::expected_role`), or else the first `Welcome`'s.
    /// Kept across reconnects; a `Welcome` naming another is fatal.
    held_role: Cell<Option<Role>>,
    _socket: std::marker::PhantomData<S>,
}

impl<'a, S: WsSocket, L: LockoutStore> Driver<'a, S, L> {
    /// The one place a control message is interpreted (the channel,
    /// attempt and reconnect rules), whatever phase read it.
    /// `current_attempt` is `Some` while an attempt's step is gated on
    /// this side.
    fn hear(&self, msg: ServerMsg, current_attempt: Option<u32>) -> Heard {
        match msg {
            ServerMsg::Welcome {
                party,
                state,
                peer_present,
                role,
                attempt,
                expires_in_seconds,
                ..
            } => {
                if party != self.params.party {
                    return Heard::Fatal(format!(
                        "the relay bound this token to the {party:?} slot, not the {:?} slot",
                        self.params.party
                    ));
                }
                // The role picks the circuit and is what the screen shows,
                // so it is held for the whole Sounding: a relay that names
                // another one — to an Initiator that chose its own, or
                // after an earlier Welcome — is not one to follow
                // (`docs/protocol.md` §5).
                if let Some(held) = self.held_role.get()
                    && held != role
                {
                    return Heard::Fatal(format!(
                        "the relay named the {role:?} role for this side, which holds the {held:?}"
                    ));
                }
                self.held_role.set(Some(role));
                self.welcomed.set(true);
                if let Some(attempt) = self.started_before_welcome.take() {
                    // The start this Welcome was waited for. Its
                    // state and presence are a bind-time snapshot, older
                    // than the start already read, and are not consulted:
                    // RUNNING means both present. The expiry is taken —
                    // nothing newer says it. Flags only, no refresh, for
                    // the explicit start's reason: the attempt phase sets
                    // its own first.
                    self.books.borrow_mut().on_welcome(
                        SoundingState::Running,
                        attempt,
                        true,
                        expires_in_seconds,
                    );
                    let mut flags = self.view.flags.borrow_mut();
                    flags.connected = true;
                    flags.reconnecting = false;
                    flags.run.role = Some(role);
                    return Heard::Running { attempt };
                }
                let update = self.books.borrow_mut().on_welcome(
                    state,
                    attempt,
                    peer_present,
                    expires_in_seconds,
                );
                // One message rebuilds everything.
                self.view.update(|f| {
                    f.connected = true;
                    f.reconnecting = false;
                    f.run.role = Some(role);
                });
                self.after_state(update.new_attempt, attempt, current_attempt)
            }
            ServerMsg::State { state, attempt } => {
                let update = self.books.borrow_mut().on_state(state, attempt);
                let heard = self.after_state(update.new_attempt, attempt, current_attempt);
                if state == SoundingState::Running
                    && current_attempt.is_none()
                    && !self.welcomed.get()
                {
                    // Ahead of this connection's Welcome, which carries the
                    // Role: the start is held until it arrives. The
                    // new-attempt detection above has run, so a new
                    // attempt's reset is not missed; not refreshed, for
                    // the explicit start's reason below.
                    self.started_before_welcome.set(Some(attempt));
                    return heard;
                }
                if matches!(heard, Heard::Nothing)
                    && state == SoundingState::Running
                    && current_attempt.is_none()
                {
                    // The explicit start: only State{RUNNING} starts an
                    // attempt, and only the lobby phase is waiting for
                    // one. Deliberately not refreshed here: the attempt
                    // phase sets its own flags first, so a silent
                    // re-confirm never flashes the confirm-entry screen.
                    return Heard::Running { attempt };
                }
                if state != SoundingState::Running {
                    // A later state supersedes a start held for its Welcome.
                    self.started_before_welcome.set(None);
                }
                self.view.refresh();
                heard
            }
            ServerMsg::PeerJoined => {
                self.books.borrow_mut().on_peer_joined();
                self.view.refresh();
                Heard::Nothing
            }
            // Non-terminal presence: the peer may come back.
            ServerMsg::PeerLeft => {
                self.books.borrow_mut().on_peer_left();
                self.view.refresh();
                Heard::Nothing
            }
            ServerMsg::Error { code, message } => {
                self.books.borrow_mut().record_fatal();
                Heard::Fatal(format!("relay rejected us: {code:?}: {message}"))
            }
        }
    }

    /// The shared tail of both announcement arms: the new-attempt
    /// detection and the stopped check.
    fn after_state(
        &self,
        new_attempt: bool,
        announced: u32,
        current_attempt: Option<u32>,
    ) -> Heard {
        let supersedes = new_attempt || current_attempt.is_some_and(|a| announced != a);
        if supersedes {
            let silent_owed = self.view.on_new_attempt();
            self.silent_owed.set(silent_owed);
            return Heard::NewAttempt;
        }
        if !self.books.borrow().should_reconnect() {
            return Heard::Stopped;
        }
        Heard::Nothing
    }

    /// Record a fatal end: books, flags, screen.
    fn go_fatal(&self, detail: &str) -> SessionOutcome {
        self.books.borrow_mut().record_fatal();
        self.view.update(|f| {
            f.reconnecting = false;
            f.fatal = true;
        });
        SessionOutcome::Fatal {
            detail: detail.to_string(),
        }
    }

    /// Refuse a second comparison after this side released: flags, screen.
    fn withheld(&self) -> SessionOutcome {
        self.view.update(|f| {
            f.reconnecting = false;
            f.withheld = true;
        });
        SessionOutcome::Withheld
    }

    /// The outcome a stopped Sounding owes — `stopped_outcome`'s twin,
    /// flags-aware.
    fn stopped(&self) -> SessionOutcome {
        let books = self.books.borrow();
        match books.state() {
            Some(SoundingState::Partial) => SessionOutcome::Partial {
                deal_possible: self.view.flags.borrow().run.result,
            },
            state => SessionOutcome::Over {
                state,
                detail: format!(
                    "the Sounding reached {} before this side had its result",
                    state.map_or_else(|| "nowhere".to_string(), |s| format!("{s:?}"))
                ),
            },
        }
    }
}

/// What ended a gate wait.
enum GateEnd {
    Input(Input),
    /// The shell dropped the sender: teardown.
    HandleDropped,
    Heard(Heard),
    ChannelDead,
}

/// Wait for a human press while pumping the channel — the gate loop
/// behind confirm-entry, the mismatch screen and bound-entry. The input
/// queue is drained first: a press made against a dead screen dies with
/// it.
async fn gated<S: WsSocket, L: LockoutStore>(
    driver: &Driver<'_, S, L>,
    channel: &RelayChannel<S>,
    inputs: &mut mpsc::UnboundedReceiver<Input>,
    attempt: u32,
) -> GateEnd {
    while inputs.try_recv().is_ok() {}
    loop {
        // Block-scoped select: the loser touches the channel and must be
        // dropped before the next read (the pinned-loser lesson,
        // attempt.rs).
        let winner = {
            let press = std::pin::pin!(inputs.recv());
            let pump = std::pin::pin!(channel.next_control());
            match select(press, pump).await {
                Either::Left((maybe, _)) => Either::Left(maybe),
                Either::Right((heard, _)) => Either::Right(heard),
            }
        };
        match winner {
            Either::Left(Some(input)) => return GateEnd::Input(input),
            Either::Left(None) => return GateEnd::HandleDropped,
            Either::Right(Ok(msg)) => match driver.hear(msg, Some(attempt)) {
                Heard::Nothing => {}
                heard => return GateEnd::Heard(heard),
            },
            Either::Right(Err(_)) => return GateEnd::ChannelDead,
        }
    }
}

/// What ended the lobby wait.
enum LobbyEnd {
    Started { attempt: u32 },
    Heard(Heard),
    ChannelDead,
}

/// Follow announcements until the relay names a running attempt —
/// `await_running`'s interactive twin, screen-emitting. Inputs are not
/// read here: no gate is on screen, and a press against the lobby means
/// nothing (it will be drained at the next gate).
async fn follow_until_running<S: WsSocket, L: LockoutStore>(
    driver: &Driver<'_, S, L>,
    channel: &RelayChannel<S>,
    reset_backoff: &dyn Fn(),
) -> LobbyEnd {
    loop {
        match channel.next_control().await {
            Ok(msg) => {
                let welcomed = matches!(msg, ServerMsg::Welcome { .. });
                let heard = driver.hear(msg, None);
                // A Welcome buys the backoff budget back.
                if welcomed {
                    reset_backoff();
                }
                match heard {
                    Heard::Nothing | Heard::NewAttempt => {}
                    Heard::Running { attempt } => return LobbyEnd::Started { attempt },
                    heard => return LobbyEnd::Heard(heard),
                }
            }
            Err(_) => return LobbyEnd::ChannelDead,
        }
    }
}

/// Why the attempt phase ended, for the connection loop to route.
enum AttemptPhaseEnd {
    Outcome(SessionOutcome),
    /// The relay named a new attempt; loop to the lobby wait.
    Superseded,
    ChannelDead,
    /// The Sounding stopped; the books hold the verdict.
    Stopped,
}

/// Drive one session interactively: bind, follow, gate the two human
/// steps per attempt, and survive every disconnect and retry the
/// product spec promises — emitting a [`Screen`] at every visible
/// change. Returns only when the session is over (terminal outcome,
/// hard lock, fatal) or the shell dropped the [`InputSender`].
#[allow(clippy::too_many_arguments)]
pub async fn run_session<S, F, C, L>(
    factory: F,
    clock: C,
    store: &L,
    params: &InteractiveParams,
    inputs: &mut mpsc::UnboundedReceiver<Input>,
    emit: &dyn Fn(Screen),
    trace: Option<Rc<TraceBus>>,
) -> SessionOutcome
where
    S: WsSocket,
    F: Fn() -> Result<S, ChannelError>,
    C: Clock + Clone,
    L: LockoutStore,
{
    let books = Rc::new(RefCell::new(Bookkeeping::new()));
    let release = seeded_release(store, &params.sounding_id);
    let view = View::new(Rc::clone(&books), &release, emit);
    // The budget is checked on session start, not only on failure.
    let lockout = seeded_lockout(store, &params.sounding_id);
    if lockout.status().hard_locked {
        view.update(|f| f.run.hard_locked = true);
    }
    let driver: Driver<'_, S, L> = Driver {
        view,
        books: Rc::clone(&books),
        lockout,
        release: &release,
        store,
        params,
        last_code: RefCell::new(None),
        silent_owed: Cell::new(false),
        welcomed: Cell::new(false),
        started_before_welcome: Cell::new(None),
        held_role: Cell::new(params.expected_role),
        _socket: std::marker::PhantomData,
    };
    driver.view.refresh();

    let reconnector = Reconnector::new(factory, clock.clone());
    let mut dial_fresh = true;

    // One iteration per connection (the same token re-authenticates a
    // slot whose connection died).
    loop {
        let connecting = async {
            if dial_fresh {
                reconnector.connect(&params.token).await
            } else {
                reconnector.reconnect(&params.token).await
            }
        };
        let channel = match connecting.await {
            Ok(channel) => Rc::new(channel),
            Err(error) => {
                // The budget spent is the honest give-up.
                return driver.go_fatal(&error.to_string());
            }
        };
        dial_fresh = false;
        // A new connection: its Welcome is still to come, and a
        // start held for the old connection's died with it.
        driver.welcomed.set(false);
        driver.started_before_welcome.set(None);

        // One iteration per attempt the relay names on this connection.
        let died = loop {
            let reset_backoff = || reconnector.reset();
            let started = match follow_until_running(&driver, &channel, &reset_backoff).await {
                LobbyEnd::Started { attempt } => attempt,
                LobbyEnd::ChannelDead => break true,
                LobbyEnd::Heard(Heard::Stopped) => break false,
                LobbyEnd::Heard(Heard::Fatal(detail)) => {
                    return driver.go_fatal(&detail);
                }
                LobbyEnd::Heard(_) => continue,
            };

            // The attempt cap's safety valve: a relay naming more attempts
            // than the protocol allows is not one to keep following. It reads
            // the attempt the relay names, not how often one started: relayd
            // may restart an attempt after a failed handshake, and guesses at
            // the words are counted by the lockout, not here.
            if started > MAX_ATTEMPTS {
                return driver.go_fatal(&format!(
                    "the relay named more than {MAX_ATTEMPTS} attempts"
                ));
            }

            // The lockout gates every confirm, silent ones included
            // (a fresh attempt buys no budget back).
            if driver.lockout.status().hard_locked {
                driver.view.update(|f| f.run.hard_locked = true);
                return SessionOutcome::Mismatch { hard_locked: true };
            }

            // So does the release guard: once this tab has released, the
            // other side may hold the result, and another attempt would be a
            // second comparison against this side's Bound.
            if driver.release.released() {
                return driver.withheld();
            }

            match run_attempt(&driver, &channel, &clock, inputs, started, trace.as_ref()).await {
                AttemptPhaseEnd::Outcome(outcome) => return outcome,
                AttemptPhaseEnd::Superseded => continue,
                AttemptPhaseEnd::ChannelDead => break true,
                AttemptPhaseEnd::Stopped => break false,
            }
        };

        if died && books.borrow().should_reconnect() {
            // A fresh connection, same token, after the schedule's delay;
            // the next Welcome rebuilds everything.
            driver.view.update(|f| {
                f.connected = false;
                f.reconnecting = true;
            });
            continue;
        }

        // The Sounding is stopped, or the channel died with nothing left
        // to reconnect for: the verdict. PARTIAL is final.
        driver.view.update(|f| {
            f.connected = false;
            f.reconnecting = false;
        });
        return driver.stopped();
    }
}

/// One named attempt, both human gates included. The confirm is gated
/// (or silent), the bound is gated, and the run's verdict is
/// routed; the frames ride the relay channel throughout.
async fn run_attempt<S, C, L>(
    driver: &Driver<'_, S, L>,
    channel: &Rc<RelayChannel<S>>,
    clock: &C,
    inputs: &mut mpsc::UnboundedReceiver<Input>,
    attempt: u32,
    trace: Option<&Rc<TraceBus>>,
) -> AttemptPhaseEnd
where
    S: WsSocket,
    C: Clock + Clone,
    L: LockoutStore,
{
    // The role is the Welcome's, and the lobby wait holds a start
    // read ahead of the Welcome until it arrives, so an attempt is never
    // named here without one; RUNNING without a role is a wire
    // impossibility the loop treats as fatal, like the session loop does.
    // It cannot change under the attempt: a Welcome naming another role
    // ends the session (`Driver::held_role`).
    let Some(role) = driver.view.flags.borrow().run.role else {
        return AttemptPhaseEnd::Outcome(
            driver.go_fatal("the relay started an attempt without ever sending a Welcome"),
        );
    };

    // The first gate — or the silent re-confirm's skip: the loop confirms
    // a fresh attempt with the last accepted code, never before RUNNING
    // (which is where this function is called).
    let mut code: Code = if driver.silent_owed.replace(false) {
        // Cloned out first, so no borrow is held across the gate's await.
        let last_code = driver.last_code.borrow().clone();
        match last_code {
            Some(code) => code,
            None => match confirm_gate(driver, channel, inputs, attempt).await {
                Ok(code) => code,
                Err(end) => return end,
            },
        }
    } else {
        match confirm_gate(driver, channel, inputs, attempt).await {
            Ok(code) => code,
            Err(end) => return end,
        }
    };

    // The pass-through: the engine's display observer, when the shell
    // asked to watch. Nothing else about the attempt changes — a `None`
    // bus is the untraced session exactly.
    let observer = trace.map(|bus| BusObserver(Rc::clone(bus)));
    let observer: Option<&dyn TraceObserver> = observer.as_ref().map(|o| o as _);

    // Confirm, and re-confirm on the mismatch screen's retry, over the
    // same attempt and channel (HandshakeRetry resumes the attempt).
    let confirmed = loop {
        driver.view.update(|f| {
            f.run.confirming = true;
            f.run.code_mismatch = false;
        });
        let joined = JoinedAttempt {
            link: RelayLink {
                channel: Rc::clone(channel),
                books: Rc::clone(&driver.books),
                token: driver.params.token.clone(),
            },
            sounding_id: driver.params.sounding_id.clone(),
            party: driver.params.party,
            role,
            attempt,
        };
        // The wire decorator is fresh per confirm round: its numbering
        // restarts with the handshake's, exactly as the envelopes' does.
        let traced = TracedPipe::new(
            RelayTransport::new(Rc::clone(channel)),
            trace.map(Rc::clone),
        );
        match joined
            .confirm_traced(&code, traced, &driver.lockout, observer)
            .await
        {
            Ok(confirmed) => {
                *driver.last_code.borrow_mut() = Some(code);
                driver.view.update(|f| {
                    f.run.confirming = false;
                    f.run.confirmed = true;
                });
                break confirmed;
            }
            Err(AttemptEnd::Mismatch { hard_locked }) => {
                // The count survives a reload — every failure is
                // persisted as it lands.
                persist_lockout(driver);
                driver.view.update(|f| {
                    f.run.confirming = false;
                    f.run.code_mismatch = true;
                    f.run.hard_locked = hard_locked;
                });
                if hard_locked {
                    return AttemptPhaseEnd::Outcome(SessionOutcome::Mismatch {
                        hard_locked: true,
                    });
                }
                // What is owed is a human with the right words —
                // wait on the mismatch screen, pumping. Presses that are
                // not a retry are stale and die here.
                let retyped = loop {
                    match gated(driver, channel, inputs, attempt).await {
                        GateEnd::Input(Input::RetryCode(retyped))
                        | GateEnd::Input(Input::ConfirmCode(retyped)) => break Ok(retyped),
                        GateEnd::Input(_) => continue,
                        other => match end_of_gate(driver, other) {
                            Some(end) => break Err(end),
                            None => continue,
                        },
                    }
                };
                match retyped {
                    Ok(retyped) => {
                        code = retyped;
                        continue;
                    }
                    Err(end) => return end,
                }
            }
            Err(end) => {
                // A confirm that ended after our tag went out was counted
                // as a guess (`JoinedAttempt::confirm`): persisted like a
                // mismatch, or a reload would buy it back.
                persist_lockout(driver);
                return route_attempt_end(driver, end);
            }
        }
    };

    // The second gate: the Bound (`docs/product.md` §2.8 — reachable only
    // once step 1 confirmed).
    let bound = loop {
        match gated(driver, channel, inputs, attempt).await {
            GateEnd::Input(Input::SubmitBound(bound)) => break bound,
            // A confirm press on the bound screen is stale; ignore.
            GateEnd::Input(_) => continue,
            other => match end_of_gate(driver, other) {
                Some(end) => return end,
                None => continue,
            },
        }
    };
    driver.view.update(|f| f.run.bound_submitted = true);

    match confirmed
        .run_traced(bound, clock, observer, driver.release)
        .await
    {
        Ok(outcome) => {
            driver
                .books
                .borrow_mut()
                .record_result(outcome.deal_possible);
            driver.view.update(|f| {
                f.run.result = Some(outcome.deal_possible);
                f.run.result_sas = Some(outcome.sas);
            });
            AttemptPhaseEnd::Outcome(SessionOutcome::Completed {
                deal_possible: outcome.deal_possible,
                sas: outcome.sas,
            })
        }
        Err(end) => route_attempt_end(driver, end),
    }
}

/// A gate that ended without an input: translate to the attempt phase's
/// vocabulary. `None` means keep gating (never happens today; kept total).
fn end_of_gate<S: WsSocket, L: LockoutStore>(
    driver: &Driver<'_, S, L>,
    end: GateEnd,
) -> Option<AttemptPhaseEnd> {
    match end {
        GateEnd::Input(_) => None,
        GateEnd::HandleDropped => Some(AttemptPhaseEnd::Outcome(SessionOutcome::Over {
            state: driver.books.borrow().state(),
            detail: "the shell dropped the input handle".into(),
        })),
        GateEnd::Heard(Heard::NewAttempt) => Some(AttemptPhaseEnd::Superseded),
        GateEnd::Heard(Heard::Stopped) => Some(AttemptPhaseEnd::Stopped),
        GateEnd::Heard(Heard::Fatal(detail)) => {
            Some(AttemptPhaseEnd::Outcome(driver.go_fatal(&detail)))
        }
        GateEnd::Heard(_) => None,
        GateEnd::ChannelDead => Some(AttemptPhaseEnd::ChannelDead),
    }
}

/// Writes the Sounding's failed-confirmation count where a reload reads it.
fn persist_lockout<S: WsSocket, L: LockoutStore>(driver: &Driver<'_, S, L>) {
    driver.store.save(
        &driver.params.sounding_id,
        driver.lockout.status().failures_total,
    );
}

/// `AttemptEnd` → the phase's vocabulary, flags updated on the terminal
/// arms.
fn route_attempt_end<S: WsSocket, L: LockoutStore>(
    driver: &Driver<'_, S, L>,
    end: AttemptEnd,
) -> AttemptPhaseEnd {
    match end {
        AttemptEnd::Superseded => {
            // After a release, the new attempt is the second comparison the
            // guard exists to refuse: say so before the reset repaints.
            if driver.release.released() {
                return AttemptPhaseEnd::Outcome(driver.withheld());
            }
            // The pump inside the step saw the supersession; the flag
            // reset (and the silent re-confirm's verdict) happens here,
            // where the flags live.
            let owed = driver.view.on_new_attempt();
            driver.silent_owed.set(owed);
            AttemptPhaseEnd::Superseded
        }
        AttemptEnd::ChannelDead(_) => AttemptPhaseEnd::ChannelDead,
        AttemptEnd::SoundingOver => AttemptPhaseEnd::Stopped,
        AttemptEnd::Mismatch { hard_locked } => {
            // Only the mid-2PC variant reaches here (the confirm's own
            // mismatch is handled at the gate); honor it.
            driver.view.update(|f| {
                f.run.code_mismatch = true;
                f.run.hard_locked = hard_locked;
            });
            AttemptPhaseEnd::Outcome(SessionOutcome::Mismatch { hard_locked })
        }
        AttemptEnd::Deviation(detail) => {
            driver.books.borrow_mut().record_deviation();
            driver.view.update(|f| f.run.deviation = true);
            AttemptPhaseEnd::Outcome(SessionOutcome::Deviation { detail })
        }
        AttemptEnd::OutOfDate => {
            // Terminal like a fatal error (no reconnect, no retry), with its
            // own screen: the fix is a reload, on one side or the other.
            let outcome = driver.go_fatal(&sounding_core::CoreError::CircuitMismatch.to_string());
            driver.view.update(|f| f.run.out_of_date = true);
            AttemptPhaseEnd::Outcome(outcome)
        }
        AttemptEnd::Fatal(detail) => AttemptPhaseEnd::Outcome(driver.go_fatal(&detail)),
        AttemptEnd::PartialWithResult(deal_possible) => {
            // The acked side of a PARTIAL: the bit is in hand, the transcript's
            // SAS is not — the result screen renders without the words.
            driver.books.borrow_mut().record_result(deal_possible);
            driver.view.update(|f| {
                f.run.result = Some(deal_possible);
                f.run.result_sas = None;
            });
            AttemptPhaseEnd::Outcome(SessionOutcome::Partial {
                deal_possible: Some(deal_possible),
            })
        }
        AttemptEnd::Withheld => AttemptPhaseEnd::Outcome(driver.withheld()),
    }
}

/// The confirm-entry gate: wait for the confirm press, pumping. Returns the
/// code, or how the gate ended instead.
async fn confirm_gate<S: WsSocket, L: LockoutStore>(
    driver: &Driver<'_, S, L>,
    channel: &Rc<RelayChannel<S>>,
    inputs: &mut mpsc::UnboundedReceiver<Input>,
    attempt: u32,
) -> Result<Code, AttemptPhaseEnd> {
    driver.view.refresh(); // ConfirmEntry
    loop {
        match gated(driver, channel, inputs, attempt).await {
            GateEnd::Input(Input::ConfirmCode(code)) | GateEnd::Input(Input::RetryCode(code)) => {
                return Ok(code);
            }
            // A bound press before step 1 is stale; ignore
            // (never a computing screen with no run, driver half).
            GateEnd::Input(_) => continue,
            other => match end_of_gate(driver, other) {
                Some(end) => return Err(end),
                None => continue,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use futures_util::future::join3;
    use sounding_core::{SealedTransport, circuit_variant, run_handshake, run_sounding};
    use sounding_protocol::{
        Envelope, Opaque, PAKE_MAX_FAILURES_PER_SOUNDING, SoundingState, TranscriptHash,
    };
    use sounding_web_driver::fakes::{FakeClock, FakeSocket};
    use sounding_web_driver::socket::SocketEvent;
    use tokio::task::yield_now;

    use super::*;
    use crate::screen::RunScreen;
    use sounding_web_run::lockout_store::{MapStore, NoStore};
    use sounding_web_run::recorded::Recorded;
    use sounding_web_run::test_pair::{WithholdOne, initiator_engine_frames};

    // ---- fixtures ----------------------------------------------------

    fn welcome(state: SoundingState, attempt: u32) -> SocketEvent {
        welcome_as(Party::Respondent, state, attempt)
    }

    /// [`welcome`] for a session that is `party`. Its role is the Ceiling,
    /// the one [`params_for`] expects of an Initiator.
    fn welcome_as(party: Party, state: SoundingState, attempt: u32) -> SocketEvent {
        welcome_with(party, Role::Ceiling, state, attempt)
    }

    /// [`welcome_as`] naming `role`: the relay's word on this side's role.
    fn welcome_with(party: Party, role: Role, state: SoundingState, attempt: u32) -> SocketEvent {
        SocketEvent::Text(
            serde_json::to_string(&ServerMsg::Welcome {
                party,
                state,
                peer_present: true,
                role,
                attempt,
                expires_in_seconds: 300,
            })
            .unwrap(),
        )
    }

    fn state(s: SoundingState, attempt: u32) -> SocketEvent {
        SocketEvent::Text(serde_json::to_string(&ServerMsg::State { state: s, attempt }).unwrap())
    }

    fn params() -> InteractiveParams {
        params_for(Party::Respondent)
    }

    /// [`params`] for a session that is `party`. An Initiator chose the
    /// Ceiling, as the create form's default does; a Respondent expects
    /// nothing and learns its role from the relay.
    fn params_for(party: Party) -> InteractiveParams {
        InteractiveParams {
            sounding_id: "snd_1".into(),
            token: "token-r".into(),
            party,
            expected_role: (party == Party::Initiator).then_some(Role::Ceiling),
        }
    }

    /// A factory over pre-scripted sockets, one per connection — the
    /// session tests' fixture.
    struct Sockets {
        queue: RefCell<VecDeque<Rc<FakeSocket>>>,
        made: Cell<usize>,
    }

    impl Sockets {
        fn new(sockets: Vec<Rc<FakeSocket>>) -> Sockets {
            Sockets {
                queue: RefCell::new(sockets.into()),
                made: Cell::new(0),
            }
        }

        fn factory(&self) -> impl Fn() -> Result<Rc<FakeSocket>, ChannelError> {
            move || {
                self.made.set(self.made.get() + 1);
                self.queue
                    .borrow_mut()
                    .pop_front()
                    .ok_or_else(|| ChannelError("the test scripted too few sockets".into()))
            }
        }
    }

    /// The peer's end of the relay, live: relayd forwards frames
    /// verbatim, so the peer's sends are envelopes scripted into the
    /// socket this side reads, and its receives are the envelopes this
    /// side wrote, read in order off the fake's capture. That makes a
    /// real two-party handshake and 2PC interleave under one executor,
    /// over the one pipe every attempt runs on — the piece the
    /// pre-scripted fakes alone cannot provide.
    struct RelayPeer {
        socket: Rc<FakeSocket>,
        /// Who the peer is; the session under test is the other party.
        party: Party,
        next_seq: Cell<u64>,
        read: Cell<usize>,
    }

    impl RelayPeer {
        /// The Initiator, on the connection `socket` stands in for.
        fn on(socket: &Rc<FakeSocket>) -> RelayPeer {
            RelayPeer::on_as(socket, Party::Initiator)
        }

        /// The peer as `party`, on the connection `socket` stands in for.
        fn on_as(socket: &Rc<FakeSocket>, party: Party) -> RelayPeer {
            RelayPeer {
                socket: Rc::clone(socket),
                party,
                next_seq: Cell::new(0),
                read: Cell::new(0),
            }
        }
    }

    impl sounding_core::Transport for RelayPeer {
        type Error = String;

        async fn send(&self, _to: Party, frame: Vec<u8>) -> Result<(), String> {
            let seq = self.next_seq.replace(self.next_seq.get() + 1);
            self.socket.script(SocketEvent::Binary(
                Envelope {
                    seq,
                    from: self.party,
                    payload: Opaque(frame),
                }
                .encode(),
            ));
            Ok(())
        }

        async fn recv(&self, _from: Party) -> Result<Vec<u8>, String> {
            loop {
                let next = self.socket.sent_bytes().get(self.read.get()).cloned();
                if let Some(bytes) = next {
                    self.read.set(self.read.get() + 1);
                    let envelope = Envelope::decode(&bytes).map_err(|e| format!("{e:?}"))?;
                    return Ok(envelope.payload.0);
                }
                yield_now().await;
            }
        }
    }

    /// Wait (cooperatively) until the emitted screens satisfy `pred`.
    async fn until_screen(screens: &RefCell<Vec<Screen>>, pred: impl Fn(&Screen) -> bool) {
        loop {
            if screens.borrow().iter().any(&pred) {
                return;
            }
            yield_now().await;
        }
    }

    /// The peer's whole side over its live end: handshake, then the 2PC
    /// as the Floor — the attempt tests' money pattern.
    async fn peer_plays(
        peer: RelayPeer,
        code: &str,
        bound: u64,
    ) -> Result<(bool, TranscriptHash), String> {
        peer_plays_as(peer, Role::Floor, code, bound).await
    }

    /// [`peer_plays`] for a peer of any party (its own), holding `role`.
    async fn peer_plays_as(
        peer: RelayPeer,
        role: Role,
        code: &str,
        bound: u64,
    ) -> Result<(bool, TranscriptHash), String> {
        let attempt = 1;
        let party = peer.party;
        let code = Code::new(code).expect("a test code parses");
        let frames = Recorded::new(peer, party);
        let keys = run_handshake(party, "snd_1", attempt, &code, &frames)
            .await
            .map_err(|e| format!("{e:?}"))?;
        let sealed = SealedTransport::new(&frames, keys);
        let bit = run_sounding(party, circuit_variant(party, role), bound, &sealed)
            .await
            .map_err(|e| format!("{e:?}"))?;
        Ok((bit, frames.transcript_hash("snd_1", attempt)))
    }

    /// The peer's handshake only — for tests that end before the 2PC.
    async fn peer_confirms(peer: RelayPeer, code: &str, attempt: u32) -> Result<(), String> {
        let code = Code::new(code).expect("a test code parses");
        let frames = Recorded::new(peer, Party::Initiator);
        run_handshake(Party::Initiator, "snd_1", attempt, &code, &frames)
            .await
            .map(|_| ())
            .map_err(|e| format!("{e:?}"))
    }

    struct Fixture {
        sockets: Sockets,
        clock: Rc<FakeClock>,
        screens: RefCell<Vec<Screen>>,
        /// `Some` only in the trace-flow tests; everything else runs
        /// unwatched, exactly as before the seam existed.
        trace: RefCell<Option<Rc<TraceBus>>>,
        /// Who the session under test is: the Respondent unless a test says.
        party: Party,
    }

    impl Fixture {
        fn new(sockets: Vec<Rc<FakeSocket>>) -> Fixture {
            Fixture {
                sockets: Sockets::new(sockets),
                clock: Rc::new(FakeClock::new()),
                screens: RefCell::new(Vec::new()),
                trace: RefCell::new(None),
                party: Party::Respondent,
            }
        }

        /// The same fixture with the session under test as `party`.
        fn with_party(self, party: Party) -> Fixture {
            Fixture { party, ..self }
        }

        async fn run<L: LockoutStore>(
            &self,
            store: &L,
            inputs: &mut mpsc::UnboundedReceiver<Input>,
        ) -> SessionOutcome {
            let trace = self.trace.borrow().clone();
            run_session(
                self.sockets.factory(),
                Rc::clone(&self.clock),
                store,
                &params_for(self.party),
                inputs,
                &|screen| self.screens.borrow_mut().push(screen),
                trace,
            )
            .await
        }

        fn kinds(&self) -> Vec<&'static str> {
            self.screens
                .borrow()
                .iter()
                .map(|s| match s {
                    Screen::Connecting => "connecting",
                    Screen::Reconnecting => "reconnecting",
                    Screen::Lobby { .. } => "lobby",
                    Screen::Run(RunScreen::ConfirmEntry) => "confirm-entry",
                    Screen::Run(RunScreen::ConfirmWaiting) => "confirm-waiting",
                    Screen::Run(RunScreen::BoundEntry { .. }) => "bound-entry",
                    Screen::Run(RunScreen::Computing) => "computing",
                    Screen::Run(RunScreen::Result { .. }) => "result",
                    Screen::Run(RunScreen::CodeMismatch { .. }) => "code-mismatch",
                    Screen::Run(RunScreen::CodeLocked) => "code-locked",
                    Screen::Partial => "partial",
                    Screen::Withheld => "withheld",
                    Screen::EndedAfterRelease => "ended-after-release",
                    Screen::Expired => "expired",
                    Screen::Abandoned => "abandoned",
                    Screen::Cancelled => "cancelled",
                    Screen::Run(RunScreen::Deviation) => "deviation",
                    Screen::Run(RunScreen::OutOfDate) => "out-of-date",
                    Screen::Error => "error",
                })
                .collect()
        }
    }

    // ---- the money test: the whole path, both gates, real crypto -----

    /// The full Respondent walk with a live peer on the relay: connecting → lobby
    /// → confirm-entry → (press) → confirm-waiting → bound-entry →
    /// (press) → computing → result, with both parties' bits agreeing
    /// and the screens in the shipped order (SC/GA tables).
    #[tokio::test]
    async fn the_full_walk_confirm_bound_result() {
        let socket = Rc::new(FakeSocket::new());
        socket.script(SocketEvent::Open);
        socket.script(welcome(SoundingState::Lobby, 1));
        socket.script(state(SoundingState::Running, 1));
        let fixture = Fixture::new(vec![Rc::clone(&socket)]);
        let peer = RelayPeer::on(&socket);
        let (sender, mut inputs) = session_inputs();

        let feeder = async {
            until_screen(&fixture.screens, |s| {
                *s == Screen::Run(RunScreen::ConfirmEntry)
            })
            .await;
            sender.confirm_code("745 219");
            until_screen(&fixture.screens, |s| {
                matches!(s, Screen::Run(RunScreen::BoundEntry { .. }))
            })
            .await;
            sender.submit_bound(60);
            until_screen(&fixture.screens, |s| {
                *s == Screen::Run(RunScreen::Computing)
            })
            .await;
            // The relay's COMPLETED, read by the run's own pump.
            socket.script(state(SoundingState::Completed, 1));
        };

        let (outcome, peer_played, ()) = join3(
            fixture.run(&NoStore, &mut inputs),
            peer_plays(peer, "745 219", 40),
            feeder,
        )
        .await;

        let (peer_bit, peer_hash) = peer_played.expect("the peer's side completes");
        let SessionOutcome::Completed { deal_possible, sas } = outcome else {
            panic!("expected completion, got {outcome:?}");
        };
        assert_eq!(deal_possible, peer_bit, "both parties read the same bit");
        assert!(deal_possible, "ceiling 60 ≥ floor 40");
        assert_eq!(
            sas,
            sounding_protocol::Sas::for_result(&peer_hash),
            "the SAS both humans read comes from the same transcript"
        );
        assert_eq!(
            fixture.kinds(),
            vec![
                "connecting",
                "lobby",
                "confirm-entry",
                "confirm-waiting",
                "bound-entry",
                "computing",
                "result"
            ],
            "the shipped screen order, exactly"
        );
        let Screen::Run(RunScreen::Result { sas: shown, .. }) =
            fixture.screens.borrow().last().unwrap().clone()
        else {
            panic!("the last screen is the result");
        };
        assert_eq!(shown, Some(sas), "the result screen carries the SAS");
    }

    // ---- the trace seam, driver level --------------------------------

    /// The same full walk, watched: run_session with a bus and the relay
    /// socket wrapped the way the shell wraps it (TracedSocket) fills
    /// all three layers — the control tap's type tags in wire order, the
    /// engine's own phase labels through the attempt's traced spellings,
    /// and the pipe's per-direction wire numbering with as many sealed
    /// frames as engine frames each way (the pairing rule's raw
    /// material). The walk itself is unchanged: same screens, same bit.
    #[tokio::test]
    async fn a_watched_walk_fills_all_three_layers() {
        use sounding_core::TraceDir;

        use crate::trace::TracedSocket;
        use sounding_web_run::trace::TraceRecord;

        let bus = Rc::new(TraceBus::new(|| 0.0));
        let socket = Rc::new(FakeSocket::new());
        socket.script(SocketEvent::Open);
        socket.script(welcome(SoundingState::Lobby, 1));
        socket.script(state(SoundingState::Running, 1));
        let clock = Rc::new(FakeClock::new());
        let peer = RelayPeer::on(&socket);
        let (sender, mut inputs) = session_inputs();
        let screens: RefCell<Vec<Screen>> = RefCell::new(Vec::new());

        let factory = {
            let socket = Rc::clone(&socket);
            let bus = Rc::clone(&bus);
            move || Ok(TracedSocket::new(Rc::clone(&socket), Rc::clone(&bus)))
        };
        let feeder = async {
            until_screen(&screens, |s| *s == Screen::Run(RunScreen::ConfirmEntry)).await;
            sender.confirm_code("745 219");
            until_screen(&screens, |s| {
                matches!(s, Screen::Run(RunScreen::BoundEntry { .. }))
            })
            .await;
            sender.submit_bound(60);
            until_screen(&screens, |s| *s == Screen::Run(RunScreen::Computing)).await;
            socket.script(state(SoundingState::Completed, 1));
        };

        let (outcome, peer_played, ()) = join3(
            run_session(
                factory,
                Rc::clone(&clock),
                &NoStore,
                &params(),
                &mut inputs,
                &|screen| screens.borrow_mut().push(screen),
                Some(Rc::clone(&bus)),
            ),
            peer_plays(peer, "745 219", 40),
            feeder,
        )
        .await;

        let (peer_bit, _) = peer_played.expect("the peer's side completes");
        let SessionOutcome::Completed { deal_possible, .. } = outcome else {
            panic!("expected completion, got {outcome:?}");
        };
        assert_eq!(deal_possible, peer_bit, "watching changed nothing");

        let records = bus.snapshot();
        let controls: Vec<(TraceDir, String)> = records
            .iter()
            .filter_map(|r| match r {
                TraceRecord::Control { dir, kind, .. } => Some((*dir, kind.clone())),
                _ => None,
            })
            .collect();
        for wanted in [
            (TraceDir::Send, "hello"),
            (TraceDir::Recv, "welcome"),
            (TraceDir::Recv, "state"),
            (TraceDir::Send, "confirmed"),
            (TraceDir::Send, "result_ack"),
        ] {
            assert!(
                controls.iter().any(|(d, k)| (*d, k.as_str()) == wanted),
                "the control tap misses {wanted:?}: {controls:?}"
            );
        }

        let phases: Vec<&str> = records
            .iter()
            .filter_map(|r| match r {
                TraceRecord::Engine { phase, .. } => Some(phase.as_str()),
                _ => None,
            })
            .collect();
        assert!(phases.contains(&"handshake"), "{phases:?}");
        assert!(phases.contains(&"lambda"), "{phases:?}");

        for dir in [TraceDir::Send, TraceDir::Recv] {
            let sealed_wire = records
                .iter()
                .filter(|r| {
                    matches!(r, TraceRecord::Wire { dir: d, seq, .. }
                        if *d == dir && *seq >= sounding_protocol::FIRST_SEALED_SEQ)
                })
                .count();
            let engine = records
                .iter()
                .filter(|r| {
                    matches!(r, TraceRecord::Engine { dir: d, phase, .. }
                        if *d == dir && phase != "handshake")
                })
                .count();
            assert_eq!(
                sealed_wire, engine,
                "{dir:?}: one sealed wire frame per engine frame"
            );
        }
    }

    // ---- gates and stale presses -------------------------------------

    /// The gates' drain rule: a confirm pressed against the lobby (before
    /// RUNNING) dies with that screen — the next gate does not fire it.
    #[tokio::test]
    async fn a_stale_press_never_confirms() {
        let socket = Rc::new(FakeSocket::new());
        socket.script(SocketEvent::Open);
        socket.script(welcome(SoundingState::Lobby, 1));
        let fixture = Fixture::new(vec![Rc::clone(&socket)]);
        let (sender, mut inputs) = session_inputs();

        let feeder = async {
            until_screen(&fixture.screens, |s| matches!(s, Screen::Lobby { .. })).await;
            // Pressed against the lobby: must die at the gate's drain.
            sender.confirm_code("745 219");
            socket.script(state(SoundingState::Running, 1));
            until_screen(&fixture.screens, |s| {
                *s == Screen::Run(RunScreen::ConfirmEntry)
            })
            .await;
            // Give the driver ample turns to (wrongly) auto-confirm.
            for _ in 0..20 {
                yield_now().await;
            }
            assert!(
                socket.sent_bytes().is_empty(),
                "the stale press must not have confirmed"
            );
            socket.script(state(SoundingState::Expired, 1));
        };

        let (outcome, ()) =
            futures_util::future::join(fixture.run(&NoStore, &mut inputs), feeder).await;
        assert!(matches!(
            outcome,
            SessionOutcome::Over {
                state: Some(SoundingState::Expired),
                ..
            }
        ));
        assert_eq!(
            fixture.kinds().last(),
            Some(&"expired"),
            "the expiry screen closed the session"
        );
        drop(sender);
    }

    /// The comparison ran and this side acked, then the connection died
    /// before `COMPLETED` arrived, and the relay names a new attempt on the
    /// reconnect. This side holds the bit: it shows it, and it never runs the
    /// second comparison the new attempt would be.
    #[tokio::test]
    async fn a_connection_lost_after_the_result_keeps_the_result_and_runs_nothing_more() {
        let first = Rc::new(FakeSocket::new());
        first.script(SocketEvent::Open);
        first.script(welcome_as(Party::Initiator, SoundingState::Lobby, 1));
        first.script(state(SoundingState::Running, 1));
        let second = Rc::new(FakeSocket::new());
        let fixture =
            Fixture::new(vec![Rc::clone(&first), Rc::clone(&second)]).with_party(Party::Initiator);
        // This session is the Initiator, the evaluator: the side the
        // Respondent's release guard never covered.
        let peer = RelayPeer::on_as(&first, Party::Respondent);
        let (sender, mut inputs) = session_inputs();

        let feeder = async {
            until_screen(&fixture.screens, |s| {
                *s == Screen::Run(RunScreen::ConfirmEntry)
            })
            .await;
            sender.confirm_code("745 219");
            until_screen(&fixture.screens, |s| {
                matches!(s, Screen::Run(RunScreen::BoundEntry { .. }))
            })
            .await;
            sender.submit_bound(60);
            // Our ack is the sign the engine returned the bit.
            while !first.sent().iter().any(|t| t.contains("result_ack")) {
                yield_now().await;
            }
            first.script(SocketEvent::Closed {
                code: 1006,
                reason: "connection lost".into(),
            });
            second.script(SocketEvent::Open);
            second.script(welcome_as(Party::Initiator, SoundingState::Lobby, 2));
            second.script(state(SoundingState::Running, 2));
        };

        // A clock whose sleeps never end, so the dead connection, not the
        // ack grace, is what ends the wait for `COMPLETED`. A session that
        // then followed the relay would sit in its reconnect backoff for
        // ever: the real-time bound below turns that into a failure.
        let params = params_for(Party::Initiator);
        let emit = |screen| fixture.screens.borrow_mut().push(screen);
        let session = run_session(
            fixture.sockets.factory(),
            sounding_web_driver::fakes::PatientClock,
            &NoStore,
            &params,
            &mut inputs,
            &emit,
            None,
        );
        let (outcome, peer_played, ()) = tokio::time::timeout(
            std::time::Duration::from_secs(20),
            join3(
                session,
                peer_plays_as(peer, Role::Floor, "745 219", 40),
                feeder,
            ),
        )
        .await
        .expect("the session ended on the result instead of following the relay");

        peer_played.expect("the peer's side completes");
        assert!(
            matches!(
                outcome,
                SessionOutcome::Partial {
                    deal_possible: Some(true)
                }
            ),
            "the bit this side computed is its outcome: {outcome:?}"
        );
        assert!(
            second.sent_bytes().is_empty(),
            "no frame of a second comparison was sent"
        );
        assert_eq!(fixture.kinds().last(), Some(&"result"));
        drop(sender);
    }

    /// relayd may return the same attempt to `LOBBY` and start it again
    /// (its handshake-retry tolerance), and that is not a new attempt: the
    /// valve reads the attempt the relay names, so restarting attempt 1 four
    /// times is followed, and naming a fourth attempt is not.
    #[tokio::test]
    async fn the_valve_reads_the_attempt_number_not_the_restarts() {
        let socket = Rc::new(FakeSocket::new());
        socket.script(SocketEvent::Open);
        socket.script(welcome(SoundingState::Lobby, 1));
        for _ in 0..4 {
            socket.script(state(SoundingState::Running, 1));
            socket.script(state(SoundingState::Lobby, 1));
        }
        socket.script(state(SoundingState::Expired, 1));
        let fixture = Fixture::new(vec![Rc::clone(&socket)]);
        let (sender, mut inputs) = session_inputs();
        let outcome = fixture.run(&NoStore, &mut inputs).await;
        assert!(
            matches!(
                outcome,
                SessionOutcome::Over {
                    state: Some(SoundingState::Expired),
                    ..
                }
            ),
            "four starts of attempt 1 are one attempt: {outcome:?}"
        );
        drop(sender);
    }

    /// The valve's other half: a fourth attempt named is not followed.
    #[tokio::test]
    async fn a_fourth_attempt_named_is_not_followed() {
        let (sender, mut inputs) = session_inputs();
        let socket = Rc::new(FakeSocket::new());
        socket.script(SocketEvent::Open);
        socket.script(welcome(SoundingState::Lobby, 1));
        // As relayd names a new attempt: its lobby, then its start.
        socket.script(state(SoundingState::Lobby, MAX_ATTEMPTS + 1));
        socket.script(state(SoundingState::Running, MAX_ATTEMPTS + 1));
        let fixture = Fixture::new(vec![Rc::clone(&socket)]);
        // Bounded: a session that followed the fourth attempt would wait
        // on the confirm gate for ever.
        let outcome = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            fixture.run(&NoStore, &mut inputs),
        )
        .await
        .expect("the fourth attempt ends the session");
        assert!(
            matches!(outcome, SessionOutcome::Fatal { .. }),
            "a fourth attempt is not one to follow: {outcome:?}"
        );
        drop(sender);
    }

    // ---- mismatch, retry, lockout ------------------------------------

    /// A relay posing as the peer takes our confirmation tag, withholds its
    /// own and drops the connection: it could test a guess offline, so the
    /// guess is counted, and persisted as a mismatch's is, so a reload does
    /// not buy it back.
    #[tokio::test]
    async fn a_withheld_tag_spends_a_guess_and_the_count_is_persisted() {
        let first = Rc::new(FakeSocket::new());
        first.script(SocketEvent::Open);
        first.script(welcome(SoundingState::Lobby, 1));
        first.script(state(SoundingState::Running, 1));
        let second = Rc::new(FakeSocket::new());
        let fixture = Fixture::new(vec![Rc::clone(&first), Rc::clone(&second)]);
        let peer = RelayPeer::on(&first);
        let (sender, mut inputs) = session_inputs();
        let store = MapStore::new();

        let relay = async {
            let guess = async {
                let dropped = Cell::new(false);
                // The guesser's frames: 0 its PAKE message, 1 its tag.
                let withholding = WithholdOne::new(&peer, 1, &dropped);
                let code = Code::new("111 111").expect("parses");
                let outcome =
                    run_handshake(Party::Initiator, "snd_1", 1, &code, &withholding).await;
                assert!(dropped.get(), "the tag was withheld");
                assert!(outcome.is_err(), "the guess was wrong");
            };
            let typing = async {
                until_screen(&fixture.screens, |s| {
                    *s == Screen::Run(RunScreen::ConfirmEntry)
                })
                .await;
                sender.confirm_code("745 219");
            };
            futures_util::future::join(guess, typing).await;
            first.script(SocketEvent::Closed {
                code: 1006,
                reason: "connection lost".into(),
            });
            second.script(SocketEvent::Open);
            second.script(welcome(SoundingState::Expired, 1));
        };

        let (outcome, ()) =
            futures_util::future::join(fixture.run(&store, &mut inputs), relay).await;
        assert!(
            matches!(outcome, SessionOutcome::Over { .. }),
            "{outcome:?}"
        );
        assert!(
            !fixture
                .screens
                .borrow()
                .iter()
                .any(|s| matches!(s, Screen::Run(RunScreen::CodeMismatch { .. }))),
            "no wrong tag arrived, so no mismatch was shown"
        );
        assert_eq!(
            store.load("snd_1"),
            1,
            "the guess was counted and persisted"
        );
        drop(sender);
    }

    /// With real crypto: the peer holds different words, the mismatch
    /// screen offers retry, the retyped code confirms the same attempt
    /// over the same pipe, and the failure count is persisted.
    #[tokio::test]
    async fn a_mismatch_offers_retry_and_the_retyped_code_confirms() {
        let socket = Rc::new(FakeSocket::new());
        socket.script(SocketEvent::Open);
        socket.script(welcome(SoundingState::Lobby, 1));
        socket.script(state(SoundingState::Running, 1));
        let fixture = Fixture::new(vec![Rc::clone(&socket)]);
        let peer = RelayPeer::on(&socket);
        let (sender, mut inputs) = session_inputs();
        let store = MapStore::new();

        // The peer: one failed handshake with its own words, then a
        // second with the shared ones, over the same relay connection.
        let peer_task = async {
            let failed = peer_confirms_reusing(&peer, "111 111", 1).await;
            assert!(failed.is_err(), "different codes must not confirm");
            peer_confirms_reusing(&peer, "745 219", 1)
                .await
                .expect("the retyped words confirm");
        };

        let feeder = async {
            until_screen(&fixture.screens, |s| {
                *s == Screen::Run(RunScreen::ConfirmEntry)
            })
            .await;
            sender.confirm_code("745 219");
            until_screen(&fixture.screens, |s| {
                *s == Screen::Run(RunScreen::CodeMismatch { can_retry: true })
            })
            .await;
            assert_eq!(store.load("snd_1"), 1, "the failure was persisted");
            sender.retry_code("745 219");
            until_screen(&fixture.screens, |s| {
                matches!(s, Screen::Run(RunScreen::BoundEntry { .. }))
            })
            .await;
            // Enough proven: end the session via the relay.
            socket.script(state(SoundingState::Expired, 1));
        };

        let (outcome, (), ()) = join3(fixture.run(&store, &mut inputs), peer_task, feeder).await;
        assert!(matches!(outcome, SessionOutcome::Over { .. }));
        let kinds = fixture.kinds();
        assert!(
            kinds
                .windows(3)
                .any(|w| w == ["code-mismatch", "confirm-waiting", "bound-entry"]),
            "retry re-runs step 1 on the same attempt: {kinds:?}"
        );
        drop(sender);
    }

    /// At the driver, a stored cap is a hard lock before any
    /// frame — the code-locked screen first, no dial wasted on confirms.
    #[tokio::test]
    async fn a_stored_cap_hard_locks_from_the_start() {
        let socket = Rc::new(FakeSocket::new());
        socket.script(SocketEvent::Open);
        socket.script(welcome(SoundingState::Lobby, 1));
        socket.script(state(SoundingState::Running, 1));
        let fixture = Fixture::new(vec![Rc::clone(&socket)]);
        let (_sender, mut inputs) = session_inputs();
        let store = MapStore::new();
        store.save("snd_1", PAKE_MAX_FAILURES_PER_SOUNDING);

        let outcome = fixture.run(&store, &mut inputs).await;
        assert!(matches!(
            outcome,
            SessionOutcome::Mismatch { hard_locked: true }
        ));
        assert_eq!(
            fixture.kinds().first(),
            Some(&"code-locked"),
            "the lock is reflected before anything else"
        );
        assert!(
            socket.sent_bytes().is_empty(),
            "no PAKE frame past the gate"
        );
    }

    /// A relay that queues a party's `Welcome` from that party's own task
    /// after the bind, rather than under the room lock, can put the peer's
    /// arrival and the attempt's start in front of it (the CI runner did,
    /// loop run 36: a Respondent hung up 43 ms after the pair formed and
    /// never came back). The start is held and the `Welcome` waited for —
    /// it carries the Role — instead of being taken for an attempt without
    /// a Welcome. Its snapshot is a bind-time one, older than the start
    /// already read, and is not consulted.
    #[tokio::test]
    async fn a_start_read_before_the_welcome_waits_for_it() {
        use futures_util::future::join;

        let socket = Rc::new(FakeSocket::new());
        socket.script(SocketEvent::Open);
        socket.script(SocketEvent::Text(
            serde_json::to_string(&ServerMsg::PeerJoined).unwrap(),
        ));
        socket.script(state(SoundingState::Running, 1));
        // The bind-time snapshot: the peer had not arrived yet.
        socket.script(SocketEvent::Text(
            serde_json::to_string(&ServerMsg::Welcome {
                party: Party::Respondent,
                state: SoundingState::Lobby,
                peer_present: false,
                role: Role::Ceiling,
                attempt: 1,
                expires_in_seconds: 300,
            })
            .unwrap(),
        ));
        let fixture = Fixture::new(vec![Rc::clone(&socket)]);
        let (_sender, mut inputs) = session_inputs();

        let feeder = async {
            until_screen(&fixture.screens, |s| {
                *s == Screen::Run(RunScreen::ConfirmEntry) || *s == Screen::Error
            })
            .await;
            // The attempt was entered: enough proven, end the session via
            // the relay. (A fatal end needs no feeding.)
            socket.script(state(SoundingState::Expired, 1));
        };

        let (outcome, ()) = join(fixture.run(&NoStore, &mut inputs), feeder).await;
        assert!(
            matches!(outcome, SessionOutcome::Over { .. }),
            "the start was taken for an attempt without a Welcome: {outcome:?}"
        );
        let kinds = fixture.kinds();
        assert!(
            kinds.contains(&"confirm-entry"),
            "the attempt was entered with the Welcome's Role: {kinds:?}"
        );
    }

    /// The same hold on a reconnect, where the Role is already known from
    /// the first connection's Welcome: it is the *connection's* Welcome a
    /// held start waits for, not the Role. Confirmed on attempt 1, the
    /// channel dies at bound-entry, and the fresh connection reads the
    /// peer's arrival and `State { RUNNING, 2 }` ahead of its own Welcome
    /// (whose snapshot still says LOBBY, peer absent). The attempt is
    /// entered — silently re-confirmed — rather than the lobby
    /// waiting for a start that has already passed.
    #[tokio::test]
    async fn a_start_read_before_a_reconnects_welcome_waits_for_it_too() {
        let first = Rc::new(FakeSocket::new());
        first.script(SocketEvent::Open);
        first.script(welcome(SoundingState::Lobby, 1));
        first.script(state(SoundingState::Running, 1));
        let second = Rc::new(FakeSocket::new());
        let fixture = Fixture::new(vec![Rc::clone(&first), Rc::clone(&second)]);
        // The live peer confirms attempt 1 on the first connection;
        // attempt 2's silent PAKE frame lands on the second.
        let peer = RelayPeer::on(&first);
        let (sender, mut inputs) = session_inputs();

        let feeder = async {
            until_screen(&fixture.screens, |s| {
                *s == Screen::Run(RunScreen::ConfirmEntry)
            })
            .await;
            sender.confirm_code("745 219");
            until_screen(&fixture.screens, |s| {
                matches!(s, Screen::Run(RunScreen::BoundEntry { .. }))
            })
            .await;
            first.script(SocketEvent::Closed {
                code: 1006,
                reason: "connection lost".into(),
            });
            second.script(SocketEvent::Open);
            // The race order on the reconnect: the peer's bind completed
            // the pair and queued its arrival and the start; this party's
            // Welcome is a bind-time snapshot from before either.
            second.script(SocketEvent::Text(
                serde_json::to_string(&ServerMsg::PeerJoined).unwrap(),
            ));
            second.script(state(SoundingState::Running, 2));
            second.script(SocketEvent::Text(
                serde_json::to_string(&ServerMsg::Welcome {
                    party: Party::Respondent,
                    state: SoundingState::Lobby,
                    peer_present: false,
                    role: Role::Ceiling,
                    attempt: 2,
                    expires_in_seconds: 290,
                })
                .unwrap(),
            ));
            // Attempt 2's silent PAKE frame on the second socket is the
            // proof the attempt was entered; a lobby stuck waiting never
            // sends one. Bounded, so a stuck lobby fails instead of hanging.
            let mut budget = 10_000;
            while second.sent_bytes().is_empty() && budget > 0 {
                budget -= 1;
                yield_now().await;
            }
            second.script(state(SoundingState::Expired, 2));
            second.script(SocketEvent::Closed {
                code: 1000,
                reason: "expired".into(),
            });
        };

        let (outcome, confirmed, ()) = join3(
            fixture.run(&NoStore, &mut inputs),
            peer_confirms(peer, "745 219", 1),
            feeder,
        )
        .await;
        confirmed.expect("attempt 1's handshake succeeded");
        assert!(matches!(outcome, SessionOutcome::Over { .. }));
        let kinds = fixture.kinds();
        assert!(
            kinds.contains(&"confirm-waiting"),
            "the reconnect's attempt was entered and confirmed itself: {kinds:?}"
        );
        assert_eq!(
            second.sent_bytes().len(),
            1,
            "attempt 2's silent PAKE frame, on the relay"
        );
        drop(sender);
    }

    // ---- silent re-confirm -------------------------------------------

    /// The silent re-confirm by construction, with real crypto on attempt
    /// 1: confirmed, then the relay names attempt 2 mid-bound-entry — the
    /// driver confirms it silently with the same code (one PAKE frame on
    /// the relay, no confirm-entry screen in between).
    #[tokio::test]
    async fn a_superseded_confirmed_attempt_reconfirms_silently() {
        let socket = Rc::new(FakeSocket::new());
        socket.script(SocketEvent::Open);
        socket.script(welcome(SoundingState::Lobby, 1));
        socket.script(state(SoundingState::Running, 1));
        let fixture = Fixture::new(vec![Rc::clone(&socket)]);
        // The live peer confirms attempt 1; attempt 2's silent PAKE frame
        // follows attempt 1's frames on the same connection.
        let peer = RelayPeer::on(&socket);
        let (sender, mut inputs) = session_inputs();
        let attempt_one_frames = Cell::new(0);

        let feeder = async {
            until_screen(&fixture.screens, |s| {
                *s == Screen::Run(RunScreen::ConfirmEntry)
            })
            .await;
            sender.confirm_code("745 219");
            until_screen(&fixture.screens, |s| {
                matches!(s, Screen::Run(RunScreen::BoundEntry { .. }))
            })
            .await;
            attempt_one_frames.set(socket.sent_bytes().len());
            // The relay spends attempt 1 and names attempt 2.
            socket.script(state(SoundingState::Lobby, 2));
            socket.script(state(SoundingState::Running, 2));
            until_screen(&fixture.screens, |s| {
                *s == Screen::Run(RunScreen::ConfirmWaiting)
            })
            .await;
            // Wait for the silent PAKE frame on the relay, then end.
            loop {
                if socket.sent_bytes().len() > attempt_one_frames.get() {
                    break;
                }
                yield_now().await;
            }
            socket.script(state(SoundingState::Expired, 2));
            socket.script(SocketEvent::Closed {
                code: 1000,
                reason: "expired".into(),
            });
        };

        let (outcome, confirmed, ()) = join3(
            fixture.run(&NoStore, &mut inputs),
            peer_confirms(peer, "745 219", 1),
            feeder,
        )
        .await;
        confirmed.expect("attempt 1's handshake succeeded");
        assert!(matches!(outcome, SessionOutcome::Over { .. }));

        let kinds = fixture.kinds();
        let entries = kinds.iter().filter(|k| **k == "confirm-entry").count();
        assert_eq!(
            entries, 1,
            "the human was asked exactly once; attempt 2 confirmed itself: {kinds:?}"
        );
        assert!(attempt_one_frames.get() > 0, "attempt 1 rode the relay");
        let sent = socket.sent_bytes();
        let attempt_two = &sent[attempt_one_frames.get()..];
        assert_eq!(
            attempt_two.len(),
            1,
            "attempt 2's silent PAKE frame, on the relay"
        );
        let envelope = Envelope::decode(&attempt_two[0]).expect("decodes");
        assert_eq!(envelope.from, Party::Respondent);
        drop(sender);
    }

    /// The silent re-confirm across a *reconnect* (a shape a live walk
    /// caught): confirmed on attempt 1, the channel dies at bound-entry,
    /// and the fresh connection's Welcome names attempt 2 already RUNNING
    /// — no lobby beat in between. The silent re-confirm must hold here too:
    /// exactly one confirm-entry ever emitted, the box never re-shown
    /// while the driver confirms attempt 2 itself.
    #[tokio::test]
    async fn a_reconnect_after_confirming_never_reshows_the_box() {
        let first = Rc::new(FakeSocket::new());
        first.script(SocketEvent::Open);
        first.script(welcome(SoundingState::Lobby, 1));
        first.script(state(SoundingState::Running, 1));
        let second = Rc::new(FakeSocket::new());
        let fixture = Fixture::new(vec![Rc::clone(&first), Rc::clone(&second)]);
        // The live peer confirms attempt 1 on the first connection;
        // attempt 2's silent PAKE frame lands on the second.
        let peer = RelayPeer::on(&first);
        let (sender, mut inputs) = session_inputs();

        let feeder = async {
            until_screen(&fixture.screens, |s| {
                *s == Screen::Run(RunScreen::ConfirmEntry)
            })
            .await;
            sender.confirm_code("745 219");
            until_screen(&fixture.screens, |s| {
                matches!(s, Screen::Run(RunScreen::BoundEntry { .. }))
            })
            .await;
            // The drop: the socket dies under the bound screen; the
            // relay superseded while we were away, so the reconnect's
            // Welcome is already RUNNING attempt 2.
            first.script(SocketEvent::Closed {
                code: 1006,
                reason: "connection lost".into(),
            });
            second.script(SocketEvent::Open);
            // The reconnect's Welcome already says RUNNING attempt 2, and
            // relayd follows every bind with an explicit State
            // announcement — the live wire shape (only the State starts
            // the attempt).
            second.script(SocketEvent::Text(
                serde_json::to_string(&ServerMsg::Welcome {
                    party: Party::Respondent,
                    state: SoundingState::Running,
                    peer_present: true,
                    role: Role::Ceiling,
                    attempt: 2,
                    expires_in_seconds: 290,
                })
                .unwrap(),
            ));
            second.script(state(SoundingState::Running, 2));
            until_screen(&fixture.screens, |s| {
                *s == Screen::Run(RunScreen::ConfirmWaiting)
            })
            .await;
            loop {
                if !second.sent_bytes().is_empty() {
                    break;
                }
                yield_now().await;
            }
            second.script(state(SoundingState::Expired, 2));
            second.script(SocketEvent::Closed {
                code: 1000,
                reason: "expired".into(),
            });
        };

        let (outcome, confirmed, ()) = join3(
            fixture.run(&NoStore, &mut inputs),
            peer_confirms(peer, "745 219", 1),
            feeder,
        )
        .await;
        confirmed.expect("attempt 1's handshake succeeded");
        assert!(matches!(outcome, SessionOutcome::Over { .. }));

        let kinds = fixture.kinds();
        let entries = kinds.iter().filter(|k| **k == "confirm-entry").count();
        assert_eq!(
            entries, 1,
            "the human was asked exactly once; the reconnect's attempt \
             confirmed itself without flashing the box: {kinds:?}"
        );
        assert!(
            kinds.contains(&"reconnecting"),
            "the drop showed the reconnecting screen: {kinds:?}"
        );
        let sent = second.sent_bytes();
        assert_eq!(sent.len(), 1, "attempt 2's silent PAKE frame, on the relay");
        drop(sender);
    }

    // ---- reconnect (RC) ----------------------------------------------

    /// A channel that dies mid-lobby shows the
    /// reconnecting screen, redials with the same token after the
    /// schedule's delay, and the next Welcome rebuilds the lobby.
    #[tokio::test]
    async fn a_dead_channel_reconnects_and_rebuilds() {
        let first = Rc::new(FakeSocket::new());
        first.script(SocketEvent::Open);
        first.script(welcome(SoundingState::Lobby, 1));
        first.script(SocketEvent::Closed {
            code: 1006,
            reason: "relay restarted".into(),
        });
        let second = Rc::new(FakeSocket::new());
        second.script(SocketEvent::Open);
        second.script(welcome(SoundingState::Lobby, 1));
        second.script(state(SoundingState::Expired, 1));
        let fixture = Fixture::new(vec![first, second]);
        let (_sender, mut inputs) = session_inputs();

        let outcome = fixture.run(&NoStore, &mut inputs).await;
        assert!(matches!(
            outcome,
            SessionOutcome::Over {
                state: Some(SoundingState::Expired),
                ..
            }
        ));
        assert_eq!(fixture.sockets.made.get(), 2, "one reconnect, same token");
        assert!(
            fixture.clock.now_ms() >= 500.0,
            "the schedule's first delay was waited out"
        );
        assert_eq!(
            fixture.kinds(),
            vec!["connecting", "lobby", "reconnecting", "lobby", "expired"]
        );
    }

    /// The schedule's honest end: a factory that never yields a socket again
    /// spends the budget and lands on the error screen.
    #[tokio::test]
    async fn a_spent_reconnect_budget_is_the_error_screen() {
        let first = Rc::new(FakeSocket::new());
        first.script(SocketEvent::Open);
        first.script(welcome(SoundingState::Lobby, 1));
        first.script(SocketEvent::Closed {
            code: 1006,
            reason: "gone".into(),
        });
        let fixture = Fixture::new(vec![first]);
        let (_sender, mut inputs) = session_inputs();

        let outcome = fixture.run(&NoStore, &mut inputs).await;
        assert!(matches!(outcome, SessionOutcome::Fatal { .. }));
        assert_eq!(fixture.kinds().last(), Some(&"error"));
    }

    /// No reconnect into a stopped Sounding — one dial, the
    /// verdict read off the books.
    #[tokio::test]
    async fn no_reconnect_into_a_stopped_sounding() {
        for (stopped, kind) in [
            (SoundingState::Expired, "expired"),
            (SoundingState::Abandoned, "abandoned"),
            (SoundingState::Cancelled, "cancelled"),
        ] {
            let socket = Rc::new(FakeSocket::new());
            socket.script(SocketEvent::Open);
            socket.script(welcome(stopped, 1));
            let fixture = Fixture::new(vec![socket]);
            let (_sender, mut inputs) = session_inputs();

            let outcome = fixture.run(&NoStore, &mut inputs).await;
            assert!(
                matches!(outcome, SessionOutcome::Over { .. }),
                "{stopped:?}"
            );
            assert_eq!(fixture.sockets.made.get(), 1, "{stopped:?}: one dial only");
            assert_eq!(fixture.kinds().last(), Some(&kind), "{stopped:?}");
        }
    }

    /// A relay error frame is fatal — the error screen, no retry.
    #[tokio::test]
    async fn a_relay_error_frame_is_fatal() {
        let socket = Rc::new(FakeSocket::new());
        socket.script(SocketEvent::Open);
        socket.script(SocketEvent::Text(
            serde_json::to_string(&ServerMsg::Error {
                code: sounding_protocol::ErrorCode::InvalidToken,
                message: "no such token".into(),
            })
            .unwrap(),
        ));
        let fixture = Fixture::new(vec![socket]);
        let (_sender, mut inputs) = session_inputs();

        let outcome = fixture.run(&NoStore, &mut inputs).await;
        let SessionOutcome::Fatal { detail } = outcome else {
            panic!("a relay error must be fatal");
        };
        assert!(detail.contains("InvalidToken"), "{detail}");
        assert_eq!(fixture.kinds().last(), Some(&"error"));
    }

    /// A Welcome naming the other party is a hard error.
    #[tokio::test]
    async fn a_party_mismatched_welcome_is_fatal() {
        let socket = Rc::new(FakeSocket::new());
        socket.script(SocketEvent::Open);
        socket.script(SocketEvent::Text(
            serde_json::to_string(&ServerMsg::Welcome {
                party: Party::Initiator,
                state: SoundingState::Lobby,
                peer_present: false,
                role: Role::Floor,
                attempt: 1,
                expires_in_seconds: 300,
            })
            .unwrap(),
        ));
        let fixture = Fixture::new(vec![socket]);
        let (_sender, mut inputs) = session_inputs();

        let outcome = fixture.run(&NoStore, &mut inputs).await;
        assert!(matches!(outcome, SessionOutcome::Fatal { .. }));
    }

    // ---- the role is pinned ------------------------------------------

    /// The role-swap attack's second half: the relay Welcomed this side as
    /// the Ceiling, the attempt confirmed, and with the Bound screen up it
    /// sends a second Welcome naming the Floor. Following it would put one
    /// role on screen while the engine computes with the other; a relay that
    /// changes roles is not one to follow. The session ends fatally there,
    /// and nothing after the handshake leaves this side.
    #[tokio::test]
    async fn a_later_welcome_that_changes_the_role_is_fatal() {
        let socket = Rc::new(FakeSocket::new());
        socket.script(SocketEvent::Open);
        socket.script(welcome(SoundingState::Lobby, 1));
        socket.script(state(SoundingState::Running, 1));
        let fixture = Fixture::new(vec![Rc::clone(&socket)]);
        let peer = RelayPeer::on(&socket);
        let (sender, mut inputs) = session_inputs();
        let at_bound_entry = Cell::new(0);

        let feeder = async {
            until_screen(&fixture.screens, |s| {
                *s == Screen::Run(RunScreen::ConfirmEntry)
            })
            .await;
            sender.confirm_code("745 219");
            until_screen(&fixture.screens, |s| {
                matches!(s, Screen::Run(RunScreen::BoundEntry { .. }))
            })
            .await;
            at_bound_entry.set(socket.sent_bytes().len());
            // The same slot, the same attempt, the other role.
            socket.script(welcome_with(
                Party::Respondent,
                Role::Floor,
                SoundingState::Running,
                1,
            ));
            for _ in 0..50 {
                yield_now().await;
            }
            // A Bound pressed after the lie must not reach the engine.
            sender.submit_bound(60);
            for _ in 0..200 {
                yield_now().await;
            }
            socket.script(state(SoundingState::Expired, 1));
        };

        // A session that followed the lie starts the comparison and waits on
        // a peer that never answers: the real-time bound ends that, and the
        // frame count below says why.
        let ended = tokio::time::timeout(
            std::time::Duration::from_secs(10),
            join3(
                fixture.run(&NoStore, &mut inputs),
                peer_confirms(peer, "745 219", 1),
                feeder,
            ),
        )
        .await;
        assert!(at_bound_entry.get() > 0, "the handshake rode the relay");
        assert_eq!(
            socket.sent_bytes().len(),
            at_bound_entry.get(),
            "no frame after the handshake"
        );
        let (outcome, confirmed, ()) = ended.expect("the session ends instead of hanging");
        confirmed.expect("attempt 1's handshake succeeded");
        let SessionOutcome::Fatal { detail } = outcome else {
            panic!("a relay that changed the role must be fatal, got {outcome:?}");
        };
        assert!(detail.contains("role"), "{detail}");
        let kinds = fixture.kinds();
        assert!(!kinds.contains(&"computing"), "{kinds:?}");
        assert_eq!(kinds.last(), Some(&"error"), "{kinds:?}");
    }

    /// The pin holds across a reconnect: the first connection's Welcome
    /// named the Ceiling, the second names the Floor. Fatal before any
    /// frame on the new connection, and no gate shown for it.
    #[tokio::test]
    async fn a_reconnects_welcome_that_changes_the_role_is_fatal() {
        let first = Rc::new(FakeSocket::new());
        first.script(SocketEvent::Open);
        first.script(welcome(SoundingState::Lobby, 1));
        first.script(SocketEvent::Closed {
            code: 1006,
            reason: "relay restarted".into(),
        });
        let second = Rc::new(FakeSocket::new());
        second.script(SocketEvent::Open);
        second.script(welcome_with(
            Party::Respondent,
            Role::Floor,
            SoundingState::Lobby,
            1,
        ));
        second.script(state(SoundingState::Running, 1));
        let fixture = Fixture::new(vec![Rc::clone(&first), Rc::clone(&second)]);
        let (_sender, mut inputs) = session_inputs();

        let feeder = async {
            until_screen(&fixture.screens, |s| {
                *s == Screen::Run(RunScreen::ConfirmEntry) || *s == Screen::Error
            })
            .await;
            second.script(state(SoundingState::Expired, 1));
        };

        let (outcome, ()) = tokio::time::timeout(
            std::time::Duration::from_secs(20),
            futures_util::future::join(fixture.run(&NoStore, &mut inputs), feeder),
        )
        .await
        .expect("the session ends instead of hanging");
        let SessionOutcome::Fatal { detail } = outcome else {
            panic!("a relay that changed the role must be fatal, got {outcome:?}");
        };
        assert!(detail.contains("role"), "{detail}");
        assert!(second.sent_bytes().is_empty(), "no frame on the relay");
        assert!(
            !fixture.kinds().contains(&"confirm-entry"),
            "{:?}",
            fixture.kinds()
        );
    }

    /// The Initiator chose the Ceiling on the create form; a relay that
    /// Welcomes it as the Floor is lying about the one thing this side knows
    /// for itself. Fatal at that Welcome: no gate, no frame.
    #[tokio::test]
    async fn an_initiator_welcomed_with_a_role_it_did_not_choose_ends_fatally() {
        let socket = Rc::new(FakeSocket::new());
        socket.script(SocketEvent::Open);
        socket.script(welcome_with(
            Party::Initiator,
            Role::Floor,
            SoundingState::Lobby,
            1,
        ));
        socket.script(state(SoundingState::Running, 1));
        let fixture = Fixture::new(vec![Rc::clone(&socket)]).with_party(Party::Initiator);
        let (_sender, mut inputs) = session_inputs();

        let feeder = async {
            until_screen(&fixture.screens, |s| {
                *s == Screen::Run(RunScreen::ConfirmEntry) || *s == Screen::Error
            })
            .await;
            socket.script(state(SoundingState::Expired, 1));
        };

        let (outcome, ()) = tokio::time::timeout(
            std::time::Duration::from_secs(20),
            futures_util::future::join(fixture.run(&NoStore, &mut inputs), feeder),
        )
        .await
        .expect("the session ends instead of hanging");
        let SessionOutcome::Fatal { detail } = outcome else {
            panic!("a Welcome naming the role not chosen must be fatal, got {outcome:?}");
        };
        assert!(detail.contains("role"), "{detail}");
        assert!(socket.sent_bytes().is_empty(), "no frame on the relay");
        assert!(
            !fixture.kinds().contains(&"confirm-entry"),
            "{:?}",
            fixture.kinds()
        );
    }

    // ---- PARTIAL is final ------------------------------------------

    /// A Welcome into PARTIAL, then relayd's close: the session ends on the
    /// partial screen with the partial-without-result verdict, and never
    /// dials again — there is nothing left to run in this Sounding.
    #[tokio::test]
    async fn a_partial_sounding_ends_the_session_without_a_second_dial() {
        let socket = Rc::new(FakeSocket::new());
        socket.script(SocketEvent::Open);
        socket.script(welcome(SoundingState::Partial, 1));
        socket.script(SocketEvent::Closed {
            code: 1000,
            reason: "the Sounding settled".into(),
        });
        let fixture = Fixture::new(vec![socket]);
        let (_sender, mut inputs) = session_inputs();

        let outcome = fixture.run(&NoStore, &mut inputs).await;
        let SessionOutcome::Partial {
            deal_possible: None,
        } = outcome
        else {
            panic!("expected the partial-without-result verdict, got {outcome:?}");
        };
        assert_eq!(fixture.sockets.made.get(), 1, "no reconnect into PARTIAL");
        assert_eq!(fixture.kinds().last(), Some(&"partial"));
    }

    // ---- helpers needing a second handshake over one channel ---------

    /// A borrowed transport as a `Transport` — so one live end can carry
    /// two handshakes in sequence (the retry case: the transport and its
    /// envelope numbering survive, the handshake starts over: the
    /// mismatch retry's HandshakeRetry).
    struct ByRef<'a, T>(&'a T);

    impl<T: sounding_core::Transport> sounding_core::Transport for ByRef<'_, T> {
        type Error = T::Error;

        async fn send(&self, to: Party, frame: Vec<u8>) -> Result<(), T::Error> {
            self.0.send(to, frame).await
        }

        async fn recv(&self, from: Party) -> Result<Vec<u8>, T::Error> {
            self.0.recv(from).await
        }
    }

    async fn peer_confirms_reusing(
        peer: &RelayPeer,
        code: &str,
        attempt: u32,
    ) -> Result<(), String> {
        let code = Code::new(code).expect("a test code parses");
        let frames = Recorded::new(ByRef(peer), Party::Initiator);
        run_handshake(Party::Initiator, "snd_1", attempt, &code, &frames)
            .await
            .map(|_| ())
            .map_err(|e| format!("{e:?}"))
    }

    // ---- the release guard: no second comparison after a release -----

    /// The dishonest Initiator: an honest handshake, then the 2PC with its
    /// last frame withheld. Returns the bit it learned.
    async fn peer_withholds(
        peer: RelayPeer,
        code: &str,
        bound: u64,
        frames: usize,
        dropped: &Cell<bool>,
    ) -> Result<bool, String> {
        let code = Code::new(code).expect("a test code parses");
        let recorded = Recorded::new(peer, Party::Initiator);
        let keys = run_handshake(Party::Initiator, "snd_1", 1, &code, &recorded)
            .await
            .map_err(|e| format!("{e:?}"))?;
        let sealed = SealedTransport::new(&recorded, keys);
        let withholding = WithholdOne::new(&sealed, frames - 1, dropped);
        run_sounding(
            Party::Initiator,
            circuit_variant(Party::Initiator, Role::Floor),
            bound,
            &withholding,
        )
        .await
        .map_err(|e| format!("{e:?}"))
    }

    fn peer_left() -> SocketEvent {
        SocketEvent::Text(serde_json::to_string(&ServerMsg::PeerLeft).unwrap())
    }

    /// The attack this guard exists for: the Initiator learns the bit,
    /// withholds its last frame, leaves, and the relay starts attempt 2. The
    /// Respondent must not be asked for its number again: the session ends
    /// withheld, and the release is persisted for a reload.
    #[tokio::test]
    async fn a_respondent_that_released_refuses_the_next_attempt() {
        let frames = initiator_engine_frames(Role::Floor).await;
        let socket = Rc::new(FakeSocket::new());
        socket.script(SocketEvent::Open);
        socket.script(welcome(SoundingState::Lobby, 1));
        socket.script(state(SoundingState::Running, 1));
        let fixture = Fixture::new(vec![Rc::clone(&socket)]);
        let peer = RelayPeer::on(&socket);
        let (sender, mut inputs) = session_inputs();
        let store = MapStore::new();
        let dropped = Cell::new(false);

        let feeder = async {
            until_screen(&fixture.screens, |s| {
                *s == Screen::Run(RunScreen::ConfirmEntry)
            })
            .await;
            sender.confirm_code("745 219");
            until_screen(&fixture.screens, |s| {
                matches!(s, Screen::Run(RunScreen::BoundEntry { .. }))
            })
            .await;
            sender.submit_bound(60);
            while !dropped.get() {
                yield_now().await;
            }
            // The Initiator leaves and the relay returns to LOBBY on attempt 2.
            // The refusal comes at once, not when attempt 2 starts: the
            // Respondent is never left waiting in a lobby for a comparison
            // it will refuse.
            socket.script(peer_left());
            socket.script(state(SoundingState::Lobby, 2));
        };

        let (outcome, peer_bit, ()) = join3(
            fixture.run(&store, &mut inputs),
            peer_withholds(peer, "745 219", 40, frames, &dropped),
            feeder,
        )
        .await;

        assert_eq!(peer_bit, Ok(true), "the Initiator learned the bit");
        assert!(
            matches!(outcome, SessionOutcome::Withheld),
            "expected the refusal, got {outcome:?}"
        );
        let kinds = fixture.kinds();
        let computing = kinds
            .iter()
            .position(|k| *k == "computing")
            .expect("the first comparison ran");
        assert!(
            !kinds[computing..]
                .iter()
                .any(|k| matches!(*k, "confirm-entry" | "confirm-waiting" | "bound-entry")),
            "never asked again after the release: {kinds:?}"
        );
        assert_eq!(kinds.last(), Some(&"withheld"), "{kinds:?}");
        assert!(store.load_released("snd_1"), "persisted for a reload");
    }

    /// A reload after a release: the stored bit refuses the relay's next
    /// attempt before any gate is shown.
    #[tokio::test]
    async fn a_reload_after_a_release_still_refuses_the_next_attempt() {
        let socket = Rc::new(FakeSocket::new());
        socket.script(SocketEvent::Open);
        socket.script(welcome(SoundingState::Lobby, 2));
        socket.script(state(SoundingState::Running, 2));
        let fixture = Fixture::new(vec![Rc::clone(&socket)]);
        let (_sender, mut inputs) = session_inputs();
        let store = MapStore::new();
        store.save_released("snd_1");

        let outcome = fixture.run(&store, &mut inputs).await;

        assert!(
            matches!(outcome, SessionOutcome::Withheld),
            "expected the refusal, got {outcome:?}"
        );
        assert!(
            !fixture
                .kinds()
                .iter()
                .any(|k| matches!(*k, "confirm-entry" | "bound-entry")),
            "{:?}",
            fixture.kinds()
        );
        assert_eq!(fixture.kinds().last(), Some(&"withheld"));
    }

    // ---- what a failure after the release says -----------------------

    /// A pipe that garbles the frame at `at` (counted from this pipe's
    /// first send) and passes every other frame through.
    struct GarbleOne<'a, T> {
        inner: &'a T,
        sent: Cell<usize>,
        at: usize,
        garbled: &'a Cell<bool>,
    }

    impl<T: sounding_core::Transport> sounding_core::Transport for GarbleOne<'_, T> {
        type Error = T::Error;

        async fn send(&self, to: Party, frame: Vec<u8>) -> Result<(), T::Error> {
            let index = self.sent.replace(self.sent.get() + 1);
            if index == self.at {
                self.garbled.set(true);
                return self.inner.send(to, vec![0xff; frame.len()]).await;
            }
            self.inner.send(to, frame).await
        }

        async fn recv(&self, from: Party) -> Result<Vec<u8>, T::Error> {
            self.inner.recv(from).await
        }
    }

    /// The Initiator that sends garbage for its last frame, its `lambda`,
    /// after the Respondent has released. Returns the bit it learned.
    async fn peer_garbles_last(
        peer: RelayPeer,
        code: &str,
        bound: u64,
        frames: usize,
        garbled: &Cell<bool>,
    ) -> Result<bool, String> {
        let code = Code::new(code).expect("a test code parses");
        let recorded = Recorded::new(peer, Party::Initiator);
        let keys = run_handshake(Party::Initiator, "snd_1", 1, &code, &recorded)
            .await
            .map_err(|e| format!("{e:?}"))?;
        let sealed = SealedTransport::new(&recorded, keys);
        let garbling = GarbleOne {
            inner: &sealed,
            sent: Cell::new(0),
            at: frames - 1,
            garbled,
        };
        run_sounding(
            Party::Initiator,
            circuit_variant(Party::Initiator, Role::Floor),
            bound,
            &garbling,
        )
        .await
        .map_err(|e| format!("{e:?}"))
    }

    /// The Respondent released its shares, and the Initiator's `lambda`
    /// then broke the rules. The deviation screen would say "you got no
    /// answer" and stop there; the Initiator may hold the answer, so the
    /// screen says that (`docs/protocol.md` §7).
    #[tokio::test]
    async fn a_deviation_after_the_release_says_the_other_side_may_have_the_answer() {
        let frames = initiator_engine_frames(Role::Floor).await;
        let socket = Rc::new(FakeSocket::new());
        socket.script(SocketEvent::Open);
        socket.script(welcome(SoundingState::Lobby, 1));
        socket.script(state(SoundingState::Running, 1));
        let fixture = Fixture::new(vec![Rc::clone(&socket)]);
        let peer = RelayPeer::on(&socket);
        let (sender, mut inputs) = session_inputs();
        let store = MapStore::new();
        let garbled = Cell::new(false);

        let feeder = async {
            until_screen(&fixture.screens, |s| {
                *s == Screen::Run(RunScreen::ConfirmEntry)
            })
            .await;
            sender.confirm_code("745 219");
            until_screen(&fixture.screens, |s| {
                matches!(s, Screen::Run(RunScreen::BoundEntry { .. }))
            })
            .await;
            sender.submit_bound(60);
        };

        let (outcome, peer_bit, ()) = tokio::time::timeout(
            std::time::Duration::from_secs(60),
            join3(
                fixture.run(&store, &mut inputs),
                peer_garbles_last(peer, "745 219", 40, frames, &garbled),
                feeder,
            ),
        )
        .await
        .expect("the session ends");

        assert!(garbled.get(), "the last frame was garbled");
        assert_eq!(peer_bit, Ok(true), "the Initiator learned the bit");
        assert!(store.load_released("snd_1"), "this side released");
        assert!(
            matches!(outcome, SessionOutcome::Deviation { .. }),
            "expected the deviation verdict, got {outcome:?}"
        );
        let kinds = fixture.kinds();
        assert_eq!(kinds.last(), Some(&"ended-after-release"), "{kinds:?}");
        assert!(!kinds.contains(&"deviation"), "{kinds:?}");
    }

    /// The Respondent released its shares, the Initiator withheld its
    /// `lambda`, and the connection then died for good. The error screen
    /// would say only that the connection failed; the Initiator may hold the
    /// answer, so the screen says that.
    #[tokio::test]
    async fn a_fatal_end_after_the_release_says_the_other_side_may_have_the_answer() {
        let frames = initiator_engine_frames(Role::Floor).await;
        let socket = Rc::new(FakeSocket::new());
        socket.script(SocketEvent::Open);
        socket.script(welcome(SoundingState::Lobby, 1));
        socket.script(state(SoundingState::Running, 1));
        // One socket only: every reconnect fails, and the budget runs out.
        let fixture = Fixture::new(vec![Rc::clone(&socket)]);
        let peer = RelayPeer::on(&socket);
        let (sender, mut inputs) = session_inputs();
        let store = MapStore::new();
        let dropped = Cell::new(false);

        let feeder = async {
            until_screen(&fixture.screens, |s| {
                *s == Screen::Run(RunScreen::ConfirmEntry)
            })
            .await;
            sender.confirm_code("745 219");
            until_screen(&fixture.screens, |s| {
                matches!(s, Screen::Run(RunScreen::BoundEntry { .. }))
            })
            .await;
            sender.submit_bound(60);
            while !dropped.get() {
                yield_now().await;
            }
            socket.script(SocketEvent::Closed {
                code: 1006,
                reason: "gone".into(),
            });
        };

        let (outcome, peer_bit, ()) = tokio::time::timeout(
            std::time::Duration::from_secs(60),
            join3(
                fixture.run(&store, &mut inputs),
                peer_withholds(peer, "745 219", 40, frames, &dropped),
                feeder,
            ),
        )
        .await
        .expect("the session ends");

        assert_eq!(peer_bit, Ok(true), "the Initiator learned the bit");
        assert!(store.load_released("snd_1"), "this side released");
        assert!(
            matches!(outcome, SessionOutcome::Fatal { .. }),
            "expected the fatal verdict, got {outcome:?}"
        );
        let kinds = fixture.kinds();
        assert_eq!(kinds.last(), Some(&"ended-after-release"), "{kinds:?}");
        assert!(!kinds.contains(&"error"), "{kinds:?}");
    }

    /// An Initiator whose tab released (its `lambda` went) and then hears
    /// PARTIAL: the Respondent may have the answer, so the screen is the
    /// withheld one, never the partial one that says neither side has it.
    #[tokio::test]
    async fn an_initiator_that_released_is_never_told_neither_side_has_the_answer() {
        let socket = Rc::new(FakeSocket::new());
        socket.script(SocketEvent::Open);
        socket.script(welcome_as(Party::Initiator, SoundingState::Partial, 1));
        let fixture = Fixture::new(vec![socket]).with_party(Party::Initiator);
        let (_sender, mut inputs) = session_inputs();
        let store = MapStore::new();
        store.save_released("snd_1");

        let outcome = fixture.run(&store, &mut inputs).await;

        assert!(
            matches!(
                outcome,
                SessionOutcome::Partial {
                    deal_possible: None
                }
            ),
            "expected the partial verdict, got {outcome:?}"
        );
        let kinds = fixture.kinds();
        assert_eq!(kinds.last(), Some(&"withheld"), "{kinds:?}");
        assert!(!kinds.contains(&"partial"), "{kinds:?}");
    }
}
