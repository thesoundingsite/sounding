//! The footer every Sounding site shares: the lockup, links to the four sites,
//! the hub's How it works page, the source and the third-party notices, and the AI:X badge (0rwx.com). The product's shells mount it into
//! `<footer id="page-footer">`; the sites without the wasm — the blog, the
//! pricing demo — paste `footer.html`, this component's English render
//! (tests/render.rs pins the two together). The links are absolute because
//! the same markup lands on four origins.

use crate::brand::Lockup;
use leptos::prelude::*;
use sounding_web_copy::footer as copy;

/// The four sites, the source and the third-party notices, in the order the
/// footer shows them: the hub first, with its How it works page beside it,
/// the source and the notices last.
fn links() -> [(&'static str, &'static str); 7] {
    [
        ("https://thesounding.site/", copy::home()),
        ("https://thesounding.site/about/how", copy::how()),
        ("https://free.thesounding.site/", copy::free()),
        ("https://pricing.thesounding.site/", copy::pricing()),
        ("https://blog.thesounding.site/", copy::blog()),
        (
            "https://github.com/thesoundingsite/sounding",
            copy::source(),
        ),
        (
            "https://thesounding.site/about/third-party.txt",
            copy::licenses(),
        ),
    ]
}

/// The footer: the whole lockup on a line of its own, linking to the product
/// from whichever site this closes, then the links and the badge. `badges` is the directory, with its trailing slash, the site
/// serves 0rwx's two badge images from: each site ships its own copy, since
/// the paid site's CSP takes images from itself alone. Both images render;
/// theme.css shows the one for the scheme in force, which a `<picture>`
/// source's media query could not do (it never sees a manual choice). The
/// dark one's alt is empty so the badge is announced once.
#[component]
pub fn PageFooter(badges: &'static str) -> impl IntoView {
    view! {
        <div class="sounding-footer">
            <Lockup href="https://thesounding.site/" steps=false/>
            <nav aria-label=copy::label()>
                {links()
                    .into_iter()
                    .map(|(href, label)| view! { <a href=href>{label}</a> })
                    .collect_view()}
            </nav>
            <a class="ai-badge" href="https://0rwx.com/" title=copy::ai_badge()>
                <img
                    class="ai-badge-light"
                    src=format!("{badges}AI-X-light.svg")
                    alt="AI:X"
                    width="32"
                    height="32"
                />
                <img
                    class="ai-badge-dark"
                    src=format!("{badges}AI-X-dark.svg")
                    alt=""
                    width="32"
                    height="32"
                />
            </a>
        </div>
    }
}
