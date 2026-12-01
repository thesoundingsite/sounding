//! The Initiator entry: the pre-session screens — landing, create form, stub
//! checkout, payment-failed, link page — wired over the pure stage machine
//! (`crate::stage`), with the markup and class names `web/src/styles.css`
//! styles, as the join app's are. The components are I/O-free; [`dispatch`]
//! routes every transition through `stage::apply` and executes the ordered
//! [`StageEffects`] against an [`EffectSink`] — [`SignalSink`] covers the
//! signal-shaped effects (and is the native tests' sink); the wasm shell's own
//! sink composes it with the storage twins (`crate::accounting_storage`) and
//! the account fetch. The checkout variant is the build's: the `accounting`
//! feature compiles the accounting flow (`crate::accounting`) in and the stub
//! checkout out. The wasm-only shell at the bottom owns the REST calls and the
//! session hand-off.
//!
//! [`StageEffects`]: crate::stage::StageEffects

use leptos::prelude::*;
use sounding_protocol::{
    CreateSoundingResponse, Fragment, HOW_PATH, PRIVACY_PATH, Role, SECURITY_PATH,
    SettlementOutcome,
};

use crate::stage::{Account, PendingCheckout, Stage, StageEvent, apply};
use sounding_web_run_ui::create::{RoleChoice, WordsOptions, WordsState, words_state};
use sounding_web_run_ui::invite_link::InviteLinkBox;
use sounding_web_run_ui::screens::ScreenHeading;

/// The on-a-call posture: a Sounding is made for the conversation already
/// under way, so the form offers no expiry choice and every Sounding it
/// creates expires an hour after creation. The clock starts at create, not at
/// payment, so the hour also covers checkout. Deliberately shorter than the
/// contract's [`DEFAULT_EXPIRY_SECONDS`](sounding_protocol::DEFAULT_EXPIRY_SECONDS):
/// that constant remains what the API assumes for callers who omit the field,
/// while this form always sends this value explicitly.
pub const FORM_EXPIRY_SECONDS: u64 = 3600;

/// `LinkPage.composeInviteUrl`, exactly: the full invite URL, fragment
/// composed client-side (`data.join_url` never carries a code
/// server-side). Spoken mode, an empty box, or a code that cannot ride
/// a link all fall back to the bare join secret — this is the
/// load-bearing check, the one place a link is actually composed
/// (`CreateForm` already flips its toggle for the last case).
pub fn compose_invite_url(data: &CreateSoundingResponse, code: &str, spoken_mode: bool) -> String {
    let base = data.join_url.split('#').next().unwrap_or(&data.join_url);
    if spoken_mode || code.trim().is_empty() {
        return format!("{base}#{}", data.join_secret);
    }
    match Fragment::encode(&data.join_secret, Some(code)) {
        Ok(fragment) => format!("{base}#{fragment}"),
        // Not wordlist-shaped: falls back to the bare link, same as
        // spoken mode.
        Err(_) => format!("{base}#{}", data.join_secret),
    }
}

/// What the create form hands the shell on submit: the request fields
/// plus the box state that rides the stage, gathered before the POST.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateSubmission {
    pub role: Role,
    pub expiry_seconds: u64,
    pub code: String,
    pub spoken_mode: bool,
}

/// Where a transition's ordered effects land (`crate::stage`'s
/// [`crate::stage::StageEffects`], as calls): the wasm shell's sink
/// implements the record halves against the storage twins;
/// [`SignalSink`] is the signal half, and the native tests' sink.
pub trait EffectSink {
    /// Write the pending-checkout record — called *before*
    /// the stage flips, with the checkout stage's own payload.
    fn write_pending_checkout(&self, record: &PendingCheckout);
    /// The discard arm's clear, and nothing else.
    fn clear_pending_checkout(&self);
    /// Drop the account state.
    fn clear_account(&self);
    /// Refetch the account after a successful redeem.
    fn refetch_account(&self);
}

/// One event through the machine: apply, execute the effects in the
/// table's order (the record write lands before the stage flips), then
/// move the stage signal.
pub fn dispatch(
    stage: RwSignal<Stage>,
    sink: &dyn EffectSink,
    event: StageEvent,
    accounting_enabled: bool,
) {
    let (next, effects) = apply(&stage.get_untracked(), event, accounting_enabled);
    if effects.write_pending_checkout
        && let Stage::Checkout {
            data,
            code,
            spoken_mode,
            role,
        } = &next
    {
        sink.write_pending_checkout(&PendingCheckout {
            data: data.clone(),
            code: code.clone(),
            spoken_mode: *spoken_mode,
            role: *role,
        });
    }
    if effects.clear_pending_checkout {
        sink.clear_pending_checkout();
    }
    if effects.clear_account {
        sink.clear_account();
    }
    if effects.refetch_account {
        sink.refetch_account();
    }
    stage.set(next);
}

