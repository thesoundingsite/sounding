//! The session screens — thin rendering over [`Screen`], one component per
//! kind. The shipped CSS (`web/src/styles.css`) is the spec for every
//! element, class and ordering here. No orchestration: the decision lives in
//! `compute_screen`, the driving in the interactive driver; a component only
//! renders payloads and forwards gate presses.
//!
//! [`Screen`]: sounding_web_run::screen::RunScreen

use leptos::prelude::*;
use sounding_protocol_core::{Party, Role, Sas};
use sounding_web_prefs::brand::HeroLogo;
use sounding_web_run::screen::RunScreen;

use crate::bound::validate_bound;

/// The one heading a screen has: every screen renders exactly one `h1`,
/// focusable by script (`tabindex="-1"`) and focused as soon as it is in the
/// DOM, so a screen reader lands on the new screen's title when the stage
/// changes — both stage switches replace `<main>`'s contents whole, and nothing
/// else tells assistive tech that the page moved on. In-screen sub-headings are
/// `h2`.
#[component]
pub fn ScreenHeading(
    #[prop(optional)] class: Option<&'static str>,
    children: Children,
) -> impl IntoView {
    let node = NodeRef::<leptos::html::H1>::new();
    focus_on_mount(node);
    // Two arms rather than an optional attribute: an absent class
    // renders as `class=""` otherwise.
    match class {
        Some(class) => {
            view! { <h1 tabindex="-1" class=class node_ref=node>{children()}</h1> }.into_any()
        }
        None => view! { <h1 tabindex="-1" node_ref=node>{children()}</h1> }.into_any(),
    }
}

