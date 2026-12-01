//! The Initiator pre-session stage machine: the [`Stage`] kinds and their
//! transitions as a pure decision table. No I/O, no storage, no framework:
//! transitions consume plain event values and *order up* their side effects
//! as [`StageEffects`] — the wasm wiring reads the record, performs the
//! writes, and delivers the events; a shell only renders whatever [`Stage`]
//! comes out (the `compute_screen` posture applied to the shell).
//!
//! Two deliberate shapes, both because a pure machine must name the effects
//! a callback would otherwise just perform: an event a stage has no control
//! for is ignored (no screen offers the combination), and
//! [`StageEffects`] spells out what a transition touches so rules like
//! "discard clears the pending record and *nothing else*" and
//! "sign-out never touches the pending record" are table-tested
//! rather than implied.

use sounding_protocol::{CreateSoundingResponse, Role, SoundingState};

/// The DRAFT Sounding plus the create box's state that in-memory state alone
/// would lose across the magic-link navigation — the value shape of the
/// pending-checkout record. The storage twin reads and writes this; here
/// it is only the resume payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingCheckout {
    pub data: CreateSoundingResponse,
    pub code: String,
    pub spoken_mode: bool,
    /// The role the Initiator chose on the create form: the session holds
    /// the relay to it (`docs/protocol.md` §5). `None` only for a record
    /// written before the role was kept.
    pub role: Option<Role>,
}

/// The signed-in shell's own account state: email, credits, and
/// whether an out-of-credits ask is already open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub email: String,
    pub credits: i64,
    pub feedback_pending: bool,
}

/// The seven `Stage` kinds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stage {
    /// The pitch and how-it-works, no operational form; both CTAs flip
    /// to `create`.
    Landing,
    Create,
    /// Entered iff the create response's `state` is DRAFT — the only
    /// branch input the shell ever reads; it is never told the server's
    /// payments flag.
    Checkout {
        data: CreateSoundingResponse,
        code: String,
        spoken_mode: bool,
        /// The role chosen on the create form, held for the session.
        role: Option<Role>,
    },
    /// Settlement reported the payment failed: the honest VOID terminal
    /// screen.
    PaymentFailed,
    Link {
        data: CreateSoundingResponse,
        code: String,
        spoken_mode: bool,
        role: Option<Role>,
    },
    /// `spoken_mode` rides on from the link page: the Initiator's lobby
    /// composes the invite link again, and composition is the one place it is
    /// read.
    Session {
        data: CreateSoundingResponse,
        code: String,
        spoken_mode: bool,
        /// What the session holds the relay to (`docs/protocol.md` §5).
        role: Option<Role>,
    },
    /// Accounting mode only: reached from the landing's zero-credits
    /// banner, not from the boot rule.
    Credits,
    /// Accounting mode only: the signed-in account's own screen —
    /// identity, balance, API keys — reached from the account line's
    /// Account button.
    Account,
}

/// The language control's hold: the switch reloads the page, so it is held on
/// the link page, where the invite is shown once, and in the session, which a
/// reload abandons — and released everywhere else.
pub fn locale_switch_held(stage: &Stage) -> bool {
    matches!(stage, Stage::Link { .. } | Stage::Session { .. })
}

/// What a transition asks the wiring to do besides rendering the next
/// stage. Named so the storage rules are assertable per row: the create
/// fork writes the pending record *before* the stage flips, the resume
/// banner's discard clears it and nothing else, sign-out never touches
/// it. The session token is absent deliberately: sign-out's logout +
/// `clear_session_token` run in the wiring that *delivers*
/// [`StageEvent::SignedOut`], so the machine only routes the
/// aftermath.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StageEffects {
    /// Write the pending-checkout record — its payload is the checkout
    /// stage's own `data`/`code`/`spoken_mode`.
    pub write_pending_checkout: bool,
    /// Clear the pending-checkout record (the resume banner's discard).
    pub clear_pending_checkout: bool,
    /// Drop the account state.
    pub clear_account: bool,
    /// Refetch the account — after a successful redeem only.
    pub refetch_account: bool,
}

