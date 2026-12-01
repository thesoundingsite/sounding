//! The accounting checkout flow and the credits stage over the pure step
//! machine (`crate::checkout_step`), behind the `accounting` cargo feature. The
//! screens are I/O-free components whose markup and classes are the ones
//! `web/src/styles.css` styles; every wire outcome is folded onto a
//! [`StepEvent`] by pure, native-tested mappers (the verify, account-load and
//! authorize arms as functions); the wasm-only halves — the typed
//! `accounting-client` on the fetch backend, the storage effects, the entry
//! actions — ride cfg fences inside the shells, the `fill_entropy` pattern, so
//! everything renders under ssr.
//!
//! The shared account forms exist once each: the [`AccountLine`],
//! [`RedeemSignupCode`] and [`FeedbackForm`] components render on the
//! confirmation, the out-of-credits screen, and the credits stage.

use leptos::prelude::*;
use sounding_protocol::CreateSoundingResponse;

use crate::checkout_step::{
    AuthorizeErrorCode, AuthorizeErrorMessage, Step, StepEvent, StepOutcome, apply, initial_step,
};
use crate::stage::{Account, StageEvent};
use sounding_web_run_ui::screens::ScreenHeading;

/// How an accounting call failed, the two-way split every call site
/// draws: the server answered with an error body (carrying its
/// `errorCode`, when it named one), or the request never got an answer
/// at all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccountingFailure {
    Refused(Option<String>),
    Network,
}

/// What `verify` hands back on success: the fresh session and
/// the account it belongs to, so no second call is needed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedSession {
    pub session_token: String,
    pub account: Account,
    /// Whether the link's signup code applied — `None` when it carried none.
    pub signup_code_applied: Option<bool>,
}

/// The verify step's fold: success routes on the verify response's own balance;
/// non-success *or* throw is the one verify-error.
pub fn verify_event(result: Result<VerifiedSession, AccountingFailure>) -> StepEvent {
    match result {
        Ok(verified) => StepEvent::VerifyOk {
            session_token: verified.session_token,
            email: Some(verified.account.email),
            credits: verified.account.credits,
        },
        Err(_) => StepEvent::VerifyFailed,
    }
}

/// The account load's fold: success routes on the balance;
/// `invalid_token` is the dead session; any other error or
/// throw is the account-error.
pub fn me_event(result: Result<Account, AccountingFailure>) -> StepEvent {
    match result {
        Ok(account) => StepEvent::MeOk {
            email: account.email,
            credits: account.credits,
        },
        Err(AccountingFailure::Refused(Some(code))) if code == "invalid_token" => {
            StepEvent::MeInvalidToken
        }
        Err(_) => StepEvent::MeFailed,
    }
}

/// The authorize step's closed vocabulary over the wire's `errorCode`: the
/// four named arms, with the default arm and the throw both `Other`.
pub fn authorize_error_from_failure(failure: AccountingFailure) -> AuthorizeErrorCode {
    match failure {
        AccountingFailure::Refused(Some(code)) => match code.as_str() {
            "invalid_token" => AuthorizeErrorCode::InvalidToken,
            "insufficient_credits" => AuthorizeErrorCode::InsufficientCredits,
            "wrong_state" => AuthorizeErrorCode::WrongState,
            "settle_unavailable" => AuthorizeErrorCode::SettleUnavailable,
            _ => AuthorizeErrorCode::Other,
        },
        _ => AuthorizeErrorCode::Other,
    }
}

/// The authorize step's fold over [`authorize_error_from_failure`].
pub fn authorize_event(result: Result<(), AccountingFailure>) -> StepEvent {
    match result {
        Ok(()) => StepEvent::AuthorizeOk,
        Err(failure) => StepEvent::AuthorizeFailed(authorize_error_from_failure(failure)),
    }
}

/// The email step's inline arms: the server said no → `errorEmail`;
/// unreachable → `errorNetwork`. Neither moves the step.
pub fn request_link_error_message(failure: AccountingFailure) -> &'static str {
    match failure {
        AccountingFailure::Network => crate::copy::accounting::error_network(),
        // The one refusal request-link makes about a code: it does not exist.
        AccountingFailure::Refused(Some(code)) if code == "invalid_signup_code" => {
            crate::copy::accounting::error_signup_code()
        }
        // Too many requests from this network: about the caller, never the
        // address, so it may be said plainly.
        AccountingFailure::Refused(Some(code)) if code == "rate_limited" => {
            crate::copy::accounting::error_rate_limited()
        }
        AccountingFailure::Refused(_) => crate::copy::accounting::error_email(),
    }
}

/// The signup-code redeem's inline arms: `invalid_signup_code` gets its
/// own line, any other refusal reads as a bad submission, unreachable
/// reads as the network.
pub fn redeem_error_message(failure: AccountingFailure) -> &'static str {
    match failure {
        AccountingFailure::Refused(Some(code)) if code == "invalid_signup_code" => {
            crate::copy::accounting::error_signup_code()
        }
        AccountingFailure::Refused(_) => crate::copy::accounting::error_email(),
        AccountingFailure::Network => crate::copy::accounting::error_network(),
    }
}

/// The ask-for-more form's inline arms: `rate_limited` is the
/// one-open-ask throttle's copy; every other error *and* the throw
/// read as the plain failure.
pub fn feedback_error_message(failure: AccountingFailure) -> &'static str {
    match failure {
        AccountingFailure::Refused(Some(code)) if code == "rate_limited" => {
            crate::copy::accounting::error_feedback_throttled()
        }
        _ => crate::copy::accounting::error_feedback(),
    }
}

