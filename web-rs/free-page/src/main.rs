// The free page's wasm entry.
#[cfg(all(feature = "csr", target_arch = "wasm32"))]
fn main() {
    use leptos::prelude::*;
    use leptos::wasm_bindgen::JsCast;

    console_error_panic_hook::set_once();
    let root: leptos::web_sys::HtmlElement = document()
        .get_element_by_id("app")
        .expect("index.html provides <main id=\"app\">")
        .unchecked_into();
    use sounding_web_free_page::{Entry, entry_for, is_about_page};
    let pathname = window().location().pathname().unwrap_or_default();
    // The locale first, so the first render already speaks it.
    sounding_web_prefs::boot(match entry_for(&pathname, "") {
        Entry::Privacy => sounding_web_copy::free::privacy_title,
        Entry::Security => sounding_web_copy::free::security_title,
        _ => sounding_web_copy::free::create_title,
    });
    leptos::mount::mount_to(root, sounding_web_free_page::web::FreeApp).forget();
    sounding_web_prefs::theme::boot();
    // An about page sits two directories below the create form
    // (about/privacy/, about/security/): the paths climb out.
    if is_about_page(&pathname) {
        sounding_web_prefs::mount_header("../../");
        sounding_web_prefs::mount_footer("../../wasm/0rwx/");
    } else {
        sounding_web_prefs::mount_header("./");
        sounding_web_prefs::mount_footer("./wasm/0rwx/");
    }
}

#[cfg(not(all(feature = "csr", target_arch = "wasm32")))]
fn main() {}
