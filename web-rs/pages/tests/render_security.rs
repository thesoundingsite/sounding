// Renders the security page server-side (the ssr feature exists solely
// for these tests) and checks every approved copy string and the section
// structure of the shipped page.
#![cfg(feature = "ssr")]

use leptos::prelude::*;
use sounding_web_pages::SecurityPage;

/// Leptos escapes text nodes; expected strings must be escaped the same
/// way before searching the rendered HTML.
fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn rendered() -> String {
    view! { <SecurityPage/> }.to_html()
}

#[test]
fn renders_every_approved_string() {
    let html = rendered();
    for (section, entry, value) in sounding_web_copy::en::STRINGS {
        if *section != "security" {
            continue;
        }
        let needle = escape(value);
        assert!(
            html.contains(&needle),
            "rendered page is missing copy key {entry}"
        );
    }
}

#[test]
fn matches_shipped_page_structure() {
    let html = rendered();
    assert!(html.contains(&format!(
        "<h1>{}</h1>",
        escape(sounding_web_copy::security::title())
    )));
    assert_eq!(html.matches("<h2>").count(), 4, "four section headings");
    assert_eq!(html.matches("<ul>").count(), 1, "one list");
    assert_eq!(html.matches("<li>").count(), 6, "six threat-model items");
    assert_eq!(html.matches("<p>").count(), 7, "seven plain paragraphs");
    // The page makes no headline claim of its own.
    assert_eq!(
        html.matches("class=\"claim\"").count(),
        0,
        "no claim paragraph"
    );
}
