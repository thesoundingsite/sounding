//! The accounting checkout's step machine: the [`Step`] kinds and their
//! transitions as a pure decision table. Same posture as [`crate::stage`]: no
//! I/O, no storage, no framework. The entry-action steps (`verifying`,
//! `loading-account`, `authorizing` — the only three that act on entry rather
//! than waiting on the user) get their async outcomes delivered as
//! [`StepEvent`] values by the wasm wiring; the machine only routes them and
//! orders up effects as [`StepEffects`].
//!
//! A stale outcome — one arriving after the step already moved — is
//! ignored by construction (the event keys on the current step): the
//! stale-outcome guard. Likewise an event no control on the current
//! step could emit.
//!
//! [`VERIFY_HASH_PREFIX`] is the shared verify-hash literal: the boot rule
//! tests presence only via [`hash_has_verify_prefix`], while
//! [`verify_token_from_hash`] is the parse half of the verify-hash consume
//! — the sole reader; the URL scrub (`replaceState`) stays in
//! the wiring. The storage twin shares the literal from here.

/// Prefix for the magic-link token that rides `location.hash`.
/// Load-bearing server-side: accountingd mints magic links against this
/// shape.
pub const VERIFY_HASH_PREFIX: &str = "#verify=";

/// The boot rule's check: presence only — an empty remainder still counts,
/// even though
/// [`verify_token_from_hash`] then yields no token.
pub fn hash_has_verify_prefix(hash: &str) -> bool {
    hash.starts_with(VERIFY_HASH_PREFIX)
}

/// The parse half of the verify-hash consume: the token after the prefix,
/// with an empty remainder counting as no token.
pub fn verify_token_from_hash(hash: &str) -> Option<&str> {
    hash.strip_prefix(VERIFY_HASH_PREFIX)
        .filter(|token| !token.is_empty())
}

/// Which line the non-retryable/retryable authorize error shows — the
/// machine carries the key and the screen resolves it (`errorWrongState` /
/// `errorSettleUnavailable` / `errorAuthorize`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthorizeErrorMessage {
    WrongState,
    SettleUnavailable,
    Other,
}

/// The ten `Step` kinds. `verify-error` carries no message: only one arm
/// produces it and it always shows `errorVerify`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Verifying {
        token: String,
    },
    LoadingAccount,
    Confirm {
        email: Option<String>,
        credits: i64,
    },
    Authorizing,
    Email,
    CheckEmail,
    OutOfCredits,
    VerifyError,
    AccountError,
    AuthorizeError {
        message: AuthorizeErrorMessage,
        retryable: bool,
    },
}

/// The closed error vocabulary the authorize step's arms switch on;
/// `Other` is the default arm and the throw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthorizeErrorCode {
    InvalidToken,
    InsufficientCredits,
    WrongState,
    SettleUnavailable,
    Other,
}

/// What a transition asks the wiring to do besides rendering the next
/// step. Sign-out's own logout + token clear run in the shared sign-out
/// wiring that *delivers* [`StepEvent::SignedOut`]; these are the
/// machine-ordered ones.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StepEffects {
    /// Store the fresh session token (the verify success).
    pub set_session_token: Option<String>,
    /// Drop the dead session (the account load's, authorize's and the
    /// out-of-credits screen's `invalid_token`).
    pub clear_session_token: bool,
    /// The Sounding is authorized: the pending record has served.
    pub clear_pending_checkout: bool,
}

/// Where a transition lands: the next step, or the component's one exit
/// up (`on_succeeded` fires only from the authorize success, and
/// `code`/`spoken_mode` never ride through it — the checkout *stage*
/// already carries them).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepOutcome {
    Next(Step),
    Succeeded,
}

