//! The app's approved copy — re-exported from the copy crate.
//! `sounding-web-copy` generates the typed module from `i18n/*.ftl`: one
//! function per entry, speaking the locale the crate's `current()` names
//! (English until boot sets it), so a removed or renamed catalog entry is a
//! compile error at every call site, and no string lives app-side. The claim
//! pins, the catalog-walk vetoes, and the pseudo-locale round-trip live with
//! the crate.

pub use sounding_web_copy::{
    accounting, banner, bound, bound_entry, checkout, code_box, confirm_step, consent, create_form,
    format, how_page, landing, link_page, links, lobby, outcomes, payment_failed, privacy,
    respondent_app, result, role_label, security, shell, status, trace,
};
