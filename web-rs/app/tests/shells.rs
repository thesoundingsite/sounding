//! The HTML shells' titles are read by the browser before any wasm runs, so
//! they are authored in the shell files — but the words are copy, and the
//! catalog is copy's one source. This pins each shell's `<title>` to its
//! `shell` entry, the same way the currency test pins `generated.rs` to the
//! catalog: the file and the entry cannot drift apart silently. It lives here,
//! beside the shells it reads, so the copy crate reads nothing outside itself
//! (`web-rs/copy/tests/self_contained.rs`).

use sounding_web_copy::en::shell;

/// The three shell files, relative to this crate. The security page has no
/// shell of its own (see below).
const SHELLS: [&str; 3] = ["index.html", "join.html", "../pages/index.html"];

fn repo_file(relative: &str) -> String {
    let path = format!("{}/{relative}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{relative} is readable: {e}"))
}

fn title_tag(title: &str) -> String {
    format!("<title>{title}</title>")
}

#[test]
fn each_shell_carries_its_catalog_title() {
    for (shell, entry) in [
        ("index.html", shell::APP_TITLE),
        ("join.html", shell::JOIN_TITLE),
        ("../pages/index.html", shell::PRIVACY_TITLE),
    ] {
        assert!(
            repo_file(shell).contains(&title_tag(entry)),
            "{shell} does not carry the catalog's title {entry:?}"
        );
    }
}

/// The security page has no shell of its own: `nix/pages-dist.nix` swaps
/// the privacy shell's title for it, so the swap's target is pinned here.
#[test]
fn the_security_title_swap_targets_the_catalog_title() {
    assert!(
        repo_file("../../nix/pages-dist.nix").contains(&title_tag(shell::SECURITY_TITLE)),
        "nix/pages-dist.nix does not swap in the catalog's title {:?}",
        shell::SECURITY_TITLE
    );
}

/// The page's controls — language and appearance — mount into a shell element
/// rather than into any page component, so every page carries them exactly when
/// every shell carries the mount point: a header above `<main>`, since the
/// controls sit at the top of the page.
#[test]
fn each_shell_carries_the_control_mount_point_above_main() {
    for shell in SHELLS {
        let html = repo_file(shell);
        let header = html
            .find(r#"<header id="page-header"></header>"#)
            .unwrap_or_else(|| {
                panic!("{shell} has no <header id=\"page-header\"> for the controls")
            });
        // The full element: the shells' head comments mention `<main id="app">` too.
        let main = html
            .find(r#"<main id="app"></main>"#)
            .expect("the shell has <main id=\"app\">");
        assert!(
            header < main,
            "{shell}: the controls' header comes before <main>"
        );
    }
}