/// Every way the step moves: the user controls and the entry-action
/// outcomes the wiring delivers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepEvent {
    /// The entry action found no stored session token
    /// (`loading-account`/`authorizing`).
    NoStoredToken,
    /// `verify` succeeded: the confirmation populates from the verify
    /// response itself — the link click proved the address, it is not
    /// the spend click.
    VerifyOk {
        session_token: String,
        email: Option<String>,
        credits: i64,
    },
    /// `verify` non-success or throw.
    VerifyFailed,
    /// `me` succeeded (the account load routes on it; the out-of-credits
    /// screen only reads it).
    MeOk { email: String, credits: i64 },
    /// `me` answered `invalid_token`.
    MeInvalidToken,
    /// `me` failed any other way, throw included (the out-of-credits
    /// screen swallows it).
    MeFailed,
    /// `authorize_sounding` succeeded.
    AuthorizeOk,
    /// `authorize_sounding` failed, arm by arm.
    AuthorizeFailed(AuthorizeErrorCode),
    /// The confirmation's one spend button.
    ConfirmSpend,
    /// The verify-error's one control, "Request a new link".
    RequestNewLink,
    /// The shared retry control: the account-error's and the
    /// retryable authorize-error's.
    Retry,
    /// `request_link` succeeded; failures stay inline in the email form
    /// and never move the step.
    EmailSent,
    /// Sign-out completed in the shared wiring.
    SignedOut,
    /// An invite redeem succeeded on the out-of-credits screen: re-route
    /// on the fresh balance.
    RedeemSucceeded,
}

/// The initial step: a verify token — already consumed from the
/// hash by the wiring — wins outright; else a stored session token
/// loads the account; else the email form.
pub fn initial_step(verify_token: Option<String>, has_session_token: bool) -> Step {
    match verify_token {
        Some(token) => Step::Verifying { token },
        None if has_session_token => Step::LoadingAccount,
        None => Step::Email,
    }
}

/// The balance-routing rule: `credits > 0` is the *only* door to
/// `confirm` — the confirmation is the only spend click in the product, and
/// zero credits short-circuits before anything could be spent.
pub fn step_for_balance(email: Option<String>, credits: i64) -> Step {
    if credits > 0 {
        Step::Confirm { email, credits }
    } else {
        Step::OutOfCredits
    }
}

