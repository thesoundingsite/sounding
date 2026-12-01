//! The Sounding logo and the lockup that pairs it with the domain,
//! thesounding.site, as the wordmark. The header opens with the lockup and
//! the footer with it again; the sites without the wasm paste `lockup.html`,
//! this component's render linking to the product (tests/render.rs pins the
//! two together).
//!
//! The logo is inline SVG, not a file: its strokes take theme.css's colour
//! tokens through the `logo-*` classes, so it follows the page's own
//! appearance choice, which an `<img>` would not (an image sees only the
//! system's scheme). It carries no `<style>` of its own, which the paid
//! pages' `style-src 'self'` would refuse.
use leptos::prelude::*;

/// The lockup's accessible name: the domain, which reads the same in every
/// language, so it is not copy.
pub const NAME: &str = "thesounding.site";

/// The logo: the sonar S, ink with accent pings and echoes. Cropped to its
/// ink, so its width follows from the height theme.css gives it. Hidden
/// from a screen reader: whatever contains it is named instead.
#[component]
pub fn Logo() -> impl IntoView {
    view! {
        <svg class="logo" viewBox="10.50 2.30 43.10 59.20" aria-hidden="true">
            <LogoParts/>
        </svg>
    }
}

/// The logo the Computing screen plays (styles.css): the same drawing,
/// framed from the origin rather than cropped, so the upper bowl's swing
/// turns about the bowls' pivot (`transform-origin: 32px 33px` reads in
/// viewBox units only when the viewBox starts at 0 0). `arrived` adds
/// `logo-arrived`, which plays the echo.
#[component]
pub fn HeroLogo(arrived: Signal<bool>) -> impl IntoView {
    view! {
        <svg
            class="logo logo-hero"
            class:logo-arrived=move || arrived.get()
            viewBox="0 0 64 64"
            aria-hidden="true"
        >
            <LogoParts/>
        </svg>
    }
}

/// The drawing both logos share. The bowls are two groups, each turned
/// about the S's centre: the upper is ink alone; the lower carries its ink,
/// the ping's arcs (innermost first), the bottom dot and its waves. The
/// echo's arcs (lowest first), the top dot and its waves stand outside
/// both. Each arc is a path of its own and named in the order it lights
/// (theme.css, styles.css); the waves are hidden by their own attributes
/// until a stylesheet animates them.
#[component]
fn LogoParts() -> impl IntoView {
    view! {
        <g class="logo-upper" transform="rotate(22 32 33)">
            <path
                class="logo-ink"
                stroke-width="3.5"
                stroke-linecap="round"
                d="M42.25 8.25A14.5 14.5 0 1 0 32 33"
            ></path>
        </g>
        <g class="logo-lower" transform="rotate(25 32 33)">
            <path
                class="logo-ink logo-lower-ink"
                stroke-width="3.5"
                stroke-linecap="round"
                pathLength="1"
                d="M32 33A13.5 13.5 0 1 1 21.81 55.36"
            ></path>
            <path
                class="logo-accent logo-ping-arc logo-ping-1"
                stroke-width="1.75"
                stroke-linecap="round"
                d="M35.63 40.43A5.54 5.54 0 1 1 25.24 44.21"
            ></path>
            <path
                class="logo-accent logo-ping-arc logo-ping-2"
                stroke-width="1.75"
                stroke-linecap="round"
                d="M39.48 42.5A8.98 8.98 0 0 1 23.62 48.27"
            ></path>
            <path
                class="logo-accent logo-ping-arc logo-ping-3"
                stroke-width="1.75"
                stroke-linecap="round"
                d="M42.02 47.15A12.42 12.42 0 0 1 24.67 53.47"
            ></path>
            <circle class="logo-accent-fill logo-ping-dot" cx="30.5" cy="42.5" r="1.75"></circle>
            <circle class="logo-wave logo-ping-wave-1" cx="30.5" cy="42.5" r="2" fill="none" opacity="0"></circle>
            <circle class="logo-wave logo-ping-wave-2" cx="30.5" cy="42.5" r="2" fill="none" opacity="0"></circle>
            <circle class="logo-wave logo-ping-wave-3" cx="30.5" cy="42.5" r="2" fill="none" opacity="0"></circle>
        </g>
        <path
            class="logo-accent logo-echo-arc logo-echo-1"
            stroke-width="1.75"
            stroke-linecap="round"
            d="M27.98 23.56A35.44 35.44 0 0 1 44.44 28.34"
        ></path>
        <path
            class="logo-accent logo-echo-arc logo-echo-2"
            stroke-width="1.75"
            stroke-linecap="round"
            d="M27.44 19.75A39.24 39.24 0 0 1 46.94 25.41"
        ></path>
        <path
            class="logo-accent logo-echo-arc logo-echo-3"
            stroke-width="1.75"
            stroke-linecap="round"
            d="M28.26 15.97A43.04 43.04 0 0 1 48.26 21.77"
        ></path>
        <circle class="logo-accent-fill logo-echo-dot" cx="39.68" cy="13.99" r="1.75"></circle>
        <circle class="logo-wave logo-echo-wave-1" cx="39.68" cy="13.99" r="2" fill="none" opacity="0"></circle>
        <circle class="logo-wave logo-echo-wave-2" cx="39.68" cy="13.99" r="2" fill="none" opacity="0"></circle>
        <circle class="logo-wave logo-echo-wave-3" cx="39.68" cy="13.99" r="2" fill="none" opacity="0"></circle>
    }
}

/// How long the lockup's ping runs (theme.css: the last wave fades by
/// 1670 ms), after which `lockup-ping` comes off so the next hover replays it.
pub const PING_MS: u64 = 1800;

/// The lockup: the logo, then "the", "sounding", a drawn accent dot and
/// "site", as one link to `href`, named by [`NAME`]. With `steps` it carries
/// `lockup-steps`, which theme.css reads to drop "the", the dot and "site",
/// then the word, as the header row narrows; without it the lockup stays
/// whole (the footer's). When the pointer rests on it or it takes focus it
/// carries `lockup-ping` for [`PING_MS`], which plays the logo's ping and
/// echo (theme.css); theme.js does the same for the pasted copy.
#[component]
pub fn Lockup(href: &'static str, steps: bool) -> impl IntoView {
    let class = if steps {
        "lockup lockup-steps"
    } else {
        "lockup"
    };
    let pinging = RwSignal::new(false);
    let ping = move || {
        if !pinging.get_untracked() {
            pinging.set(true);
            set_timeout(
                move || pinging.set(false),
                std::time::Duration::from_millis(PING_MS),
            );
        }
    };
    view! {
        <a
            class=class
            class:lockup-ping=move || pinging.get()
            href=href
            aria-label=NAME
            on:mouseenter=move |_| ping()
            on:focus=move |_| ping()
        >
            <Logo/>
            <span class="lockup-word" aria-hidden="true">
                <span class="lockup-the">"the"</span>
                <span class="lockup-name">"sounding"</span>
                <span class="lockup-dot"></span>
                <span class="lockup-site">"site"</span>
            </span>
        </a>
    }
}