/// The signal half of the shell's sink: the account and resume-banner
/// state react. The record write and the refetch are I/O — the wasm
/// shell's sink supplies them over this one (storage twin + account
/// fetch); standing alone this is the native tests' sink, where no
/// transition orders either (the machine only writes the record in
/// accounting mode).
#[derive(Clone, Copy)]
pub struct SignalSink {
    pub account: RwSignal<Option<Account>>,
    pub pending: RwSignal<Option<PendingCheckout>>,
}

impl EffectSink for SignalSink {
    fn write_pending_checkout(&self, _record: &PendingCheckout) {
        // The storage half is the wasm shell's.
    }

    fn clear_pending_checkout(&self) {
        self.pending.set(None);
    }

    fn clear_account(&self) {
        self.account.set(None);
    }

    fn refetch_account(&self) {
        // The account fetch is the wasm shell's.
    }
}

/// The Session stage's renderer, injected so the pre-session view stays
/// I/O-free: the wasm shell hands the real session mount, the render
/// tests a payload-echoing stand-in. The arguments are the response,
/// the code, the composed invite URL the lobby shows again, and the role
/// chosen on the create form (`None` from a pending record that predates
/// keeping it), which the session holds the relay to. A plain
/// fn pointer — both hands capture nothing, and the render tree wants
/// `Send`.
pub type SessionFn = fn(CreateSoundingResponse, String, String, Option<Role>) -> AnyView;

/// The landing's how-it-works block: the approved copy verbatim, plus
/// the two links out to the pages that go into the detail this block
/// only gestures at — labelled with those pages' own titles (carried
/// entries, not new ones).
#[component]
pub fn HowItWorks() -> impl IntoView {
    view! {
        <section id="how-it-works">
            <h2>{crate::copy::landing::how_it_works_heading()}</h2>
            <p>{crate::copy::landing::how_it_works_lede()}</p>
            <ol>
                <li><strong>{crate::copy::landing::step1_lead()}</strong> " " {crate::copy::landing::step1_rest()}</li>
                <li><strong>{crate::copy::landing::step2_lead()}</strong> " " {crate::copy::landing::step2_rest()}</li>
                <li><strong>{crate::copy::landing::step3_lead()}</strong> " " {crate::copy::landing::step3_rest()}</li>
                <li><strong>{crate::copy::landing::step4_lead()}</strong> " " {crate::copy::landing::step4_rest()}</li>
            </ol>
            <p class="hint">
                {crate::copy::landing::how_it_works_footer()} " "
                <a href=HOW_PATH>{crate::copy::how_page::title()}</a>
                {crate::copy::format::list_separator()}
                <a href=SECURITY_PATH>{crate::copy::security::title()}</a>
                {crate::copy::format::list_separator()}
                <a href=PRIVACY_PATH>{crate::copy::privacy::title()}</a>
            </p>
        </section>
    }
}

/// The landing/create account line: who the stored session belongs to
/// and what they have, in view before the Create click. Renders nothing
/// without an account; the fetch that fills the signal is the
/// accounting phase's.
#[component]
pub fn CreateAccountLine(
    account: RwSignal<Option<Account>>,
    on_sign_out: Callback<()>,
    /// The Account button: the signed-in account's own screen.
    on_open_account: Callback<()>,
) -> impl IntoView {
    let signing_out = RwSignal::new(false);
    move || {
        account.get().map(|account| {
            view! {
                <div class="account-line">
                    <span>{crate::copy::accounting::signed_in_as(&account.email)}</span>
                    <span>{crate::copy::accounting::soundings_left(account.credits)}</span>
                    <button
                        type="button"
                        class="button-quiet"
                        on:click=move |_| on_open_account.run(())
                    >
                        {crate::copy::accounting::account_open()}
                    </button>
                    <button
                        type="button"
                        class="button-quiet"
                        disabled=move || signing_out.get()
                        on:click=move |_| {
                            signing_out.set(true);
                            on_sign_out.run(());
                        }
                    >
                        {move || {
                            if signing_out.get() {
                                crate::copy::accounting::signing_out()
                            } else {
                                crate::copy::accounting::sign_out()
                            }
                        }}
                    </button>
                </div>
            }
        })
    }
}

/// The landing's resume/discard banner: shown whenever a pending
/// checkout exists but the boot rule didn't commit straight to the
/// checkout stage. Discard is client-side tidy-up only — the record
/// clears, nothing else moves.
#[component]
fn ResumeBanner(record: PendingCheckout, on_event: Callback<StageEvent>) -> impl IntoView {
    view! {
        <div class="banner">
            <p>{crate::copy::landing::resume_banner_line()}</p>
            <button
                type="button"
                on:click=move |_| on_event.run(StageEvent::Resume(record.clone()))
            >
                {crate::copy::landing::resume_banner_finish()}
            </button>
            <button
                type="button"
                class="button-quiet"
                on:click=move |_| on_event.run(StageEvent::Discard)
            >
                {crate::copy::landing::resume_banner_discard()}
            </button>
        </div>
    }
}

