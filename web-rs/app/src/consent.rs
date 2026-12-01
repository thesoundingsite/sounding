//! The Respondent's consent gate.
//! Fetching `SessionInfo` binds no slot, so a Respondent can read every term
//! and leave without occupying the Sounding. The fetch itself is the app
//! shell's (through the [`crate::api`] seam); these components render its
//! states, so the render tests cover them without any I/O.

use leptos::prelude::*;
use sounding_protocol::{PRIVACY_PATH, Role, SECURITY_PATH, SessionInfo, SoundingState};

use crate::api::{ApiError, JoinApi};
use crate::countdown::CountdownLine;
use sounding_web_run_ui::screens::{OutcomeScreen, ScreenHeading, StatusLine};

/// The consent stage's states.
#[derive(Debug, Clone, PartialEq)]
pub enum ConsentState {
    Loading,
    Loaded(SessionInfo),
    Declined,
    /// The message is one of the two approved error hints;
    /// `retryable` is true for the network one alone, which is the
    /// error a second read can clear.
    Error {
        message: String,
        retryable: bool,
    },
}

/// The consent read over the REST seam (it binds no slot): the info
/// call's two failures become the two approved hints, and only the
/// unreachable server is offered a retry — which is this same read,
/// run again.
pub async fn load_consent<A: JoinApi>(api: &A, sounding_id: &str, token: &str) -> ConsentState {
    match api.info(sounding_id, token).await {
        Ok(info) => ConsentState::Loaded(info),
        Err(ApiError::Refused) => ConsentState::Error {
            message: crate::copy::consent::error_invalid().to_string(),
            retryable: false,
        },
        Err(ApiError::Network) => ConsentState::Error {
            message: crate::copy::consent::error_network().to_string(),
            retryable: true,
        },
        Err(ApiError::RateLimited) => ConsentState::Error {
            message: crate::copy::consent::error_rate_limited().to_string(),
            retryable: true,
        },
    }
}

/// The consent gate over one load state. `on_accept` moves the app to
/// the session stage; `on_decline` fires the decline call (the
/// app's — the control is disabled while it runs via `declining`);
/// `on_retry` runs the consent read again after a network error.
#[component]
pub fn ConsentScreen(
    state: ConsentState,
    declining: Signal<bool>,
    on_accept: Callback<()>,
    on_decline: Callback<()>,
    on_retry: Callback<()>,
) -> impl IntoView {
    match state {
        ConsentState::Loading => {
            view! { <StatusLine text=crate::copy::consent::loading() /> }.into_any()
        }
        ConsentState::Error { message, retryable } => view! {
            <ScreenHeading>{crate::copy::consent::error_title()}</ScreenHeading>
            <p class="hint">{message}</p>
            {retryable.then(|| {
                view! {
                    <button type="button" on:click=move |_| on_retry.run(())>
                        {crate::copy::consent::retry()}
                    </button>
                }
            })}
        }
        .into_any(),
        ConsentState::Declined => view! {
            <OutcomeScreen
                title=crate::copy::outcomes::abandoned_title()
                hint=crate::copy::outcomes::abandoned_hint()
            />
        }
        .into_any(),
        // A Sounding can stop between the invite being sent and the link
        // being opened: each stopped state gets its own honest
        // screen rather than a generic error at WebSocket auth.
        ConsentState::Loaded(info) => match info.state {
            SoundingState::Expired => view! {
                <OutcomeScreen
                    title=crate::copy::outcomes::expired_title()
                    hint=crate::copy::outcomes::expired_hint()
                />
            }
            .into_any(),
            SoundingState::Cancelled => view! {
                <OutcomeScreen
                    title=crate::copy::outcomes::cancelled_title()
                    hint=crate::copy::outcomes::cancelled_hint()
                />
            }
            .into_any(),
            SoundingState::Abandoned => view! {
                <OutcomeScreen
                    title=crate::copy::outcomes::abandoned_title()
                    hint=crate::copy::outcomes::abandoned_hint()
                />
            }
            .into_any(),
            SoundingState::Completed => view! {
                <OutcomeScreen
                    title=crate::copy::outcomes::completed_title()
                    hint=crate::copy::outcomes::completed_hint()
                />
            }
            .into_any(),
            // Deliberately says less than the in-session partial screen: a
            // reload cannot tell which side this tab was.
            SoundingState::Partial => view! {
                <OutcomeScreen
                    title=crate::copy::outcomes::partial_ended_title()
                    hint=crate::copy::outcomes::partial_ended_hint()
                />
            }
            .into_any(),
            SoundingState::Void => view! {
                <OutcomeScreen
                    title=crate::copy::outcomes::void_title()
                    hint=crate::copy::outcomes::void_hint()
                />
            }
            .into_any(),
            // Not terminal: settlement may still land; the link is told
            // to keep, not to give up.
            SoundingState::Draft => view! {
                <ScreenHeading>{crate::copy::consent::not_ready_title()}</ScreenHeading>
                <p class="hint">{crate::copy::consent::not_ready_hint()}</p>
            }
            .into_any(),
            _ => view! {
                <ConsentDetails info=info declining=declining on_accept=on_accept on_decline=on_decline />
            }
            .into_any(),
        },
    }
}

/// Action first, guarantees quiet: title, lede, the two controls, one link-out
/// line, the countdown, and the no-vouch claim as fine print.
#[component]
fn ConsentDetails(
    info: SessionInfo,
    declining: Signal<bool>,
    on_accept: Callback<()>,
    on_decline: Callback<()>,
) -> impl IntoView {
    let their_role = match info.role {
        Role::Ceiling => Role::Floor,
        Role::Floor => Role::Ceiling,
    };
    let anchor = Signal::derive(move || Some(info.expires_in_seconds));
    view! {
        <ScreenHeading>{crate::copy::consent::title()}</ScreenHeading>
        <p>{crate::copy::consent::intro(info.role, their_role)}</p>
        <button type="button" on:click=move |_| on_accept.run(())>{crate::copy::consent::join()}</button>
        <button
            type="button"
            class="button-quiet"
            disabled=move || declining.get()
            on:click=move |_| on_decline.run(())
        >
            {move || {
                if declining.get() {
                    crate::copy::consent::declining()
                } else {
                    crate::copy::consent::decline()
                }
            }}
        </button>
        <p class="hint">
            {crate::copy::consent::retention()} " " <a href=PRIVACY_PATH>{crate::copy::links::what_we_store()}</a>
            {crate::copy::format::list_separator()}
            <a href=SECURITY_PATH>{crate::copy::links::how_this_works()}</a>
            {crate::copy::format::list_separator()}
            // Opens in a new tab so the invite isn't lost mid-flow.
            <a href="/" target="_blank" rel="noopener">{crate::copy::links::what_is_this()}</a>
        </p>
        <CountdownLine anchor=anchor line=|remaining| crate::copy::consent::expires_in(remaining) />
        <p class="hint fine-print">{crate::copy::consent::no_vouch()}</p>
        <p class="hint fine-print">{crate::copy::consent::repeat_caution()}</p>
    }
}
