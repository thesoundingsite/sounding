//! The lockout persistence seam, as a trait: a shell keeps the failure
//! count in sessionStorage keyed by sounding_id so a reload keeps the budget;
//! the app crate's wasm impl is its `lockout_store`, and a caller with no
//! storage takes [`NoStore`].
//!
//! The seam is deliberately dumb — a count in, a count out, keyed by the
//! sounding id, nothing else stored anywhere (the module only ever
//! sees small integers). Failure fails *open* on both verbs: an
//! unreadable store is a fresh budget (more permissive, never less
//! secure), and a failed save is silently a session-lifetime count.
//!
//! The existing in-memory [`crate::lockout::Lockout`] is untouched: the
//! driver seeds one by replaying the stored count into it on session
//! start and hands the store every fresh total as failures land —
//! composition, not a second budget implementation.
//!
//! The same seam keeps the release guard's one bit ([`crate::release`]):
//! whether this client released its share of the result in the Sounding.
//! That bit cannot fail safe in storage: an unreadable store reads as "not
//! released", so persistence only narrows the window a reload opens; the
//! relay is what closes it.

use std::cell::RefCell;
use std::collections::HashMap;

use crate::lockout::Lockout;
use crate::release::ReleaseGuard;

/// Where a Sounding's failure count survives a reload.
pub trait LockoutStore {
    /// The persisted count for this Sounding — 0 when absent or
    /// unreadable (fail open).
    fn load(&self, sounding_id: &str) -> u32;
    /// Persist the new total. Best effort: a store that cannot write
    /// keeps the budget session-lifetime, never blocks the session.
    fn save(&self, sounding_id: &str, failures_total: u32);
    /// Whether this client released its share of the result in this Sounding.
    /// `false` when absent or unreadable.
    fn load_released(&self, sounding_id: &str) -> bool;
    /// Persist that this client released. Best effort, like
    /// [`save`](Self::save). Nothing ever clears it.
    fn save_released(&self, sounding_id: &str);
}

/// No persistence at all: the budget lives exactly as long as the
/// session object — the in-memory verdict for headless callers.
pub struct NoStore;

impl LockoutStore for NoStore {
    fn load(&self, _sounding_id: &str) -> u32 {
        0
    }

    fn save(&self, _sounding_id: &str, _failures_total: u32) {}

    fn load_released(&self, _sounding_id: &str) -> bool {
        false
    }

    fn save_released(&self, _sounding_id: &str) {}
}

/// An in-memory map store — test support, and the reload-parity fixture
/// (two sessions over one store are two page loads over one
/// sessionStorage).
pub struct MapStore {
    counts: RefCell<HashMap<String, u32>>,
    released: RefCell<std::collections::HashSet<String>>,
}

impl MapStore {
    pub fn new() -> MapStore {
        MapStore {
            counts: RefCell::new(HashMap::new()),
            released: RefCell::new(std::collections::HashSet::new()),
        }
    }
}

impl Default for MapStore {
    fn default() -> MapStore {
        MapStore::new()
    }
}

impl LockoutStore for MapStore {
    fn load(&self, sounding_id: &str) -> u32 {
        self.counts.borrow().get(sounding_id).copied().unwrap_or(0)
    }

    fn save(&self, sounding_id: &str, failures_total: u32) {
        self.counts
            .borrow_mut()
            .insert(sounding_id.to_string(), failures_total);
    }

    fn load_released(&self, sounding_id: &str) -> bool {
        self.released.borrow().contains(sounding_id)
    }

    fn save_released(&self, sounding_id: &str) {
        self.released.borrow_mut().insert(sounding_id.to_string());
    }
}

/// A [`Lockout`] seeded from the store: the persisted count replayed in,
/// so a reload keeps the budget without the in-memory module
/// growing a second constructor.
pub fn seeded_lockout(store: &dyn LockoutStore, sounding_id: &str) -> Lockout {
    let lockout = Lockout::new();
    for _ in 0..store.load(sounding_id) {
        lockout.record_failure();
    }
    lockout
}

/// A [`ReleaseGuard`] seeded from the store, persisting the release back to
/// it: a reload keeps a release this tab already made.
pub fn seeded_release<'a>(store: &'a dyn LockoutStore, sounding_id: &str) -> ReleaseGuard<'a> {
    let id = sounding_id.to_string();
    ReleaseGuard::seeded(
        store.load_released(sounding_id),
        Box::new(move || store.save_released(&id)),
    )
}

#[cfg(test)]
mod tests {
    use sounding_protocol_core::PAKE_MAX_FAILURES_PER_SOUNDING;

    use super::*;

    /// The stored count seeds the budget, and a stored cap is a
    /// hard lock before any confirm.
    #[test]
    fn a_stored_count_seeds_the_budget() {
        let store = MapStore::new();
        store.save("snd_1", 2);
        let lockout = seeded_lockout(&store, "snd_1");
        assert_eq!(lockout.status().failures_total, 2);
        assert!(!lockout.status().hard_locked);

        store.save("snd_2", PAKE_MAX_FAILURES_PER_SOUNDING);
        assert!(
            seeded_lockout(&store, "snd_2").status().hard_locked,
            "a reload does not reset a spent budget"
        );
    }

    /// The store is keyed by Sounding: one Sounding's spent budget says
    /// nothing about another's (the budget is per-Sounding).
    #[test]
    fn counts_are_per_sounding() {
        let store = MapStore::new();
        store.save("snd_1", 7);
        assert_eq!(store.load("snd_2"), 0);
    }

    /// A release persisted by one session object is a release for the next
    /// (two sessions over one store are two page loads), and only for its
    /// own Sounding.
    #[test]
    fn a_release_survives_a_reload_of_its_own_sounding() {
        use sounding_core::ReleaseObserver;

        let store = MapStore::new();
        seeded_release(&store, "snd_1").on_output_release();
        assert!(seeded_release(&store, "snd_1").released());
        assert!(!seeded_release(&store, "snd_2").released());
    }

    /// Fail open: no store at all is a fresh budget.
    #[test]
    fn no_store_is_a_fresh_budget() {
        assert_eq!(NoStore.load("snd_1"), 0);
        NoStore.save("snd_1", 9);
        assert_eq!(NoStore.load("snd_1"), 0, "NoStore keeps nothing");
    }
}