/// The zero-credits banner: same weight as the resume banner and
/// stacks with it; reuses the checkout's pinned out-of-credits line
/// rather than introducing a second telling of it.
#[component]
fn ZeroCreditsBanner(on_event: Callback<StageEvent>) -> impl IntoView {
    view! {
        <div class="banner">
            <p>{crate::copy::accounting::out_of_credits_title()}</p>
            <button type="button" on:click=move |_| on_event.run(StageEvent::GetMore)>
                {crate::copy::landing::get_more()}
            </button>
        </div>
    }
}

/// The landing stage: hero, the account line, both banners per their show
/// conditions, and the two CTAs bracketing the how-it-works block.
#[component]
fn LandingView(
    account: RwSignal<Option<Account>>,
    pending: RwSignal<Option<PendingCheckout>>,
    on_event: Callback<StageEvent>,
    on_sign_out: Callback<()>,
) -> impl IntoView {
    // Account deletion is accounting mode's; the stub build renders nothing
    // there. Its aftermath: the session is already cleared, so the account
    // line and the control go with the account; the notice is this view's
    // own.
    #[cfg(feature = "accounting")]
    let delete_account = {
        let deleted = RwSignal::new(false);
        let on_deleted = Callback::new(move |()| account.set(None));
        view! {
            <crate::accounting::DeleteAccount account=account deleted=deleted on_deleted=on_deleted />
        }
        .into_any()
    };
    #[cfg(not(feature = "accounting"))]
    let delete_account = ();
    view! {
        // The tagline is the hero and the heading: the header's lockup names
        // the product above it (decided 2026-11-26), so no "Sounding" title.
        <ScreenHeading class="tagline">{crate::copy::create_form::tagline()}</ScreenHeading>
        <CreateAccountLine
            account=account
            on_sign_out=on_sign_out
            on_open_account=Callback::new(move |()| on_event.run(StageEvent::OpenAccount))
        />
        {move || {
            pending
                .get()
                .map(|record| view! { <ResumeBanner record=record on_event=on_event /> })
        }}
        {move || {
            account
                .get()
                .is_some_and(|account| account.credits == 0)
                .then(|| view! { <ZeroCreditsBanner on_event=on_event /> })
        }}
        <button type="button" on:click=move |_| on_event.run(StageEvent::StartCreate)>
            {crate::copy::create_form::submit()}
        </button>
        <HowItWorks />
        <button type="button" on:click=move |_| on_event.run(StageEvent::StartCreate)>
            {crate::copy::create_form::submit()}
        </button>
        {delete_account}
    }
}

/// Screen 1: the role, that's the whole form (the expiry is the fixed
/// [`FORM_EXPIRY_SECONDS`]), plus the check-words
/// box (the join crate's own [`CodeBox`], reused) with generation, the
/// spoken-mode toggle and the linkability flip, under the stage's heading.
/// The POST lives behind [`on_create`]: the wasm shell
/// owns it, so this component renders under ssr for the tests.
#[component]
pub fn CreateFormView(
    submitting: RwSignal<bool>,
    error: RwSignal<Option<String>>,
    on_create: Callback<CreateSubmission>,
) -> impl IntoView {
    let role = RwSignal::new(Role::Ceiling);
    let WordsState {
        code,
        spoken_mode,
        on_toggle,
    } = words_state();

    view! {
        <ScreenHeading>{crate::copy::create_form::heading()}</ScreenHeading>
        <form
            class="create-form"
            on:submit=move |ev| {
                ev.prevent_default();
                on_create.run(CreateSubmission {
                    role: role.get_untracked(),
                    expiry_seconds: FORM_EXPIRY_SECONDS,
                    code: code.get_untracked(),
                    spoken_mode: spoken_mode.get_untracked(),
                });
            }
        >
            <RoleChoice role=role />

            <CreateFormOptions
                code=code
                spoken_mode=spoken_mode
                on_toggle=on_toggle
            />

            <button type="submit" disabled=move || submitting.get()>
                {move || {
                    if submitting.get() {
                        crate::copy::create_form::submitting()
                    } else {
                        crate::copy::create_form::submit()
                    }
                }}
            </button>
            {move || {
                error
                    .get()
                    .map(|message| view! { <p class="error" role="alert">{message}</p> })
            }}
        </form>
    }
}

/// The create form's fold: the words are a means, not an end, so the role and
/// the submit are the form and the rest — the check-words box, the spoken
/// toggle and the link-privacy note — waits under one native disclosure,
/// closed by default and never persisted. The code is generated at render and
/// rides the link whether or not anyone opens this. Its own component,
/// type-erased: nested inline, the fold's elements push the render tests'
/// compilation past rustc's query depth.
#[component]
fn CreateFormOptions(
    code: RwSignal<String>,
    spoken_mode: RwSignal<bool>,
    on_toggle: Callback<bool>,
) -> impl IntoView {
    view! {
        <details>
            <summary>{crate::copy::create_form::more_options()}</summary>
            <div class="more-options">
                <WordsOptions code=code spoken_mode=spoken_mode on_toggle=on_toggle />
            </div>
        </details>
    }
    .into_any()
}

