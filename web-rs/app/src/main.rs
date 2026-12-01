// The trunk entry: one bundle, both pages — the pathname picks the mount.
// `/s/…` is the Respondent's join app (app.rs's wasm-only App); everything else
// is the Initiator entry.
#[cfg(all(feature = "csr", target_arch = "wasm32"))]
fn main() {
    use leptos::prelude::*;
    use leptos::wasm_bindgen::JsCast;
    use sounding_web_app::entry::{Entry, entry_for_pathname};

    // First, before anything can panic: with the hook a wasm panic names
    // its message and location in the console instead of dying as a bare
    // `RuntimeError: unreachable`.
    console_error_panic_hook::set_once();

    let root: leptos::web_sys::HtmlElement = document()
        .get_element_by_id("app")
        .expect("index.html provides <main id=\"app\">")
        .unchecked_into();
    let pathname = window().location().pathname().unwrap_or_default();
    let entry = entry_for_pathname(&pathname);
    // The locale first, so the first render already speaks it: negotiated,
    // applied to <html lang> and the title.
    sounding_web_prefs::boot(match entry {
        Entry::Join => sounding_web_app::copy::shell::join_title,
        Entry::Initiator => sounding_web_app::copy::shell::app_title,
    });
    // forget(): the page owns the view for its whole lifetime (the pages
    // crate's main.rs does the same).
    match entry {
        Entry::Join => leptos::mount::mount_to(root, sounding_web_app::app::App).forget(),
        Entry::Initiator => {
            leptos::mount::mount_to(root, sounding_web_app::initiator::InitiatorApp).forget()
        }
    }
    // The shells stamp a stored appearance choice before the first
    // paint; this is the same act from the wasm side, so a shell
    // without that script still honours the choice.
    sounding_web_prefs::theme::boot();
    sounding_web_prefs::mount_header("/");
    sounding_web_prefs::mount_footer("/wasm/join/0rwx/");
}

#[cfg(not(all(feature = "csr", target_arch = "wasm32")))]
fn main() {}