/// Every way the shell moves the stage: the shell's callbacks, as plain
/// values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StageEvent {
    /// Either landing CTA, both labelled `createForm.submit`.
    StartCreate,
    /// The resume banner's finish arm, carrying the record it resumes.
    Resume(PendingCheckout),
    /// The resume banner's discard arm.
    Discard,
    /// The zero-credits banner's one button, `landing.getMore`.
    GetMore,
    /// The quiet Back control: the create form's and the credits
    /// view's.
    Back,
    /// The create form succeeded.
    Created {
        data: CreateSoundingResponse,
        code: String,
        spoken_mode: bool,
        /// The role the form submitted.
        role: Role,
    },
    /// Settlement succeeded — the checkout's one exit up, either
    /// variant.
    CheckoutSucceeded,
    /// The stub settle reported the payment failed.
    CheckoutFailed,
    /// The stub settle call itself failed (non-success or throw):
    /// `checkout.errorSettle` shows inline, the stage stays put, and it
    /// is never silently retried.
    SettleErrored,
    /// The link page's continue.
    ContinueToSession,
    /// Sign-out completed: logout + token clear already ran in the
    /// delivering wiring (the credits view routes home).
    SignedOut,
    /// An invite redeem succeeded in the credits view.
    Redeemed,
    /// The account line's Account button.
    OpenAccount,
}

/// The boot rule: `checkout` (with the pending record's payload)
/// iff accounting is enabled ∧ a pending record exists ∧ the hash has
/// the `#verify=` prefix — presence only, per
/// [`crate::checkout_step::hash_has_verify_prefix`];
/// [`crate::checkout_step::verify_token_from_hash`] remains the sole
/// reader (the scrub stays in the wiring). Otherwise `landing`:
/// pending-without-token is also the legitimate mid-magic-link state,
/// and the landing surfaces it as the resume banner instead (never
/// `create` directly).
pub fn initial_stage(
    accounting_enabled: bool,
    pending: Option<PendingCheckout>,
    hash_has_verify_prefix: bool,
) -> Stage {
    if accounting_enabled
        && hash_has_verify_prefix
        && let Some(pending) = pending
    {
        return Stage::Checkout {
            data: pending.data,
            code: pending.code,
            spoken_mode: pending.spoken_mode,
            role: pending.role,
        };
    }
    Stage::Landing
}

/// The resume banner's show condition: landing only, iff a
/// pending record exists. Landing-only by design — once a CTA flips to
/// `create` the banner is gone; it names a decision only the landing
/// asks.
pub fn resume_banner_shown(stage: &Stage, pending: Option<&PendingCheckout>) -> bool {
    matches!(stage, Stage::Landing) && pending.is_some()
}

/// The zero-credits banner's show condition: landing only, iff
/// the signed-in account has exactly 0 credits. Stacks with the resume
/// banner rather than replacing it.
pub fn zero_credits_banner_shown(stage: &Stage, account: Option<&Account>) -> bool {
    matches!(stage, Stage::Landing) && account.is_some_and(|account| account.credits == 0)
}

/// The account line's show condition: the landing and create
/// stages, iff an account is in hand.
pub fn account_line_shown(stage: &Stage, account: Option<&Account>) -> bool {
    matches!(stage, Stage::Landing | Stage::Create) && account.is_some()
}

