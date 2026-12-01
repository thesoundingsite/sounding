//! The preferences a browser holds, shared by the app and the policy pages: the
//! **locale** here and the **appearance** choice in [`theme`]. Both have the
//! same three parts — what a stored value means as a pure function, the boot
//! that applies it to the page before anything renders, and the control in the
//! header that changes it — and both are the only places their choice touches
//! `localStorage`.
//!
//! For the locale that reach is `navigator.languages`, `<html lang>`, and
//! `document.title`; for appearance it is `<html data-theme>`. The catalogs
//! and the dispatching surface are `sounding-web-copy`'s; this crate is the
//! browser-facing half. [`PageHeader`] is where the two controls meet.

pub mod brand;
pub mod footer;
pub mod theme;

use leptos::prelude::*;
use sounding_web_copy::{Locale, locale};
use theme::ThemeSwitch;

/// The localStorage key the language control writes: the one thing
/// the browser keeps for this purpose, and `/privacy` names it.
pub const STORAGE_KEY: &str = "locale";

/// An offered locale, by tag — case-insensitively, as BCP 47 is. A carried
/// but unoffered catalog is never negotiated into.
fn carried(tag: &str) -> Option<Locale> {
    Locale::offered().find(|locale| locale.tag().eq_ignore_ascii_case(tag))
}

/// Negotiation, pure and natively tested: a stored choice wins when it
/// names a locale this build carries; then `navigator.languages` in order,
/// matched on the primary subtag (`es-MX` → `es`); then English.
pub fn resolve(stored: Option<&str>, navigator_languages: &[&str]) -> Locale {
    if let Some(locale) = stored.and_then(carried) {
        return locale;
    }
    navigator_languages
        .iter()
        .find_map(|language| carried(language.split(['-', '_']).next()?))
        .unwrap_or(Locale::En)
}

/// Negotiate and apply, before anything renders: the dispatching surface's
/// locale, `<html lang>` and `dir`, and `document.title`. `title` is the shell's
/// catalog entry, looked up *after* the locale is set — hence a function.
#[cfg(feature = "csr")]
pub fn boot(title: fn() -> &'static str) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let stored = window
        .local_storage()
        .ok()
        .flatten()
        .and_then(|storage| storage.get_item(STORAGE_KEY).ok().flatten());
    let languages: Vec<String> = window
        .navigator()
        .languages()
        .iter()
        .filter_map(|value| value.as_string())
        .collect();
    let languages: Vec<&str> = languages.iter().map(String::as_str).collect();
    let locale = resolve(stored.as_deref(), &languages);
    sounding_web_copy::set_current(locale);
    if let Some(document) = window.document() {
        if let Some(html) = document.document_element() {
            let _ = html.set_attribute("lang", locale.tag());
            let _ = html.set_attribute("dir", locale.dir());
        }
        document.set_title(title());
    }
}

/// Mount the page's header into the shell's `<header id="page-header">`
/// (every shell carries one — the copy crate's shells test pins it), so
/// every page shows the lockup and the controls without any page component
/// knowing. `home` is where the lockup links: the site's own front page.
#[cfg(feature = "csr")]
pub fn mount_header(home: &'static str) {
    use leptos::wasm_bindgen::JsCast;
    let Some(header) = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id("page-header"))
    else {
        return;
    };
    // forget(): the page owns the controls for its whole lifetime, the same
    // as the main mounts.
    leptos::mount::mount_to(header.unchecked_into(), move || {
        view! { <PageHeader home=home/> }
    })
    .forget();
}

/// Mount the shared footer into the shell's `<footer id="page-footer">`, the
/// header's counterpart below `<main>`. `badges` is where this bundle ships
/// the AI:X images ([`footer::PageFooter`]); tests/shells.rs pins each
/// entry's argument to its dist's copy.
#[cfg(feature = "csr")]
pub fn mount_footer(badges: &'static str) {
    use leptos::wasm_bindgen::JsCast;
    let Some(footer) = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id("page-footer"))
    else {
        return;
    };
    // forget(), as for the header.
    leptos::mount::mount_to(footer.unchecked_into(), move || {
        view! { <footer::PageFooter badges=badges/> }
    })
    .forget();
}

