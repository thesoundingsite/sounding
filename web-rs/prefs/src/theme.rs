//! Appearance at runtime, the locale's sibling:
//! three states with the system's own preference as the default, the boot
//! that applies a stored choice to the page, and the control that changes
//! it. The stylesheet holds both palettes and picks between them from
//! `color-scheme`, so applying a choice is one attribute on `<html>` and
//! nothing has to re-render.

use leptos::prelude::*;
use sounding_web_copy::theme as copy;

/// The localStorage key the appearance control writes: a person's own
/// light-or-dark choice, and the second thing this site keeps in a browser
/// (`/privacy` names it beside the language). Absent means [`Theme::Auto`].
pub const STORAGE_KEY: &str = "theme";

/// The attribute the shells' script and [`apply`] stamp on `<html>`, and
/// the stylesheet reads.
pub const ATTRIBUTE: &str = "data-theme";

/// The three states a person picks between.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Theme {
    /// The system's preference, whatever it is and whenever it changes.
    /// The default, and the state a choice has to be revocable back to.
    Auto,
    Light,
    Dark,
}

impl Theme {
    /// In the order the control shows them: the default first, then the two
    /// choices, light before dark.
    pub const ALL: [Theme; 3] = [Theme::Auto, Theme::Light, Theme::Dark];

    /// What this state is called on `<html data-theme>` and in storage.
    /// `Auto` is the absence of both — no attribute, no stored key — so the
    /// page follows the system the way it does before anyone has chosen.
    pub fn attribute(self) -> Option<&'static str> {
        match self {
            Theme::Auto => None,
            Theme::Light => Some("light"),
            Theme::Dark => Some("dark"),
        }
    }

    /// The state's name in the page's language.
    pub fn label(self) -> &'static str {
        match self {
            Theme::Auto => copy::auto(),
            Theme::Light => copy::light(),
            Theme::Dark => copy::dark(),
        }
    }
}

/// What a stored value means. Only the two names count: anything else — no
/// key, an empty one, a value from a build that knew other names — is the
/// default rather than an error, since there is nothing here worth
/// failing over.
pub fn resolve(stored: Option<&str>) -> Theme {
    match stored {
        Some("light") => Theme::Light,
        Some("dark") => Theme::Dark,
        _ => Theme::Auto,
    }
}

/// This browser's storage, and `None` wherever there is no browser: the
/// ssr render test builds this crate off-wasm, where a `web_sys` call is
/// not a `None` but an abort, so the whole touch is gated rather than the
/// result unwrapped. Same shape for [`html`].
fn storage() -> Option<web_sys::Storage> {
    #[cfg(feature = "csr")]
    {
        web_sys::window().and_then(|window| window.local_storage().ok().flatten())
    }
    #[cfg(not(feature = "csr"))]
    None
}

fn html() -> Option<web_sys::Element> {
    #[cfg(feature = "csr")]
    {
        web_sys::window()
            .and_then(|window| window.document())
            .and_then(|document| document.document_element())
    }
    #[cfg(not(feature = "csr"))]
    None
}

/// The choice this browser is holding. Off-wasm there is no browser and the
/// answer is the default.
pub fn current() -> Theme {
    let stored = storage().and_then(|storage| storage.get_item(STORAGE_KEY).ok().flatten());
    resolve(stored.as_deref())
}

/// Stamp a state on `<html>`. The shells' inline script does this before
/// the first paint; this is the same act once the wasm is running.
pub fn apply(theme: Theme) {
    let Some(html) = html() else {
        return;
    };
    match theme.attribute() {
        Some(value) => {
            let _ = html.set_attribute(ATTRIBUTE, value);
        }
        None => {
            let _ = html.remove_attribute(ATTRIBUTE);
        }
    }
}

/// Apply what this browser is holding — the shells' script again, from the
/// wasm side, so a shell without it still honours a stored choice.
pub fn boot() {
    apply(current());
}