/// The transition function: one event against the current step.
pub fn apply(step: &Step, event: StepEvent) -> (StepOutcome, StepEffects) {
    let stay = |step: &Step| (StepOutcome::Next(step.clone()), StepEffects::default());
    let to = |step: Step| (StepOutcome::Next(step), StepEffects::default());
    let email_with_dead_session = || {
        (
            StepOutcome::Next(Step::Email),
            StepEffects {
                clear_session_token: true,
                ..StepEffects::default()
            },
        )
    };
    match step {
        Step::Verifying { .. } => match event {
            // The session stores, then the balance rule routes on the verify
            // response's own balance.
            StepEvent::VerifyOk {
                session_token,
                email,
                credits,
            } => (
                StepOutcome::Next(step_for_balance(email, credits)),
                StepEffects {
                    set_session_token: Some(session_token),
                    ..StepEffects::default()
                },
            ),
            StepEvent::VerifyFailed => to(Step::VerifyError),
            _ => stay(step),
        },
        Step::VerifyError => match event {
            // The one control.
            StepEvent::RequestNewLink => to(Step::Email),
            _ => stay(step),
        },
        Step::LoadingAccount => match event {
            // The account load, arm by arm.
            StepEvent::NoStoredToken => to(Step::Email),
            StepEvent::MeOk { email, credits } => (
                StepOutcome::Next(step_for_balance(Some(email), credits)),
                StepEffects::default(),
            ),
            StepEvent::MeInvalidToken => email_with_dead_session(),
            StepEvent::MeFailed => to(Step::AccountError),
            _ => stay(step),
        },
        Step::AccountError => match event {
            // The retry control.
            StepEvent::Retry => to(Step::LoadingAccount),
            _ => stay(step),
        },
        Step::Confirm { .. } => match event {
            // The one spend click in the product.
            StepEvent::ConfirmSpend => to(Step::Authorizing),
            // Sign-out.
            StepEvent::SignedOut => to(Step::Email),
            _ => stay(step),
        },
        Step::Authorizing => match event {
            StepEvent::NoStoredToken => to(Step::Email),
            // The record has served; the one exit up.
            StepEvent::AuthorizeOk => (
                StepOutcome::Succeeded,
                StepEffects {
                    clear_pending_checkout: true,
                    ..StepEffects::default()
                },
            ),
            // The authorize error arms, exhaustively.
            StepEvent::AuthorizeFailed(code) => match code {
                AuthorizeErrorCode::InvalidToken => email_with_dead_session(),
                AuthorizeErrorCode::InsufficientCredits => to(Step::OutOfCredits),
                // relayd refused definitively; the spend already
                // reversed.
                AuthorizeErrorCode::WrongState => to(Step::AuthorizeError {
                    message: AuthorizeErrorMessage::WrongState,
                    retryable: false,
                }),
                // The one retryable code: the spend stands, the same
                // authorize call is safe.
                AuthorizeErrorCode::SettleUnavailable => to(Step::AuthorizeError {
                    message: AuthorizeErrorMessage::SettleUnavailable,
                    retryable: true,
                }),
                AuthorizeErrorCode::Other => to(Step::AuthorizeError {
                    message: AuthorizeErrorMessage::Other,
                    retryable: false,
                }),
            },
            _ => stay(step),
        },
        Step::AuthorizeError { retryable, .. } => match event {
            // The retry control renders only on the retryable
            // error; the non-retryable one has nothing to press.
            StepEvent::Retry if *retryable => to(Step::Authorizing),
            _ => stay(step),
        },
        Step::Email => match event {
            // Failures stay inline; only success moves the step.
            StepEvent::EmailSent => to(Step::CheckEmail),
            _ => stay(step),
        },
        // Title + hint and nothing else — the magic-link
        // navigation is the only way forward.
        Step::CheckEmail => stay(step),
        Step::OutOfCredits => match event {
            // A dead session falls back to email entry exactly as
            // authorize's invalid_token does.
            StepEvent::MeInvalidToken => email_with_dead_session(),
            // Re-route on the fresh balance.
            StepEvent::RedeemSucceeded => to(Step::LoadingAccount),
            // Sign-out.
            StepEvent::SignedOut => to(Step::Email),
            // Success populates the identity line, a throw costs
            // only it — neither moves the step.
            _ => stay(step),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn no_effects() -> StepEffects {
        StepEffects::default()
    }

    fn next(step: Step) -> StepOutcome {
        StepOutcome::Next(step)
    }

    fn stays(step: &Step, event: StepEvent) {
        assert_eq!(apply(step, event), (next(step.clone()), no_effects()));
    }

    /// A verify token wins outright, even over a stored session;
    /// else the stored session loads the account; else the email form.
    #[test]
    fn the_initial_step_prefers_the_verify_token() {
        assert_eq!(
            initial_step(Some("tok".into()), true),
            Step::Verifying {
                token: "tok".into()
            }
        );
        assert_eq!(
            initial_step(Some("tok".into()), false),
            Step::Verifying {
                token: "tok".into()
            }
        );
        assert_eq!(initial_step(None, true), Step::LoadingAccount);
        assert_eq!(initial_step(None, false), Step::Email);
    }

    /// The parse half of the verify-hash consume — the token after the
    /// prefix, an empty remainder counting as no token.
    #[test]
    fn the_hash_parse_yields_the_token_or_nothing() {
        assert_eq!(verify_token_from_hash("#verify=abc123"), Some("abc123"));
        assert_eq!(verify_token_from_hash("#verify="), None);
        assert_eq!(verify_token_from_hash("#other=abc"), None);
        assert_eq!(verify_token_from_hash(""), None);
    }

    /// The boot rule's check is presence-only — `#verify=`
    /// with an empty remainder still boots to checkout, where the parse
    /// then yields no token and the stored session (or the email form)
    /// takes over.
    #[test]
    fn the_boot_check_is_presence_only() {
        assert!(hash_has_verify_prefix("#verify=abc123"));
        assert!(hash_has_verify_prefix("#verify="));
        assert!(!hash_has_verify_prefix("#verify"));
        assert!(!hash_has_verify_prefix(""));
    }

    /// `credits > 0` is the only door to confirm.
    #[test]
    fn the_balance_routes_positive_credits_to_confirm() {
        assert_eq!(
            step_for_balance(Some("a@example.test".into()), 1),
            Step::Confirm {
                email: Some("a@example.test".into()),
                credits: 1,
            }
        );
        assert_eq!(
            step_for_balance(Some("a@example.test".into()), 0),
            Step::OutOfCredits
        );
        // The door does not swing open for a negative balance either.
        assert_eq!(step_for_balance(None, -1), Step::OutOfCredits);
    }

    /// Verify success stores the session and routes on the verify
    /// response's own balance; failure is the verify-error, whose one
    /// control requests a new link.
    #[test]
    fn verifying_routes_on_the_verify_response() {
        let verifying = Step::Verifying {
            token: "tok".into(),
        };
        let ok = |credits| StepEvent::VerifyOk {
            session_token: "sess".into(),
            email: Some("a@example.test".into()),
            credits,
        };
        assert_eq!(
            apply(&verifying, ok(2)),
            (
                next(Step::Confirm {
                    email: Some("a@example.test".into()),
                    credits: 2,
                }),
                StepEffects {
                    set_session_token: Some("sess".into()),
                    ..StepEffects::default()
                }
            )
        );
        // The balance rule gates here too: a verified account at zero
        // credits never sees the confirmation.
        let (outcome, effects) = apply(&verifying, ok(0));
        assert_eq!(outcome, next(Step::OutOfCredits));
        assert_eq!(effects.set_session_token, Some("sess".into()));
        assert_eq!(
            apply(&verifying, StepEvent::VerifyFailed),
            (next(Step::VerifyError), no_effects())
        );
        assert_eq!(
            apply(&Step::VerifyError, StepEvent::RequestNewLink),
            (next(Step::Email), no_effects())
        );
    }

    /// Loading-account falls back to the email form without a
    /// token, routes on the balance, drops a dead session, and offers a
    /// retry out of the account-error.
    #[test]
    fn loading_account_covers_every_me_arm() {
        let loading = Step::LoadingAccount;
        assert_eq!(
            apply(&loading, StepEvent::NoStoredToken),
            (next(Step::Email), no_effects())
        );
        assert_eq!(
            apply(
                &loading,
                StepEvent::MeOk {
                    email: "a@example.test".into(),
                    credits: 3,
                }
            ),
            (
                next(Step::Confirm {
                    email: Some("a@example.test".into()),
                    credits: 3,
                }),
                no_effects()
            )
        );
        assert_eq!(
            apply(&loading, StepEvent::MeInvalidToken),
            (
                next(Step::Email),
                StepEffects {
                    clear_session_token: true,
                    ..StepEffects::default()
                }
            )
        );
        assert_eq!(
            apply(&loading, StepEvent::MeFailed),
            (next(Step::AccountError), no_effects())
        );
        assert_eq!(
            apply(&Step::AccountError, StepEvent::Retry),
            (next(Step::LoadingAccount), no_effects())
        );
    }

    /// Authorize success clears the pending record and fires the
    /// one exit up.
    #[test]
    fn authorize_success_clears_the_record_and_exits() {
        assert_eq!(
            apply(&Step::Authorizing, StepEvent::AuthorizeOk),
            (
                StepOutcome::Succeeded,
                StepEffects {
                    clear_pending_checkout: true,
                    ..StepEffects::default()
                }
            )
        );
    }

    /// Every error arm, exhaustively — `settle_unavailable` the
    /// one retryable.
    #[test]
    fn authorize_errors_land_arm_by_arm() {
        let failed = |code| StepEvent::AuthorizeFailed(code);
        assert_eq!(
            apply(&Step::Authorizing, StepEvent::NoStoredToken),
            (next(Step::Email), no_effects())
        );
        assert_eq!(
            apply(&Step::Authorizing, failed(AuthorizeErrorCode::InvalidToken)),
            (
                next(Step::Email),
                StepEffects {
                    clear_session_token: true,
                    ..StepEffects::default()
                }
            )
        );
        assert_eq!(
            apply(
                &Step::Authorizing,
                failed(AuthorizeErrorCode::InsufficientCredits)
            ),
            (next(Step::OutOfCredits), no_effects())
        );
        // relayd refused definitively; the spend already reversed.
        assert_eq!(
            apply(&Step::Authorizing, failed(AuthorizeErrorCode::WrongState)),
            (
                next(Step::AuthorizeError {
                    message: AuthorizeErrorMessage::WrongState,
                    retryable: false,
                }),
                no_effects()
            )
        );
        // The one retryable code: the spend stands, the same authorize
        // call is safe.
        assert_eq!(
            apply(
                &Step::Authorizing,
                failed(AuthorizeErrorCode::SettleUnavailable)
            ),
            (
                next(Step::AuthorizeError {
                    message: AuthorizeErrorMessage::SettleUnavailable,
                    retryable: true,
                }),
                no_effects()
            )
        );
        assert_eq!(
            apply(&Step::Authorizing, failed(AuthorizeErrorCode::Other)),
            (
                next(Step::AuthorizeError {
                    message: AuthorizeErrorMessage::Other,
                    retryable: false,
                }),
                no_effects()
            )
        );
    }

    /// The retry control exists only on the retryable error — the
    /// non-retryable one renders none, so the event cannot move it.
    #[test]
    fn only_the_retryable_authorize_error_retries() {
        let retryable = Step::AuthorizeError {
            message: AuthorizeErrorMessage::SettleUnavailable,
            retryable: true,
        };
        assert_eq!(
            apply(&retryable, StepEvent::Retry),
            (next(Step::Authorizing), no_effects())
        );
        let dead_end = Step::AuthorizeError {
            message: AuthorizeErrorMessage::WrongState,
            retryable: false,
        };
        stays(&dead_end, StepEvent::Retry);
    }

    /// The confirmation's spend button, and its sign-out.
    #[test]
    fn confirm_spends_or_signs_out() {
        let confirm = Step::Confirm {
            email: Some("a@example.test".into()),
            credits: 2,
        };
        assert_eq!(
            apply(&confirm, StepEvent::ConfirmSpend),
            (next(Step::Authorizing), no_effects())
        );
        assert_eq!(
            apply(&confirm, StepEvent::SignedOut),
            (next(Step::Email), no_effects())
        );
    }

    /// A sent link flips to check-email, which renders title +
    /// hint and nothing else — the magic-link navigation is the only
    /// way forward.
    #[test]
    fn the_email_step_flips_to_check_email_and_stops() {
        assert_eq!(
            apply(&Step::Email, StepEvent::EmailSent),
            (next(Step::CheckEmail), no_effects())
        );
        stays(&Step::CheckEmail, StepEvent::EmailSent);
        stays(&Step::CheckEmail, StepEvent::Retry);
    }

    /// The out-of-credits entry fetch informs — a dead session
    /// falls back to the email form, anything else leaves the screen
    /// standing; a successful redeem re-routes on the fresh balance.
    #[test]
    fn out_of_credits_survives_its_entry_fetch() {
        let screen = Step::OutOfCredits;
        assert_eq!(
            apply(&screen, StepEvent::MeInvalidToken),
            (
                next(Step::Email),
                StepEffects {
                    clear_session_token: true,
                    ..StepEffects::default()
                }
            )
        );
        // The identity line is the only casualty of a throw; success
        // only populates it — neither moves the step.
        stays(&screen, StepEvent::MeFailed);
        stays(
            &screen,
            StepEvent::MeOk {
                email: "a@example.test".into(),
                credits: 0,
            },
        );
        assert_eq!(
            apply(&screen, StepEvent::RedeemSucceeded),
            (next(Step::LoadingAccount), no_effects())
        );
        // Sign-out's arm on this screen.
        assert_eq!(
            apply(&screen, StepEvent::SignedOut),
            (next(Step::Email), no_effects())
        );
    }

    /// The success exit fires only from the authorizing step — a
    /// stale `AuthorizeOk` anywhere else is ignored (the stale-outcome
    /// guard).
    #[test]
    fn success_fires_only_from_authorizing() {
        for step in [
            Step::Verifying {
                token: "tok".into(),
            },
            Step::LoadingAccount,
            Step::Confirm {
                email: None,
                credits: 1,
            },
            Step::Email,
            Step::CheckEmail,
            Step::OutOfCredits,
            Step::VerifyError,
            Step::AccountError,
        ] {
            stays(&step, StepEvent::AuthorizeOk);
        }
    }

    /// Sign-out routes to the email form from both screens that
    /// carry the account line, and never touches the pending record
    /// (the stage machine's narrow sign-out, one implementation).
    #[test]
    fn sign_out_routes_to_email_and_spares_the_pending_record() {
        let confirm = Step::Confirm {
            email: Some("a@example.test".into()),
            credits: 2,
        };
        for step in [confirm, Step::OutOfCredits] {
            let (outcome, effects) = apply(&step, StepEvent::SignedOut);
            assert_eq!(outcome, next(Step::Email));
            assert!(!effects.clear_pending_checkout);
        }
    }

    /// The stale-outcome guard, beyond the success exit: a stale verify or me
    /// outcome after the step moved on is ignored.
    #[test]
    fn stale_outcomes_are_ignored() {
        stays(&Step::Email, StepEvent::VerifyFailed);
        stays(
            &Step::Email,
            StepEvent::MeOk {
                email: "a@example.test".into(),
                credits: 5,
            },
        );
        stays(
            &Step::CheckEmail,
            StepEvent::AuthorizeFailed(AuthorizeErrorCode::Other),
        );
    }
}