/// The transition function: one event against the current stage, first
/// by stage then by event. `accounting_enabled` is the create fork's one
/// branch input beyond the event itself: the pending record is written iff
/// accounting mode enters the checkout stage.
pub fn apply(stage: &Stage, event: StageEvent, accounting_enabled: bool) -> (Stage, StageEffects) {
    let stay = |stage: &Stage| (stage.clone(), StageEffects::default());
    match stage {
        Stage::Landing => match event {
            // Both CTAs.
            StageEvent::StartCreate => (Stage::Create, StageEffects::default()),
            // Finish resumes the record's own payload.
            StageEvent::Resume(pending) => (
                Stage::Checkout {
                    data: pending.data,
                    code: pending.code,
                    spoken_mode: pending.spoken_mode,
                    role: pending.role,
                },
                StageEffects::default(),
            ),
            // Discard is client-side tidy-up only — the record
            // clears, nothing else moves.
            StageEvent::Discard => (
                Stage::Landing,
                StageEffects {
                    clear_pending_checkout: true,
                    ..StageEffects::default()
                },
            ),
            // The zero-credits banner's one button.
            StageEvent::GetMore => (Stage::Credits, StageEffects::default()),
            StageEvent::OpenAccount => (Stage::Account, StageEffects::default()),
            // The stage stays; the account is the only casualty.
            StageEvent::SignedOut => (
                Stage::Landing,
                StageEffects {
                    clear_account: true,
                    ..StageEffects::default()
                },
            ),
            _ => stay(stage),
        },
        Stage::Create => match event {
            // The quiet Back.
            StageEvent::Back => (Stage::Landing, StageEffects::default()),
            StageEvent::OpenAccount => (Stage::Account, StageEffects::default()),
            // DRAFT is the only branch input; the pending record
            // is written (before the flip) iff accounting is enabled.
            StageEvent::Created {
                data,
                code,
                spoken_mode,
                role,
            } => {
                if data.state == SoundingState::Draft {
                    (
                        Stage::Checkout {
                            data,
                            code,
                            spoken_mode,
                            role: Some(role),
                        },
                        StageEffects {
                            write_pending_checkout: accounting_enabled,
                            ..StageEffects::default()
                        },
                    )
                } else {
                    (
                        Stage::Link {
                            data,
                            code,
                            spoken_mode,
                            role: Some(role),
                        },
                        StageEffects::default(),
                    )
                }
            }
            // Sign-out, same as the landing's arm.
            StageEvent::SignedOut => (
                Stage::Create,
                StageEffects {
                    clear_account: true,
                    ..StageEffects::default()
                },
            ),
            _ => stay(stage),
        },
        Stage::Checkout {
            data,
            code,
            spoken_mode,
            role,
        } => match event {
            // The one exit up carries the stage's own payload.
            StageEvent::CheckoutSucceeded => (
                Stage::Link {
                    data: data.clone(),
                    code: code.clone(),
                    spoken_mode: *spoken_mode,
                    role: *role,
                },
                StageEffects::default(),
            ),
            // The stub's failed settlement.
            StageEvent::CheckoutFailed => (Stage::PaymentFailed, StageEffects::default()),
            // A failed settle call shows inline and stays put.
            StageEvent::SettleErrored => stay(stage),
            _ => stay(stage),
        },
        // Terminal — the restart link is a page reload.
        Stage::PaymentFailed => stay(stage),
        Stage::Link {
            data,
            code,
            spoken_mode,
            role,
        } => match event {
            StageEvent::ContinueToSession => (
                Stage::Session {
                    data: data.clone(),
                    code: code.clone(),
                    spoken_mode: *spoken_mode,
                    role: *role,
                },
                StageEffects::default(),
            ),
            _ => stay(stage),
        },
        // No stage exit — the session's terminal screens carry
        // the restart link.
        Stage::Session { .. } => stay(stage),
        Stage::Account => match event {
            StageEvent::Back => (Stage::Landing, StageEffects::default()),
            StageEvent::SignedOut => (
                Stage::Landing,
                StageEffects {
                    clear_account: true,
                    ..StageEffects::default()
                },
            ),
            _ => stay(stage),
        },
        Stage::Credits => match event {
            // All three exits land on the landing.
            StageEvent::Back => (Stage::Landing, StageEffects::default()),
            StageEvent::SignedOut => (
                Stage::Landing,
                StageEffects {
                    clear_account: true,
                    ..StageEffects::default()
                },
            ),
            StageEvent::Redeemed => (
                Stage::Landing,
                StageEffects {
                    refetch_account: true,
                    ..StageEffects::default()
                },
            ),
            _ => stay(stage),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn response(state: SoundingState) -> CreateSoundingResponse {
        CreateSoundingResponse {
            sounding_id: "snd-1".into(),
            creator_key: "creator-key".into(),
            join_secret: "join-secret".into(),
            join_url: "https://example.test/s/snd-1".into(),
            state,
        }
    }

    fn pending() -> PendingCheckout {
        PendingCheckout {
            data: response(SoundingState::Draft),
            code: "wordlist words here".into(),
            spoken_mode: false,
            role: Some(Role::Floor),
        }
    }

    fn account(credits: i64) -> Account {
        Account {
            email: "initiator@example.test".into(),
            credits,
            feedback_pending: false,
        }
    }

    fn checkout() -> Stage {
        Stage::Checkout {
            data: response(SoundingState::Draft),
            code: "wordlist words here".into(),
            spoken_mode: true,
            role: Some(Role::Ceiling),
        }
    }

    fn no_effects() -> StageEffects {
        StageEffects::default()
    }

    /// The boot commits to checkout only with all three — accounting
    /// enabled, a pending record, and the `#verify=` hash present.
    #[test]
    fn boot_commits_to_checkout_only_with_record_and_hash() {
        let p = pending();
        assert_eq!(
            initial_stage(true, Some(p.clone()), true),
            Stage::Checkout {
                data: p.data.clone(),
                code: p.code.clone(),
                spoken_mode: p.spoken_mode,
                role: p.role,
            }
        );
        // Pending without the hash: the legitimate mid-magic-link (or
        // signed-out) state — the landing's resume banner, never the
        // checkout's email step.
        assert_eq!(initial_stage(true, Some(p.clone()), false), Stage::Landing);
        // The hash without a record resumes nothing.
        assert_eq!(initial_stage(true, None, true), Stage::Landing);
        // Accounting off: the record is never read.
        assert_eq!(initial_stage(false, Some(p), true), Stage::Landing);
    }

    /// The landing's CTAs flip to create.
    #[test]
    fn landing_cta_flips_to_create() {
        assert_eq!(
            apply(&Stage::Landing, StageEvent::StartCreate, true),
            (Stage::Create, no_effects())
        );
    }

    /// Created branches on DRAFT alone — DRAFT → checkout (writing
    /// the pending record iff accounting), anything else → link.
    #[test]
    fn created_forks_on_draft_and_writes_pending_iff_accounting() {
        let event = |state| StageEvent::Created {
            data: response(state),
            code: "the words".into(),
            spoken_mode: false,
            role: Role::Ceiling,
        };
        let (stage, effects) = apply(&Stage::Create, event(SoundingState::Draft), true);
        assert_eq!(
            stage,
            Stage::Checkout {
                data: response(SoundingState::Draft),
                code: "the words".into(),
                spoken_mode: false,
                role: Some(Role::Ceiling),
            }
        );
        assert_eq!(
            effects,
            StageEffects {
                write_pending_checkout: true,
                ..StageEffects::default()
            }
        );
        // Stub mode: same fork, no record — nothing would read it back.
        let (stage, effects) = apply(&Stage::Create, event(SoundingState::Draft), false);
        assert!(matches!(stage, Stage::Checkout { .. }));
        assert_eq!(effects, no_effects());
        // READY skips settlement entirely.
        let (stage, effects) = apply(&Stage::Create, event(SoundingState::Ready), true);
        assert_eq!(
            stage,
            Stage::Link {
                data: response(SoundingState::Ready),
                code: "the words".into(),
                spoken_mode: false,
                role: Some(Role::Ceiling),
            }
        );
        assert_eq!(effects, no_effects());
    }

    /// The create form's quiet Back.
    #[test]
    fn create_backs_out_to_the_landing() {
        assert_eq!(
            apply(&Stage::Create, StageEvent::Back, true),
            (Stage::Landing, no_effects())
        );
    }

    /// The resume banner shows on the landing iff a record exists.
    #[test]
    fn resume_banner_is_landing_only_and_needs_a_record() {
        let p = pending();
        assert!(resume_banner_shown(&Stage::Landing, Some(&p)));
        assert!(!resume_banner_shown(&Stage::Landing, None));
        // Once a CTA flips to create the banner is gone.
        assert!(!resume_banner_shown(&Stage::Create, Some(&p)));
    }

    /// Finish resumes the record's payload into checkout.
    #[test]
    fn resume_carries_the_record_into_checkout() {
        let p = pending();
        let (stage, effects) = apply(&Stage::Landing, StageEvent::Resume(p.clone()), true);
        assert_eq!(
            stage,
            Stage::Checkout {
                data: p.data,
                code: p.code,
                spoken_mode: p.spoken_mode,
                role: p.role,
            }
        );
        assert_eq!(effects, no_effects());
    }

    /// Discard clears the pending record and *nothing else* — the
    /// DRAFT rots to VOID via the existing sweeper.
    #[test]
    fn discard_clears_the_record_and_nothing_else() {
        let (stage, effects) = apply(&Stage::Landing, StageEvent::Discard, true);
        assert_eq!(stage, Stage::Landing);
        assert_eq!(
            effects,
            StageEffects {
                clear_pending_checkout: true,
                ..StageEffects::default()
            }
        );
    }

    /// The zero-credits banner needs a signed-in account at exactly
    /// 0 credits, on the landing only.
    #[test]
    fn zero_credits_banner_needs_a_broke_account_on_the_landing() {
        assert!(zero_credits_banner_shown(
            &Stage::Landing,
            Some(&account(0))
        ));
        assert!(!zero_credits_banner_shown(
            &Stage::Landing,
            Some(&account(1))
        ));
        assert!(!zero_credits_banner_shown(&Stage::Landing, None));
        assert!(!zero_credits_banner_shown(
            &Stage::Create,
            Some(&account(0))
        ));
    }

    /// The two banners stack rather than replace each other.
    #[test]
    fn the_banners_stack() {
        let p = pending();
        let broke = account(0);
        assert!(resume_banner_shown(&Stage::Landing, Some(&p)));
        assert!(zero_credits_banner_shown(&Stage::Landing, Some(&broke)));
    }

    /// The banner's one button goes to the credits stage.
    #[test]
    fn get_more_goes_to_credits() {
        assert_eq!(
            apply(&Stage::Landing, StageEvent::GetMore, true),
            (Stage::Credits, no_effects())
        );
    }

    /// The credits view's three exits all land on the landing —
    /// back plainly, sign-out clearing the account, redeem refetching it.
    #[test]
    fn credits_exits_all_land_home() {
        assert_eq!(
            apply(&Stage::Credits, StageEvent::Back, true),
            (Stage::Landing, no_effects())
        );
        assert_eq!(
            apply(&Stage::Credits, StageEvent::SignedOut, true),
            (
                Stage::Landing,
                StageEffects {
                    clear_account: true,
                    ..StageEffects::default()
                }
            )
        );
        assert_eq!(
            apply(&Stage::Credits, StageEvent::Redeemed, true),
            (
                Stage::Landing,
                StageEffects {
                    refetch_account: true,
                    ..StageEffects::default()
                }
            )
        );
    }

    /// The account line's Account button opens the Account screen from
    /// the landing and from the create form, and nowhere else.
    #[test]
    fn open_account_goes_to_the_account_screen_from_the_account_line() {
        for stage in [Stage::Landing, Stage::Create] {
            assert_eq!(
                apply(&stage, StageEvent::OpenAccount, true),
                (Stage::Account, no_effects()),
                "{stage:?}"
            );
        }
        for stage in [checkout(), Stage::PaymentFailed, Stage::Credits] {
            assert_eq!(
                apply(&stage, StageEvent::OpenAccount, true),
                (stage.clone(), no_effects()),
                "{stage:?}"
            );
        }
    }

    /// The Account screen's exits land on the landing: back plainly,
    /// sign-out clearing the account. Nothing else moves it.
    #[test]
    fn account_exits_land_home() {
        assert_eq!(
            apply(&Stage::Account, StageEvent::Back, true),
            (Stage::Landing, no_effects())
        );
        assert_eq!(
            apply(&Stage::Account, StageEvent::SignedOut, true),
            (
                Stage::Landing,
                StageEffects {
                    clear_account: true,
                    ..StageEffects::default()
                }
            )
        );
        for event in [
            StageEvent::StartCreate,
            StageEvent::GetMore,
            StageEvent::Redeemed,
        ] {
            assert_eq!(
                apply(&Stage::Account, event.clone(), true),
                (Stage::Account, no_effects()),
                "{event:?}"
            );
        }
        assert!(!account_line_shown(&Stage::Account, Some(&account(3))));
        assert!(!locale_switch_held(&Stage::Account));
    }

    /// Settlement's exit up is the link page, with the *stage's
    /// own* payload — the checkout component never carries it.
    #[test]
    fn checkout_success_carries_the_stage_payload_to_the_link() {
        let (stage, effects) = apply(&checkout(), StageEvent::CheckoutSucceeded, false);
        assert_eq!(
            stage,
            Stage::Link {
                data: response(SoundingState::Draft),
                code: "wordlist words here".into(),
                spoken_mode: true,
                role: Some(Role::Ceiling),
            }
        );
        assert_eq!(effects, no_effects());
    }

    /// The stub's failed settlement is the honest VOID terminal.
    #[test]
    fn checkout_failure_is_the_payment_failed_terminal() {
        assert_eq!(
            apply(&checkout(), StageEvent::CheckoutFailed, false),
            (Stage::PaymentFailed, no_effects())
        );
    }

    /// A settle call that itself fails shows inline and stays put —
    /// never silently retried into a settled state.
    #[test]
    fn settle_error_stays_on_the_checkout() {
        assert_eq!(
            apply(&checkout(), StageEvent::SettleErrored, false),
            (checkout(), no_effects())
        );
    }

    /// Payment-failed is terminal — no event moves it (the restart
    /// link is a page reload, not a transition).
    #[test]
    fn payment_failed_is_terminal() {
        for event in [
            StageEvent::StartCreate,
            StageEvent::Back,
            StageEvent::CheckoutSucceeded,
            StageEvent::ContinueToSession,
        ] {
            assert_eq!(
                apply(&Stage::PaymentFailed, event, true),
                (Stage::PaymentFailed, no_effects())
            );
        }
    }

    /// The link page's continue carries `data`, `code` and
    /// `spoken_mode` into the session unchanged — the lobby composes
    /// the invite link again from the same three.
    #[test]
    fn continue_carries_the_link_payload_into_the_session() {
        let link = Stage::Link {
            data: response(SoundingState::Ready),
            code: "the words".into(),
            spoken_mode: true,
            role: Some(Role::Ceiling),
        };
        assert_eq!(
            apply(&link, StageEvent::ContinueToSession, true),
            (
                Stage::Session {
                    data: response(SoundingState::Ready),
                    code: "the words".into(),
                    spoken_mode: true,
                    role: Some(Role::Ceiling),
                },
                no_effects()
            )
        );
    }

    /// The session has no stage exit — its terminal screens carry
    /// the restart link instead.
    #[test]
    fn the_session_stage_has_no_exit() {
        let session = Stage::Session {
            data: response(SoundingState::Ready),
            code: "the words".into(),
            spoken_mode: false,
            role: Some(Role::Ceiling),
        };
        for event in [
            StageEvent::Back,
            StageEvent::StartCreate,
            StageEvent::SignedOut,
        ] {
            assert_eq!(
                apply(&session, event, true),
                (session.clone(), no_effects())
            );
        }
    }

    /// The account line renders on the landing and create stages
    /// iff an account is in hand.
    #[test]
    fn the_account_line_shows_signed_in_pre_session_stages_only() {
        let a = account(3);
        assert!(account_line_shown(&Stage::Landing, Some(&a)));
        assert!(account_line_shown(&Stage::Create, Some(&a)));
        assert!(!account_line_shown(&Stage::Landing, None));
        assert!(!account_line_shown(&Stage::Credits, Some(&a)));
        assert!(!account_line_shown(&checkout(), Some(&a)));
    }

    /// The language control is held on the stages a reload would damage:
    /// the link page and the session, and nowhere else.
    #[test]
    fn the_language_control_is_held_on_the_link_page_and_in_the_session() {
        let link = Stage::Link {
            data: response(SoundingState::Ready),
            code: "the words".into(),
            spoken_mode: false,
            role: Some(Role::Ceiling),
        };
        let session = Stage::Session {
            data: response(SoundingState::Ready),
            code: "the words".into(),
            spoken_mode: false,
            role: Some(Role::Ceiling),
        };
        assert!(locale_switch_held(&link));
        assert!(locale_switch_held(&session));
        for stage in [
            Stage::Landing,
            Stage::Create,
            checkout(),
            Stage::PaymentFailed,
            Stage::Credits,
        ] {
            assert!(!locale_switch_held(&stage), "{stage:?}");
        }
    }

    /// Sign-out on the landing or create stage keeps the stage,
    /// drops the account, and never touches the pending record.
    #[test]
    fn sign_out_stays_put_and_never_touches_the_pending_record() {
        for stage in [Stage::Landing, Stage::Create] {
            let (next, effects) = apply(&stage, StageEvent::SignedOut, true);
            assert_eq!(next, stage);
            assert_eq!(
                effects,
                StageEffects {
                    clear_account: true,
                    ..StageEffects::default()
                }
            );
            assert!(
                !effects.clear_pending_checkout,
                "sign-out's meaning stays narrow"
            );
        }
    }
}