/// The header above every page: one row with the lockup at its start,
/// linking to `home`, and against its end the controls that belong to the
/// page rather than to any one screen — appearance and language; under it
/// the caveat while the page speaks a catalog no reviewer has signed off.
/// The lockup steps down as the row narrows (theme.css), and the controls
/// are icons and a language tag, so the row fits a phone in every language.
#[component]
pub fn PageHeader(home: &'static str) -> impl IntoView {
    let notice = (!sounding_web_copy::current().is_reviewed())
        .then(|| view! { <p class="locale-notice">{locale::unreviewed_notice()}</p> });
    view! {
        <div class="header-controls">
            <brand::Lockup href=home steps=true/>
            <ThemeSwitch/>
            <LocaleSwitch/>
        </div>
        {notice}
    }
}

thread_local! {
    /// Whether the page is holding the language control (below). One cell
    /// per thread, like the copy crate's current locale and for the same
    /// reason: the browser has one thread, and a native test's hold cannot
    /// leak into another test's render.
    ///
    /// Reference-counted (`Arc`), not arena-owned: a thread-local is
    /// created on first touch, and the first touch is whatever effect
    /// first reads or sets it — the header's `disabled` render effect or
    /// the app's stage effect. An arena `RwSignal` created inside an
    /// effect's run belongs to that run and is disposed when the effect
    /// runs again, after which every read panics ("tried to access a
    /// reactive value that has already been disposed"). This cell
    /// outlives every component, so nothing may own it.
    static HELD: ArcRwSignal<bool> = ArcRwSignal::new(false);
}

/// Hold the language control, or release it. Held, it renders disabled
/// with [`locale::switch_locked`] as its title. The app holds it on the
/// stages a reload would damage — the link page, where the invite is shown
/// once, and the session, which a reload abandons — because the choice
/// itself reloads (`choose`). Reactive: a mounted control follows the
/// call.
pub fn hold_locale_switch(held: bool) {
    HELD.with(|signal| signal.set(held));
}

/// Whether the language control is held — tracked when read in a view.
pub fn locale_switch_held() -> bool {
    HELD.with(|signal| signal.get())
}

/// The control's action: remember the choice, reload. The page
/// reads its copy into views at render time, so a fresh load is the honest
/// switch. Natively there is no window and nothing happens.
fn choose(locale: Locale) {
    let Some(window) = web_sys::window() else {
        return;
    };
    if let Ok(Some(storage)) = window.local_storage() {
        let _ = storage.set_item(STORAGE_KEY, locale.tag());
    }
    let _ = window.location().reload();
}

/// The language control: a native select behind a globe, one option per offered
/// locale named in its own language, the current one selected — at five
/// languages a row of text links no longer fits a phone. An
/// offered-but-unreviewed locale carries its mark, in its own language too; the
/// notice that goes with an unreviewed page is the header's, since it belongs
/// under both controls. With fewer than two offered there is nothing to switch
/// to and the control is omitted.
#[component]
pub fn LocaleSwitch() -> impl IntoView {
    let current = sounding_web_copy::current();
    (Locale::offered().count() >= 2).then(|| {
        view! {
            <div class="locale-switch">
                <span class="locale-globe" aria-hidden="true">"🌐"</span>
                // The closed control shows the tag, not the name, so it is as
                // narrow in Spanish as in English; the names and the
                // unreviewed mark are in the list. The select lies over the
                // tag and the chevron, transparent (styles.css), so a press
                // anywhere on the control opens the browser's own list.
                <span class="locale-tag" aria-hidden="true">{current.tag().to_uppercase()}</span>
                <svg class="locale-chevron" aria-hidden="true" viewBox="0 0 10 10" width="10" height="10">
                    <path d="M2 3.5l3 3 3-3"></path>
                </svg>
                <select
                    aria-label=locale::switch_label()
                    // The row's geometry is pinned left-to-right so the
                    // control does not change edges when the page does
                    // (the sheet's .header-controls note), so the closed
                    // select declares its own direction: the name it shows
                    // is the current locale's, and an unreviewed one
                    // carries a parenthesised mark that would otherwise be
                    // laid out against its own language.
                    dir=current.dir()
                    // Held while a Sounding is in flight (hold_locale_switch):
                    // the reason is the title, so a hover or a screen reader
                    // says why rather than just refusing.
                    disabled=locale_switch_held
                    title=move || locale_switch_held().then(locale::switch_locked)
                    on:change=move |ev| {
                        let tag = event_target_value(&ev);
                        if let Some(candidate) = Locale::offered().find(|candidate| candidate.tag() == tag) {
                            choose(candidate);
                        }
                    }
                >
                    {Locale::offered()
                        .map(|candidate| {
                            view! {
                                <option
                                    value=candidate.tag()
                                    lang=candidate.tag()
                                    dir=candidate.dir()
                                    selected=candidate == current
                                >
                                    {entry_name(candidate)}
                                </option>
                            }
                        })
                        .collect_view()}
                </select>
            </div>
        }
    })
}

