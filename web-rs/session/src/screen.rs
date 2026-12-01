//! The pure UI state machine: the screen decision table, in priority order,
//! first match wins. No I/O, no clock: the interactive driver
//! ([`crate::interactive`]) owns a [`ScreenState`] and recomputes on every
//! change; a shell only renders whatever [`Screen`] comes out.
//!
//! The run's half of the table — the screens that do not depend on the
//! pipe, and the flags they read — is `sounding-web-run`'s
//! [`RunScreen`] and [`RunFlags`], shared with any client that carries
//! the run over another pipe; this module composes them with the relay's
//! own screens in one priority order.
//!
//! `BoundEntry` carries the `Role`, because the driver learned it from the
//! relay. And `Result`'s SAS is an `Option`: `None` renders nothing.

use sounding_protocol::SoundingState;
pub use sounding_web_run::screen::{RunFlags, RunScreen};

/// Exactly one screen to render: the relay's own kinds here, the run's
/// under [`Screen::Run`].
#[derive(Debug, Clone, PartialEq)]
pub enum Screen {
    Connecting,
    /// The socket dropped after a prior successful Welcome; a backoff
    /// reconnect is in flight.
    Reconnecting,
    Lobby {
        peer_present: bool,
        expires_in_seconds: Option<u64>,
    },
    /// One of the run's screens: the two-step gate, the result, the
    /// mismatch, the lock, deviation, out of date.
    Run(RunScreen),
    /// The unacked party out of a PARTIAL Outcome, which is final.
    Partial,
    /// This side released its share of the result and the relay then started
    /// another attempt, or ended the Sounding `PARTIAL`: the other side may
    /// hold the result, and this client refuses a second comparison
    /// (`sounding_web_run::release`).
    Withheld,
    /// This side released its share of the result and the comparison then
    /// failed (a deviation, a fatal error): the other side may hold the
    /// result, which the deviation and error screens would not say.
    EndedAfterRelease,
    Expired,
    Abandoned,
    Cancelled,
    Error,
}

/// Everything the screen decision reads: the relay's fields here, the run's
/// in [`RunFlags`].
#[derive(Debug, Clone, PartialEq)]
pub struct ScreenState {
    /// Welcome received at least once for the current connection.
    pub connected: bool,
    /// A prior connection died and a backoff reconnect is running.
    pub reconnecting: bool,
    pub sounding_state: Option<SoundingState>,
    pub peer_present: bool,
    /// The run's flags. Their Role comes from the latest Welcome.
    pub run: RunFlags,
    /// A relay error frame or a spent reconnect budget.
    pub fatal_error: bool,
    /// Server-computed countdown from the last Welcome/SessionInfo.
    pub expires_in_seconds: Option<u64>,
    /// This client refused a second comparison after releasing. Sticky.
    pub withheld: bool,
    /// This side has released its share of the result in this Sounding
    /// (`sounding_web_run::release`): from then on the other side may hold
    /// the answer. Sticky.
    pub released: bool,
}

impl ScreenState {
    /// The initial state: nothing known, nothing done.
    pub fn new() -> ScreenState {
        ScreenState {
            connected: false,
            reconnecting: false,
            sounding_state: None,
            peer_present: false,
            run: RunFlags::default(),
            fatal_error: false,
            expires_in_seconds: None,
            withheld: false,
            released: false,
        }
    }
}

impl Default for ScreenState {
    fn default() -> ScreenState {
        ScreenState::new()
    }
}

