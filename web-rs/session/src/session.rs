//! The session loop, in `play_side`'s shape — one session that binds the relay
//! slot, follows the relay's announcements, runs attempts as they are named,
//! and survives every disconnect the reconnect contract promises. Every rule
//! meets here: the lobby wait ends only on the explicit `State{RUNNING}`,
//! attempts are the relay's to name, a drop is retried by announcement on a
//! live channel and by the backoff schedule on a dead one, the re-confirm
//! after a spent attempt is silent by construction — the loop confirms the
//! next named attempt with the same code, never before `RUNNING` — and the
//! outcome is read off the books the announcements fed. Every attempt's frames
//! ride the relay channel itself ([`RelayTransport`]).

use std::cell::RefCell;
use std::future::Future;
use std::rc::Rc;

use futures_util::future::{Either, select};
use sounding_protocol::{Code, MAX_ATTEMPTS, Party, Role, Sas, ServerMsg, SoundingState};
use sounding_web_driver::clock::Clock;
use sounding_web_driver::socket::WsSocket;

use crate::attempt::RelayLink;
use crate::bookkeeping::Bookkeeping;
use crate::channel::RelayChannel;
use crate::reconnect::Reconnector;
use crate::transport::RelayTransport;
use sounding_web_run::ChannelError;
use sounding_web_run::attempt::{AttemptEnd, JoinedAttempt};
use sounding_web_run::lockout::Lockout;
use sounding_web_run::release::ReleaseGuard;

/// One side's inputs, `Side`'s twin: everything between "the human has a
/// token and a code" and the loop.
pub struct SessionParams {
    pub sounding_id: String,
    pub token: String,
    /// Which slot this token is expected to bind.
    pub party: Party,
    pub code: Code,
    pub bound: u64,
    /// How long the Sounding is worth waiting on, in the clock's milliseconds —
    /// the caller's bound (no hard-coded lobby timeout in the twin). Bounds
    /// everything up to the confirmation; deliberately not the 2PC.
    pub joinable_ms: f64,
}

/// How the session ended — the `Screen`'s headless twin: everything a
/// shell would render.
#[derive(Debug)]
pub enum SessionOutcome {
    /// Both parties acked one transcript: the bit, and the SAS to read
    /// aloud.
    Completed { deal_possible: bool, sas: Sas },
    /// The Sounding settled `PARTIAL`, which is final. `deal_possible` is
    /// `Some` iff this side ran the 2PC and holds the bit.
    Partial { deal_possible: Option<bool> },
    /// The codes did not match. What is owed is a human with the right
    /// words — or, hard-locked, nothing at all.
    Mismatch { hard_locked: bool },
    /// The counterparty deviated. Terminal, never retried.
    Deviation { detail: String },
    /// The Sounding stopped without this side's result — expired,
    /// abandoned, cancelled, or it was over before the 2PC could start.
    /// `state` is what the books last heard.
    Over {
        state: Option<SoundingState>,
        detail: String,
    },
    /// This side released its share of the result, and the relay then started
    /// another attempt instead of that one finishing: the other side may
    /// hold the result, and this client refuses a second comparison
    /// (`sounding_web_run::release`). Terminal.
    Withheld,
    /// This client failed: reconnect budget spent, a relay error frame,
    /// a party mismatch, our own bug.
    Fatal { detail: String },
}

/// What ended the wait for `RUNNING`.
enum Waited {
    Started { attempt: u32, role: Role },
    ChannelDead,
    Outcome(SessionOutcome),
}