/// The ask-for-more form's client-side gate: a positive integer or nothing
/// (the empty box, fractions, zero, negatives, and non-numbers all fail
/// alike).
pub fn parse_requested_credits(raw: &str) -> Option<u32> {
    raw.trim().parse::<u32>().ok().filter(|amount| *amount > 0)
}

/// One inline form's submit state — the submitting flag and the error
/// line, kept per form.
#[derive(Clone, Copy)]
pub struct FormState {
    pub submitting: RwSignal<bool>,
    pub error: RwSignal<Option<String>>,
}

impl FormState {
    pub fn new() -> Self {
        FormState {
            submitting: RwSignal::new(false),
            error: RwSignal::new(None),
        }
    }
}

impl Default for FormState {
    fn default() -> Self {
        Self::new()
    }
}

/// The out-of-credits screen's entry-fetch state: the identity
/// line's email and whether an ask was already open at mount.
#[derive(Clone, Copy)]
pub struct OutOfCreditsState {
    pub email: RwSignal<Option<String>>,
    pub ask_open: RwSignal<bool>,
}

impl OutOfCreditsState {
    pub fn new() -> Self {
        OutOfCreditsState {
            email: RwSignal::new(None),
            ask_open: RwSignal::new(false),
        }
    }
}

impl Default for OutOfCreditsState {
    fn default() -> Self {
        Self::new()
    }
}