/// Screen 2: the invite link, shown once — read-only input, copy
/// button, shown-once warning; the fragment is composed by
/// [`compose_invite_url`], as the lobby's is again later.
#[component]
pub fn LinkPageView(
    data: CreateSoundingResponse,
    code: String,
    spoken_mode: bool,
    on_continue: Callback<()>,
) -> impl IntoView {
    let link_carries_code = !spoken_mode && !code.trim().is_empty();
    let invite_url = compose_invite_url(&data, &code, spoken_mode);
    view! {
        <ScreenHeading>{crate::copy::link_page::title()}</ScreenHeading>
        <InviteLinkBox invite_url=invite_url />
        {if link_carries_code {
            view! { <p class="hint">{crate::copy::create_form::code_hint_linked()}</p> }
        } else {
            view! { <p class="hint">{crate::copy::link_page::link_omits_code()}</p> }
        }}
        <p class="warning">{crate::copy::link_page::refresh_warning()}</p>
        <button type="button" on:click=move |_| on_continue.run(())>
            {crate::copy::link_page::continue_button()}
        </button>
    }
}

/// The stub checkout: exactly two buttons, no abandon control (an abandoned
/// checkout rots `DRAFT → VOID` through the ordinary sweeper); a settle call
/// that itself fails is reported honestly here and never silently retried.
/// The POST lives behind [`on_settle`], the shell's. Compiled out of the
/// accounting build: the dist is the configuration.
#[cfg(not(feature = "accounting"))]
#[component]
pub fn StubCheckout(
    submitting: RwSignal<bool>,
    error: RwSignal<Option<String>>,
    on_settle: Callback<SettlementOutcome>,
) -> impl IntoView {
    view! {
        <ScreenHeading>{crate::copy::checkout::title()}</ScreenHeading>
        <p class="price">{crate::copy::checkout::price()}</p>
        <p class="hint stub-notice">{crate::copy::checkout::stub_notice()}</p>
        <button
            type="button"
            disabled=move || submitting.get()
            on:click=move |_| on_settle.run(SettlementOutcome::Succeeded)
        >
            {move || {
                if submitting.get() {
                    crate::copy::checkout::submitting()
                } else {
                    crate::copy::checkout::succeed()
                }
            }}
        </button>
        <button
            type="button"
            disabled=move || submitting.get()
            on:click=move |_| on_settle.run(SettlementOutcome::Failed)
        >
            {move || {
                if submitting.get() {
                    crate::copy::checkout::submitting()
                } else {
                    crate::copy::checkout::fail()
                }
            }}
        </button>
        {move || {
            error
                .get()
                .map(|message| view! { <p class="error" role="alert">{message}</p> })
        }}
    }
}

/// The honest VOID terminal screen: `DRAFT -> VOID` via a failed
/// settlement; the restart link is a page reload.
#[component]
pub fn PaymentFailedScreen() -> impl IntoView {
    view! {
        <ScreenHeading>{crate::copy::payment_failed::title()}</ScreenHeading>
        <p class="hint">{crate::copy::payment_failed::explanation()}</p>
        <a href="/" class="restart">{crate::copy::outcomes::restart()}</a>
    }
}

/// The stage switch: one screen per [`Stage`] kind, everything
/// I/O-free — the callbacks carry the presses out to the shell,
/// [`SessionFn`] carries the session mount in.
#[component]
pub fn InitiatorView(
    stage: RwSignal<Stage>,
    account: RwSignal<Option<Account>>,
    pending: RwSignal<Option<PendingCheckout>>,
    create_submitting: RwSignal<bool>,
    create_error: RwSignal<Option<String>>,
    settle_submitting: RwSignal<bool>,
    settle_error: RwSignal<Option<String>>,
    on_event: Callback<StageEvent>,
    on_create: Callback<CreateSubmission>,
    on_settle: Callback<SettlementOutcome>,
    on_sign_out: Callback<()>,
    session: SessionFn,
) -> impl IntoView {
    // The settle seam is the stub checkout's; the accounting build
    // compiles that screen out and leaves the props unread.
    #[cfg(feature = "accounting")]
    let _ = (settle_submitting, settle_error, on_settle);
    move || match stage.get() {
        Stage::Landing => view! {
            <LandingView
                account=account
                pending=pending
                on_event=on_event
                on_sign_out=on_sign_out
            />
        }
        .into_any(),
        Stage::Create => view! {
            <CreateAccountLine
            account=account
            on_sign_out=on_sign_out
            on_open_account=Callback::new(move |()| on_event.run(StageEvent::OpenAccount))
        />
            <button
                type="button"
                class="button-quiet"
                on:click=move |_| on_event.run(StageEvent::Back)
            >
                {crate::copy::landing::back()}
            </button>
            <CreateFormView
                submitting=create_submitting
                error=create_error
                on_create=on_create
            />
        }
        .into_any(),
        // The checkout variant is the build's — the accounting
        // flow with the feature on, the stub otherwise.
        Stage::Checkout {
            data,
            code: _,
            spoken_mode: _,
            role: _,
        } => {
            #[cfg(feature = "accounting")]
            let checkout = view! {
                <crate::accounting::AccountingCheckout
                    data=data
                    on_succeeded=Callback::new(move |()| {
                        on_event.run(StageEvent::CheckoutSucceeded)
                    })
                />
            }
            .into_any();
            #[cfg(not(feature = "accounting"))]
            let checkout = {
                let _ = data;
                view! {
                    <StubCheckout
                        submitting=settle_submitting
                        error=settle_error
                        on_settle=on_settle
                    />
                }
                .into_any()
            };
            checkout
        }
        Stage::PaymentFailed => view! { <PaymentFailedScreen /> }.into_any(),
        Stage::Link {
            data,
            code,
            spoken_mode,
            role: _,
        } => view! {
            <LinkPageView
                data=data
                code=code
                spoken_mode=spoken_mode
                on_continue=Callback::new(move |()| on_event.run(StageEvent::ContinueToSession))
            />
        }
        .into_any(),
        Stage::Session {
            data,
            code,
            spoken_mode,
            role,
        } => {
            let invite_url = compose_invite_url(&data, &code, spoken_mode);
            (session)(data, code, invite_url, role)
        }
        // The Account stage is accounting mode's too.
        Stage::Account => {
            #[cfg(feature = "accounting")]
            let screen = view! {
                <crate::account::AccountView account=account on_event=on_event />
            }
            .into_any();
            #[cfg(not(feature = "accounting"))]
            let screen = ().into_any();
            screen
        }
        // The credits stage is accounting mode's; the stub build
        // renders nothing there.
        Stage::Credits => {
            #[cfg(feature = "accounting")]
            let credits = view! {
                <crate::accounting::CreditsView account=account on_event=on_event />
            }
            .into_any();
            #[cfg(not(feature = "accounting"))]
            let credits = ().into_any();
            credits
        }
    }
}

