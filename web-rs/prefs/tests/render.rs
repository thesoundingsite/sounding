// Renders the language control server-side (the ssr feature exists solely for
// this test) and checks its shape: a native select (at five languages) with one
// option per offered locale, each named in its own language, the current one
// selected, the control named from the catalog in the current locale — and the
// caveat for an offered but unreviewed catalog: a mark beside its name, a
// notice with the reader while the page speaks it.
#![cfg(feature = "ssr")]

use leptos::prelude::*;
use sounding_web_copy::{Locale, en, es, he};
use sounding_web_prefs::brand::{self, HeroLogo, Lockup};
use sounding_web_prefs::footer::PageFooter;
use sounding_web_prefs::theme::{self, Theme, ThemeSwitch};
use sounding_web_prefs::{LocaleSwitch, PageHeader};

fn rendered() -> String {
    view! { <LocaleSwitch/> }.to_html()
}

/// The whole header, controls and caveat — what a shell actually mounts.
fn header() -> String {
    view! { <PageHeader home="/"/> }.to_html()
}

/// The controls share one row, so they read as a pair of page-level
/// settings rather than as two unrelated widgets in a corner.
// The language control renders only when two or more locales are offered,
// which only a preview build does while the served build is English-only.
#[cfg(feature = "preview-locales")]
#[test]
fn the_header_carries_both_controls_on_one_row() {
    sounding_web_copy::set_current(Locale::En);
    let html = header();
    let row = html
        .find(r#"class="header-controls""#)
        .expect("the header opens with the controls' row");
    let theme = html
        .find(r#"class="theme-switch""#)
        .expect("the appearance control is in it");
    let locale = html
        .find(r#"class="locale-switch""#)
        .expect("the language control is in it");
    assert!(row < theme && theme < locale, "{html}");
}

/// The row's geometry does not mirror with the page,
/// so the closed select says which direction its own name reads in —
/// otherwise an unreviewed right-to-left locale's parenthesised mark is
/// laid out against its language.
// The language control renders only when two or more locales are offered,
// which only a preview build does while the served build is English-only.
#[cfg(feature = "preview-locales")]
#[test]
fn the_select_declares_the_direction_of_the_name_it_shows() {
    for locale in [Locale::En, Locale::He] {
        sounding_web_copy::set_current(locale);
        let html = rendered();
        let select = html
            .split("<select")
            .nth(1)
            .expect("the control is a select");
        let select = &select[..select.find('>').expect("the open tag ends")];
        assert!(
            select.contains(&format!(r#"dir="{}""#, locale.dir())),
            "{locale:?} reads {}: {select}",
            locale.dir()
        );
    }
}

/// The appearance control shows all three states at once, named from the
/// catalog in the page's language, and says which one is in force. Nothing
/// is stored in a native render, so that one is Auto — the default.
#[test]
fn the_appearance_control_shows_three_named_states_with_the_default_pressed() {
    sounding_web_copy::set_current(Locale::En);
    let html = header();
    assert!(
        html.contains(&format!(r#"aria-label="{}""#, en::theme::LABEL)),
        "{html}"
    );
    for state in [en::theme::AUTO, en::theme::LIGHT, en::theme::DARK] {
        assert!(html.contains(state), "{state} is shown: {html}");
    }
    assert_eq!(html.matches(r#"aria-pressed="true""#).count(), 1, "{html}");
    let pressed = html
        .split("<button")
        .find(|button| button.contains(r#"aria-pressed="true""#))
        .expect("one state is in force");
    assert!(
        pressed.contains(en::theme::AUTO),
        "the default is the system's: {pressed}"
    );
}

/// The control's markup for a site without the wasm (the blog, the pricing
/// demo), which pastes it beside theme.css and theme.js.
const STATIC_SWITCH: &str = "theme-switch.html";

fn static_switch() -> String {
    let path = format!("{}/{STATIC_SWITCH}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{STATIC_SWITCH} is readable: {e}"))
}

/// What a pasted copy needs beyond the component's own render: the hook
/// theme.js finds the group by, and each button's state. Removing exactly
/// these (and the comment and the indentation) has to leave the component's
/// English render, so the two controls cannot drift apart in shape,
/// labels, order or the state shown before the script runs.
#[test]
fn the_static_switch_is_this_controls_own_markup() {
    sounding_web_copy::set_current(Locale::En);
    // `<!>` is the renderer's placeholder for the list of buttons, a marker
    // for hydration rather than markup a pasted copy should carry.
    let component = view! { <ThemeSwitch/> }.to_html().replace("<!>", "");

    let mut snippet = static_switch();
    if let Some(open) = snippet.find("<!--") {
        let close = snippet[open..].find("-->").expect("the comment closes") + open + 3;
        snippet.replace_range(open..close, "");
    }
    let mut stripped: String = snippet.lines().map(str::trim).collect();
    stripped = stripped.replacen(" data-theme-switch", "", 1);
    for value in ["auto", "light", "dark"] {
        stripped = stripped.replacen(&format!(r#" value="{value}""#), "", 1);
    }
    assert_eq!(stripped, component);
}

/// Each pasted button names the state theme.js applies for it: the two
/// stored names, and anything else (`auto`) as the default, the way
/// `resolve` reads storage. In the component's order.
#[test]
fn the_static_switch_buttons_name_their_states() {
    let snippet = static_switch();
    let values: Vec<&str> = snippet
        .split(r#"value=""#)
        .skip(1)
        .map(|rest| &rest[..rest.find('"').expect("the value closes")])
        .collect();
    let states: Vec<Theme> = values
        .iter()
        .map(|value| theme::resolve(Some(value)))
        .collect();
    assert_eq!(states, Theme::ALL, "{values:?}");
    assert!(snippet.contains(" data-theme-switch"), "{snippet}");
}

/// Every state's name is copy like everything else: the control speaks the
/// page's language.
#[cfg(feature = "preview-locales")]
#[test]
fn the_appearance_states_follow_the_current_locale() {
    sounding_web_copy::set_current(Locale::Xa);
    let html = header();
    for state in [en::theme::AUTO, en::theme::LIGHT, en::theme::DARK] {
        assert!(
            html.contains(&sounding_web_copy::accent(state)),
            "{state}: {html}"
        );
    }
}

// The language control renders only when two or more locales are offered,
// which only a preview build does while the served build is English-only.
#[cfg(feature = "preview-locales")]
#[test]
fn every_offered_locale_is_an_option_and_the_current_one_is_selected() {
    sounding_web_copy::set_current(Locale::En);
    let html = rendered();
    assert_eq!(
        html.matches("<option").count(),
        Locale::offered().count(),
        "{html}"
    );
    assert_eq!(html.matches(" selected").count(), 1, "{html}");
    for locale in Locale::offered() {
        assert!(html.contains(locale.native_name()), "{html}");
        assert!(
            html.contains(&format!(r#"value="{}""#, locale.tag())),
            "{html}"
        );
    }
    assert!(
        !html.contains("<button"),
        "the control is a select, not a row of buttons: {html}"
    );
    assert!(html.contains("🌐"), "the globe anchors recognition: {html}");
}

// The language control renders only when two or more locales are offered,
// which only a preview build does while the served build is English-only.
#[cfg(feature = "preview-locales")]
#[test]
fn the_select_is_named_from_the_catalog_in_the_current_locale() {
    sounding_web_copy::set_current(Locale::En);
    let html = rendered();
    assert!(
        html.contains(&format!(r#"aria-label="{}""#, en::locale::SWITCH_LABEL)),
        "{html}"
    );
}

/// Switching the current locale moves the selection and speaks the
/// control's name in the new locale — the control itself is copy like
/// everything else.
#[cfg(feature = "preview-locales")]
#[test]
fn the_selection_and_the_name_follow_the_current_locale() {
    sounding_web_copy::set_current(Locale::Xa);
    let html = rendered();
    let selected = html
        .split("<option")
        .find(|option| option.contains(" selected"))
        .expect("the current locale is the selected option");
    assert!(selected.contains(Locale::Xa.native_name()), "{selected}");
    let label = sounding_web_copy::accent(en::locale::SWITCH_LABEL);
    assert!(html.contains(&format!(r#"aria-label="{label}""#)), "{html}");
}

/// The served shape (the nix dist builds without the preview feature; the
/// gate runs this crate that way): English only, while the English copy is
/// being reworked (decided 2026-11-29). The translations stay carried and
/// tested, and preview builds still offer them; with one locale offered the
/// control does not render at all.
#[cfg(not(feature = "preview-locales"))]
#[test]
fn the_served_build_offers_english_only_and_no_control() {
    assert_eq!(Locale::offered().collect::<Vec<_>>(), vec![Locale::En]);
    assert!(Locale::ALL.len() >= 3, "the translations are still carried");
    assert!(!rendered().contains("<select"), "{}", rendered());
}

/// An offered-but-unreviewed locale is marked in the control in its own
/// language, whatever the page speaks — the mark travels with the name —
/// and each option declares its language and direction so the name reads
/// right in any page.
// The language control renders only when two or more locales are offered,
// which only a preview build does while the served build is English-only.
#[cfg(feature = "preview-locales")]
#[test]
fn an_unreviewed_locale_is_marked_in_its_own_language() {
    sounding_web_copy::set_current(Locale::En);
    let html = rendered();
    for (locale, mark) in [
        (Locale::Es, es::locale::UNREVIEWED_MARK),
        (Locale::He, he::locale::UNREVIEWED_MARK),
    ] {
        assert!(
            html.contains(&format!("{} ({mark})", locale.native_name())),
            "{locale:?} is marked: {html}"
        );
        assert!(
            html.contains(&format!(
                r#"lang="{}" dir="{}""#,
                locale.tag(),
                locale.dir()
            )),
            "{locale:?} declares its language and direction: {html}"
        );
    }
    assert!(
        !html.contains(&format!("{} (", Locale::En.native_name())),
        "English is the reviewed reference: {html}"
    );
}

/// The caveat sits with the reader: a notice in the page's language under
/// the control while the current locale is unreviewed, nothing when it is
/// reviewed.
#[test]
fn the_notice_shows_for_an_unreviewed_current_locale_only() {
    sounding_web_copy::set_current(Locale::Es);
    let html = header();
    assert!(html.contains(r#"class="locale-notice""#), "{html}");
    assert!(html.contains(es::locale::UNREVIEWED_NOTICE), "{html}");
    sounding_web_copy::set_current(Locale::He);
    assert!(header().contains(he::locale::UNREVIEWED_NOTICE));
    sounding_web_copy::set_current(Locale::En);
    let html = header();
    assert!(!html.contains("locale-notice"), "{html}");
}

/// A reload mid-Sounding would lose the once-shown invite or abandon the run,
/// so the app holds the control on those stages: held, it renders disabled with
/// the reason as its title; released, it is the plain control again.
// The language control renders only when two or more locales are offered,
// which only a preview build does while the served build is English-only.
#[cfg(feature = "preview-locales")]
#[test]
fn a_held_control_renders_disabled_with_the_reason_as_its_title() {
    sounding_web_copy::set_current(Locale::En);
    let open_tag = || {
        let html = rendered();
        let select = html
            .split("<select")
            .nth(1)
            .expect("the control is a select")
            .to_string();
        select[..select.find('>').expect("the open tag ends")].to_string()
    };
    sounding_web_prefs::hold_locale_switch(true);
    let held = open_tag();
    assert!(held.contains("disabled"), "{held}");
    assert!(
        held.contains(&format!(r#"title="{}""#, en::locale::SWITCH_LOCKED)),
        "{held}"
    );
    sounding_web_prefs::hold_locale_switch(false);
    let released = open_tag();
    assert!(!released.contains("disabled"), "{released}");
    assert!(!released.contains("title="), "{released}");
}

/// The footer under every Sounding site, rendered as the product's shells
/// mount it and as footer.html carries it for the sites without the wasm.
fn footer(badges: &'static str) -> String {
    // `<!>` as above: a hydration marker, not markup.
    view! { <PageFooter badges=badges/> }
        .to_html()
        .replace("<!>", "")
}

const STATIC_FOOTER: &str = "footer.html";

/// Every site links every other in the same order, the hub first (with its
/// How it works page beside it) and the source last, by absolute URL: the
/// same markup lands on four origins.
#[test]
fn the_footer_links_every_sounding_site_and_the_source_in_order() {
    sounding_web_copy::set_current(Locale::En);
    let html = footer("/badges/");
    assert!(
        html.contains(&format!(r#"aria-label="{}""#, en::footer::LABEL)),
        "{html}"
    );
    let mut from = 0;
    for (href, label) in [
        ("https://thesounding.site/", en::footer::HOME),
        ("https://thesounding.site/about/how", en::footer::HOW),
        ("https://free.thesounding.site/", en::footer::FREE),
        ("https://pricing.thesounding.site/", en::footer::PRICING),
        ("https://blog.thesounding.site/", en::footer::BLOG),
        (
            "https://github.com/thesoundingsite/sounding",
            en::footer::SOURCE,
        ),
        (
            "https://thesounding.site/about/third-party.txt",
            en::footer::LICENSES,
        ),
    ] {
        let link = format!(r#"href="{href}">{label}</a>"#);
        from += html[from..]
            .find(&link)
            .unwrap_or_else(|| panic!("{link} is missing or out of order: {html}"));
    }
}

/// The AI:X badge comes as both of 0rwx's images, one per scheme, served
/// from the directory the site ships them in; only the light one carries
/// the alt text, so a screen reader announces the badge once whichever
/// theme.css shows.
#[test]
fn the_ai_badge_is_both_images_from_the_given_directory_announced_once() {
    sounding_web_copy::set_current(Locale::En);
    let html = footer("/badges/");
    assert!(html.contains(r#"href="https://0rwx.com/""#), "{html}");
    assert!(
        html.contains(&format!(r#"title="{}""#, en::footer::AI_BADGE)),
        "{html}"
    );
    assert!(
        html.contains(r#"src="/badges/AI-X-light.svg" alt="AI:X""#),
        "{html}"
    );
    assert!(
        html.contains(r#"src="/badges/AI-X-dark.svg" alt="""#),
        "{html}"
    );
    assert_eq!(html.matches(r#"alt="AI:X""#).count(), 1, "{html}");
}

/// The pasted copy is the component's English render over `/0rwx/`, the
/// directory the blog serves the badges from, once the comment and the
/// indentation are gone: the two footers cannot drift apart.
#[test]
fn the_static_footer_is_this_components_own_markup() {
    sounding_web_copy::set_current(Locale::En);
    let path = format!("{}/{STATIC_FOOTER}", env!("CARGO_MANIFEST_DIR"));
    let mut snippet = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{STATIC_FOOTER} is readable: {e}"));
    if let Some(open) = snippet.find("<!--") {
        let close = snippet[open..].find("-->").expect("the comment closes") + open + 3;
        snippet.replace_range(open..close, "");
    }
    let stripped: String = snippet.lines().map(str::trim).collect();
    assert_eq!(stripped, footer("/0rwx/"));
}

/// The lockup: the logo, then the domain as the wordmark, as one link home.
/// The logo is inline SVG coloured by theme.css's classes (an `<img>` would
/// follow the system's scheme, not the page's choice) and carries no
/// `<style>`, which the paid pages' CSP refuses. The link is named once, by
/// the domain; the drawn parts are hidden from a screen reader.
fn lockup(href: &'static str, steps: bool) -> String {
    view! { <Lockup href=href steps=steps/> }
        .to_html()
        .replace("<!>", "")
}

#[test]
fn the_lockup_is_the_logo_then_the_domain_named_once() {
    let html = lockup("/", false);
    assert!(
        html.starts_with(r#"<a href="/" aria-label="thesounding.site" class="lockup">"#),
        "{html}"
    );
    assert_eq!(brand::NAME, "thesounding.site");
    assert!(!html.contains("<style"), "{html}");
    let svg = html.find("<svg").expect("the logo is inline SVG");
    assert!(html[svg..].starts_with(r#"<svg viewBox="#), "{html}");
    // each colour class leads its element's classes (the parts it colours
    // also carry their names in the ping and echo)
    for class in ["logo-ink", "logo-accent", "logo-accent-fill"] {
        assert!(
            html.contains(&format!(r#"class="{class}""#))
                || html.contains(&format!(r#"class="{class} "#)),
            "{class}: {html}"
        );
    }
    let mut from = svg;
    for part in [
        r#"<span class="lockup-word" aria-hidden="true">"#,
        r#"<span class="lockup-the">the</span>"#,
        r#"<span class="lockup-name">sounding</span>"#,
        r#"<span class="lockup-dot"></span>"#,
        r#"<span class="lockup-site">site</span>"#,
    ] {
        from += html[from..]
            .find(part)
            .unwrap_or_else(|| panic!("{part} is missing or out of order: {html}"));
    }
    assert_eq!(html.matches("aria-label=").count(), 1, "{html}");
    assert!(
        html.contains(r#"<svg viewBox="10.50 2.30 43.10 59.20" aria-hidden="true" class="logo">"#),
        "{html}"
    );
}

/// The header's lockup steps down as the row narrows (theme.css): it says so
/// with a class, so the footer's stays whole.
#[test]
fn only_a_stepping_lockup_carries_the_step_class() {
    assert!(
        lockup("/", true).starts_with(
            r#"<a href="/" aria-label="thesounding.site" class="lockup lockup-steps">"#
        )
    );
    assert!(
        lockup("/", false)
            .starts_with(r#"<a href="/" aria-label="thesounding.site" class="lockup">"#)
    );
}

/// The pasted copy for a site without the wasm (the blog's header): the
/// component's render linking to the product, once the comment and the
/// indentation are gone.
#[test]
fn the_static_lockup_is_this_components_own_markup() {
    let path = format!("{}/lockup.html", env!("CARGO_MANIFEST_DIR"));
    let mut snippet =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("lockup.html is readable: {e}"));
    if let Some(open) = snippet.find("<!--") {
        let close = snippet[open..].find("-->").expect("the comment closes") + open + 3;
        snippet.replace_range(open..close, "");
    }
    let stripped: String = snippet.lines().map(str::trim).collect();
    assert_eq!(stripped, lockup("https://thesounding.site/", false));
}

/// The header row opens with the lockup, linking to the home it is given,
/// stepping down as the row narrows; the controls follow it.
#[test]
fn the_header_row_opens_with_the_lockup_home() {
    sounding_web_copy::set_current(Locale::En);
    let html = header();
    let row = html.find(r#"class="header-controls""#).expect("the row");
    let lockup = html
        .find(r#"<a href="/" aria-label="thesounding.site" class="lockup lockup-steps">"#)
        .expect("the stepping lockup, linking home");
    let theme = html
        .find(r#"class="theme-switch""#)
        .expect("the appearance control");
    assert!(row < lockup && lockup < theme, "{html}");
}

/// Each appearance state is an icon whose name, in the page's language, is
/// both what a screen reader says and what a pointer's hover shows: the
/// words made the row too wide to share with the lockup in Spanish.
#[test]
fn each_appearance_state_is_an_icon_named_in_the_page_language() {
    for (locale, states) in [
        (
            Locale::En,
            [en::theme::AUTO, en::theme::LIGHT, en::theme::DARK],
        ),
        (
            Locale::Es,
            [es::theme::AUTO, es::theme::LIGHT, es::theme::DARK],
        ),
    ] {
        sounding_web_copy::set_current(locale);
        let html = view! { <ThemeSwitch/> }.to_html();
        let buttons: Vec<&str> = html.split("<button").skip(1).collect();
        assert_eq!(buttons.len(), 3, "{html}");
        for (button, state) in buttons.iter().zip(states) {
            assert!(
                button.contains(&format!(r#"aria-label="{state}" title="{state}""#)),
                "{locale:?} {state}: {button}"
            );
            assert!(button.contains(r#"<svg aria-hidden="true""#), "{button}");
            assert!(
                !button.contains(&format!(">{state}<")),
                "the name is not shown as text: {button}"
            );
        }
    }
    sounding_web_copy::set_current(Locale::En);
}

/// The closed language control shows the language's tag, not its name, so
/// it is as narrow in Spanish as in English; the names, and the unreviewed
/// mark, are in the list it opens.
// The language control renders only when two or more locales are offered,
// which only a preview build does while the served build is English-only.
#[cfg(feature = "preview-locales")]
#[test]
fn the_closed_language_control_shows_the_current_tag() {
    for locale in [Locale::En, Locale::Es, Locale::He] {
        sounding_web_copy::set_current(locale);
        let html = rendered();
        let tag = locale.tag().to_uppercase();
        assert!(
            html.contains(&format!(
                r#"<span aria-hidden="true" class="locale-tag">{tag}</span>"#
            )),
            "{locale:?}: {html}"
        );
        assert!(
            html.find(r#"class="locale-tag""#) < html.find("<select"),
            "the tag sits under the select, which comes last: {html}"
        );
    }
    sounding_web_copy::set_current(Locale::En);
}

/// The footer opens with the whole lockup, linking to the product from
/// whichever site it closes.
#[test]
fn the_footer_opens_with_the_whole_lockup() {
    sounding_web_copy::set_current(Locale::En);
    let html = footer("/badges/");
    let lockup = html
        .find(
            r#"<a href="https://thesounding.site/" aria-label="thesounding.site" class="lockup">"#,
        )
        .expect("the lockup, linking to the product");
    let nav = html.find("<nav").expect("the links");
    assert!(lockup < nav, "{html}");
}

// ---- the logo's ping and echo (decided 2026-11-27) -----------------------

/// The `d` of the one `<path>` carrying exactly `class`.
fn path_d(html: &str, class: &str) -> String {
    let marker = format!(r#"class="{class}""#);
    assert_eq!(html.matches(&marker).count(), 1, "{class}: {html}");
    let at = html.find(&marker).unwrap();
    let open = html[..at].rfind("<path").expect("a path");
    let tag = &html[open..at + html[at..].find('>').unwrap()];
    let d = tag.find(r#"d=""#).expect("a d attribute") + 3;
    let end = tag[d..].find('"').unwrap() + d;
    tag[d..end].to_string()
}

/// The ping leaves the bottom dot and lights its arcs one by one, then the
/// echo lights the top arcs into the top dot, so each arc is a path of its
/// own, named in the order it lights. Split, they draw exactly the strokes
/// the logo drew as two paths, so the still logo is unchanged.
#[test]
fn each_arc_is_its_own_path_named_in_the_order_it_lights() {
    let html = lockup("/", false);
    let ping: Vec<String> = (1..=3)
        .map(|n| path_d(&html, &format!("logo-accent logo-ping-arc logo-ping-{n}")))
        .collect();
    let echo: Vec<String> = (1..=3)
        .map(|n| path_d(&html, &format!("logo-accent logo-echo-arc logo-echo-{n}")))
        .collect();
    // innermost (nearest the bottom dot) first; lowest (farthest from the
    // top dot) first
    assert_eq!(
        format!("{}{}{}", ping[2], ping[1], ping[0]),
        "M42.02 47.15A12.42 12.42 0 0 1 24.67 53.47M39.48 42.5A8.98 8.98 0 0 1 23.62 48.27M35.63 40.43A5.54 5.54 0 1 1 25.24 44.21"
    );
    assert_eq!(
        format!("{}{}{}", echo[2], echo[1], echo[0]),
        "M28.26 15.97A43.04 43.04 0 0 1 48.26 21.77M27.44 19.75A39.24 39.24 0 0 1 46.94 25.41M27.98 23.56A35.44 35.44 0 0 1 44.44 28.34"
    );
    // the bottom dot turns with the lower bowl; the top dot does not
    let lower = html.find(r#"class="logo-lower""#).expect("the lower bowl");
    let ping_dot = html
        .find(r#"class="logo-accent-fill logo-ping-dot""#)
        .unwrap();
    let echo_dot = html
        .find(r#"class="logo-accent-fill logo-echo-dot""#)
        .unwrap();
    let lower_end = lower + html[lower..].find("</g>").unwrap();
    assert!(lower < ping_dot && ping_dot < lower_end, "{html}");
    assert!(echo_dot > lower_end, "{html}");
    assert!(html.contains(r#"class="logo-upper""#), "{html}");
}

/// Three waves for each dot, centred on it, hidden by their own attributes
/// until theme.css animates them, so a page whose stylesheet predates them
/// still shows the plain logo.
#[test]
fn each_dot_carries_three_hidden_waves() {
    let html = lockup("/", false);
    for (dot, (cx, cy)) in [("ping", ("30.5", "42.5")), ("echo", ("39.68", "13.99"))] {
        for n in 1..=3 {
            let class = format!(r#"class="logo-wave logo-{dot}-wave-{n}""#);
            let at = html
                .find(&class)
                .unwrap_or_else(|| panic!("{class}: {html}"));
            let open = html[..at].rfind("<circle").unwrap();
            let tag = &html[open..at + html[at..].find('>').unwrap()];
            for attr in [
                format!(r#"cx="{cx}""#),
                format!(r#"cy="{cy}""#),
                r#"fill="none""#.to_string(),
                r#"opacity="0""#.to_string(),
            ] {
                assert!(tag.contains(&attr), "{attr} on {dot} wave {n}: {tag}");
            }
        }
    }
}

/// The logo the Computing screen plays: the same drawing, framed from the
/// origin so the upper bowl's swing turns about its pivot (theme.css's
/// `transform-origin: 32px 33px`), the lower stroke measured as one so it
/// can draw itself, and the echo shown once the session says it arrived.
#[test]
fn the_hero_logo_is_the_logo_framed_from_the_origin() {
    let still = view! { <HeroLogo arrived=Signal::stored(false)/> }.to_html();
    assert!(
        still.contains(r#"<svg viewBox="0 0 64 64" aria-hidden="true" class="logo logo-hero">"#),
        "{still}"
    );
    assert!(still.contains(r#"pathLength="1""#), "{still}");
    assert_eq!(
        path_d(&still, "logo-accent logo-ping-arc logo-ping-1"),
        path_d(&lockup("/", false), "logo-accent logo-ping-arc logo-ping-1")
    );
    let arrived = view! { <HeroLogo arrived=Signal::stored(true)/> }.to_html();
    assert!(
        arrived.contains(r#"class="logo logo-hero logo-arrived""#),
        "{arrived}"
    );
}
