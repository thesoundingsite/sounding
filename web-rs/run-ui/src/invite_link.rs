//! The invite link as a thing a person passes on: the read-only box, the copy
//! button with its reported outcome, and the system share sheet where the
//! browser has one. Rendered by the link page and again by the Initiator's
//! lobby; the URL itself is composed by the caller
//! (`initiator::compose_invite_url`, the one place a link ever is).

use leptos::prelude::*;

use crate::screens::announce;

/// What the copy button last did: the button's label and the error line under
/// it follow this; the shell's live region says the same thing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CopyState {
    #[default]
    Idle,
    /// The clipboard took the link; the button reads so for two seconds.
    Copied,
    /// The clipboard refused (a permission, an insecure context): the
    /// person is told to select the link and copy it by hand.
    Failed,
}

/// Land a clipboard write's outcome: the button's state, and the region.
pub fn report_copy(state: RwSignal<CopyState>, outcome: Result<(), ()>) {
    match outcome {
        Ok(()) => {
            state.set(CopyState::Copied);
            announce(sounding_web_copy::link_page::copied());
        }
        Err(()) => {
            state.set(CopyState::Failed);
            announce(sounding_web_copy::link_page::copy_failed());
        }
    }
}

/// The invite link, its copy button, and — where `navigator.share`
/// exists — a share button. The read-only box has no visible label, so
/// its accessible name is the link page's title.
#[component]
pub fn InviteLinkBox(
    invite_url: String,
    #[prop(default = RwSignal::new(CopyState::Idle))] copy_state: RwSignal<CopyState>,
) -> impl IntoView {
    let input_ref = NodeRef::<leptos::html::Input>::new();
    let copy_click = {
        let invite_url = invite_url.clone();
        move |_| copy_invite_link(&input_ref, &invite_url, copy_state)
    };
    let share = share_available().then(|| {
        let invite_url = invite_url.clone();
        view! {
            <button type="button" class="button-quiet" on:click=move |_| share_invite_link(&invite_url)>
                {sounding_web_copy::link_page::share_button()}
            </button>
        }
    });
    view! {
        <input
            node_ref=input_ref
            type="text"
            readonly=true
            value=invite_url
            class="invite-link"
            autocomplete="off"
            aria-label=sounding_web_copy::link_page::title()
        />
        <button type="button" on:click=copy_click>
            {move || match copy_state.get() {
                CopyState::Copied => sounding_web_copy::link_page::copied(),
                CopyState::Idle | CopyState::Failed => sounding_web_copy::link_page::copy_button(),
            }}
        </button>
        {share}
        {move || {
            (copy_state.get() == CopyState::Failed)
                .then(|| view! { <p class="error">{sounding_web_copy::link_page::copy_failed()}</p> })
        }}
    }
}

/// The copy button's action: select the input and
/// write the clipboard; the outcome is reported either way, and a
/// success reverts to the plain button after two seconds.
#[cfg(target_arch = "wasm32")]
fn copy_invite_link(
    input: &NodeRef<leptos::html::Input>,
    invite_url: &str,
    copy_state: RwSignal<CopyState>,
) {
    use std::time::Duration;

    if let Some(input) = input.get_untracked() {
        input.select();
    }
    let write = window().navigator().clipboard().write_text(invite_url);
    leptos::task::spawn_local(async move {
        let outcome = wasm_bindgen_futures::JsFuture::from(write)
            .await
            .map(|_| ())
            .map_err(|_| ());
        report_copy(copy_state, outcome);
        if outcome.is_ok() {
            set_timeout(
                move || copy_state.set(CopyState::Idle),
                Duration::from_secs(2),
            );
        }
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn copy_invite_link(
    _input: &NodeRef<leptos::html::Input>,
    _invite_url: &str,
    _copy_state: RwSignal<CopyState>,
) {
    // Clipboard and selection are browser affordances; the ssr build
    // only renders the button.
}

/// Whether this browser has a share sheet (`navigator.share`): phones
/// mostly do, desktops mostly do not, and the button is offered only
/// where pressing it does something.
#[cfg(target_arch = "wasm32")]
pub fn share_available() -> bool {
    js_sys::Reflect::has(&window().navigator(), &"share".into()).unwrap_or(false)
}

#[cfg(not(target_arch = "wasm32"))]
pub fn share_available() -> bool {
    false
}

/// Hand the link to the share sheet. A dismissed sheet rejects the
/// promise; awaited and dropped, so nothing reaches the console.
#[cfg(target_arch = "wasm32")]
fn share_invite_link(invite_url: &str) {
    let data = web_sys::ShareData::new();
    data.set_url(invite_url);
    let shared = window().navigator().share_with_data(&data);
    leptos::task::spawn_local(async move {
        let _ = wasm_bindgen_futures::JsFuture::from(shared).await;
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn share_invite_link(_invite_url: &str) {
    // Never rendered natively: `share_available` is false there.
}