/// An [`InitiatorView`] with inert callbacks and a session arm that
/// echoes its payload: the render tests' entry, and nothing else.
pub fn detached_initiator_view(
    stage: Stage,
    account: Option<Account>,
    pending: Option<PendingCheckout>,
) -> impl IntoView {
    let session: SessionFn = |data, code, invite_url, role| {
        let role = role.map_or("none", Role::as_str);
        view! { <p>{format!("session {} {} {} role={role}", data.sounding_id, code, invite_url)}</p> }
            .into_any()
    };
    view! {
        <InitiatorView
            stage=RwSignal::new(stage)
            account=RwSignal::new(account)
            pending=RwSignal::new(pending)
            create_submitting=RwSignal::new(false)
            create_error=RwSignal::new(None)
            settle_submitting=RwSignal::new(false)
            settle_error=RwSignal::new(None)
            on_event=Callback::new(|_| {})
            on_create=Callback::new(|_| {})
            on_settle=Callback::new(|_| {})
            on_sign_out=Callback::new(|()| {})
            session=session
        />
    }
}

/// The create form's inline error for a failed create: unreachable,
/// refused, or rate-limited (the relay's per-IP create budget).
pub fn create_error_message(error: crate::api::ApiError) -> &'static str {
    match error {
        crate::api::ApiError::Network => crate::copy::create_form::error_network(),
        crate::api::ApiError::Refused => crate::copy::create_form::error_create(),
        crate::api::ApiError::RateLimited => crate::copy::create_form::error_rate_limited(),
    }
}

#[cfg(target_arch = "wasm32")]
pub use web::InitiatorApp;

#[cfg(target_arch = "wasm32")]
mod web {
    //! The wasm-only wiring: the boot rule against the real location,
    //! the two REST calls (create, the stub settle) behind
    //! [`InitiatorApi`], and the session hand-off as the Initiator.

    use leptos::prelude::*;
    use leptos::task::spawn_local;
    use sounding_protocol::{Party, SettlementOutcome};

    use super::{CreateSubmission, EffectSink, InitiatorView, SessionFn, SignalSink, dispatch};
    use crate::api::{HttpApi, InitiatorApi};
    use crate::app::SessionMount;
    use crate::checkout_step::hash_has_verify_prefix;
    use crate::stage::{Account, PendingCheckout, StageEvent, initial_stage, locale_switch_held};
    use sounding_web_run_ui::screens::{LiveRegion, LiveRegionView};
    // The settle handler's stage peek is the stub build's alone.
    #[cfg(not(feature = "accounting"))]
    use crate::stage::Stage;

    /// The build's checkout variant: the dist is the configuration — no
    /// runtime flag.
    const ACCOUNTING_ENABLED: bool = cfg!(feature = "accounting");

    /// The shell's real sink: the pending-record halves
    /// land on the storage twins, the signal halves on [`SignalSink`],
    /// and the redeem refetch runs the account fetch. In the stub build
    /// no transition ever orders the storage or fetch effects (the
    /// machine writes the record iff accounting, and the credits stage
    /// is unreachable), so the composition costs it nothing.
    #[derive(Clone, Copy)]
    struct ShellSink {
        signals: SignalSink,
    }