/// Read announcements until the relay names a running attempt — the
/// native `await_running`, books-backed. Only the explicit
/// `State { RUNNING }` ends the wait; a `Welcome` whose own state says
/// `RUNNING` is bookkeeping, never a start signal. Stopped states end
/// the session instead, presence passes through, and a
/// party-mismatched `Welcome` is a hard error.
async fn await_running<S: WsSocket>(
    channel: &RelayChannel<S>,
    books: &RefCell<Bookkeeping>,
    expected: Party,
    role: &mut Option<Role>,
    reset_backoff: &dyn Fn(),
) -> Waited {
    loop {
        match channel.next_control().await {
            Ok(ServerMsg::Welcome {
                party,
                state,
                peer_present,
                role: welcomed,
                attempt,
                expires_in_seconds,
                ..
            }) => {
                if party != expected {
                    return Waited::Outcome(SessionOutcome::Fatal {
                        detail: format!(
                            "the relay bound this token to the {party:?} slot, not the {expected:?} slot"
                        ),
                    });
                }
                // The role is held for the whole Sounding, across
                // reconnects: a relay that names another one after the
                // first Welcome is not one to follow (`docs/protocol.md` §5).
                if let Some(held) = *role
                    && held != welcomed
                {
                    return Waited::Outcome(SessionOutcome::Fatal {
                        detail: format!(
                            "the relay named the {welcomed:?} role for this side, which holds the {held:?}"
                        ),
                    });
                }
                // One message rebuilds everything: the Role is taken from
                // here and nowhere else, the backoff budget is bought
                // back, and the state runs the same detection a State
                // message does.
                *role = Some(welcomed);
                reset_backoff();
                books
                    .borrow_mut()
                    .on_welcome(state, attempt, peer_present, expires_in_seconds);
                if let Some(outcome) = stopped_outcome(books) {
                    return Waited::Outcome(outcome);
                }
            }
            Ok(ServerMsg::State { state, attempt }) => {
                books.borrow_mut().on_state(state, attempt);
                if state == SoundingState::Running {
                    let Some(role) = *role else {
                        return Waited::Outcome(SessionOutcome::Fatal {
                            detail: "the relay started an attempt without ever sending a Welcome"
                                .into(),
                        });
                    };
                    return Waited::Started { attempt, role };
                }
                if let Some(outcome) = stopped_outcome(books) {
                    return Waited::Outcome(outcome);
                }
            }
            // The peer may come back; the relay decides when the attempt
            // starts and says so with State{RUNNING}.
            Ok(ServerMsg::PeerJoined) => books.borrow_mut().on_peer_joined(),
            Ok(ServerMsg::PeerLeft) => books.borrow_mut().on_peer_left(),
            Ok(ServerMsg::Error { code, message }) => {
                books.borrow_mut().record_fatal();
                return Waited::Outcome(SessionOutcome::Fatal {
                    detail: format!("relay rejected us: {code:?}: {message}"),
                });
            }
            Err(_) => return Waited::ChannelDead,
        }
    }
}

/// The outcome a stopped Sounding owes, read off the books — `None`
/// while the Sounding is still live for us.
fn stopped_outcome(books: &RefCell<Bookkeeping>) -> Option<SessionOutcome> {
    let books = books.borrow();
    if books.should_reconnect() {
        return None;
    }
    let state = books.state();
    Some(match state {
        Some(SoundingState::Partial) => SessionOutcome::Partial {
            // We never ran the 2PC (a with-result partial returns from the
            // attempt itself), so this side does not hold the bit.
            deal_possible: None,
        },
        _ => SessionOutcome::Over {
            state,
            detail: format!(
                "the Sounding reached {} before this side had its result",
                state.map_or_else(|| "nowhere".to_string(), |s| format!("{s:?}"))
            ),
        },
    })
}

/// Race a step against the session deadline. `None` means the deadline
/// won: the Sounding stopped being joinable.
async fn bounded<C: Clock, F: Future>(clock: &C, deadline: f64, step: F) -> Option<F::Output> {
    let remaining = deadline - clock.now_ms();
    if remaining <= 0.0 {
        return None;
    }
    let step = std::pin::pin!(step);
    let expiry = std::pin::pin!(clock.sleep_ms(remaining));
    match select(step, expiry).await {
        Either::Left((output, _)) => Some(output),
        Either::Right(((), _)) => None,
    }
}

fn out_of_time(books: &RefCell<Bookkeeping>) -> SessionOutcome {
    SessionOutcome::Over {
        state: books.borrow().state(),
        detail: "the Sounding stopped being joinable before the check words were confirmed".into(),
    }
}

