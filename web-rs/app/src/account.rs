//! The Account screen: the signed-in account's identity, balance and API keys
//! (`docs/api-keys.md`), behind the `accounting` feature.
//!
//! Built the way the rest of the shell is: the screen and its keys panel are
//! I/O-free components over signals, so every state renders under ssr; the
//! pure helpers ([`key_error_message`], [`key_label`]) are native-tested; the
//! wasm-only half — the typed accounting client and the session token — rides
//! cfg fences, as `accounting.rs` does.

use leptos::prelude::*;
use sounding_web_run_ui::screens::ScreenHeading;

use crate::accounting::{AccountLine, AccountingFailure, FormState};
use crate::stage::{Account, StageEvent};

/// The longest key name the server accepts, in characters.
pub const MAX_KEY_NAME_CHARS: usize = 100;

/// One API key as the Account screen lists it. Dates are the server's
/// RFC 3339 cut to the day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyRow {
    pub id: String,
    pub label: String,
    pub created_on: String,
    pub last_used_on: Option<String>,
    pub revoked_on: Option<String>,
}

/// A key just made: its name and its secret, shown once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MintedKey {
    pub label: String,
    pub secret: String,
}

/// What the keys panel shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeysState {
    Loading,
    Failed,
    Loaded(Vec<KeyRow>),
}

/// The keys panel's signals, owned by the screen.
#[derive(Clone, Copy)]
pub struct KeysPanelState {
    pub keys: RwSignal<KeysState>,
    pub minted: RwSignal<Option<MintedKey>>,
    /// The key whose revoke is awaiting a yes, by id.
    pub confirming: RwSignal<Option<String>>,
    pub mint_form: FormState,
    pub revoke_form: FormState,
}

impl KeysPanelState {
    pub fn new(keys: KeysState) -> Self {
        KeysPanelState {
            keys: RwSignal::new(keys),
            minted: RwSignal::new(None),
            confirming: RwSignal::new(None),
            mint_form: FormState::new(),
            revoke_form: FormState::new(),
        }
    }
}

/// A key name as the server will take it: trimmed, 1 to
/// [`MAX_KEY_NAME_CHARS`] characters. `None` means the form says so and
/// sends nothing.
pub fn key_label(raw: &str) -> Option<String> {
    let label = raw.trim();
    (!label.is_empty() && label.chars().count() <= MAX_KEY_NAME_CHARS).then(|| label.to_string())
}

/// The keys panel's inline error for a failed mint or revoke.
pub fn key_error_message(failure: AccountingFailure) -> &'static str {
    match failure {
        AccountingFailure::Refused(Some(code)) if code == "too_many_keys" => {
            crate::copy::accounting::error_key_too_many()
        }
        AccountingFailure::Refused(Some(code)) if code == "invalid_request" => {
            crate::copy::accounting::error_key_name()
        }
        AccountingFailure::Network => crate::copy::accounting::error_network(),
        AccountingFailure::Refused(_) => crate::copy::accounting::error_key(),
    }
}

/// The Account screen: the account line, Back, the heading and balance, and
/// the keys panel. The keys load when the screen mounts (wasm only).
#[component]
pub fn AccountView(
    account: RwSignal<Option<Account>>,
    on_event: Callback<StageEvent>,
) -> impl IntoView {
    let panel = KeysPanelState::new(KeysState::Loading);
    #[cfg(target_arch = "wasm32")]
    wasm::load_keys(panel);
    let on_mint = Callback::new(move |raw: String| {
        panel.mint_form.error.set(None);
        let Some(label) = key_label(&raw) else {
            panel
                .mint_form
                .error
                .set(Some(crate::copy::accounting::error_key_name().to_string()));
            return;
        };
        #[cfg(target_arch = "wasm32")]
        wasm::mint(panel, label);
        #[cfg(not(target_arch = "wasm32"))]
        let _ = label;
    });
    let on_revoke = Callback::new(move |key_id: String| {
        #[cfg(target_arch = "wasm32")]
        wasm::revoke(panel, key_id);
        #[cfg(not(target_arch = "wasm32"))]
        let _ = key_id;
    });
    let on_sign_out = Callback::new(move |()| {
        #[cfg(target_arch = "wasm32")]
        leptos::task::spawn_local(async move {
            crate::accounting::perform_sign_out().await;
            on_event.run(StageEvent::SignedOut);
        });
    });
    view! {
        <AccountScreen
            account=account
            panel=panel
            on_event=on_event
            on_sign_out=on_sign_out
            on_mint=on_mint
            on_revoke=on_revoke
        />
    }
}

