//! The appearance choice has to be on the page before the first paint, and
//! the wasm that owns the control arrives long after it — so the shells
//! apply it themselves, with `theme.js` beside this crate's sources, a
//! classic blocking script in each shell's head. That file names the storage
//! key and the two attribute values, and this crate owns those constants:
//! this pins the file to them, the way the copy crate's shells test pins the
//! titles to the catalog.
//!
//! The shells carry no inline script at all: relayd serves the pages under a
//! Content-Security-Policy whose `script-src` is `'self'`, which an inline
//! script would break (relayd's `static_files` says why the policy is strict).

use sounding_web_prefs::brand::PING_MS;
use sounding_web_prefs::theme::{ATTRIBUTE, STORAGE_KEY, Theme};

const SHELLS: [&str; 3] = [
    "../app/index.html",
    "../app/join.html",
    "../pages/index.html",
];

/// How each shell names the theme file: trunk's script asset (the dev server
/// copies and links it), which the Nix dist builds rewrite to the packaged
/// path. Both shells sit one directory beside this crate, so the relative
/// path is the same from each.
const THEME_TAG: &str = r#"<script data-trunk src="../prefs/theme.js"></script>"#;

fn repo_file(relative: &str) -> String {
    let path = format!("{}/{relative}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{relative} is readable: {e}"))
}

#[test]
fn each_shell_loads_the_theme_file_before_the_first_paint() {
    for shell in SHELLS {
        let html = repo_file(shell);
        let tag = html
            .find(THEME_TAG)
            .unwrap_or_else(|| panic!("{shell} does not load theme.js as {THEME_TAG}"));
        // Before the body, or the paint it is there to get ahead of has
        // already happened. The exact tag above carries no `async`, `defer`
        // or `type="module"`, any of which would let the paint go first.
        let body = html
            .find("<body>")
            .unwrap_or_else(|| panic!("{shell} has a body"));
        assert!(tag < body, "{shell}: theme.js loads before the body");
    }
}

/// Every shell that links the stylesheet, the free page's included (it is
/// out of [`SHELLS`] only because it carries an inline script: GitHub Pages
/// sets no CSP).
const STYLED_SHELLS: [&str; 4] = [
    "../app/index.html",
    "../app/join.html",
    "../pages/index.html",
    "../free-page/index.html",
];

/// The tokens and the appearance control live in theme.css, and styles.css
/// paints with them, so a shell that drops the first loses every colour and
/// the control's shape.
#[test]
fn each_shell_links_the_theme_sheet_ahead_of_the_stylesheet() {
    const THEME_SHEET: &str = r#"<link data-trunk rel="css" href="../../web/src/theme.css" />"#;
    const STYLESHEET: &str = r#"<link data-trunk rel="css" href="../../web/src/styles.css" />"#;
    for shell in STYLED_SHELLS {
        let html = repo_file(shell);
        let theme = html
            .find(THEME_SHEET)
            .unwrap_or_else(|| panic!("{shell} does not link theme.css as {THEME_SHEET}"));
        let styles = html
            .find(STYLESHEET)
            .unwrap_or_else(|| panic!("{shell} does not link styles.css as {STYLESHEET}"));
        assert!(theme < styles, "{shell}: theme.css links first");
    }
}

#[test]
fn no_shell_carries_an_inline_script() {
    for shell in SHELLS {
        let html = repo_file(shell);
        for (at, _) in html.match_indices("<script") {
            let open = &html[at..];
            let end = open
                .find('>')
                .unwrap_or_else(|| panic!("{shell}: unclosed <script"));
            assert!(
                open[..end].contains(" src="),
                "{shell} has an inline script, which the pages' CSP refuses: {}",
                &open[..end + 1]
            );
        }
    }
}