/// Whose account the screen is acting on, and the way out of it —
/// shared by the confirmation, the out-of-credits screen, and the
/// credits stage. The sign-out I/O lives behind the callback (the shared
/// sign-out wiring); the pressed state is this component's own, and dies
/// with it.
#[component]
pub fn AccountLine(
    #[prop(into)] email: Signal<Option<String>>,
    on_sign_out: Callback<()>,
) -> impl IntoView {
    let signing_out = RwSignal::new(false);
    view! {
        <div class="account-line">
            {move || email.get().map(|email| view! { <span>{crate::copy::accounting::signed_in_as(&email)}</span> })}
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
}

/// Account deletion, on the landing under the account line
/// (`docs/privacy.md`): quiet until opened, and the confirmation says what
/// goes, what stays, and the Soundings given up before anything happens.
/// `deleted` is the caller's, so the notice outlives the account line it
/// replaces; `on_deleted` runs after the server said yes and the local
/// session is cleared.
#[component]
pub fn DeleteAccount(
    account: RwSignal<Option<Account>>,
    deleted: RwSignal<bool>,
    on_deleted: Callback<()>,
) -> impl IntoView {
    let open = RwSignal::new(false);
    let form = FormState::new();
    let confirm = move |_| {
        form.error.set(None);
        #[cfg(target_arch = "wasm32")]
        {
            form.submitting.set(true);
            leptos::task::spawn_local(async move {
                let result = perform_delete().await;
                form.submitting.set(false);
                match result {
                    Ok(()) => {
                        open.set(false);
                        deleted.set(true);
                        on_deleted.run(());
                    }
                    Err(_) => form
                        .error
                        .set(Some(crate::copy::accounting::delete_error().to_string())),
                }
            });
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = on_deleted;
    };
    view! {
        {move || {
            deleted
                .get()
                .then(|| view! { <p class="notice" role="status">{crate::copy::accounting::deleted()}</p> })
        }}
        {move || {
            account.get().map(|account| {
                if open.get() {
                    view! {
                        <section class="account-form delete-account">
                            <h2>{crate::copy::accounting::delete_title()}</h2>
                            <p>{crate::copy::accounting::soundings_left(account.credits)}</p>
                            <p>{crate::copy::accounting::delete_body()}</p>
                            <button
                                type="button"
                                disabled=move || form.submitting.get()
                                on:click=confirm
                            >
                                {move || {
                                    if form.submitting.get() {
                                        crate::copy::accounting::deleting()
                                    } else {
                                        crate::copy::accounting::delete_confirm()
                                    }
                                }}
                            </button>
                            <button
                                type="button"
                                class="button-quiet"
                                disabled=move || form.submitting.get()
                                on:click=move |_| {
                                    form.error.set(None);
                                    open.set(false);
                                }
                            >
                                {crate::copy::accounting::delete_keep()}
                            </button>
                            {move || {
                                form.error
                                    .get()
                                    .map(|message| view! { <p class="error" role="alert">{message}</p> })
                            }}
                        </section>
                    }
                    .into_any()
                } else {
                    view! {
                        <button
                            type="button"
                            class="button-quiet delete-account-open"
                            on:click=move |_| open.set(true)
                        >
                            {crate::copy::accounting::delete_open()}
                        </button>
                    }
                    .into_any()
                }
            })
        }}
    }
}

/// The email step: address in, magic link out. Failures stay
/// inline; only the delivered `EmailSent` event moves the step.
///
/// The optional signup-code field is always shown: the shell never asks which
/// stage the gate is in, and a returning user leaves it blank. The callback
/// gets the address and whatever was typed in the field.
#[component]
pub fn EmailStep(form: FormState, on_submit: Callback<(String, String)>) -> impl IntoView {
    let email = RwSignal::new(String::new());
    let signup_code = RwSignal::new(String::new());
    view! {
        <ScreenHeading>{crate::copy::accounting::email_title()}</ScreenHeading>
        <p class="hint">{crate::copy::accounting::email_hint()}</p>
        <form class="account-form" on:submit=move |ev| {
            ev.prevent_default();
            on_submit.run((email.get_untracked(), signup_code.get_untracked()));
        }>
            <label for="accounting-email">{crate::copy::accounting::email_label()}</label>
            <input
                id="accounting-email"
                type="email"
                prop:value=move || email.get()
                on:input=move |ev| email.set(event_target_value(&ev))
            />
            <label for="accounting-signup-code">{crate::copy::accounting::redeem_label()}</label>
            <input
                id="accounting-signup-code"
                type="text"
                autocomplete="off"
                aria-describedby="accounting-signup-code-hint"
                prop:value=move || signup_code.get()
                on:input=move |ev| signup_code.set(event_target_value(&ev))
            />
            <p class="hint" id="accounting-signup-code-hint">
                {crate::copy::accounting::signup_code_hint()}
            </p>
            <button type="submit" disabled=move || form.submitting.get()>
                {move || {
                    if form.submitting.get() {
                        crate::copy::accounting::email_submitting()
                    } else {
                        crate::copy::accounting::email_submit()
                    }
                }}
            </button>
            {move || {
                form.error
                    .get()
                    .map(|message| view! { <p class="error" role="alert">{message}</p> })
            }}
        </form>
    }
}

/// The signup-code form: token-based, not DRAFT-based — one implementation
/// for the out-of-credits screen and the credits stage alike.
#[component]
pub fn RedeemSignupCode(form: FormState, on_submit: Callback<String>) -> impl IntoView {
    let signup_code = RwSignal::new(String::new());
    view! {
        <form class="account-form" on:submit=move |ev| {
            ev.prevent_default();
            on_submit.run(signup_code.get_untracked());
        }>
            <p>
                <strong>{crate::copy::accounting::redeem_heading()}</strong>
            </p>
            <label for="signup-code">{crate::copy::accounting::redeem_label()}</label>
            <input
                id="signup-code"
                type="text"
                prop:value=move || signup_code.get()
                on:input=move |ev| signup_code.set(event_target_value(&ev))
            />
            <button type="submit" disabled=move || form.submitting.get()>
                {move || {
                    if form.submitting.get() {
                        crate::copy::accounting::redeem_submitting()
                    } else {
                        crate::copy::accounting::redeem_button()
                    }
                }}
            </button>
            {move || {
                form.error
                    .get()
                    .map(|message| view! { <p class="error" role="alert">{message}</p> })
            }}
        </form>
    }
}

/// The ask-for-more form. The client-side gate runs here — a submission
/// that fails [`parse_requested_credits`] never reaches the callback —
/// and the two settled lines replace the whole form: `sent` for the
/// just-submitted moment, `already_asked` (from `feedback_pending` at
/// mount) for an ask that arrived earlier and would make "Sent." read as
/// wrong.
#[component]
pub fn FeedbackForm(
    #[prop(into)] already_asked: Signal<bool>,
    sent: RwSignal<bool>,
    form: FormState,
    on_submit: Callback<(u32, String)>,
) -> impl IntoView {
    let requested_credits = RwSignal::new(String::new());
    let message = RwSignal::new(String::new());
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        form.error.set(None);
        match parse_requested_credits(&requested_credits.get_untracked()) {
            None => form.error.set(Some(
                crate::copy::accounting::error_requested_credits_required().to_string(),
            )),
            Some(amount) => on_submit.run((amount, message.get_untracked())),
        }
    };
    move || {
        if sent.get() {
            view! { <p class="hint">{crate::copy::accounting::feedback_sent()}</p> }.into_any()
        } else if already_asked.get() {
            view! { <p class="hint">{crate::copy::accounting::feedback_open()}</p> }.into_any()
        } else {
            view! {
                <form class="account-form" on:submit=submit>
                    <p>
                        <strong>{crate::copy::accounting::request_more_heading()}</strong>
                    </p>
                    <label for="requested-credits">{crate::copy::accounting::requested_credits_label()}</label>
                    <input
                        id="requested-credits"
                        type="number"
                        min="1"
                        step="1"
                        prop:value=move || requested_credits.get()
                        on:input=move |ev| requested_credits.set(event_target_value(&ev))
                    />
                    <label for="feedback-message">{crate::copy::accounting::feedback_message_label()}</label>
                    // 1000 UTF-16 units can never exceed 3000 UTF-8 bytes,
                    // comfortably under accountingd's 4096-byte backstop —
                    // the browser stops input before the server refuses it.
                    <textarea
                        id="feedback-message"
                        maxlength="1000"
                        prop:value=move || message.get()
                        on:input=move |ev| message.set(event_target_value(&ev))
                    ></textarea>
                    <button type="submit" disabled=move || form.submitting.get()>
                        {move || {
                            if form.submitting.get() {
                                crate::copy::accounting::feedback_submitting()
                            } else {
                                crate::copy::accounting::feedback_submit()
                            }
                        }}
                    </button>
                    {move || {
                        form.error
                            .get()
                            .map(|message| view! { <p class="error" role="alert">{message}</p> })
                    }}
                </form>
            }
            .into_any()
        }
    }
}

/// The one line that says a signup code did not apply: the verify that
/// opened this session carried a code somebody else had spent first
/// The sign-in itself worked.
#[component]
pub fn CodeNotApplied(flag: RwSignal<bool>) -> impl IntoView {
    move || {
        flag.get().then(|| {
            view! {
                <p class="status" role="status">
                    {crate::copy::accounting::signup_code_not_applied()}
                </p>
            }
        })
    }
}

/// The step switch: one screen per [`Step`] kind, I/O-free — the
/// entry actions and the form submissions live behind the callbacks,
/// exactly the [`crate::initiator::InitiatorView`] posture one level
/// down.
#[component]
pub fn CheckoutStepView(
    step: RwSignal<Step>,
    on_event: Callback<StepEvent>,
    on_sign_out: Callback<()>,
    email_form: FormState,
    on_request_link: Callback<(String, String)>,
    /// Set when the verify that opened this session reported its signup
    /// code was spent by somebody else first: the next screen says so.
    code_not_applied: RwSignal<bool>,
    redeem_form: FormState,
    on_redeem: Callback<String>,
    feedback_form: FormState,
    feedback_sent: RwSignal<bool>,
    on_feedback: Callback<(u32, String)>,
    oc: OutOfCreditsState,
) -> impl IntoView {
    move || match step.get() {
        Step::Verifying { .. } => {
            view! { <p class="status">{crate::copy::accounting::verifying()}</p> }.into_any()
        }
        Step::LoadingAccount => {
            view! { <p class="status">{crate::copy::accounting::loading_account()}</p> }.into_any()
        }
        Step::Confirm { email, credits } => view! {
            <CodeNotApplied flag=code_not_applied />
            <AccountLine
                email=Signal::derive(move || email.clone())
                on_sign_out=on_sign_out
            />
            <ScreenHeading>{crate::copy::accounting::confirm_title()}</ScreenHeading>
            <p>{crate::copy::accounting::confirm_balance(credits)}</p>
            <button type="button" on:click=move |_| on_event.run(StepEvent::ConfirmSpend)>
                {crate::copy::accounting::confirm_button()}
            </button>
        }
        .into_any(),
        Step::Authorizing => {
            view! { <p class="status">{crate::copy::accounting::authorizing()}</p> }.into_any()
        }
        Step::Email => view! { <EmailStep form=email_form on_submit=on_request_link /> }.into_any(),
        Step::CheckEmail => view! {
            <ScreenHeading>{crate::copy::accounting::check_email_title()}</ScreenHeading>
            <p class="hint">{crate::copy::accounting::check_email_hint()}</p>
            <p class="hint">{crate::copy::accounting::check_email_junk()}</p>
            <p class="hint">{crate::copy::accounting::check_email_new_here()}</p>
        }
        .into_any(),
        Step::VerifyError => view! {
            <p class="error" role="alert">{crate::copy::accounting::error_verify()}</p>
            <button type="button" on:click=move |_| on_event.run(StepEvent::RequestNewLink)>
                {crate::copy::accounting::request_new_link()}
            </button>
        }
        .into_any(),
        Step::AccountError => view! {
            <p class="error" role="alert">{crate::copy::accounting::error_network()}</p>
            <button type="button" on:click=move |_| on_event.run(StepEvent::Retry)>
                {crate::copy::accounting::retry()}
            </button>
        }
        .into_any(),
        Step::AuthorizeError { message, retryable } => {
            // The step carried the key; the copy resolves here.
            let text = match message {
                AuthorizeErrorMessage::WrongState => crate::copy::accounting::error_wrong_state(),
                AuthorizeErrorMessage::SettleUnavailable => {
                    crate::copy::accounting::error_settle_unavailable()
                }
                AuthorizeErrorMessage::Other => crate::copy::accounting::error_authorize(),
            };
            view! {
                <p class="error" role="alert">{text}</p>
                // The retry control renders only on the retryable
                // error; the non-retryable one has nothing to press.
                {retryable
                    .then(|| {
                        view! {
                            <button type="button" on:click=move |_| on_event.run(StepEvent::Retry)>
                                {crate::copy::accounting::retry()}
                            </button>
                        }
                    })}
            }
            .into_any()
        }
        Step::OutOfCredits => view! {
            <CodeNotApplied flag=code_not_applied />
            <AccountLine email=oc.email on_sign_out=on_sign_out />
            <ScreenHeading>{crate::copy::accounting::out_of_credits_title()}</ScreenHeading>
            <p>{crate::copy::accounting::out_of_credits_body()}</p>
            <RedeemSignupCode form=redeem_form on_submit=on_redeem />
            <FeedbackForm
                already_asked=oc.ask_open
                sent=feedback_sent
                form=feedback_form
                on_submit=on_feedback
            />
        }
        .into_any(),
    }
}

/// A [`CheckoutStepView`] with inert callbacks and fresh form state:
/// the render tests' entry for a given step, and nothing else.
pub fn detached_checkout_view(step: Step) -> impl IntoView {
    view! {
        <CheckoutStepView
            step=RwSignal::new(step)
            on_event=Callback::new(|_| {})
            on_sign_out=Callback::new(|()| {})
            email_form=FormState::new()
            on_request_link=Callback::new(|_| {})
            code_not_applied=RwSignal::new(false)
            redeem_form=FormState::new()
            on_redeem=Callback::new(|_| {})
            feedback_form=FormState::new()
            feedback_sent=RwSignal::new(false)
            on_feedback=Callback::new(|_| {})
            oc=OutOfCreditsState::new()
        />
    }
}

/// The accounting checkout, whole: the step machine over the real seams.
/// Self-contained — the initial step consumes the verify hash, the
/// entry-action steps act via the typed client, and the ordered
/// [`crate::checkout_step::StepEffects`] land on the storage twins. On
/// native the storage reads are absent and no entry action runs, so the
/// ssr render is the email step.
#[component]
pub fn AccountingCheckout(
    data: CreateSoundingResponse,
    on_succeeded: Callback<()>,
) -> impl IntoView {
    let step = RwSignal::new(initial_step(
        crate::accounting_storage::take_verify_token(),
        crate::accounting_storage::get_session_token().is_some(),
    ));
    let email_form = FormState::new();
    let code_not_applied = RwSignal::new(false);
    let redeem_form = FormState::new();
    let feedback_form = FormState::new();
    let feedback_sent = RwSignal::new(false);
    let oc = OutOfCreditsState::new();
    // The stale-outcome guard's async half: every step move bumps the
    // generation, and an entry action's outcome is delivered only if
    // the step has not moved since it was spawned.
    let generation = StoredValue::new(0u64);

    // One event through the machine (the success exit included): apply,
    // execute the ordered effects against the storage twins, then move
    // the step — only when it actually moved, so an entry action never
    // re-fires off a stay.
    let apply_now = move |event: StepEvent| {
        // A late outcome — a fetch that lands after success moved the
        // stage — finds this component disposed; there is no step left
        // to apply it to, and a plain read would panic.
        let Some(current) = step.try_get_untracked() else {
            return;
        };
        let (outcome, effects) = apply(&current, event);
        if let Some(token) = effects.set_session_token {
            crate::accounting_storage::set_session_token(&token);
        }
        if effects.clear_session_token {
            crate::accounting_storage::clear_session_token();
        }
        if effects.clear_pending_checkout {
            crate::accounting_storage::clear_pending_checkout();
        }
        match outcome {
            StepOutcome::Succeeded => on_succeeded.run(()),
            StepOutcome::Next(next) => {
                if next != current {
                    generation.update_value(|generation| *generation += 1);
                    step.set(next);
                }
            }
        }
    };

    // The entry actions (verify, account load and authorize, plus the
    // out-of-credits screen's best-effort fetch): `verifying`,
    // `loading-account` and `authorizing` are the only steps that act
    // on entry rather than waiting on the user.
    #[cfg(target_arch = "wasm32")]
    let sounding_id = data.sounding_id.clone();
    #[cfg(not(target_arch = "wasm32"))]
    let _ = &data;
    Effect::new(move |_| {
        let current = step.get();
        #[cfg(target_arch = "wasm32")]
        {
            let expected = generation.get_value();
            let deliver = move |event: StepEvent| {
                // try_: the same late-outcome case as apply_now — a disposed
                // generation means the whole checkout is gone, so no outcome
                // is current any more.
                if generation.try_get_value() == Some(expected) {
                    apply_now(event);
                }
            };
            match current {
                Step::Verifying { token } => leptos::task::spawn_local(async move {
                    let result = client::verify(&token).await;
                    if let Ok(verified) = &result {
                        code_not_applied.set(verified.signup_code_applied == Some(false));
                    }
                    deliver(verify_event(result));
                }),
                Step::LoadingAccount => match crate::accounting_storage::get_session_token() {
                    None => apply_now(StepEvent::NoStoredToken),
                    Some(token) => leptos::task::spawn_local(async move {
                        deliver(me_event(client::me(&token).await));
                    }),
                },
                Step::Authorizing => match crate::accounting_storage::get_session_token() {
                    None => apply_now(StepEvent::NoStoredToken),
                    Some(token) => {
                        let sounding_id = sounding_id.clone();
                        leptos::task::spawn_local(async move {
                            deliver(authorize_event(
                                client::authorize_sounding(&token, &sounding_id).await,
                            ));
                        })
                    }
                },
                // One best-effort `me` on entry — success populates the
                // identity line and the open-ask flag, a dead session
                // falls back to email entry, a throw costs only the
                // line. Handled here rather than through the machine
                // because success and throw both stay put.
                Step::OutOfCredits => {
                    if let Some(token) = crate::accounting_storage::get_session_token() {
                        leptos::task::spawn_local(async move {
                            match client::me(&token).await {
                                Ok(account) => {
                                    if generation.try_get_value() == Some(expected) {
                                        oc.email.set(Some(account.email));
                                        oc.ask_open.set(account.feedback_pending);
                                    }
                                }
                                Err(AccountingFailure::Refused(Some(code)))
                                    if code == "invalid_token" =>
                                {
                                    deliver(StepEvent::MeInvalidToken);
                                }
                                Err(_) => {}
                            }
                        });
                    }
                }
                _ => {}
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = current;
    });

    // The email submission — failures stay inline, only success
    // delivers `EmailSent`. The submitting flag is reset when the call
    // settles, as the stub settle's flag is.
    let on_request_link = Callback::new(move |(email, signup_code): (String, String)| {
        #[cfg(target_arch = "wasm32")]
        {
            email_form.error.set(None);
            email_form.submitting.set(true);
            leptos::task::spawn_local(async move {
                let result = client::request_link(&email, &signup_code).await;
                email_form.submitting.set(false);
                match result {
                    Ok(()) => apply_now(StepEvent::EmailSent),
                    Err(failure) => email_form
                        .error
                        .set(Some(request_link_error_message(failure).to_string())),
                }
            });
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = (email, signup_code);
    });

    // The signup-code redeem on this screen: a redeem re-routes on the
    // fresh balance.
    let on_redeem = Callback::new(move |code: String| {
        #[cfg(target_arch = "wasm32")]
        submit_redeem(
            redeem_form,
            code,
            Callback::new(move |()| apply_now(StepEvent::RedeemSucceeded)),
        );
        #[cfg(not(target_arch = "wasm32"))]
        let _ = code;
    });

    let on_feedback = Callback::new(move |(amount, message): (u32, String)| {
        #[cfg(target_arch = "wasm32")]
        submit_feedback(feedback_form, feedback_sent, amount, message);
        #[cfg(not(target_arch = "wasm32"))]
        let _ = (amount, message);
    });

    // The shared sign-out wiring — best-effort logout, the local
    // clear regardless, then the aftermath event routes to email.
    let on_sign_out = Callback::new(move |()| {
        #[cfg(target_arch = "wasm32")]
        leptos::task::spawn_local(async move {
            perform_sign_out().await;
            apply_now(StepEvent::SignedOut);
        });
    });

    view! {
        <CheckoutStepView
            step=step
            on_event=Callback::new(apply_now)
            on_sign_out=on_sign_out
            email_form=email_form
            on_request_link=on_request_link
            code_not_applied=code_not_applied
            redeem_form=redeem_form
            on_redeem=on_redeem
            feedback_form=feedback_form
            feedback_sent=feedback_sent
            on_feedback=on_feedback
            oc=oc
        />
    }
}

/// The credits stage: reached only from the landing's zero-credits
/// banner. Token-based, not DRAFT-based — the same [`AccountLine`],
/// [`RedeemSignupCode`] and [`FeedbackForm`] as the checkout's
/// out-of-credits screen, over the shell's lifted account state.
#[component]
pub fn CreditsView(
    account: RwSignal<Option<Account>>,
    on_event: Callback<StageEvent>,
) -> impl IntoView {
    let redeem_form = FormState::new();
    let feedback_form = FormState::new();
    let feedback_sent = RwSignal::new(false);
    let email = Signal::derive(move || account.get().map(|account| account.email));
    let already_asked = Signal::derive(move || {
        account
            .get()
            .is_some_and(|account| account.feedback_pending)
    });
    // The credits view's sign-out: the same shared wiring as the
    // checkout's, with the stage machine routing the aftermath
    // home.
    let on_sign_out = Callback::new(move |()| {
        #[cfg(target_arch = "wasm32")]
        leptos::task::spawn_local(async move {
            perform_sign_out().await;
            on_event.run(StageEvent::SignedOut);
        });
    });
    let on_redeem = Callback::new(move |code: String| {
        #[cfg(target_arch = "wasm32")]
        submit_redeem(
            redeem_form,
            code,
            Callback::new(move |()| on_event.run(StageEvent::Redeemed)),
        );
        #[cfg(not(target_arch = "wasm32"))]
        let _ = code;
    });
    let on_feedback = Callback::new(move |(amount, message): (u32, String)| {
        #[cfg(target_arch = "wasm32")]
        submit_feedback(feedback_form, feedback_sent, amount, message);
        #[cfg(not(target_arch = "wasm32"))]
        let _ = (amount, message);
    });
    view! {
        <AccountLine email=email on_sign_out=on_sign_out />
        <button
            type="button"
            class="button-quiet"
            on:click=move |_| on_event.run(StageEvent::Back)
        >
            {crate::copy::landing::back()}
        </button>
        <ScreenHeading>{crate::copy::accounting::out_of_credits_title()}</ScreenHeading>
        <p>{crate::copy::accounting::out_of_credits_body()}</p>
        <RedeemSignupCode form=redeem_form on_submit=on_redeem />
        <FeedbackForm
            already_asked=already_asked
            sent=feedback_sent
            form=feedback_form
            on_submit=on_feedback
        />
    }
}

/// The shell's account fetch: quiet on *every* failure — no token,
/// a refusal, a throw all read as "no account to show". This call
/// informs; the checkout enforces.
#[cfg(target_arch = "wasm32")]
pub async fn fetch_account() -> Option<Account> {
    let token = crate::accounting_storage::get_session_token()?;
    client::me(&token).await.ok()
}

/// Sign-out: best-effort logout — errors swallowed, the server side
/// runs out its own 30-day clock — then the local clear
/// unconditionally. Never touches the pending-checkout record.
#[cfg(target_arch = "wasm32")]
pub async fn perform_sign_out() {
    if let Some(token) = crate::accounting_storage::get_session_token() {
        client::logout(&token).await;
    }
    crate::accounting_storage::clear_session_token();
}

/// Deletion: the server first, and only on its yes the local clear — a
/// failure leaves the stored session as it was, to try again.
#[cfg(target_arch = "wasm32")]
pub async fn perform_delete() -> Result<(), AccountingFailure> {
    let Some(token) = crate::accounting_storage::get_session_token() else {
        return Err(AccountingFailure::Refused(None));
    };
    let result = client::delete_account(&token).await;
    if result.is_ok() {
        crate::accounting_storage::clear_session_token();
    }
    result
}

/// The signup-code redeem's submit wiring, shared by the
/// out-of-credits screen and the credits stage: token read at
/// submit — absent means the inline authorize error without a
/// request ever leaving.
#[cfg(target_arch = "wasm32")]
fn submit_redeem(form: FormState, code: String, on_redeemed: Callback<()>) {
    form.error.set(None);
    let Some(token) = crate::accounting_storage::get_session_token() else {
        form.error
            .set(Some(crate::copy::accounting::error_authorize().to_string()));
        return;
    };
    form.submitting.set(true);
    leptos::task::spawn_local(async move {
        let result = client::redeem_signup_code(&token, &code).await;
        form.submitting.set(false);
        match result {
            Ok(()) => on_redeemed.run(()),
            Err(failure) => form
                .error
                .set(Some(redeem_error_message(failure).to_string())),
        }
    });
}

/// The ask-for-more form's submit wiring, shared likewise (the client-side
/// gate already ran in [`FeedbackForm`]).
#[cfg(target_arch = "wasm32")]
fn submit_feedback(form: FormState, sent: RwSignal<bool>, amount: u32, message: String) {
    form.error.set(None);
    let Some(token) = crate::accounting_storage::get_session_token() else {
        form.error
            .set(Some(crate::copy::accounting::error_authorize().to_string()));
        return;
    };
    form.submitting.set(true);
    leptos::task::spawn_local(async move {
        let result = client::submit_feedback(&token, amount, &message).await;
        form.submitting.set(false);
        match result {
            Ok(()) => sent.set(true),
            Err(failure) => form
                .error
                .set(Some(feedback_error_message(failure).to_string())),
        }
    });
}

#[cfg(target_arch = "wasm32")]
mod client {
    //! The typed accounting client on the fetch backend, the way `api.rs` runs
    //! the relay client: same-origin base URL, the bearer token in sensitive
    //! default headers via the seam `api.rs` already built, every wire outcome
    //! folded onto [`AccountingFailure`] here and nowhere else. None of the
    //! eleven endpoints is WS-shaped, so there is no target fence in the
    //! generated crate.

    use accounting_client::types;

    use super::{AccountingFailure, VerifiedSession};
    use crate::api::web::{bearer_http, origin};
    use crate::stage::Account;

    /// The client with no capability: request-link and verify are the
    /// calls made before any session exists.
    fn unauthenticated() -> Result<accounting_client::Client, AccountingFailure> {
        let origin = origin().map_err(|_| AccountingFailure::Network)?;
        Ok(accounting_client::Client::new(&origin))
    }

    /// The client a session token rides, built per call like the relay
    /// client's.
    fn client(token: &str) -> Result<accounting_client::Client, AccountingFailure> {
        let origin = origin().map_err(|_| AccountingFailure::Network)?;
        let http = bearer_http(token).map_err(|_| AccountingFailure::Network)?;
        Ok(accounting_client::Client::new_with_client(&origin, http))
    }

    /// The generated error folded onto the seam's split: only a request
    /// that never got an answer is `Network`; an error response carries
    /// its `errorCode`; everything else the server said — an
    /// undocumented status, an unparseable body — is a refusal with no
    /// code.
    fn classify(e: accounting_client::Error<types::Error>) -> AccountingFailure {
        match e {
            accounting_client::Error::CommunicationError(_) => AccountingFailure::Network,
            accounting_client::Error::ErrorResponse(rv) => {
                AccountingFailure::Refused(rv.into_inner().error_code)
            }
            _ => AccountingFailure::Refused(None),
        }
    }

    /// progenitor's `Account`, field for field (the `api.rs` mapping
    /// posture: at this seam and nowhere else).
    fn account(account: types::Account) -> Account {
        Account {
            email: account.email,
            credits: account.credits,
            feedback_pending: account.feedback_pending,
        }
    }

    /// The code field's text goes as typed; a blank field sends none, which
    /// is a returning user's sign-in and not a wrong code.
    pub async fn request_link(email: &str, signup_code: &str) -> Result<(), AccountingFailure> {
        let signup_code = signup_code.trim();
        unauthenticated()?
            .request_link()
            .body(types::RequestLinkRequest {
                email: email.to_string(),
                signup_code: (!signup_code.is_empty()).then(|| signup_code.to_string()),
            })
            .send()
            .await
            .map(|_| ())
            .map_err(classify)
    }

    pub async fn verify(token: &str) -> Result<VerifiedSession, AccountingFailure> {
        unauthenticated()?
            .verify()
            .body(types::VerifyRequest {
                token: token.to_string(),
            })
            .send()
            .await
            .map(|response| {
                let response = response.into_inner();
                VerifiedSession {
                    session_token: response.session_token,
                    account: account(response.account),
                    signup_code_applied: response.signup_code_applied,
                }
            })
            .map_err(classify)
    }

    pub async fn me(token: &str) -> Result<Account, AccountingFailure> {
        client(token)?
            .me()
            .send()
            .await
            .map(|response| account(response.into_inner()))
            .map_err(classify)
    }

    /// Best-effort by construction: the one caller ignores the result
    /// (the local session clears regardless).
    pub async fn logout(token: &str) {
        let Ok(client) = client(token) else { return };
        let _ = client.logout().send().await;
    }

    pub async fn delete_account(token: &str) -> Result<(), AccountingFailure> {
        client(token)?
            .delete_account()
            .send()
            .await
            .map(|_| ())
            .map_err(classify)
    }

    pub async fn authorize_sounding(
        token: &str,
        sounding_id: &str,
    ) -> Result<(), AccountingFailure> {
        client(token)?
            .authorize_sounding()
            .sounding_id(sounding_id)
            .send()
            .await
            .map(|_| ())
            .map_err(classify)
    }

    pub async fn redeem_signup_code(token: &str, code: &str) -> Result<(), AccountingFailure> {
        client(token)?
            .redeem_signup_code()
            .body(types::RedeemSignupCodeRequest {
                code: code.to_string(),
            })
            .send()
            .await
            .map(|_| ())
            .map_err(classify)
    }

    pub async fn submit_feedback(
        token: &str,
        requested_credits: u32,
        message: &str,
    ) -> Result<(), AccountingFailure> {
        client(token)?
            .submit_feedback()
            .body(types::FeedbackRequest {
                message: message.to_string(),
                requested_credits,
            })
            .send()
            .await
            .map(|_| ())
            .map_err(classify)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account(credits: i64) -> Account {
        Account {
            email: "initiator@example.test".into(),
            credits,
            feedback_pending: false,
        }
    }

    /// The verify step's fold: success carries the session and routes on the
    /// verify response's own balance; every failure — coded, uncoded,
    /// network — is the one verify-error event.
    #[test]
    fn verify_folds_success_and_every_failure() {
        assert_eq!(
            verify_event(Ok(VerifiedSession {
                session_token: "sess".into(),
                account: account(2),
                signup_code_applied: None,
            })),
            StepEvent::VerifyOk {
                session_token: "sess".into(),
                email: Some("initiator@example.test".into()),
                credits: 2,
            }
        );
        for failure in [
            AccountingFailure::Refused(Some("invalid_link".into())),
            AccountingFailure::Refused(None),
            AccountingFailure::Network,
        ] {
            assert_eq!(verify_event(Err(failure)), StepEvent::VerifyFailed);
        }
    }

    /// The account load's fold: `invalid_token` is the dead session; any other
    /// refusal and the throw are the account-error.
    #[test]
    fn me_folds_the_dead_session_apart_from_the_rest() {
        assert_eq!(
            me_event(Ok(account(3))),
            StepEvent::MeOk {
                email: "initiator@example.test".into(),
                credits: 3,
            }
        );
        assert_eq!(
            me_event(Err(AccountingFailure::Refused(Some(
                "invalid_token".into()
            )))),
            StepEvent::MeInvalidToken
        );
        assert_eq!(
            me_event(Err(AccountingFailure::Refused(Some("other".into())))),
            StepEvent::MeFailed
        );
        assert_eq!(
            me_event(Err(AccountingFailure::Refused(None))),
            StepEvent::MeFailed
        );
        assert_eq!(
            me_event(Err(AccountingFailure::Network)),
            StepEvent::MeFailed
        );
    }

    /// The authorize step's vocabulary: the four named codes, with the
    /// default arm and the throw both `Other`.
    #[test]
    fn authorize_maps_the_closed_vocabulary() {
        let refused = |code: &str| AccountingFailure::Refused(Some(code.into()));
        assert_eq!(
            authorize_error_from_failure(refused("invalid_token")),
            AuthorizeErrorCode::InvalidToken
        );
        assert_eq!(
            authorize_error_from_failure(refused("insufficient_credits")),
            AuthorizeErrorCode::InsufficientCredits
        );
        assert_eq!(
            authorize_error_from_failure(refused("wrong_state")),
            AuthorizeErrorCode::WrongState
        );
        assert_eq!(
            authorize_error_from_failure(refused("settle_unavailable")),
            AuthorizeErrorCode::SettleUnavailable
        );
        assert_eq!(
            authorize_error_from_failure(refused("something_else")),
            AuthorizeErrorCode::Other
        );
        assert_eq!(
            authorize_error_from_failure(AccountingFailure::Refused(None)),
            AuthorizeErrorCode::Other
        );
        assert_eq!(
            authorize_error_from_failure(AccountingFailure::Network),
            AuthorizeErrorCode::Other
        );
        assert_eq!(authorize_event(Ok(())), StepEvent::AuthorizeOk);
        assert_eq!(
            authorize_event(Err(refused("wrong_state"))),
            StepEvent::AuthorizeFailed(AuthorizeErrorCode::WrongState)
        );
    }

    /// The inline error lines, arm by arm — each form's
    /// split is its own.
    #[test]
    fn the_inline_error_messages_pick_their_arms() {
        let refused = |code: &str| AccountingFailure::Refused(Some(code.into()));
        assert_eq!(
            request_link_error_message(refused("anything")),
            crate::copy::accounting::error_email()
        );
        assert_eq!(
            request_link_error_message(AccountingFailure::Network),
            crate::copy::accounting::error_network()
        );
        assert_eq!(
            request_link_error_message(refused("rate_limited")),
            crate::copy::accounting::error_rate_limited()
        );
        assert_eq!(
            redeem_error_message(refused("invalid_signup_code")),
            crate::copy::accounting::error_signup_code()
        );
        assert_eq!(
            redeem_error_message(refused("other")),
            crate::copy::accounting::error_email()
        );
        assert_eq!(
            redeem_error_message(AccountingFailure::Network),
            crate::copy::accounting::error_network()
        );
        assert_eq!(
            feedback_error_message(refused("rate_limited")),
            crate::copy::accounting::error_feedback_throttled()
        );
        assert_eq!(
            feedback_error_message(refused("other")),
            crate::copy::accounting::error_feedback()
        );
        // An unanswered request reads as the plain failure, not the network.
        assert_eq!(
            feedback_error_message(AccountingFailure::Network),
            crate::copy::accounting::error_feedback()
        );
    }

    /// The ask-for-more form's client-side gate: a positive integer or nothing.
    #[test]
    fn the_requested_credits_gate_takes_positive_integers_only() {
        assert_eq!(parse_requested_credits("3"), Some(3));
        assert_eq!(parse_requested_credits(" 12 "), Some(12));
        assert_eq!(parse_requested_credits("1"), Some(1));
        assert_eq!(parse_requested_credits("0"), None);
        assert_eq!(parse_requested_credits("-1"), None);
        assert_eq!(parse_requested_credits("2.5"), None);
        assert_eq!(parse_requested_credits(""), None);
        assert_eq!(parse_requested_credits("many"), None);
    }
}
