//! The locale axis: one bundle with
//! every locale's module compiled in, the current locale a thread-local the
//! app sets once at boot, and a dispatching surface — the functions the app
//! calls — forwarding to the current locale's module. With nothing set, it
//! speaks English.

use sounding_protocol_core::Role::Ceiling;
use sounding_web_copy::{Locale, create_form, current, en, lobby, role_label, set_current};

/// Whether this build offers the translations: only preview builds do while the
/// served build speaks English alone (decided 2026-11-29). The catalogs are
/// carried and tested either way.
const PREVIEW: bool = cfg!(feature = "preview-locales");

#[test]
fn english_is_the_default_and_the_first_locale() {
    assert_eq!(current(), Locale::En);
    assert_eq!(Locale::ALL[0], Locale::En);
    assert_eq!(Locale::En.tag(), "en");
    assert_eq!(Locale::En.native_name(), "English");
}

#[test]
fn the_dispatching_surface_forwards_to_the_current_locale() {
    set_current(Locale::En);
    assert_eq!(create_form::title(), en::create_form::TITLE);
    assert_eq!(lobby::expires_in("42"), en::lobby::expires_in("42"));
    assert_eq!(role_label(Ceiling), en::role_label(Ceiling));
}

#[test]
fn the_current_locale_is_per_thread() {
    // Native test threads each carry their own current locale, so a test
    // that sets one cannot leak into another; wasm has one
    // thread, so the app's boot-time set is global there.
    set_current(*Locale::ALL.last().expect("at least English"));
    let elsewhere = std::thread::spawn(current)
        .join()
        .expect("the probe thread ran");
    assert_eq!(elsewhere, Locale::En);
}

/// The per-locale metadata: the closed set of facts about a
/// locale that are neither copy nor logic — direction, digit grouping, the
/// plural rule, whether the language control offers it.
#[test]
fn english_metadata() {
    assert_eq!(Locale::En.dir(), "ltr");
    assert_eq!(Locale::En.group_separator(), ",");
    assert_eq!(
        Locale::En.plural_rule(),
        sounding_web_copy::PluralRule::English
    );
    assert!(Locale::En.is_offered());
    assert_eq!(Locale::offered().next(), Some(Locale::En));
}

/// Spanish: carried and tested, offered before its reviewer signs off,
/// marked unreviewed.
#[test]
fn spanish_is_carried_but_offered_only_in_preview() {
    assert!(Locale::ALL.contains(&Locale::Es));
    assert_eq!(Locale::Es.tag(), "es");
    assert_eq!(Locale::Es.native_name(), "Español");
    assert_eq!(Locale::Es.dir(), "ltr");
    assert_eq!(Locale::Es.group_separator(), ".");
    assert_eq!(
        Locale::Es.plural_rule(),
        sounding_web_copy::PluralRule::Spanish
    );
    assert_eq!(Locale::Es.is_offered(), PREVIEW);
    assert_eq!(Locale::offered().any(|l| l == Locale::Es), PREVIEW);
}

/// Hebrew: the first right-to-left locale, carried and tested, offered
/// before its reviewer signs off.
#[test]
fn hebrew_is_carried_right_to_left_and_offered() {
    assert!(Locale::ALL.contains(&Locale::He));
    assert_eq!(Locale::He.tag(), "he");
    assert_eq!(Locale::He.native_name(), "עברית");
    assert_eq!(Locale::He.dir(), "rtl");
    assert_eq!(Locale::He.group_separator(), ",");
    assert_eq!(
        Locale::He.plural_rule(),
        sounding_web_copy::PluralRule::Hebrew
    );
    assert_eq!(Locale::He.is_offered(), PREVIEW);
}

/// Offered before review: the control
/// marks the entry and the page carries a notice until a reviewer who reads
/// the language signs off — sign-off flips `reviewed`, not `offered`.
/// English is the reference and needs no reviewer.
#[test]
fn spanish_and_hebrew_are_offered_unreviewed_and_english_is_reviewed() {
    assert!(Locale::En.is_reviewed());
    for locale in [Locale::Es, Locale::He] {
        assert_eq!(locale.is_offered(), PREVIEW, "{locale:?}");
        assert!(!locale.is_reviewed(), "{locale:?}");
    }
}

/// The one place that speaks a locale other than the page's — the control
/// naming each entry in its own language — borrows the thread's current
/// locale and gives it back.
#[test]
fn with_current_speaks_the_locale_for_the_call_and_restores() {
    set_current(Locale::En);
    let inside = sounding_web_copy::with_current(Locale::Es, || {
        assert_eq!(current(), Locale::Es);
        create_form::title()
    });
    assert_eq!(inside, sounding_web_copy::es::create_form::TITLE);
    assert_eq!(current(), Locale::En);
}

/// Brazilian Portuguese and French: carried and tested, offered unreviewed
/// until their reviewers sign off. French groups digits with the narrow no-break space.
#[test]
fn portuguese_and_french_are_carried_and_offered_unreviewed() {
    for (locale, tag, name, separator, rule) in [
        (
            Locale::Pt,
            "pt",
            "Português",
            ".",
            sounding_web_copy::PluralRule::Portuguese,
        ),
        (
            Locale::Fr,
            "fr",
            "Français",
            "\u{202F}",
            sounding_web_copy::PluralRule::French,
        ),
    ] {
        assert!(Locale::ALL.contains(&locale));
        assert_eq!(locale.tag(), tag);
        assert_eq!(locale.native_name(), name);
        assert_eq!(locale.dir(), "ltr");
        assert_eq!(locale.group_separator(), separator);
        assert_eq!(locale.plural_rule(), rule);
        assert_eq!(locale.is_offered(), PREVIEW, "{locale:?}");
        assert!(!locale.is_reviewed(), "{locale:?}");
    }
    assert_eq!(Locale::offered().count(), if PREVIEW { 10 } else { 1 });
}

/// Simplified Chinese, Russian, German, and Arabic: carried and tested,
/// offered unreviewed until their reviewers sign off. Arabic is the second right-to-left locale;
/// Russian groups digits with the narrow no-break space. Arabic-Indic
/// separators and digits are a reviewer question — ASCII digits and ","
/// until answered.
#[test]
fn chinese_russian_german_and_arabic_are_carried_and_offered_unreviewed() {
    for (locale, tag, name, dir, separator, rule) in [
        (
            Locale::Zh,
            "zh",
            "中文",
            "ltr",
            ",",
            sounding_web_copy::PluralRule::Chinese,
        ),
        (
            Locale::Ru,
            "ru",
            "Русский",
            "ltr",
            "\u{202F}",
            sounding_web_copy::PluralRule::Russian,
        ),
        (
            Locale::De,
            "de",
            "Deutsch",
            "ltr",
            ".",
            sounding_web_copy::PluralRule::German,
        ),
        (
            Locale::Ar,
            "ar",
            "العربية",
            "rtl",
            ",",
            sounding_web_copy::PluralRule::Arabic,
        ),
    ] {
        assert!(Locale::ALL.contains(&locale));
        assert_eq!(locale.tag(), tag);
        assert_eq!(locale.native_name(), name);
        assert_eq!(locale.dir(), dir);
        assert_eq!(locale.group_separator(), separator);
        assert_eq!(locale.plural_rule(), rule);
        assert_eq!(locale.is_offered(), PREVIEW, "{locale:?}");
        assert!(!locale.is_reviewed(), "{locale:?}");
    }
}
