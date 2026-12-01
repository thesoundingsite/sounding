// Renders the page server-side (the ssr feature exists solely for this
// test) and checks every approved copy string and the shipped page's
// section structure.
#![cfg(feature = "ssr")]

use leptos::prelude::*;
use sounding_web_pages::PrivacyPage;

/// Leptos escapes text nodes; expected strings must be escaped the same
/// way before searching the rendered HTML.
fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn rendered() -> String {
    view! { <PrivacyPage/> }.to_html()
}

#[test]
fn renders_every_approved_string() {
    let html = rendered();
    for (section, entry, value) in sounding_web_copy::en::STRINGS {
        if *section != "privacy" {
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
        escape(sounding_web_copy::privacy::title())
    )));
    assert_eq!(html.matches("<h2>").count(), 6, "six section headings");
    assert_eq!(html.matches("<ul>").count(), 3, "three lists");
    assert_eq!(html.matches("<li>").count(), 14, "fourteen list items");
    assert_eq!(html.matches("<p>").count(), 8, "eight paragraphs");
}
