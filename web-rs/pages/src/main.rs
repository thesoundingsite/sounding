#[cfg(feature = "csr")]
fn main() {
    use leptos::prelude::{document, window};
    use leptos::wasm_bindgen::JsCast;

    // First, before anything can panic: with the hook a wasm panic names
    // its message and location in the console instead of dying as a bare
    // `RuntimeError: unreachable`.
    console_error_panic_hook::set_once();

    let root: leptos::web_sys::HtmlElement = document()
        .get_element_by_id("app")
        .expect("index.html provides <main id=\"app\">")
        .unchecked_into();
    // The shipped site serves one HTML entry per page
    // (about/privacy/index.html, about/security/index.html); trunk serves a
    // single entry, so pick the page from the path instead.
    let path = window().location().pathname().unwrap_or_default();
    let security = path.contains("security");
    // The locale first, so the first render already speaks it.
    sounding_web_prefs::boot(if security {
        sounding_web_copy::shell::security_title
    } else {
        sounding_web_copy::shell::privacy_title
    });
    // forget(): the page owns the view for its whole lifetime.
    if security {
        leptos::mount::mount_to(root, sounding_web_pages::SecurityPage).forget();
    } else {
        leptos::mount::mount_to(root, sounding_web_pages::PrivacyPage).forget();
    }
    // The shells stamp a stored appearance choice before the first
    // paint; this is the same act from the wasm side, so a shell
    // without that script still honours the choice.
    sounding_web_prefs::theme::boot();
    sounding_web_prefs::mount_header("/");
    sounding_web_prefs::mount_footer("/wasm/pages/0rwx/");
}

#[cfg(not(feature = "csr"))]
fn main() {}