    impl EffectSink for ShellSink {
        fn write_pending_checkout(&self, record: &PendingCheckout) {
            crate::accounting_storage::set_pending_checkout(record);
        }

        fn clear_pending_checkout(&self) {
            crate::accounting_storage::clear_pending_checkout();
            self.signals.clear_pending_checkout();
        }

        fn clear_account(&self) {
            self.signals.clear_account();
        }

        fn refetch_account(&self) {
            #[cfg(feature = "accounting")]
            {
                let account = self.signals.account;
                spawn_local(async move {
                    account.set(crate::accounting::fetch_account().await);
                });
            }
        }
    }

    /// The whole Initiator flow: the stage machine over the real
    /// seams. Accounting mode reads the resume record once at mount
    /// and fetches the account once; the stub build has neither a
    /// record to read nor a session to show, so both signals boot
    /// empty. The shell's one live region is provided here and
    /// mounted after the stage switch.
    #[component]
    pub fn InitiatorApp() -> impl IntoView {
        LiveRegion::provide();
        let pending = RwSignal::new(if ACCOUNTING_ENABLED {
            crate::accounting_storage::get_pending_checkout()
        } else {
            None
        });
        let account = RwSignal::new(None::<Account>);
        let hash = window().location().hash().unwrap_or_default();
        // Root-owned, like every signal in this component: the mount is
        // forgotten (main.rs), so the callbacks below may read these
        // plainly after an await — nothing ever disposes them.
        let stage = RwSignal::new(initial_stage(
            ACCOUNTING_ENABLED,
            pending.get_untracked(),
            hash_has_verify_prefix(&hash),
        ));
        let sink = ShellSink {
            signals: SignalSink { account, pending },
        };

        // Once on mount, not once per stage the account line
        // appears on; quiet on every failure.
        #[cfg(feature = "accounting")]
        spawn_local(async move {
            account.set(crate::accounting::fetch_account().await);
        });

        // The language control follows the stage: held on the link page and in
        // the session, released elsewhere.
        Effect::new(move |_| {
            sounding_web_prefs::hold_locale_switch(stage.with(locale_switch_held));
        });

        let create_submitting = RwSignal::new(false);
        let create_error = RwSignal::new(None::<String>);
        let settle_submitting = RwSignal::new(false);
        let settle_error = RwSignal::new(None::<String>);

        let on_event =
            { Callback::new(move |event| dispatch(stage, &sink, event, ACCOUNTING_ENABLED)) };
        // Sign-out — best-effort logout + the local
        // token clear in the one shared wiring — then the aftermath
        // event routes; the stub build has no session, so the event is
        // all there is to deliver.
        let on_sign_out = {
            Callback::new(move |()| {
                #[cfg(feature = "accounting")]
                spawn_local(async move {
                    crate::accounting::perform_sign_out().await;
                    dispatch(stage, &sink, StageEvent::SignedOut, ACCOUNTING_ENABLED);
                });
                #[cfg(not(feature = "accounting"))]
                dispatch(stage, &sink, StageEvent::SignedOut, ACCOUNTING_ENABLED);
            })
        };
        let on_create = {
            Callback::new(move |submission: CreateSubmission| {
                create_error.set(None);
                create_submitting.set(true);
                spawn_local(async move {
                    match HttpApi
                        .create_sounding(submission.role, submission.expiry_seconds)
                        .await
                    {
                        Ok(data) => {
                            create_submitting.set(false);
                            dispatch(
                                stage,
                                &sink,
                                StageEvent::Created {
                                    data,
                                    code: submission.code,
                                    spoken_mode: submission.spoken_mode,
                                    role: submission.role,
                                },
                                ACCOUNTING_ENABLED,
                            );
                        }
                        Err(error) => {
                            create_error.set(Some(super::create_error_message(error).to_string()));
                            create_submitting.set(false);
                        }
                    }
                });
            })
        };
        // The stub settle seam; the accounting build compiles the stub
        // checkout out, so nothing ever presses this.
        #[cfg(feature = "accounting")]
        let on_settle = Callback::new(|_: SettlementOutcome| {});
        #[cfg(not(feature = "accounting"))]
        let on_settle = {
            Callback::new(move |outcome: SettlementOutcome| {
                let Stage::Checkout { data, .. } = stage.get_untracked() else {
                    return;
                };
                settle_error.set(None);
                settle_submitting.set(true);
                spawn_local(async move {
                    match HttpApi
                        .settle(&data.sounding_id, &data.creator_key, outcome)
                        .await
                    {
                        Ok(()) => {
                            settle_submitting.set(false);
                            dispatch(
                                stage,
                                &sink,
                                match outcome {
                                    SettlementOutcome::Succeeded => StageEvent::CheckoutSucceeded,
                                    SettlementOutcome::Failed => StageEvent::CheckoutFailed,
                                },
                                ACCOUNTING_ENABLED,
                            );
                        }
                        Err(_) => {
                            // Shown inline, the stage stays put,
                            // never silently retried.
                            settle_error
                                .set(Some(crate::copy::checkout::error_settle().to_string()));
                            settle_submitting.set(false);
                            dispatch(stage, &sink, StageEvent::SettleErrored, ACCOUNTING_ENABLED);
                        }
                    }
                });
            })
        };
        // The creator key is the capability, the created code
        // pre-fills the box, and the lobby shows the link again.
        let session: SessionFn = |data, code, invite_url, role| {
            view! {
                <SessionMount
                    sounding_id=data.sounding_id
                    token=data.creator_key
                    party=Party::Initiator
                    initial_code=code
                    invite_url=Some(invite_url)
                    expected_role=role
                />
            }
            .into_any()
        };

        view! {
            <InitiatorView
                stage=stage
                account=account
                pending=pending
                create_submitting=create_submitting
                create_error=create_error
                settle_submitting=settle_submitting
                settle_error=settle_error
                on_event=on_event
                on_create=on_create
                on_settle=on_settle
                on_sign_out=on_sign_out
                session=session
            />
            <LiveRegionView />
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;
    use sounding_protocol::SoundingState;
    use sounding_protocol::{
        DEFAULT_EXPIRY_SECONDS, GENERATED_CODE_WORDS, MAX_EXPIRY_SECONDS, MIN_EXPIRY_SECONDS,
        SUGGESTED_CODE_WORDS,
    };
    use sounding_web_run_ui::create::{code_change_flips_spoken, generate_code, is_code_linkable};

    #[test]
    fn a_failed_create_picks_its_line() {
        use crate::api::ApiError;
        assert_eq!(
            create_error_message(ApiError::Network),
            crate::copy::create_form::error_network()
        );
        assert_eq!(
            create_error_message(ApiError::Refused),
            crate::copy::create_form::error_create()
        );
        assert_eq!(
            create_error_message(ApiError::RateLimited),
            crate::copy::create_form::error_rate_limited()
        );
    }

    fn response() -> CreateSoundingResponse {
        CreateSoundingResponse {
            sounding_id: "snd-1".into(),
            creator_key: "creator-key".into(),
            join_secret: "S3cretT0ken".into(),
            join_url: "https://example.test/s/snd-1".into(),
            state: SoundingState::Draft,
        }
    }

    /// CF: the one fixed expiry — an hour (decided 2026-11-27), within the
    /// contract's bounds and deliberately shorter than its default (the
    /// API's omitted-field assumption stays 72 h).
    #[test]
    fn the_form_expiry_is_one_fixed_hour() {
        assert_eq!(FORM_EXPIRY_SECONDS, 3600);
        assert!((MIN_EXPIRY_SECONDS..=MAX_EXPIRY_SECONDS).contains(&FORM_EXPIRY_SECONDS));
        assert_ne!(FORM_EXPIRY_SECONDS, DEFAULT_EXPIRY_SECONDS);
    }

    /// CF: the linkability check tracks `Fragment::encode`'s rule —
    /// wordlist-shaped after normalization rides, everything else
    /// (punctuation, digits, the empty box) does not.
    #[test]
    fn linkability_follows_the_fragment_rule() {
        assert!(is_code_linkable("amber canyon"));
        assert!(
            is_code_linkable("  Amber   CANYON  "),
            "normalization first"
        );
        assert!(!is_code_linkable("see you at 4"));
        assert!(!is_code_linkable("hunter2!"));
        assert!(!is_code_linkable(""));
        assert!(!is_code_linkable("   "));
    }

    /// CF: the spoken-mode flip fires only from default mode, and only
    /// on contents that cannot ride a link — clearing the box counts.
    #[test]
    fn the_flip_guards_default_mode_only() {
        assert!(code_change_flips_spoken(false, "hunter2!"));
        assert!(code_change_flips_spoken(false, ""));
        assert!(!code_change_flips_spoken(false, "amber canyon"));
        assert!(!code_change_flips_spoken(true, "hunter2!"));
        assert!(!code_change_flips_spoken(true, ""));
    }

    /// The composed URL carries the encoded code iff it can ride —
    /// spoken mode, an empty box, and a non-wordlist code all fall
    /// back to the bare join secret.
    #[test]
    fn the_invite_url_composes_and_falls_back() {
        let data = response();
        assert_eq!(
            compose_invite_url(&data, "amber canyon", false),
            "https://example.test/s/snd-1#S3cretT0ken.amber-canyon"
        );
        // The box's raw form is normalized into the link.
        assert_eq!(
            compose_invite_url(&data, "  Amber   CANYON ", false),
            "https://example.test/s/snd-1#S3cretT0ken.amber-canyon"
        );
        // Spoken mode: the words never ride, whatever the box holds.
        assert_eq!(
            compose_invite_url(&data, "amber canyon", true),
            "https://example.test/s/snd-1#S3cretT0ken"
        );
        // The empty box is the spoken-mode sentinel.
        assert_eq!(
            compose_invite_url(&data, "   ", false),
            "https://example.test/s/snd-1#S3cretT0ken"
        );
        // Not wordlist-shaped: the load-bearing fallback.
        assert_eq!(
            compose_invite_url(&data, "see you at 4!", false),
            "https://example.test/s/snd-1#S3cretT0ken"
        );
    }

    /// The form at rest — the fold never opened — still hands its generated
    /// code to the link: the words are made and carried whether or not anyone
    /// looked at them.
    #[test]
    fn a_generated_code_rides_the_link_unopened() {
        let code = generate_code(GENERATED_CODE_WORDS);
        assert_eq!(
            compose_invite_url(&response(), &code, false),
            format!(
                "https://example.test/s/snd-1#S3cretT0ken.{}",
                code.replace(' ', "-")
            )
        );
    }

    /// CF: generation draws one word per byte — four for the box, three
    /// for the spoken suggestion (the contract's two constants).
    #[test]
    fn generated_codes_have_the_contract_word_counts() {
        assert_eq!(
            generate_code(GENERATED_CODE_WORDS).split(' ').count(),
            GENERATED_CODE_WORDS
        );
        assert_eq!(
            generate_code(SUGGESTED_CODE_WORDS).split(' ').count(),
            SUGGESTED_CODE_WORDS
        );
        assert!(is_code_linkable(&generate_code(GENERATED_CODE_WORDS)));
    }

    /// A sink that records the calls in order, for the dispatch rows.
    #[derive(Default)]
    struct RecordingSink {
        calls: RefCell<Vec<String>>,
    }

    impl EffectSink for RecordingSink {
        fn write_pending_checkout(&self, record: &PendingCheckout) {
            self.calls
                .borrow_mut()
                .push(format!("write:{}", record.data.sounding_id));
        }
        fn clear_pending_checkout(&self) {
            self.calls.borrow_mut().push("clear_pending".into());
        }
        fn clear_account(&self) {
            self.calls.borrow_mut().push("clear_account".into());
        }
        fn refetch_account(&self) {
            self.calls.borrow_mut().push("refetch".into());
        }
    }

    fn with_owner(f: impl FnOnce()) {
        let owner = Owner::new();
        owner.set();
        f();
    }

    /// The create fork through the wiring: a DRAFT create in accounting mode
    /// writes the record — with the checkout stage's own payload — before
    /// anything else; without accounting, nothing is ordered.
    #[test]
    fn dispatch_executes_the_created_write() {
        with_owner(|| {
            let stage = RwSignal::new(Stage::Create);
            let sink = RecordingSink::default();
            let event = StageEvent::Created {
                data: response(),
                code: "the words".into(),
                spoken_mode: false,
                role: Role::Ceiling,
            };
            dispatch(stage, &sink, event.clone(), true);
            assert_eq!(*sink.calls.borrow(), vec!["write:snd-1".to_string()]);
            assert!(matches!(stage.get_untracked(), Stage::Checkout { .. }));

            let stage = RwSignal::new(Stage::Create);
            let sink = RecordingSink::default();
            dispatch(stage, &sink, event, false);
            assert!(sink.calls.borrow().is_empty());
        });
    }

    /// Discard and sign-out through the wiring: discard clears the record and
    /// nothing else; sign-out clears the account and never the record.
    #[test]
    fn dispatch_executes_discard_and_sign_out_narrowly() {
        with_owner(|| {
            let stage = RwSignal::new(Stage::Landing);
            let sink = RecordingSink::default();
            dispatch(stage, &sink, StageEvent::Discard, true);
            assert_eq!(*sink.calls.borrow(), vec!["clear_pending".to_string()]);

            let sink = RecordingSink::default();
            dispatch(stage, &sink, StageEvent::SignedOut, true);
            assert_eq!(*sink.calls.borrow(), vec!["clear_account".to_string()]);
        });
    }

    /// The credits view's redeem through the wiring: a redeem orders the
    /// account refetch.
    #[test]
    fn dispatch_executes_the_redeem_refetch() {
        with_owner(|| {
            let stage = RwSignal::new(Stage::Credits);
            let sink = RecordingSink::default();
            dispatch(stage, &sink, StageEvent::Redeemed, true);
            assert_eq!(*sink.calls.borrow(), vec!["refetch".to_string()]);
            assert_eq!(stage.get_untracked(), Stage::Landing);
        });
    }

    /// The shell's sink: the two signal-shaped effects land on the
    /// signals; the stubbed halves order nothing visible.
    #[test]
    fn the_signal_sink_moves_the_signals() {
        with_owner(|| {
            let account = RwSignal::new(Some(Account {
                email: "initiator@example.test".into(),
                credits: 3,
                feedback_pending: false,
            }));
            let pending = RwSignal::new(Some(PendingCheckout {
                data: response(),
                code: "the words".into(),
                spoken_mode: false,
                role: Some(Role::Ceiling),
            }));
            let sink = SignalSink { account, pending };
            sink.clear_pending_checkout();
            assert!(pending.get_untracked().is_none());
            assert!(
                account.get_untracked().is_some(),
                "the record clear is narrow"
            );
            sink.clear_account();
            assert!(account.get_untracked().is_none());
        });
    }
}