/// The screen's markup over its state, with every press carried out by a
/// callback: what [`AccountView`] mounts and what the render tests render.
#[component]
pub fn AccountScreen(
    account: RwSignal<Option<Account>>,
    panel: KeysPanelState,
    on_event: Callback<StageEvent>,
    on_sign_out: Callback<()>,
    on_mint: Callback<String>,
    on_revoke: Callback<String>,
) -> impl IntoView {
    let email = Signal::derive(move || account.get().map(|account| account.email));
    view! {
        <AccountLine email=email on_sign_out=on_sign_out />
        <button
            type="button"
            class="button-quiet"
            on:click=move |_| on_event.run(StageEvent::Back)
        >
            {crate::copy::landing::back()}
        </button>
        <ScreenHeading>{crate::copy::accounting::account_title()}</ScreenHeading>
        {move || {
            account
                .get()
                .map(|account| {
                    view! { <p>{crate::copy::accounting::soundings_left(account.credits)}</p> }
                })
        }}
        <KeysPanel panel=panel on_mint=on_mint on_revoke=on_revoke />
    }
}

/// The API keys: what a key is, the secret of one just made (once), the list
/// with a two-step revoke on each live key, and the form that makes one.
#[component]
pub fn KeysPanel(
    panel: KeysPanelState,
    on_mint: Callback<String>,
    on_revoke: Callback<String>,
) -> impl IntoView {
    let name = RwSignal::new(String::new());
    view! {
        <section class="account-keys">
            <h2>{crate::copy::accounting::keys_title()}</h2>
            <p class="hint">{crate::copy::accounting::keys_intro()}</p>
            {move || {
                panel
                    .minted
                    .get()
                    .map(|minted| {
                        view! {
                            <div class="key-secret" role="status">
                                <p>
                                    <strong>
                                        {crate::copy::accounting::key_secret_title(&minted.label)}
                                    </strong>
                                </p>
                                <p class="warning">
                                    {crate::copy::accounting::key_secret_warning()}
                                </p>
                                <p>
                                    <code>{minted.secret.clone()}</code>
                                </p>
                                <button
                                    type="button"
                                    on:click=move |_| panel.minted.set(None)
                                >
                                    {crate::copy::accounting::key_secret_done()}
                                </button>
                            </div>
                        }
                    })
            }}
            {move || match panel.keys.get() {
                KeysState::Loading => {
                    view! { <p class="hint">{crate::copy::accounting::keys_loading()}</p> }
                        .into_any()
                }
                KeysState::Failed => {
                    view! {
                        <p class="error" role="alert">
                            {crate::copy::accounting::error_keys_load()}
                        </p>
                    }
                        .into_any()
                }
                KeysState::Loaded(keys) if keys.is_empty() => {
                    view! { <p>{crate::copy::accounting::keys_none()}</p> }.into_any()
                }
                KeysState::Loaded(keys) => {
                    view! {
                        <ul class="key-list">
                            {keys
                                .into_iter()
                                .map(|key| view! { <KeyItem key=key panel=panel on_revoke=on_revoke /> })
                                .collect_view()}
                        </ul>
                    }
                        .into_any()
                }
            }}
            {move || {
                panel
                    .revoke_form
                    .error
                    .get()
                    .map(|message| view! { <p class="error" role="alert">{message}</p> })
            }}
            <form class="account-form" on:submit=move |ev| {
                ev.prevent_default();
                on_mint.run(name.get_untracked());
            }>
                <label for="key-name">{crate::copy::accounting::key_name_label()}</label>
                <input
                    id="key-name"
                    type="text"
                    maxlength=MAX_KEY_NAME_CHARS.to_string()
                    prop:value=move || name.get()
                    on:input=move |ev| name.set(event_target_value(&ev))
                />
                <button type="submit" disabled=move || panel.mint_form.submitting.get()>
                    {move || {
                        if panel.mint_form.submitting.get() {
                            crate::copy::accounting::key_minting()
                        } else {
                            crate::copy::accounting::key_mint()
                        }
                    }}
                </button>
                {move || {
                    panel
                        .mint_form
                        .error
                        .get()
                        .map(|message| view! { <p class="error" role="alert">{message}</p> })
                }}
            </form>
        </section>
    }
}

