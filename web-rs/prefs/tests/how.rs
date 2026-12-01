//! The "How it works" page (`web/how/`) is plain files, not a Leptos shell,
//! and relayd will serve it under the same Content-Security-Policy as every
//! other page: `script-src 'self'` and `style-src 'self'`. So its shell may
//! carry no inline script, no `<style>` element and no `style` attribute.
//! It is a site without the wasm, so it takes the shared look the way the
//! blog and the pricing demo do (`web/README.md`): theme.css, theme.js as a
//! classic script in the head, and the lockup, appearance control and
//! footer pasted from this crate's snippets, which `render.rs` pins to their
//! components. This pins the pastes to the snippets.
//!
//! Its copy is the catalog's `how-*` entries (the copy crate's
//! `i18n/en.ftl`), which the page reads from `web/how/copy.en.js`. The
//! copy crate reads nothing outside itself (its `self_contained` test), so
//! the pins that hold the page and the catalog together live here: the
//! committed module is what the catalog generates; every `how-*` id the
//! page names is in the catalog and every entry is named; the shell's own
//! text (shown before the script runs) is the catalog's.

use std::collections::BTreeSet;

const SHELL: &str = "../../web/how/index.html";

/// From the shell, the theme script beside this crate's sources.
const THEME_TAG: &str = r#"<script src="../../web-rs/prefs/theme.js"></script>"#;

fn repo_file(relative: &str) -> String {
    let path = format!("{}/{relative}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{relative} is readable: {e}"))
}

/// A snippet's markup: the file after its leading `<!-- … -->` comment.
fn snippet(name: &str) -> String {
    let file = repo_file(name);
    let (_, markup) = file
        .split_once("-->")
        .unwrap_or_else(|| panic!("{name} starts with its comment"));
    markup.trim().to_string()
}

#[test]
fn the_shell_carries_no_inline_script_or_style() {
    let html = repo_file(SHELL);
    for (at, _) in html.match_indices("<script") {
        let tag_end = html[at..].find('>').expect("a script tag closes") + at;
        let tag = &html[at..=tag_end];
        assert!(tag.contains(" src="), "{SHELL}: an inline script: {tag}");
        assert!(
            html[tag_end + 1..].starts_with("</script>"),
            "{SHELL}: a script with a src and a body: {tag}"
        );
    }
    assert!(!html.contains("<style"), "{SHELL}: a <style> element");
    assert!(!html.contains(" style="), "{SHELL}: a style attribute");
}

#[test]
fn the_shell_loads_the_theme_before_the_first_paint() {
    let html = repo_file(SHELL);
    let tag = html
        .find(THEME_TAG)
        .unwrap_or_else(|| panic!("{SHELL} does not load theme.js as {THEME_TAG}"));
    let body = html.find("<body").expect("a body");
    assert!(tag < body, "{SHELL}: theme.js loads before the body");
    let theme_css = html.find("../src/theme.css").expect("theme.css is linked");
    let own_css = html
        .find(r#"href="styles.css""#)
        .expect("the page's sheet is linked");
    assert!(theme_css < own_css, "{SHELL}: theme.css comes first");
}

#[test]
fn the_shell_pastes_the_shared_lockup_control_and_footer_verbatim() {
    let html = repo_file(SHELL);
    for name in ["lockup.html", "theme-switch.html", "footer.html"] {
        let markup = snippet(name);
        assert!(
            html.contains(&markup),
            "{SHELL} does not carry {name}'s markup verbatim; paste it again"
        );
    }
}

const SCRIPTS: [&str; 5] = [
    "how.js",
    "page.js",
    "components.js",
    "scenes.js",
    "simple-scenes.js",
];

fn how_file(name: &str) -> String {
    repo_file(&format!("../../web/how/{name}"))
}

/// Every `how-*` id quoted in a script: `"how-…"`.
fn quoted_ids(source: &str) -> BTreeSet<String> {
    let mut ids = BTreeSet::new();
    for (at, _) in source.match_indices("\"how-") {
        let rest = &source[at + 1..];
        let end = rest.find('"').expect("a quoted id closes");
        ids.insert(rest[..end].to_string());
    }
    ids
}

/// The ids the shell names: the values of its `data-copy` and
/// `data-copy-aria` attributes (its class names are not ids).
fn shell_ids(html: &str) -> BTreeSet<String> {
    let mut ids = BTreeSet::new();
    for attribute in [" data-copy=\"", " data-copy-aria=\""] {
        for (at, _) in html.match_indices(attribute) {
            let rest = &html[at + attribute.len()..];
            ids.insert(rest[..rest.find('"').expect("the id closes")].to_string());
        }
    }
    ids
}

fn catalog_ids() -> BTreeSet<String> {
    sounding_web_copy::how_entries()
        .into_iter()
        .map(|(id, _)| id)
        .collect()
}

#[test]
fn the_committed_module_is_what_the_catalog_generates() {
    assert_eq!(
        how_file("copy.en.js"),
        sounding_web_copy::how_module(),
        "web/how/copy.en.js is out of date: from web-rs/, run \
         cargo run --locked -p sounding-web-copy --bin emit -- how > ../web/how/copy.en.js"
    );
}

#[test]
fn the_page_names_every_how_entry_and_nothing_else() {
    let mut named = shell_ids(&how_file("index.html"));
    for script in SCRIPTS {
        named.extend(quoted_ids(&how_file(script)));
    }
    let catalog = catalog_ids();
    let missing: Vec<_> = named.difference(&catalog).collect();
    let unused: Vec<_> = catalog.difference(&named).collect();
    assert!(
        missing.is_empty(),
        "the page names ids the catalog lacks: {missing:?}"
    );
    assert!(
        unused.is_empty(),
        "how-* entries nothing on the page names: {unused:?}"
    );
}

#[test]
fn the_shells_own_text_is_the_catalogs() {
    let html = how_file("index.html");
    let entries: std::collections::BTreeMap<_, _> =
        sounding_web_copy::how_entries().into_iter().collect();
    let mut checked = 0;
    for (at, _) in html.match_indices(" data-copy=\"") {
        let rest = &html[at + " data-copy=\"".len()..];
        let id = &rest[..rest.find('"').expect("the id closes")];
        let text_start = rest.find('>').expect("the tag closes") + 1;
        let text = &rest[text_start..text_start + rest[text_start..].find('<').expect("text ends")];
        assert_eq!(
            Some(&text.to_string()),
            entries.get(id),
            "web/how/index.html's text for {id} is not the catalog's"
        );
        checked += 1;
    }
    for (at, _) in html.match_indices(" data-copy-aria=\"") {
        let rest = &html[at + " data-copy-aria=\"".len()..];
        let id = &rest[..rest.find('"').expect("the id closes")];
        let tag = &html[html[..at].rfind('<').expect("in a tag")..at + rest.find('>').unwrap()];
        let expected = format!("aria-label=\"{}\"", entries.get(id).expect("a catalog id"));
        assert!(
            tag.contains(&expected),
            "web/how/index.html's aria-label for {id} is not the catalog's"
        );
        checked += 1;
    }
    assert!(checked > 0, "the shell carries no catalog text at all");
}