/// Remember a choice and apply it. Unlike the language control there is no
/// reload: the page reads its colours from custom properties, so the
/// attribute alone repaints it.
fn choose(theme: Theme) {
    if let Some(storage) = storage() {
        match theme.attribute() {
            // Auto is the absence of a preference, so choosing it removes
            // the key rather than storing a third name — the privacy page says
            // this site keeps a choice, and after Auto there is none.
            None => {
                let _ = storage.remove_item(STORAGE_KEY);
            }
            Some(value) => {
                let _ = storage.set_item(STORAGE_KEY, value);
            }
        }
    }
    apply(theme);
}

/// The appearance control: the three states side by side, the current one
/// pressed. A segmented group rather than a select — three states is few
/// enough to show at once, and one of them is a default a person has to be
/// able to see they are in. Each state is an icon named in the page's
/// language, the name both what a screen reader says and what a hover
/// shows: the words made the header row too wide to share with the lockup
/// in Spanish (and German, Portuguese, Russian).
#[component]
pub fn ThemeSwitch() -> impl IntoView {
    let (chosen, set_chosen) = signal(current());
    view! {
        <div class="theme-switch" role="group" aria-label=copy::label()>
            {Theme::ALL
                .into_iter()
                .map(|candidate| {
                    view! {
                        <button
                            type="button"
                            aria-label=candidate.label()
                            title=candidate.label()
                            aria-pressed=move || (chosen.get() == candidate).to_string()
                            on:click=move |_| {
                                choose(candidate);
                                set_chosen.set(candidate);
                            }
                        >
                            {icon(candidate)}
                        </button>
                    }
                })
                .collect_view()}
        </div>
    }
}

/// Each state's icon, drawn in the button's text colour: Auto a circle
/// half filled (the system decides, either way), Light a sun, Dark a moon.
fn icon(theme: Theme) -> impl IntoView {
    let shape = match theme {
        Theme::Auto => view! {
            <circle cx="9" cy="9" r="6.5"></circle>
            <path d="M9 2.5a6.5 6.5 0 0 1 0 13z" fill="currentColor"></path>
        }
        .into_any(),
        Theme::Light => view! {
            <circle cx="9" cy="9" r="3.2"></circle>
            <path d="M9 1.5v2M9 14.5v2M1.5 9h2M14.5 9h2M3.7 3.7l1.4 1.4M12.9 12.9l1.4 1.4M3.7 14.3l1.4-1.4M12.9 5.1l1.4-1.4"></path>
        }
        .into_any(),
        Theme::Dark => view! { <path d="M14.8 11.2A6.5 6.5 0 0 1 6.8 3.2a6.5 6.5 0 1 0 8 8z"></path> }
            .into_any(),
    };
    view! {
        <svg
            aria-hidden="true"
            viewBox="0 0 18 18"
            width="18"
            height="18"
            fill="none"
            stroke="currentColor"
            stroke-width="1.4"
            stroke-linecap="round"
            stroke-linejoin="round"
        >
            {shape}
        </svg>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_stored_means_the_system_decides() {
        assert_eq!(resolve(None), Theme::Auto);
        assert_eq!(Theme::Auto.attribute(), None);
    }

    #[test]
    fn only_the_two_names_count() {
        assert_eq!(resolve(Some("light")), Theme::Light);
        assert_eq!(resolve(Some("dark")), Theme::Dark);
        // A value this build does not know is the default, not a failure.
        assert_eq!(resolve(Some("")), Theme::Auto);
        assert_eq!(resolve(Some("auto")), Theme::Auto);
        assert_eq!(resolve(Some("Dark")), Theme::Auto);
    }

    /// What is stored is what the stylesheet reads, so the round trip has
    /// to close: every state's stored value resolves back to itself.
    #[test]
    fn every_state_round_trips_through_storage() {
        for theme in Theme::ALL {
            assert_eq!(resolve(theme.attribute()), theme);
        }
    }
}