/// Move focus to the heading once it exists — the browser half of the
/// rule above. Programmatic focus on an `h1` is not a tab stop (the
/// negative tabindex), so the keyboard order is untouched.
#[cfg(target_arch = "wasm32")]
fn focus_on_mount(node: NodeRef<leptos::html::H1>) {
    Effect::new(move |_| {
        if let Some(heading) = node.get() {
            let _ = heading.focus();
        }
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn focus_on_mount(_node: NodeRef<leptos::html::H1>) {
    // The ssr render has no DOM to focus.
}

/// The shell's one live region: a `role="status"` element mounted once, whose
/// text is whatever a screen last said — the status line, the confirmed banner,
/// the result headline, the copy button's outcome. One persistent region
/// because an element inserted *with* a new screen is not reliably announced,
/// however it is labelled; the screens themselves carry no live roles. Provided
/// as context by the shell; a screen speaks through [`announce`], which is a
/// no-op wherever no shell provided one (the render tests' detached views).
#[derive(Clone, Copy)]
pub struct LiveRegion(RwSignal<String>);

impl LiveRegion {
    /// Provide a fresh region to everything under the current owner, and
    /// hand it back — the shell mounts [`LiveRegionView`] over it, the
    /// tests read [`LiveRegion::text`].
    pub fn provide() -> LiveRegion {
        let region = LiveRegion(RwSignal::new(String::new()));
        provide_context(region);
        region
    }

    /// What the region says right now.
    pub fn text(&self) -> String {
        self.0.get_untracked()
    }
}

/// Say `text` through the shell's region. Setting the same text again is
/// not a change, so it is not re-announced; the screens' lines differ
/// from one another, which is all the flow needs.
pub fn announce(text: impl Into<String>) {
    if let Some(region) = use_context::<LiveRegion>() {
        region.0.set(text.into());
    }
}

/// The region's element — off the page (`.visually-hidden`), polite, and
/// mounted exactly once by each entry's shell.
#[component]
pub fn LiveRegionView() -> impl IntoView {
    let region = expect_context::<LiveRegion>();
    view! {
        <div class="visually-hidden" role="status" aria-live="polite">{move || region.0.get()}</div>
    }
}

/// One status line (a status-only screen's whole markup): the line is
/// the whole screen, so it is also the screen's heading — `h1.status`,
/// the stylesheet's `.status` size on the heading element — and what
/// the shell's live region says.
#[component]
pub fn StatusLine(text: &'static str) -> impl IntoView {
    announce(text);
    view! { <ScreenHeading class="status">{text}</ScreenHeading> }
}

/// Where the check-words box's heading sits in its screen's outline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxHeading {
    /// The screen's own heading — step 1, where the box is the screen.
    Screen,
    /// A section under the screen's heading — the create form.
    Section,
    /// None — the mismatch screen's heading already says what the box is for.
    Hidden,
}

/// The check-words box: one editable component, under a "Before you
/// begin" heading. The value it holds is never derived or validated
/// here — the code is input, not state.
#[component]
pub fn CodeBox(
    value: RwSignal<String>,
    #[prop(optional)] hint: Option<String>,
    #[prop(default = BoxHeading::Section)] heading: BoxHeading,
) -> impl IntoView {
    view! {
        <div class="code-box">
            {match heading {
                BoxHeading::Screen => Some(
                    view! { <ScreenHeading>{sounding_web_copy::code_box::heading()}</ScreenHeading> }.into_any(),
                ),
                BoxHeading::Section => Some(view! { <h2>{sounding_web_copy::code_box::heading()}</h2> }.into_any()),
                BoxHeading::Hidden => None,
            }}
            <label for="code-input">{sounding_web_copy::code_box::label()}</label>
            <input
                id="code-input"
                type="text"
                autocomplete="off"
                class="code-input"
                prop:value=move || value.get()
                on:input=move |ev| value.set(event_target_value(&ev))
            />
            // The hint guard: absent or empty renders no element at
            // all, not an empty one (the Initiator's no-hint arm
            // arrives as the empty sentinel through ConfirmStep).
            {hint
                .filter(|hint| !hint.is_empty())
                .map(|hint| view! { <p class="hint">{hint}</p> })}
        </div>
    }
}

/// Step 1: the box plus the confirm control, gated non-empty
/// (docs/product.md §2.6). The render tests find the control by its
/// `.confirm-button` class.
#[component]
pub fn ConfirmStep(
    code: RwSignal<String>,
    on_confirm: Callback<String>,
    #[prop(optional)] hint: Option<String>,
) -> impl IntoView {
    view! {
        // An absent hint rides through as the empty sentinel; the box's
        // truthiness guard renders nothing for it.
        <CodeBox value=code hint=hint.unwrap_or_default() heading=BoxHeading::Screen />
        <button
            type="button"
            class="confirm-button"
            disabled=move || code.get().trim().is_empty()
            on:click=move |_| on_confirm.run(code.get_untracked())
        >
            {sounding_web_copy::confirm_step::confirm()}
        </button>
    }
}

/// The persistent confirmed-channel banner:
/// claims exactly the channel, nothing more. Announced through the
/// shell's region rather than a live role of its own: it arrives with
/// the screen, and an element inserted live is not reliably read.
#[component]
pub fn ConfirmedBanner() -> impl IntoView {
    announce(sounding_web_copy::banner::confirmed());
    view! { <p class="banner">{sounding_web_copy::banner::confirmed()}</p> }
}

/// Step 2: the Bound form — autocomplete off, numeric inputmode, the
/// never-leaves-your-device hint, the tie fine print — under the
/// screen's heading. Validation is [`validate_bound`]; on success the
/// value goes to the gate. The input is described by the privacy hint,
/// the unit hint and the error line (all by id), is marked invalid while
/// the error is set, and carries no placeholder — the label already names
/// it.
#[component]
pub fn BoundEntry(
    role: Role,
    on_submit: Callback<u64>,
    /// An earlier attempt was lost before the comparison finished: say the
    /// run is starting again.
    #[prop(default = false)]
    retried: bool,
    /// The validation error, if any; a prop so the render tests can
    /// show the invalid state.
    #[prop(default = RwSignal::new(None))]
    error: RwSignal<Option<String>>,
) -> impl IntoView {
    let value = RwSignal::new(String::new());
    view! {
        <ScreenHeading>{sounding_web_copy::bound_entry::title(role)}</ScreenHeading>
        {retried.then(|| view! { <p class="hint">{sounding_web_copy::bound_entry::retry_note()}</p> })}
        <p id="bound-privacy" class="hint private">{sounding_web_copy::bound_entry::privacy()}</p>
        <form
            class="bound-form"
            on:submit=move |ev| {
                ev.prevent_default();
                match validate_bound(&value.get_untracked()) {
                    Ok(bound) => {
                        error.set(None);
                        on_submit.run(bound);
                    }
                    Err(message) => error.set(Some(message)),
                }
            }
        >
            <label for="bound-input">{sounding_web_copy::bound_entry::label(role)}</label>
            <p id="bound-hint" class="hint">{sounding_web_copy::bound_entry::hint()}</p>
            <input
                id="bound-input"
                type="text"
                inputmode="numeric"
                autocomplete="off"
                class="bound-input"
                aria-describedby="bound-privacy bound-hint bound-error"
                aria-invalid=move || error.get().map(|_| "true")
                prop:value=move || value.get()
                on:input=move |ev| value.set(event_target_value(&ev))
            />
            <button type="submit">{sounding_web_copy::bound_entry::submit(role)}</button>
            <p id="bound-error" class="error" role="alert">{move || error.get().unwrap_or_default()}</p>
        </form>
        <p class="hint fine-print">{sounding_web_copy::bound_entry::tie_fine_print()}</p>
    }
}

/// The four-word SAS: purely display.
#[component]
pub fn SasWords(words: Sas, caption: String) -> impl IntoView {
    view! {
        <div class="sas">
            <p class="sas-words">{words.words().join(sounding_web_copy::format::list_separator())}</p>
            <p class="hint fine-print">{caption}</p>
        </div>
    }
}

/// The result screen: exactly two states, identical
/// layout regardless of role; the answer is the hero, the SAS and the
/// retention claim are receipts under it.
#[component]
pub fn ResultScreen(
    deal_possible: bool,
    sas: Option<Sas>,
    /// The retention claim and the links under the answer: what is true
    /// of them depends on who carried the run.
    receipt: AnyView,
    #[prop(default = "/")] restart_href: &'static str,
) -> impl IntoView {
    let message = if deal_possible {
        sounding_web_copy::result::deal_possible()
    } else {
        sounding_web_copy::result::no_deal()
    };
    let next = if deal_possible {
        sounding_web_copy::result::next_yes()
    } else {
        sounding_web_copy::result::next_no()
    };
    // The answer is what the wait was for: the region says it as well
    // as the heading taking focus.
    announce(message);
    view! {
        <ScreenHeading class="result-headline">{message}</ScreenHeading>
        <p class="hint">{sounding_web_copy::result::based_on_inputs()}</p>
        <p class="hint">{next}</p>
        {sas.map(|sas| view! { <SasWords words=sas caption=sounding_web_copy::result::sas_caption().to_string() /> })}
        <p class="hint fine-print">{receipt}</p>
        <a href=restart_href class="restart">{sounding_web_copy::result::rerun_cta()}</a>
    }
}

/// One terminal-outcome screen's shared shape: a
/// heading, the honest hint, and the restart link.
#[component]
pub fn OutcomeScreen(
    title: &'static str,
    hint: &'static str,
    #[prop(default = "/")] restart_href: &'static str,
) -> impl IntoView {
    view! {
        <ScreenHeading>{title}</ScreenHeading>
        <p class="hint">{hint}</p>
        <a href=restart_href class="restart">{sounding_web_copy::outcomes::restart()}</a>
    }
}

/// The check-words mismatch: distinct from a network failure — retype
/// and retry, until the sounding-wide lockout is spent.
#[component]
pub fn CodeMismatch(
    can_retry: bool,
    code: RwSignal<String>,
    on_retry: Callback<String>,
) -> impl IntoView {
    view! {
        <ScreenHeading>{sounding_web_copy::outcomes::mismatch_title()}</ScreenHeading>
        <p class="hint">{sounding_web_copy::outcomes::mismatch_hint()}</p>
        <CodeBox value=code heading=BoxHeading::Hidden />
        {if can_retry {
            view! {
                <button type="button" on:click=move |_| on_retry.run(code.get_untracked())>
                    {sounding_web_copy::outcomes::mismatch_retry()}
                </button>
            }
            .into_any()
        } else {
            view! { <p class="hint">{sounding_web_copy::outcomes::mismatch_budget_spent()}</p> }.into_any()
        }}
    }
}

/// What a run screen needs from whoever renders it: the check-words box,
/// the gate presses, which party this side is, and the two things that
/// differ by pipe.
#[derive(Clone, Copy)]
pub struct RunContext {
    pub code: RwSignal<String>,
    /// Whether the link carried the code (the confirm-entry hint's variant).
    pub from_link: bool,
    /// The confirm-entry hint's one fork; every other screen is
    /// party-blind.
    pub party: Party,
    pub on_confirm: Callback<String>,
    pub on_retry: Callback<String>,
    pub on_submit: Callback<u64>,
    pub restart_href: &'static str,
    /// The line of receipts under a result.
    pub receipt: fn() -> AnyView,
    /// Whether the Computing screen is playing the echo: the result is in
    /// and held back while it plays ([`hold_for_echo`](crate::echo::hold_for_echo)).
    pub echo: Signal<bool>,
}

/// Renders one run screen.
pub fn run_view(screen: RunScreen, context: RunContext) -> AnyView {
    let RunContext {
        code,
        from_link,
        party,
        on_confirm,
        on_retry,
        on_submit,
        restart_href,
        receipt,
        echo,
    } = context;
    match screen {
        RunScreen::ConfirmEntry => {
            // The mode hint is the Respondent's alone:
            // the link carried the words, or ask for them — the
            // Initiator chose the words and gets no hint at all.
            let hint = match party {
                Party::Respondent if from_link => {
                    sounding_web_copy::confirm_step::hint_from_link().to_string()
                }
                Party::Respondent => sounding_web_copy::confirm_step::hint_ask().to_string(),
                // The no-hint arm rides the empty sentinel, which
                // the box's truthiness guard renders as nothing.
                Party::Initiator => String::new(),
            };
            view! { <ConfirmStep code=code on_confirm=on_confirm hint=hint /> }.into_any()
        }
        RunScreen::ConfirmWaiting => {
            view! { <StatusLine text=sounding_web_copy::status::confirm_waiting() /> }.into_any()
        }
        RunScreen::BoundEntry { role, retried } => view! {
            <ConfirmedBanner />
            <BoundEntry role=role retried=retried on_submit=on_submit />
        }
        .into_any(),
        RunScreen::Computing => view! {
            <StatusLine text=sounding_web_copy::status::computing() />
            <div class="computing-logo">
                <HeroLogo arrived=echo />
            </div>
        }
        .into_any(),
        RunScreen::Result { deal_possible, sas } => view! {
            <ResultScreen
                deal_possible=deal_possible
                sas=sas
                receipt=receipt()
                restart_href=restart_href
            />
        }
        .into_any(),
        RunScreen::CodeMismatch { can_retry } => {
            view! { <CodeMismatch can_retry=can_retry code=code on_retry=on_retry /> }.into_any()
        }
        RunScreen::CodeLocked => view! {
            <OutcomeScreen
                title=sounding_web_copy::outcomes::locked_title()
                hint=sounding_web_copy::outcomes::locked_hint()
                restart_href=restart_href
            />
        }
        .into_any(),
        RunScreen::Deviation => view! {
            <OutcomeScreen
                title=sounding_web_copy::outcomes::deviation_title()
                hint=sounding_web_copy::outcomes::deviation_hint()
                restart_href=restart_href
            />
        }
        .into_any(),
        RunScreen::OutOfDate => view! {
            <OutcomeScreen
                title=sounding_web_copy::outcomes::out_of_date_title()
                hint=sounding_web_copy::outcomes::out_of_date_hint()
                restart_href=restart_href
            />
        }
        .into_any(),
    }
}
