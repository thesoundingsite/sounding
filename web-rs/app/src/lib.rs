//! The Leptos web app, both entries path-routed over one bundle ([`entry`]):
//!
//! - the Respondent's join app — the whole `/s/<sounding_id>#<fragment>`
//!   path through consent, the session screens, and the outcomes — as thin rendering over the interactive driver's
//!   Screen stream (`sounding-web-session`);
//! - the Initiator entry ([`initiator`]) — the pre-session shell and the
//!   accounting flow.
//!
//! Module map: [`copy`] re-exports the approved strings (the copy crate's
//! generated module from `i18n/en.ftl`); the components and app shell render
//! the Screen stream; the wasm-only halves (sockets, REST, storage) stay in
//! `main.rs`-adjacent wiring so every component renders under the `ssr` feature
//! for the render tests.

#[cfg(feature = "accounting")]
pub mod account;
#[cfg(feature = "accounting")]
pub mod accounting;
pub mod accounting_storage;
pub mod api;
pub mod app;
pub mod checkout_step;
pub mod consent;
pub mod copy;
pub mod countdown;
pub mod entry;
pub mod initiator;
pub mod invite;
pub mod lockout_store;
pub mod screens;
pub mod stage;

#[cfg(test)]
mod tests {
    use leptos::prelude::*;
    use sounding_web_run::lockout::Lockout;

    /// The wiring proof: both dependency edges in one flow, natively. A
    /// session value (the lockout budget) drives a Leptos signal and a
    /// derived memo — the Screen-stream shape the components render — and
    /// the derivation tracks the update.
    #[test]
    fn a_session_value_flows_through_leptos_reactivity() {
        let owner = Owner::new();
        owner.set();

        let lockout = Lockout::new();
        let status = RwSignal::new(lockout.status());
        let hard_locked = Memo::new(move |_| status.get().hard_locked);
        assert!(!hard_locked.get_untracked(), "a fresh budget is not locked");

        let after = std::iter::repeat_with(|| lockout.record_failure())
            .take_while(|s| !s.hard_locked)
            .last();
        status.set(lockout.status());
        assert!(after.is_some(), "the cap is at least one failure away");
        assert!(
            hard_locked.get_untracked(),
            "the memo tracks the signal: a spent budget reads hard-locked"
        );
    }
}