/// One key in the list: its name, when it was made, its last use or
/// revocation, and — while live — Revoke, then the confirm with its two
/// answers.
#[component]
fn KeyItem(key: KeyRow, panel: KeysPanelState, on_revoke: Callback<String>) -> impl IntoView {
    let made = crate::copy::accounting::key_made(&key.created_on);
    let used = match &key.last_used_on {
        Some(day) => crate::copy::accounting::key_last_used(day),
        None => crate::copy::accounting::key_never_used().to_string(),
    };
    let label = key.label.clone();
    let id = key.id.clone();
    let action = match key.revoked_on.clone() {
        Some(day) => view! { <p>{crate::copy::accounting::key_revoked(&day)}</p> }.into_any(),
        None => {
            let confirming_id = id.clone();
            let yes_id = id.clone();
            (move || {
                if panel.confirming.get().as_deref() == Some(confirming_id.as_str()) {
                    let yes_id = yes_id.clone();
                    view! {
                        <p>{crate::copy::accounting::key_revoke_confirm(&label)}</p>
                        <button
                            type="button"
                            disabled=move || panel.revoke_form.submitting.get()
                            on:click=move |_| on_revoke.run(yes_id.clone())
                        >
                            {crate::copy::accounting::key_revoke_yes()}
                        </button>
                        <button
                            type="button"
                            class="button-quiet"
                            on:click=move |_| panel.confirming.set(None)
                        >
                            {crate::copy::accounting::key_revoke_no()}
                        </button>
                    }
                    .into_any()
                } else {
                    let ask_id = confirming_id.clone();
                    view! {
                        <button
                            type="button"
                            class="button-quiet"
                            on:click=move |_| {
                                panel.revoke_form.error.set(None);
                                panel.confirming.set(Some(ask_id.clone()));
                            }
                        >
                            {crate::copy::accounting::key_revoke()}
                        </button>
                    }
                    .into_any()
                }
            })
            .into_any()
        }
    };
    view! {
        <li class="key-item">
            <p>
                <strong>{key.label.clone()}</strong>
            </p>
            <p class="hint">{made}" · "{used}</p>
            {action}
        </li>
    }
}

/// An [`AccountScreen`] over fixed state with inert callbacks: the render
/// tests' entry, and nothing else.
pub fn detached_account_view(
    account: Option<Account>,
    keys: KeysState,
    minted: Option<MintedKey>,
    confirming: Option<String>,
) -> impl IntoView {
    let panel = KeysPanelState::new(keys);
    panel.minted.set(minted);
    panel.confirming.set(confirming);
    view! {
        <AccountScreen
            account=RwSignal::new(account)
            panel=panel
            on_event=Callback::new(|_| {})
            on_sign_out=Callback::new(|()| {})
            on_mint=Callback::new(|_| {})
            on_revoke=Callback::new(|_| {})
        />
    }
}

#[cfg(target_arch = "wasm32")]
mod wasm {
    //! The keys panel's I/O: the session token read at each call, the typed
    //! accounting client on the fetch backend, and every outcome folded onto
    //! the panel's signals.

    use accounting_client::types;
    use leptos::prelude::*;

    use super::{KeyRow, KeysPanelState, KeysState, MintedKey, key_error_message};
    use crate::accounting::AccountingFailure;
    use crate::api::web::{bearer_http, origin};

    fn client(token: &str) -> Result<accounting_client::Client, AccountingFailure> {
        let origin = origin().map_err(|_| AccountingFailure::Network)?;
        let http = bearer_http(token).map_err(|_| AccountingFailure::Network)?;
        Ok(accounting_client::Client::new_with_client(&origin, http))
    }

    fn classify(e: accounting_client::Error<types::Error>) -> AccountingFailure {
        match e {
            accounting_client::Error::CommunicationError(_) => AccountingFailure::Network,
            accounting_client::Error::ErrorResponse(rv) => {
                AccountingFailure::Refused(rv.into_inner().error_code)
            }
            _ => AccountingFailure::Refused(None),
        }
    }

    fn day(rfc3339: &str) -> String {
        rfc3339.chars().take(10).collect()
    }

    fn row(key: types::ApiKey) -> KeyRow {
        KeyRow {
            id: key.id,
            label: key.label,
            created_on: day(&key.created_at),
            last_used_on: key.last_used_on,
            revoked_on: key.revoked_at.as_deref().map(day),
        }
    }