/// Play one side of a Sounding to completion: bind, follow, confirm, run, ack —
/// and survive every disconnect and retry the product spec promises. The
/// lockout is the caller's (its persistence is a shell concern); everything
/// else this session owns. `observe_attempt` is told each attempt's number, the
/// relay's, as the attempt starts.
pub async fn play<S, F, C>(
    factory: F,
    clock: C,
    lockout: &Lockout,
    params: &SessionParams,
    observe_attempt: &dyn Fn(u32),
) -> SessionOutcome
where
    S: WsSocket,
    F: Fn() -> Result<S, ChannelError>,
    C: Clock + Clone,
{
    let books = Rc::new(RefCell::new(Bookkeeping::new()));
    let reconnector = Reconnector::new(factory, clock.clone());
    let deadline = clock.now_ms() + params.joinable_ms;
    let mut role: Option<Role> = None;
    // In memory only: this driver has no shell to persist through.
    let release = ReleaseGuard::new();
    let mut lost_once = false;

    // One iteration per connection (the same token re-authenticates a
    // slot whose connection died).
    loop {
        let connecting = async {
            if lost_once {
                reconnector.reconnect(&params.token).await
            } else {
                reconnector.connect(&params.token).await
            }
        };
        let channel = match bounded(&clock, deadline, connecting).await {
            Some(Ok(channel)) => Rc::new(channel),
            Some(Err(error)) => {
                // The budget spent is the honest give-up.
                books.borrow_mut().record_fatal();
                return SessionOutcome::Fatal {
                    detail: error.to_string(),
                };
            }
            None => return out_of_time(&books),
        };
        lost_once = true;

        // One iteration per attempt the relay names on this connection.
        loop {
            let reset_backoff = || reconnector.reset();
            let waiting = await_running(&channel, &books, params.party, &mut role, &reset_backoff);
            let started = match bounded(&clock, deadline, waiting).await {
                Some(Waited::Started { attempt, role }) => (attempt, role),
                Some(Waited::Outcome(outcome)) => return outcome,
                Some(Waited::ChannelDead) => {
                    if books.borrow().should_reconnect() {
                        break; // a fresh connection, same token
                    }
                    return stopped_outcome(&books).unwrap_or_else(|| out_of_time(&books));
                }
                None => return out_of_time(&books),
            };
            let (attempt, role) = started;

            // The attempt cap is a safety valve: the counter is the
            // server's, but a relay naming more attempts than the protocol
            // allows is not one to keep following. It reads the attempt
            // named, not how often one started (relayd may restart one).
            if attempt > MAX_ATTEMPTS {
                return SessionOutcome::Fatal {
                    detail: format!("the relay named more than {MAX_ATTEMPTS} attempts"),
                };
            }

            // The lockout gates every confirm, silent ones included
            // (a fresh attempt buys no budget back).
            if lockout.status().hard_locked {
                return SessionOutcome::Mismatch { hard_locked: true };
            }

            // So does the release guard: a client that has released never runs
            // another comparison in this Sounding.
            if release.released() {
                return SessionOutcome::Withheld;
            }

            observe_attempt(attempt);

            let joined = JoinedAttempt {
                link: RelayLink {
                    channel: Rc::clone(&channel),
                    books: Rc::clone(&books),
                    token: params.token.clone(),
                },
                sounding_id: params.sounding_id.clone(),
                party: params.party,
                role,
                attempt,
            };
            // Confirm is bounded by the deadline; the run deliberately is
            // not — a party that confirms a moment before the
            // deadline deserves its result, not a race with it.
            let confirmed = match bounded(
                &clock,
                deadline,
                joined.confirm(
                    &params.code,
                    RelayTransport::new(Rc::clone(&channel)),
                    lockout,
                ),
            )
            .await
            {
                Some(step) => step,
                None => return out_of_time(&books),
            };
            let ended = match confirmed {
                Ok(session) => match session.run(params.bound, &clock, &release).await {
                    Ok(outcome) => {
                        return SessionOutcome::Completed {
                            deal_possible: outcome.deal_possible,
                            sas: outcome.sas,
                        };
                    }
                    Err(ended) => ended,
                },
                Err(ended) => ended,
            };

            match ended {
                // The relay named a new attempt: the loop confirms it with
                // the same code, silently, never before RUNNING — the
                // silent re-confirm by construction.
                AttemptEnd::Superseded => continue,
                AttemptEnd::ChannelDead(_) => {
                    if books.borrow().should_reconnect() {
                        break; // reconnect with the same token
                    }
                    return stopped_outcome(&books).unwrap_or_else(|| out_of_time(&books));
                }
                AttemptEnd::SoundingOver => {
                    return stopped_outcome(&books).unwrap_or_else(|| out_of_time(&books));
                }
                AttemptEnd::Mismatch { hard_locked } => {
                    return SessionOutcome::Mismatch { hard_locked };
                }
                AttemptEnd::Deviation(detail) => {
                    books.borrow_mut().record_deviation();
                    return SessionOutcome::Deviation { detail };
                }
                AttemptEnd::OutOfDate => {
                    books.borrow_mut().record_fatal();
                    return SessionOutcome::Fatal {
                        detail: sounding_core::CoreError::CircuitMismatch.to_string(),
                    };
                }
                AttemptEnd::Fatal(detail) => {
                    books.borrow_mut().record_fatal();
                    return SessionOutcome::Fatal { detail };
                }
                AttemptEnd::PartialWithResult(deal_possible) => {
                    return SessionOutcome::Partial {
                        deal_possible: Some(deal_possible),
                    };
                }
                AttemptEnd::Withheld => return SessionOutcome::Withheld,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::collections::VecDeque;

    use sounding_protocol::Envelope;
    use sounding_web_driver::fakes::{FakeClock, FakeSocket};
    use sounding_web_driver::socket::SocketEvent;

    use super::*;

    fn welcome(party: Party, state: SoundingState, attempt: u32) -> SocketEvent {
        SocketEvent::Text(
            serde_json::to_string(&ServerMsg::Welcome {
                party,
                state,
                peer_present: true,
                role: Role::Ceiling,
                attempt,
                expires_in_seconds: 300,
            })
            .unwrap(),
        )
    }

    fn state(s: SoundingState, attempt: u32) -> SocketEvent {
        SocketEvent::Text(serde_json::to_string(&ServerMsg::State { state: s, attempt }).unwrap())
    }

    fn params() -> SessionParams {
        SessionParams {
            sounding_id: "snd_1".into(),
            token: "token-i".into(),
            party: Party::Initiator,
            code: Code::new("745 219").expect("parses"),
            bound: 60,
            joinable_ms: 60_000.0,
        }
    }

    /// A factory over pre-scripted sockets, one per connection.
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

    async fn play_scripted(
        sockets: &Sockets,
        clock: &Rc<FakeClock>,
        lockout: &Lockout,
        started: &RefCell<Vec<u32>>,
    ) -> SessionOutcome {
        play(
            sockets.factory(),
            Rc::clone(clock),
            lockout,
            &params(),
            &|attempt| started.borrow_mut().push(attempt),
        )
        .await
    }

    /// A Welcome whose own state says RUNNING starts nothing — no
    /// frame leaves until the explicit State{RUNNING} arrives.
    #[tokio::test]
    async fn a_welcome_alone_never_starts_the_attempt() {
        let socket = Rc::new(FakeSocket::new());
        socket.script(SocketEvent::Open);
        socket.script(welcome(Party::Initiator, SoundingState::Running, 1));
        // No explicit State{RUNNING}: the script runs dry and the session
        // deadline ends the wait.
        let sockets = Sockets::new(vec![Rc::clone(&socket)]);
        let clock = Rc::new(FakeClock::new());
        let started = RefCell::new(Vec::new());

        let outcome = play_scripted(&sockets, &clock, &Lockout::new(), &started).await;
        assert!(matches!(outcome, SessionOutcome::Over { .. }));
        assert!(
            socket.sent_bytes().is_empty(),
            "no engine frame before the explicit RUNNING"
        );
        assert!(started.borrow().is_empty(), "no attempt was ever started");
    }

    /// The silent re-confirm, by construction: the relay names
    /// attempt 1, this side confirms (one PAKE frame); the relay names
    /// attempt 2, this side confirms again with the same code and no
    /// outside help — and never before each RUNNING.
    #[tokio::test]
    async fn each_named_attempt_confirms_itself_silently() {
        let socket = Rc::new(FakeSocket::new());
        socket.script(SocketEvent::Open);
        socket.script(welcome(Party::Initiator, SoundingState::Lobby, 1));
        socket.script(state(SoundingState::Running, 1));
        // The peer never answers; the relay spends the attempt and names
        // attempt 2 (a mid-session drop on their side).
        socket.script(state(SoundingState::Lobby, 2));
        socket.script(state(SoundingState::Running, 2));
        // Then nothing: the deadline ends the session.
        let sockets = Sockets::new(vec![Rc::clone(&socket)]);
        let clock = Rc::new(FakeClock::new());
        let started = RefCell::new(Vec::new());

        let outcome = play_scripted(&sockets, &clock, &Lockout::new(), &started).await;
        assert!(matches!(outcome, SessionOutcome::Over { .. }));

        let sent = socket.sent_bytes();
        assert_eq!(sent.len(), 2, "one PAKE frame per named attempt");
        for frame in &sent {
            let envelope = Envelope::decode(frame).expect("decodes");
            assert_eq!(envelope.from, Party::Initiator);
        }
        assert_eq!(
            started.borrow().clone(),
            vec![1, 2],
            "each named attempt started afresh, numbered by the relay"
        );
    }

    /// A Welcome naming the other party is a hard error.
    #[tokio::test]
    async fn a_party_mismatched_welcome_is_fatal() {
        let socket = Rc::new(FakeSocket::new());
        socket.script(SocketEvent::Open);
        socket.script(welcome(Party::Respondent, SoundingState::Lobby, 1));
        let sockets = Sockets::new(vec![socket]);
        let clock = Rc::new(FakeClock::new());
        let started = RefCell::new(Vec::new());

        let outcome = play_scripted(&sockets, &clock, &Lockout::new(), &started).await;
        let SessionOutcome::Fatal { detail } = outcome else {
            panic!("a mismatched slot must be fatal, got {outcome:?}");
        };
        assert!(detail.contains("slot"), "{detail}");
    }

    /// The role is pinned at the first Welcome: a later one naming the
    /// other role — on the same connection or a reconnect — is fatal, and
    /// no frame leaves for the attempt it would have started.
    #[tokio::test]
    async fn a_welcome_that_changes_the_role_is_fatal() {
        let floor_welcome = |state, attempt| {
            SocketEvent::Text(
                serde_json::to_string(&ServerMsg::Welcome {
                    party: Party::Initiator,
                    state,
                    peer_present: true,
                    role: Role::Floor,
                    attempt,
                    expires_in_seconds: 300,
                })
                .unwrap(),
            )
        };

        // The same connection.
        let socket = Rc::new(FakeSocket::new());
        socket.script(SocketEvent::Open);
        socket.script(welcome(Party::Initiator, SoundingState::Lobby, 1));
        socket.script(floor_welcome(SoundingState::Lobby, 1));
        socket.script(state(SoundingState::Running, 1));
        let sockets = Sockets::new(vec![Rc::clone(&socket)]);
        let clock = Rc::new(FakeClock::new());
        let started = RefCell::new(Vec::new());
        let outcome = play_scripted(&sockets, &clock, &Lockout::new(), &started).await;
        let SessionOutcome::Fatal { detail } = outcome else {
            panic!("a relay that changed the role must be fatal, got {outcome:?}");
        };
        assert!(detail.contains("role"), "{detail}");
        assert!(socket.sent_bytes().is_empty(), "no frame on the relay");
        assert!(started.borrow().is_empty(), "no attempt was started");

        // A reconnect.
        let first = Rc::new(FakeSocket::new());
        first.script(SocketEvent::Open);
        first.script(welcome(Party::Initiator, SoundingState::Lobby, 1));
        first.script(SocketEvent::Closed {
            code: 1006,
            reason: "relay restarted".into(),
        });
        let second = Rc::new(FakeSocket::new());
        second.script(SocketEvent::Open);
        second.script(floor_welcome(SoundingState::Lobby, 1));
        second.script(state(SoundingState::Running, 1));
        let sockets = Sockets::new(vec![first, Rc::clone(&second)]);
        let clock = Rc::new(FakeClock::new());
        let started = RefCell::new(Vec::new());
        let outcome = play_scripted(&sockets, &clock, &Lockout::new(), &started).await;
        let SessionOutcome::Fatal { detail } = outcome else {
            panic!("a reconnect's Welcome that changed the role must be fatal, got {outcome:?}");
        };
        assert!(detail.contains("role"), "{detail}");
        assert!(second.sent_bytes().is_empty(), "no frame on the relay");
        assert!(started.borrow().is_empty(), "no attempt was started");
    }

    /// A Welcome into a stopped Sounding ends the session with
    /// that verdict — PARTIAL without the bit, EXPIRED as over.
    #[tokio::test]
    async fn a_welcome_into_a_stopped_sounding_is_the_verdict() {
        for (stopped, expect_partial) in [
            (SoundingState::Partial, true),
            (SoundingState::Expired, false),
        ] {
            let socket = Rc::new(FakeSocket::new());
            socket.script(SocketEvent::Open);
            socket.script(welcome(Party::Initiator, stopped, 1));
            let sockets = Sockets::new(vec![socket]);
            let clock = Rc::new(FakeClock::new());
            let started = RefCell::new(Vec::new());

            let outcome = play_scripted(&sockets, &clock, &Lockout::new(), &started).await;
            match outcome {
                SessionOutcome::Partial {
                    deal_possible: None,
                    ..
                } => assert!(expect_partial, "{stopped:?} is not partial"),
                SessionOutcome::Over { state, .. } => {
                    assert!(!expect_partial, "{stopped:?} should be partial");
                    assert_eq!(state, Some(stopped));
                }
                other => panic!("unexpected outcome {other:?} for {stopped:?}"),
            }
        }
    }

    /// The reconnect contract: a channel that dies mid-lobby
    /// gets a fresh connection with the same token after the schedule's
    /// delay, the next Welcome rebuilds everything, and the fresh
    /// connection's numbering starts at zero.
    #[tokio::test]
    async fn a_dead_channel_reconnects_and_the_next_welcome_rebuilds() {
        let first = Rc::new(FakeSocket::new());
        first.script(SocketEvent::Open);
        first.script(welcome(Party::Initiator, SoundingState::Lobby, 1));
        first.script(SocketEvent::Closed {
            code: 1006,
            reason: "relay restarted".into(),
        });
        let second = Rc::new(FakeSocket::new());
        second.script(SocketEvent::Open);
        // The relay restarts into RUNNING attempt 2 directly — the
        // new-attempt detection's second-signal case: LOBBY is never
        // announced.
        second.script(welcome(Party::Initiator, SoundingState::Running, 2));
        second.script(state(SoundingState::Running, 2));
        let sockets = Sockets::new(vec![Rc::clone(&first), Rc::clone(&second)]);
        let clock = Rc::new(FakeClock::new());
        let started = RefCell::new(Vec::new());

        let outcome = play_scripted(&sockets, &clock, &Lockout::new(), &started).await;
        assert!(matches!(outcome, SessionOutcome::Over { .. }));
        assert_eq!(sockets.made.get(), 2, "one reconnect, same token");
        assert!(
            clock.now_ms() >= 500.0,
            "the schedule's first delay was waited out"
        );
        assert_eq!(
            started.borrow().clone(),
            vec![2],
            "the reconnect's attempt is the relay's number, straight from the Welcome"
        );
        let sent = second.sent_bytes();
        assert_eq!(sent.len(), 1, "the new connection confirmed attempt 2");
        assert_eq!(
            Envelope::decode(&sent[0]).expect("decodes").seq,
            0,
            "a fresh connection numbers from zero"
        );
    }

    /// A hard-locked Sounding never confirms — the gate holds
    /// before any frame leaves, silent re-confirms included.
    #[tokio::test]
    async fn a_hard_lock_gates_every_confirm() {
        let socket = Rc::new(FakeSocket::new());
        socket.script(SocketEvent::Open);
        socket.script(welcome(Party::Initiator, SoundingState::Lobby, 1));
        socket.script(state(SoundingState::Running, 1));
        let sockets = Sockets::new(vec![Rc::clone(&socket)]);
        let clock = Rc::new(FakeClock::new());
        let started = RefCell::new(Vec::new());
        let lockout = Lockout::new();
        for _ in 0..sounding_protocol::PAKE_MAX_FAILURES_PER_SOUNDING {
            lockout.record_failure();
        }

        let outcome = play_scripted(&sockets, &clock, &lockout, &started).await;
        assert!(matches!(
            outcome,
            SessionOutcome::Mismatch { hard_locked: true }
        ));
        assert!(
            socket.sent_bytes().is_empty(),
            "no PAKE frame past the gate"
        );
    }

    /// A relay error frame is fatal for the session.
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
        let sockets = Sockets::new(vec![socket]);
        let clock = Rc::new(FakeClock::new());
        let started = RefCell::new(Vec::new());

        let outcome = play_scripted(&sockets, &clock, &Lockout::new(), &started).await;
        let SessionOutcome::Fatal { detail } = outcome else {
            panic!("a relay error must be fatal, got {outcome:?}");
        };
        assert!(detail.contains("InvalidToken"), "{detail}");
    }

    /// A session that heard a stopped state does not reconnect — the
    /// endless connect/close loop never starts. One socket,
    /// one dial, the verdict read off the books.
    #[tokio::test]
    async fn no_reconnect_into_a_stopped_sounding() {
        let socket = Rc::new(FakeSocket::new());
        socket.script(SocketEvent::Open);
        socket.script(welcome(Party::Initiator, SoundingState::Lobby, 1));
        socket.script(state(SoundingState::Expired, 1));
        let sockets = Sockets::new(vec![socket]);
        let clock = Rc::new(FakeClock::new());
        let started = RefCell::new(Vec::new());

        let outcome = play_scripted(&sockets, &clock, &Lockout::new(), &started).await;
        assert!(matches!(
            outcome,
            SessionOutcome::Over {
                state: Some(SoundingState::Expired),
                ..
            }
        ));
        assert_eq!(
            sockets.made.get(),
            1,
            "no second dial into a stopped Sounding"
        );
    }

    /// Through a whole attempt: a PARTIAL announced mid-confirm is
    /// recorded, not a kill; relayd's close is what ends the step, and
    /// the session then reads the books — partial, no bit, no
    /// second dial.
    #[tokio::test]
    async fn a_mid_attempt_partial_ends_via_the_close_not_the_announcement() {
        let socket = Rc::new(FakeSocket::new());
        socket.script(SocketEvent::Open);
        socket.script(welcome(Party::Initiator, SoundingState::Lobby, 1));
        socket.script(state(SoundingState::Running, 1));
        // The confirm parks (no peer frames); the relay announces PARTIAL
        // for the same attempt and closes — the announce_and_close shape.
        socket.script(state(SoundingState::Partial, 1));
        socket.script(SocketEvent::Closed {
            code: 1000,
            reason: "the Sounding settled".into(),
        });
        let sockets = Sockets::new(vec![Rc::clone(&socket)]);
        let clock = Rc::new(FakeClock::new());
        let started = RefCell::new(Vec::new());

        let outcome = play_scripted(&sockets, &clock, &Lockout::new(), &started).await;
        let SessionOutcome::Partial {
            deal_possible: None,
        } = outcome
        else {
            panic!(
                "a mid-attempt PARTIAL without a run is partial-without-result, got {outcome:?}"
            );
        };
        assert_eq!(
            sockets.made.get(),
            1,
            "no reconnect into a settled Sounding"
        );
        assert_eq!(
            socket.sent_bytes().len(),
            1,
            "the confirm's PAKE frame went out before the settle"
        );
    }

    /// The attempt cap's safety valve: a relay that names more attempts
    /// than the protocol allows is not one to keep following.
    #[tokio::test]
    async fn more_attempts_than_the_protocol_allows_is_fatal() {
        let socket = Rc::new(FakeSocket::new());
        socket.script(SocketEvent::Open);
        socket.script(welcome(Party::Initiator, SoundingState::Lobby, 1));
        for attempt in 1..=(MAX_ATTEMPTS + 1) {
            socket.script(state(SoundingState::Running, attempt));
            socket.script(state(SoundingState::Lobby, attempt + 1));
        }
        socket.script(state(SoundingState::Running, MAX_ATTEMPTS + 2));
        let sockets = Sockets::new(vec![socket]);
        let clock = Rc::new(FakeClock::new());
        let started = RefCell::new(Vec::new());

        let outcome = play_scripted(&sockets, &clock, &Lockout::new(), &started).await;
        let SessionOutcome::Fatal { detail } = outcome else {
            panic!("expected the attempt valve, got {outcome:?}");
        };
        assert!(detail.contains("more than"), "{detail}");
    }
}