/// The decision table, first match wins. The run's ranks (the hard lock,
/// deviation and the circuit check; the code mismatch and the result in
/// hand; the two-step gate) are [`RunFlags`]'s, each commented there.
pub fn compute_screen(state: &ScreenState) -> Screen {
    if let Some(run) = state.run.terminal() {
        // After this side released, a deviation or a failed circuit check
        // no longer means nobody has the answer: the other side may hold
        // it, and that is what the screen must say (`docs/protocol.md` §7).
        if state.released && run != RunScreen::CodeLocked {
            return Screen::EndedAfterRelease;
        }
        return Screen::Run(run);
    }
    if state.withheld {
        // The refusal outranks whatever the relay says next (it will say
        // LOBBY or RUNNING, which is the attempt this client refused).
        return Screen::Withheld;
    }
    if state.fatal_error {
        // A fatal error before the peer acked still ends the session
        // honestly — outranks an in-flight local result. After a release,
        // honestly means saying the other side may hold the answer.
        if state.released {
            return Screen::EndedAfterRelease;
        }
        return Screen::Error;
    }
    if let Some(run) = state.run.outcome() {
        return Screen::Run(run);
    }
    match state.sounding_state {
        // One screen per stopped state. PARTIAL after this side released is
        // the withheld screen: the other side may hold the answer.
        Some(SoundingState::Partial) if state.released => return Screen::Withheld,
        Some(SoundingState::Partial) => return Screen::Partial,
        Some(SoundingState::Expired) => return Screen::Expired,
        Some(SoundingState::Abandoned) => return Screen::Abandoned,
        Some(SoundingState::Cancelled) => return Screen::Cancelled,
        _ => {}
    }
    if state.reconnecting {
        // Below the outcomes — a stopped Sounding's screen wins
        // over the reconnect spinner.
        return Screen::Reconnecting;
    }
    if !state.connected {
        // Before the first Welcome.
        return Screen::Connecting;
    }
    if state.sounding_state == Some(SoundingState::Running) {
        // The two-step gate. A missing Role is unreachable in practice —
        // it comes from the Welcome that RUNNING requires; this table's
        // honest answer to it is the we-don't-know-enough screen.
        return state.run.gate().map_or(Screen::Connecting, Screen::Run);
    }
    if state.sounding_state == Some(SoundingState::Completed) {
        // The result hasn't resolved locally yet; keep "computing"
        // rather than fall back to the lobby.
        return Screen::Run(RunScreen::Computing);
    }
    // The waiting room — LOBBY, READY, or nothing announced yet.
    Screen::Lobby {
        peer_present: state.peer_present,
        expires_in_seconds: state.expires_in_seconds,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sounding_protocol::{Role, Sas};

    fn base() -> ScreenState {
        ScreenState::new()
    }

    /// A state deep in the happy path, for the priority tests to override:
    /// connected, RUNNING, confirmed, submitted.
    fn mid_run() -> ScreenState {
        ScreenState {
            connected: true,
            sounding_state: Some(SoundingState::Running),
            run: RunFlags {
                role: Some(Role::Ceiling),
                confirmed: true,
                bound_submitted: true,
                ..RunFlags::default()
            },
            ..base()
        }
    }

    /// `mid_run` with its run flags changed by `f`.
    fn mid_run_with(f: impl FnOnce(&mut RunFlags)) -> ScreenState {
        let mut state = mid_run();
        f(&mut state.run);
        state
    }

    /// Before anything is known, the screen is connecting.
    #[test]
    fn the_initial_state_is_connecting() {
        assert_eq!(compute_screen(&base()), Screen::Connecting);
    }

    /// The hard lock outranks everything else at once.
    #[test]
    fn hard_lock_outranks_everything() {
        let state = ScreenState {
            fatal_error: true,
            ..mid_run_with(|run| {
                run.hard_locked = true;
                run.deviation = true;
                run.code_mismatch = true;
                run.result = Some(true);
            })
        };
        assert_eq!(compute_screen(&state), Screen::Run(RunScreen::CodeLocked));
    }

    /// A circuit mismatch is its own screen and outranks the fatal error a
    /// closing socket raises after it; deviation still outranks it.
    #[test]
    fn out_of_date_outranks_fatal_but_not_deviation() {
        let mut state = ScreenState {
            fatal_error: true,
            ..mid_run_with(|run| run.out_of_date = true)
        };
        assert_eq!(compute_screen(&state), Screen::Run(RunScreen::OutOfDate));
        state.run.deviation = true;
        assert_eq!(compute_screen(&state), Screen::Run(RunScreen::Deviation));
    }

    /// Deviation outranks the fatal error, the mismatch, and a
    /// result in hand — a socket dying after the report must not
    /// overwrite the one specific thing we know.
    #[test]
    fn deviation_outranks_fatal_and_result() {
        let state = ScreenState {
            fatal_error: true,
            ..mid_run_with(|run| {
                run.deviation = true;
                run.code_mismatch = true;
                run.result = Some(true);
            })
        };
        assert_eq!(compute_screen(&state), Screen::Run(RunScreen::Deviation));
    }

    /// A fatal error outranks an in-flight local result.
    #[test]
    fn fatal_error_outranks_a_result_in_hand() {
        let state = ScreenState {
            fatal_error: true,
            ..mid_run_with(|run| run.result = Some(true))
        };
        assert_eq!(compute_screen(&state), Screen::Error);
    }

    /// The mismatch outranks the result and every state screen, and
    /// retry is offered whenever the lock has not fallen.
    #[test]
    fn code_mismatch_offers_retry_until_the_lock() {
        let state = mid_run_with(|run| {
            run.code_mismatch = true;
            run.result = Some(false);
        });
        assert_eq!(
            compute_screen(&state),
            Screen::Run(RunScreen::CodeMismatch { can_retry: true })
        );
    }

    /// A result in hand wins over PARTIAL — the acked side of a
    /// PARTIAL Outcome already has its answer (with or without the SAS).
    #[test]
    fn a_result_in_hand_wins_over_partial() {
        let state = ScreenState {
            sounding_state: Some(SoundingState::Partial),
            ..mid_run_with(|run| {
                run.result = Some(true);
                run.result_sas = None;
            })
        };
        assert_eq!(
            compute_screen(&state),
            Screen::Run(RunScreen::Result {
                deal_possible: true,
                sas: None
            })
        );
    }

    /// PARTIAL without a result is the partial screen.
    #[test]
    fn partial_without_a_result_is_the_partial_screen() {
        let state = ScreenState {
            connected: true,
            sounding_state: Some(SoundingState::Partial),
            ..base()
        };
        assert_eq!(compute_screen(&state), Screen::Partial);
    }

    /// After this side released, a failure is not "no answer": the other
    /// side may hold it. Deviation, the circuit check and a fatal error all
    /// say so instead of their own words; the hard lock still outranks.
    #[test]
    fn after_the_release_a_failure_says_the_other_side_may_have_the_answer() {
        for (what, state) in [
            ("deviation", mid_run_with(|run| run.deviation = true)),
            ("out of date", mid_run_with(|run| run.out_of_date = true)),
            (
                "fatal",
                ScreenState {
                    fatal_error: true,
                    ..mid_run()
                },
            ),
            (
                "deviation and fatal",
                ScreenState {
                    fatal_error: true,
                    ..mid_run_with(|run| run.deviation = true)
                },
            ),
        ] {
            let released = ScreenState {
                released: true,
                ..state
            };
            assert_eq!(
                compute_screen(&released),
                Screen::EndedAfterRelease,
                "{what}"
            );
        }
        let locked = ScreenState {
            released: true,
            ..mid_run_with(|run| run.hard_locked = true)
        };
        assert_eq!(compute_screen(&locked), Screen::Run(RunScreen::CodeLocked));
    }

    /// PARTIAL after this side released is the withheld screen, not the
    /// partial one: the Initiator's partial words say neither side has the
    /// answer, which its release has made untrue.
    #[test]
    fn partial_after_the_release_is_withheld() {
        let state = ScreenState {
            connected: true,
            sounding_state: Some(SoundingState::Partial),
            released: true,
            ..base()
        };
        assert_eq!(compute_screen(&state), Screen::Withheld);
        // A result in hand still wins: that side has its answer.
        let with_result = ScreenState {
            run: RunFlags {
                result: Some(true),
                ..RunFlags::default()
            },
            ..state
        };
        assert_eq!(
            compute_screen(&with_result),
            Screen::Run(RunScreen::Result {
                deal_possible: true,
                sas: None
            })
        );
    }

    /// One screen per stopped state, and each outranks the reconnect
    /// spinner.
    #[test]
    fn stopped_states_have_their_own_screens_over_the_spinner() {
        for (sounding_state, screen) in [
            (SoundingState::Expired, Screen::Expired),
            (SoundingState::Abandoned, Screen::Abandoned),
            (SoundingState::Cancelled, Screen::Cancelled),
        ] {
            let state = ScreenState {
                sounding_state: Some(sounding_state),
                reconnecting: true,
                ..base()
            };
            assert_eq!(compute_screen(&state), screen, "{sounding_state:?}");
        }
    }

    /// Reconnecting names the dropped connection; a first
    /// connect that has not welcomed yet is connecting.
    #[test]
    fn reconnecting_wins_over_connecting() {
        let state = ScreenState {
            reconnecting: true,
            connected: false,
            sounding_state: Some(SoundingState::Running),
            ..base()
        };
        assert_eq!(compute_screen(&state), Screen::Reconnecting);
    }

    /// The two-step gate, all four cells — entry, waiting, bound,
    /// computing.
    #[test]
    fn running_walks_the_two_step_gate() {
        let running = ScreenState {
            connected: true,
            sounding_state: Some(SoundingState::Running),
            run: RunFlags {
                role: Some(Role::Floor),
                ..RunFlags::default()
            },
            ..base()
        };
        let with = |f: fn(&mut RunFlags)| {
            let mut state = running.clone();
            f(&mut state.run);
            compute_screen(&state)
        };
        assert_eq!(
            compute_screen(&running),
            Screen::Run(RunScreen::ConfirmEntry)
        );
        assert_eq!(
            with(|run| run.confirming = true),
            Screen::Run(RunScreen::ConfirmWaiting)
        );
        assert_eq!(
            with(|run| run.confirmed = true),
            Screen::Run(RunScreen::BoundEntry {
                role: Role::Floor,
                retried: false
            })
        );
        assert_eq!(
            with(|run| {
                run.confirmed = true;
                run.bound_submitted = true;
            }),
            Screen::Run(RunScreen::Computing)
        );
    }

    /// COMPLETED with no local result keeps showing computing
    /// rather than falling back to the lobby.
    #[test]
    fn completed_without_a_local_result_keeps_computing() {
        let state = ScreenState {
            connected: true,
            sounding_state: Some(SoundingState::Completed),
            ..base()
        };
        assert_eq!(compute_screen(&state), Screen::Run(RunScreen::Computing));
    }

    /// The lobby carries presence and the countdown anchor.
    #[test]
    fn the_lobby_carries_presence_and_expiry() {
        let state = ScreenState {
            connected: true,
            sounding_state: Some(SoundingState::Lobby),
            peer_present: true,
            expires_in_seconds: Some(240),
            ..base()
        };
        assert_eq!(
            compute_screen(&state),
            Screen::Lobby {
                peer_present: true,
                expires_in_seconds: Some(240)
            }
        );
    }

    /// The lobby's reach: READY (and a connected state with nothing
    /// announced) also land in the lobby — the fallback arm.
    #[test]
    fn ready_falls_back_to_the_lobby() {
        let state = ScreenState {
            connected: true,
            sounding_state: Some(SoundingState::Ready),
            ..base()
        };
        assert!(matches!(compute_screen(&state), Screen::Lobby { .. }));
    }

    /// The bound entry's totalized guard: RUNNING+confirmed with no Role
    /// known (a state the wire cannot produce) renders the
    /// we-don't-know-enough screen rather than inventing a Role.
    #[test]
    fn bound_entry_without_a_role_does_not_invent_one() {
        let state = ScreenState {
            connected: true,
            sounding_state: Some(SoundingState::Running),
            run: RunFlags {
                role: None,
                confirmed: true,
                ..RunFlags::default()
            },
            ..base()
        };
        assert_eq!(compute_screen(&state), Screen::Connecting);
    }

    /// The result screen carries the SAS when it is in hand.
    #[test]
    fn the_result_carries_the_sas_when_in_hand() {
        let sas = Sas::for_result(&sounding_protocol::TranscriptHash::from_bytes([7u8; 32]));
        let state = mid_run_with(|run| {
            run.result = Some(false);
            run.result_sas = Some(sas);
        });
        assert_eq!(
            compute_screen(&state),
            Screen::Run(RunScreen::Result {
                deal_possible: false,
                sas: Some(sas)
            })
        );
    }
}