/// A locale's entry in the control: its name in its own language and, until
/// its reviewer signs off, its mark in that language too — "Español (sin
/// revisar)" reads as one thing to the person it is for. Each entry's
/// `lang` and `dir` are its own, so the name reads right whatever the page
/// speaks.
fn entry_name(locale: Locale) -> String {
    if locale.is_reviewed() {
        locale.native_name().to_string()
    } else {
        let mark = sounding_web_copy::with_current(locale, locale::unreviewed_mark);
        format!("{} ({mark})", locale.native_name())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_known_means_english() {
        assert_eq!(resolve(None, &[]), Locale::En);
        assert_eq!(resolve(Some("tlh"), &["tlh", "x-pig-latin"]), Locale::En);
    }

    #[test]
    fn navigator_languages_match_on_the_primary_subtag_in_order() {
        assert_eq!(resolve(None, &["en-US", "en"]), Locale::En);
        assert_eq!(resolve(None, &["tlh", "EN-gb"]), Locale::En);
        assert_eq!(resolve(None, &["en_US"]), Locale::En);
    }

    #[test]
    fn a_stored_choice_must_name_a_carried_locale_to_count() {
        assert_eq!(resolve(Some("EN"), &["tlh"]), Locale::En);
        assert_eq!(
            resolve(Some("en-US"), &[]),
            Locale::En,
            "a stored tag is a full tag, not a prefix"
        );
    }

    #[cfg(feature = "preview-locales")]
    #[test]
    fn a_stored_choice_beats_the_navigator_and_the_navigator_beats_english() {
        assert_eq!(resolve(Some("xa"), &["en-US"]), Locale::Xa);
        assert_eq!(resolve(None, &["xa-Latn", "en"]), Locale::Xa);
        assert_eq!(resolve(Some("tlh"), &["xa"]), Locale::Xa);
    }
}

#[cfg(test)]
mod review_gate {
    use super::*;

    /// An offered catalog is negotiated into whether or not its reviewer has
    /// signed off: the caveat is the
    /// control's and the page's to show, not negotiation's to withhold.
    // Only a preview build offers a translated catalog for now.
    #[cfg(feature = "preview-locales")]
    #[test]
    fn an_unreviewed_but_offered_catalog_is_negotiated_into() {
        assert!(!Locale::Es.is_reviewed());
        assert_eq!(resolve(Some("es"), &[]), Locale::Es);
        assert_eq!(resolve(None, &["he-IL", "en"]), Locale::He);
    }

    /// The served build offers English only, so a stored translation or a
    /// browser asking for one gets English: a carried but unoffered catalog
    /// is never negotiated into.
    #[cfg(not(feature = "preview-locales"))]
    #[test]
    fn a_translation_is_not_negotiated_into_while_unoffered() {
        assert_eq!(resolve(Some("es"), &[]), Locale::En);
        assert_eq!(resolve(None, &["he-IL", "fr"]), Locale::En);
    }
}