/// On a site without the wasm, theme.js also drives the pasted control
/// (theme-switch.html): it finds the group by the hook the component never
/// renders, so on the product's own pages it leaves the Leptos control
/// alone; and it makes the same three moves `choose` does — store a name,
/// or for Auto remove the key and the attribute — and marks the pressed one.
#[test]
fn the_theme_file_drives_the_pasted_control_as_choose_does() {
    let script = repo_file("theme.js");
    let snippet = repo_file("theme-switch.html");
    for needle in [
        r#""[data-theme-switch]""#.to_string(),
        format!(r#"setItem("{STORAGE_KEY}""#),
        format!(r#"removeItem("{STORAGE_KEY}")"#),
        format!(r#"removeAttribute("{ATTRIBUTE}")"#),
        r#""aria-pressed""#.to_string(),
    ] {
        assert!(script.contains(&needle), "theme.js lacks {needle}");
    }
    assert!(snippet.contains(" data-theme-switch"), "{snippet}");
}

#[test]
fn the_theme_file_applies_a_stored_choice() {
    let script = repo_file("theme.js");
    assert!(
        script.contains(&format!(r#"getItem("{STORAGE_KEY}")"#)),
        "theme.js reads a key other than {STORAGE_KEY:?}"
    );
    assert!(
        script.contains(&format!(r#"setAttribute("{ATTRIBUTE}""#)),
        "theme.js stamps something other than {ATTRIBUTE:?}"
    );
    for state in Theme::ALL {
        if let Some(value) = state.attribute() {
            assert!(
                script.contains(&format!(r#""{value}""#)),
                "theme.js does not know {value:?}"
            );
        }
    }
}

/// The footer mounts into a shell element the way the header's controls do,
/// so every page carries it exactly when every shell carries the mount
/// point: after `<main>`, since it closes the page.
#[test]
fn each_shell_carries_the_footer_mount_point_below_main() {
    for shell in STYLED_SHELLS {
        let html = repo_file(shell);
        let main = html
            .find(r#"<main id="app"></main>"#)
            .unwrap_or_else(|| panic!("{shell} has <main id=\"app\">"));
        let footer = html
            .find(r#"<footer id="page-footer"></footer>"#)
            .unwrap_or_else(|| panic!("{shell} has no <footer id=\"page-footer\">"));
        assert!(main < footer, "{shell}: the footer comes after <main>");
    }
}

/// Each bundle hands the footer the directory its own dist copies the badge
/// images into, and the shell asks trunk's dev server for the same
/// directory, so the badge loads in both. The paid site serves only under
/// /wasm/ (relayd's static_files), and its CSP takes images from itself
/// alone, so each bundle carries its own copy.
#[test]
fn each_entry_mounts_the_footer_over_the_badges_its_dist_ships() {
    for (main, shells, base, nix, dest) in [
        (
            "../app/src/main.rs",
            &["../app/index.html", "../app/join.html"][..],
            "/wasm/join/0rwx/",
            "../../nix/join-dist.nix",
            "$out/wasm/join/0rwx",
        ),
        (
            "../pages/src/main.rs",
            &["../pages/index.html"][..],
            "/wasm/pages/0rwx/",
            "../../nix/pages-dist.nix",
            "$out/wasm/pages/0rwx",
        ),
        (
            "../free-page/src/main.rs",
            &["../free-page/index.html"][..],
            "./wasm/0rwx/",
            "../../nix/free-dist.nix",
            "$out/wasm/0rwx",
        ),
    ] {
        let call = format!(r#"mount_footer("{base}")"#);
        assert!(repo_file(main).contains(&call), "{main} lacks {call}");
        let copy = format!("cp -r web-rs/prefs/0rwx {dest}");
        assert!(repo_file(nix).contains(&copy), "{nix} lacks {copy}");
        let target = base.trim_start_matches(['.', '/']).trim_end_matches('/');
        let dev = format!(
            r#"<link data-trunk rel="copy-dir" href="../prefs/0rwx" data-target-path="{target}" />"#
        );
        for shell in shells {
            assert!(repo_file(shell).contains(&dev), "{shell} lacks {dev}");
        }
    }
}

/// The icons and the wordmark's font ride with each bundle the way the
/// badges do (`brand/`, beside `theme.css`): the paid pages' CSP takes
/// images and fonts from their own origin alone and relayd serves only
/// under /wasm/, so each dist ships its own copy, each shell links the
/// icons from it, and trunk's dev server is asked for the same directory.
#[test]
fn each_shell_links_the_icons_its_dist_ships() {
    for (shells, base, nix, dest) in [
        (
            &["../app/index.html", "../app/join.html"][..],
            "/wasm/join/brand/",
            "../../nix/join-dist.nix",
            "$out/wasm/join/brand",
        ),
        (
            &["../pages/index.html"][..],
            "/wasm/pages/brand/",
            "../../nix/pages-dist.nix",
            "$out/wasm/pages/brand",
        ),
        (
            &["../free-page/index.html"][..],
            "./wasm/brand/",
            "../../nix/free-dist.nix",
            "$out/wasm/brand",
        ),
    ] {
        let copy = format!("cp -r web-rs/prefs/brand {dest}");
        assert!(repo_file(nix).contains(&copy), "{nix} lacks {copy}");
        let target = base.trim_start_matches(['.', '/']).trim_end_matches('/');
        let dev = format!(
            r#"<link data-trunk rel="copy-dir" href="../prefs/brand" data-target-path="{target}" />"#
        );
        for shell in shells {
            let html = repo_file(shell);
            assert!(html.contains(&dev), "{shell} lacks {dev}");
            for link in [
                format!(r#"<link rel="icon" href="{base}favicon.svg" type="image/svg+xml" />"#),
                format!(
                    r#"<link rel="icon" href="{base}favicon-32.png" type="image/png" sizes="32x32" />"#
                ),
                format!(
                    r#"<link rel="icon" href="{base}favicon-16.png" type="image/png" sizes="16x16" />"#
                ),
                format!(r#"<link rel="apple-touch-icon" href="{base}apple-touch-icon.png" />"#),
            ] {
                assert!(html.contains(&link), "{shell} lacks {link}");
            }
        }
    }
}

/// A browser asks for /favicon.ico at the site's root whatever the page
/// links, so the two dists that are a site's root put one there.
#[test]
fn the_root_dists_carry_favicon_ico() {
    for nix in ["../../nix/join-dist.nix", "../../nix/free-dist.nix"] {
        let copy = "cp web-rs/prefs/brand/favicon.ico $out/favicon.ico";
        assert!(repo_file(nix).contains(copy), "{nix} lacks {copy}");
    }
    let cut = repo_file("../../nix/packages.nix");
    assert!(
        cut.matches("/favicon.ico $out/favicon.ico").count() >= 2,
        "both composed dists copy the join dist's favicon.ico to their root"
    );
}

/// theme.css names the wordmark's font by a path relative to itself, which
/// is where every dist puts `brand/`, and the file it names is there.
#[test]
fn the_theme_sheet_loads_the_wordmark_font_from_beside_itself() {
    let sheet = repo_file("../../web/src/theme.css");
    let face = r#"src: url("brand/SpaceGrotesk-thesounding.woff2") format("woff2");"#;
    assert!(sheet.contains(face), "theme.css lacks {face}");
    assert!(
        sheet.contains(r#"font-family: "Space Grotesk";"#),
        "{sheet}"
    );
    let font = format!(
        "{}/brand/SpaceGrotesk-thesounding.woff2",
        env!("CARGO_MANIFEST_DIR")
    );
    assert!(
        std::fs::metadata(&font).is_ok_and(|m| m.len() > 0),
        "{font} is missing"
    );
}

/// Every part of the logo that lights or spreads in its ping, by its class
/// (brand.rs).
const PING_PARTS: [&str; 14] = [
    "logo-ping-dot",
    "logo-ping-1",
    "logo-ping-2",
    "logo-ping-3",
    "logo-ping-wave-1",
    "logo-ping-wave-2",
    "logo-ping-wave-3",
    "logo-echo-1",
    "logo-echo-2",
    "logo-echo-3",
    "logo-echo-dot",
    "logo-echo-wave-1",
    "logo-echo-wave-2",
    "logo-echo-wave-3",
];

const MOTION_ALLOWED: &str = "@media (prefers-reduced-motion: no-preference)";

/// The lockup's ping (theme.css) times every part, and plays only for a
/// reader who has not asked for reduced motion: no `.lockup-ping` rule
/// comes before the motion query opens.
#[test]
fn the_theme_sheet_times_every_part_of_the_lockups_ping() {
    let css = repo_file("../../web/src/theme.css");
    let motion = css.find(MOTION_ALLOWED).expect("a motion query");
    let first = css.find(".lockup-ping").expect("the ping's rules");
    assert!(
        motion < first,
        "a .lockup-ping rule outside the motion query"
    );
    for part in PING_PARTS {
        let rule = format!(".lockup-ping .{part}");
        assert!(css.contains(&rule), "theme.css has no {rule}");
    }
}

/// On a site without the wasm, theme.js plays the pasted lockup's ping as
/// the Lockup component does: the same class, for the same time, when the
/// pointer rests on the lockup or it takes focus.
#[test]
fn the_theme_file_pings_the_pasted_lockup_as_the_component_does() {
    let script = repo_file("theme.js");
    for needle in [
        r#""lockup-ping""#.to_string(),
        r#""mouseover""#.to_string(),
        r#""focusin""#.to_string(),
        format!("}}, {PING_MS});"),
    ] {
        assert!(script.contains(&needle), "theme.js lacks {needle}");
    }
}

/// The Computing screen's logo (styles.css) plays its introduction and,
/// once the result is in, the echo, with every part timed, and only for a
/// reader who has not asked for reduced motion.
#[test]
fn the_stylesheet_times_every_part_of_the_computing_logo() {
    let css = repo_file("../../web/src/styles.css");
    let motion = css.find(MOTION_ALLOWED).expect("a motion query");
    let first = css.find(".logo-hero .logo-lower-ink {").expect("the draw");
    assert!(
        motion < first,
        "the computing logo moves outside the motion query"
    );
    for part in PING_PARTS {
        let (introduction, echo) = (
            format!(".logo-hero .{part}"),
            format!(".logo-hero.logo-arrived .{part}"),
        );
        assert!(
            css.contains(&introduction) || css.contains(&echo),
            "styles.css times nothing for {part}"
        );
    }
    for part in ["logo-echo-1", "logo-echo-dot", "logo-echo-wave-1"] {
        let echo = format!(".logo-hero.logo-arrived .{part}");
        assert!(css.contains(&echo), "styles.css has no {echo}");
    }
}