    fn token() -> Result<String, AccountingFailure> {
        crate::accounting_storage::get_session_token().ok_or(AccountingFailure::Refused(None))
    }

    async fn fetch(token: &str) -> Result<Vec<KeyRow>, AccountingFailure> {
        client(token)?
            .list_api_keys()
            .send()
            .await
            .map(|answer| answer.into_inner().keys.into_iter().map(row).collect())
            .map_err(classify)
    }

    /// Fill the list, or say it could not be read.
    pub fn load_keys(panel: KeysPanelState) {
        leptos::task::spawn_local(async move {
            let loaded = match token() {
                Ok(token) => fetch(&token).await,
                Err(failure) => Err(failure),
            };
            panel.keys.set(match loaded {
                Ok(keys) => KeysState::Loaded(keys),
                Err(_) => KeysState::Failed,
            });
        });
    }

    pub fn mint(panel: KeysPanelState, label: String) {
        let Ok(token) = token() else {
            panel
                .mint_form
                .error
                .set(Some(crate::copy::accounting::error_key().to_string()));
            return;
        };
        panel.mint_form.submitting.set(true);
        leptos::task::spawn_local(async move {
            let minted = match client(&token) {
                Ok(client) => client
                    .mint_api_key()
                    .body(types::MintApiKeyRequest {
                        label: label.clone(),
                    })
                    .send()
                    .await
                    .map(|answer| answer.into_inner())
                    .map_err(classify),
                Err(failure) => Err(failure),
            };
            panel.mint_form.submitting.set(false);
            match minted {
                Ok(minted) => {
                    panel.minted.set(Some(MintedKey {
                        label: minted.key.label,
                        secret: minted.secret,
                    }));
                    load_keys(panel);
                }
                Err(failure) => {
                    panel
                        .mint_form
                        .error
                        .set(Some(key_error_message(failure).to_string()));
                    // A refusal may mean the list is stale — `too_many_keys`
                    // above all, which asks for a revoke the holder must be
                    // able to see — so it is read again.
                    load_keys(panel);
                }
            }
        });
    }

    pub fn revoke(panel: KeysPanelState, key_id: String) {
        let Ok(token) = token() else {
            panel
                .revoke_form
                .error
                .set(Some(crate::copy::accounting::error_key().to_string()));
            return;
        };
        panel.revoke_form.submitting.set(true);
        leptos::task::spawn_local(async move {
            let revoked = match client(&token) {
                Ok(client) => client
                    .revoke_api_key()
                    .key_id(&key_id)
                    .send()
                    .await
                    .map(|_| ())
                    .map_err(classify),
                Err(failure) => Err(failure),
            };
            panel.revoke_form.submitting.set(false);
            match revoked {
                Ok(()) => {
                    panel.confirming.set(None);
                    load_keys(panel);
                }
                Err(failure) => panel
                    .revoke_form
                    .error
                    .set(Some(key_error_message(failure).to_string())),
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_name_is_trimmed_and_bounded() {
        assert_eq!(key_label("  laptop  "), Some("laptop".to_string()));
        assert_eq!(key_label(""), None);
        assert_eq!(key_label("   "), None);
        assert_eq!(key_label(&"x".repeat(100)), Some("x".repeat(100)));
        assert_eq!(key_label(&"x".repeat(101)), None);
        // Characters, not bytes: a name of 100 two-byte letters is fine.
        assert_eq!(key_label(&"é".repeat(100)), Some("é".repeat(100)));
    }

    #[test]
    fn a_failed_mint_or_revoke_says_why() {
        assert_eq!(
            key_error_message(AccountingFailure::Refused(Some("too_many_keys".into()))),
            crate::copy::accounting::error_key_too_many()
        );
        assert_eq!(
            key_error_message(AccountingFailure::Refused(Some("invalid_request".into()))),
            crate::copy::accounting::error_key_name()
        );
        assert_eq!(
            key_error_message(AccountingFailure::Network),
            crate::copy::accounting::error_network()
        );
        for other in [
            AccountingFailure::Refused(None),
            AccountingFailure::Refused(Some("no_such_key".into())),
            AccountingFailure::Refused(Some("invalid_token".into())),
        ] {
            assert_eq!(
                key_error_message(other.clone()),
                crate::copy::accounting::error_key(),
                "{other:?}"
            );
        }
    }
}
