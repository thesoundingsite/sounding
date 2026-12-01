//! The sessionStorage [`LockoutStore`]: the failure count survives
//! a reload, keyed by sounding_id, failing open on both verbs — the join
//! crate's wasm half of the seam `sounding_web_run::lockout_store`
//! carved.
//!
//! The storage key and record shape are a fixed v2 schema, **kept stable
//! deliberately** rather than minted fresh per build: sessionStorage is
//! per-tab, so the only writer this page can ever meet is another build of the
//! join page in the same tab — a deploy landing mid-session. A stable key keeps
//! the sounding-wide lockout budget sticky across that swap in both directions;
//! a fresh key would hand a reloading client a fresh budget for free, which is
//! the one direction the lockout must not fail.
//!
//! The parse rules: absent, unreadable, or not-a-plain-count values are a
//! fresh budget (fail open — more permissive, never less secure), and nothing
//! but the sounding_id and a small integer ever touches storage.
//!
//!
//! Beside it, under its own key, the release guard's one bit: whether this tab
//! released its share of the result in the Sounding
//! (`sounding_web_run::release`). Only the sounding_id and the literal
//! [`RELEASED`] are ever stored; anything else reads as not released.
//!
//! [`LockoutStore`]: sounding_web_run::lockout_store::LockoutStore

/// The v2 key, byte for byte. v1 records are ignored by construction:
/// they live under a different prefix.
pub fn storage_key(sounding_id: &str) -> String {
    format!("sounding/pake-lockout/v2/{sounding_id}")
}

/// The stored count out of a raw v2 record, by the parse rules: `None`,
/// garbage, a missing field, or anything but a plain non-negative
/// integer reads as 0 — a reset budget is the safe direction to fail in.
pub fn parse_count(raw: Option<&str>) -> u32 {
    let Some(raw) = raw else { return 0 };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(raw) else {
        return 0;
    };
    value
        .get("failuresTotal")
        .and_then(serde_json::Value::as_u64)
        .map_or(0, |count| u32::try_from(count).unwrap_or(u32::MAX))
}

/// The v2 record for a count — compact `{"failuresTotal":n}`, the shape
/// [`parse_count`] reads, so any build of the page can read another's
/// record.
pub fn serialize_count(failures_total: u32) -> String {
    serde_json::json!({ "failuresTotal": failures_total }).to_string()
}

/// The release bit's key: its own prefix, so a lockout record and a release
/// record never collide.
pub fn released_key(sounding_id: &str) -> String {
    format!("sounding/output-released/v1/{sounding_id}")
}

/// The one value a release record holds.
pub const RELEASED: &str = "released";

/// Whether a raw release record says released: exactly [`RELEASED`], and
/// nothing else.
pub fn parse_released(raw: Option<&str>) -> bool {
    raw == Some(RELEASED)
}

#[cfg(target_arch = "wasm32")]
pub use web::SessionLockoutStore;

#[cfg(target_arch = "wasm32")]
mod web {
    //! The store over the page's real sessionStorage. Both verbs go
    //! through the pure halves above; storage refusals (private
    //! browsing, a locked-down runtime) fail open.

    use sounding_web_run::lockout_store::LockoutStore;

    use super::{
        RELEASED, parse_count, parse_released, released_key, serialize_count, storage_key,
    };

    fn storage() -> Option<web_sys::Storage> {
        web_sys::window()?.session_storage().ok().flatten()
    }

    pub struct SessionLockoutStore;

    impl LockoutStore for SessionLockoutStore {
        fn load(&self, sounding_id: &str) -> u32 {
            let raw = storage().and_then(|s| s.get_item(&storage_key(sounding_id)).ok().flatten());
            parse_count(raw.as_deref())
        }

        fn save(&self, sounding_id: &str, failures_total: u32) {
            if let Some(s) = storage() {
                let _ = s.set_item(&storage_key(sounding_id), &serialize_count(failures_total));
            }
        }

        fn load_released(&self, sounding_id: &str) -> bool {
            let raw = storage().and_then(|s| s.get_item(&released_key(sounding_id)).ok().flatten());
            parse_released(raw.as_deref())
        }

        fn save_released(&self, sounding_id: &str) {
            if let Some(s) = storage() {
                let _ = s.set_item(&released_key(sounding_id), RELEASED);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use sounding_protocol::PAKE_MAX_FAILURES_PER_SOUNDING;
    use sounding_web_run::lockout_store::{LockoutStore, seeded_lockout};

    use super::*;

    /// A test double over the pure halves — what the wasm store does,
    /// with a map for the tab's sessionStorage.
    struct RawStore(std::cell::RefCell<std::collections::HashMap<String, String>>);

    impl RawStore {
        fn new() -> RawStore {
            RawStore(std::cell::RefCell::new(std::collections::HashMap::new()))
        }

        fn set(&self, key: &str, raw: &str) {
            self.0.borrow_mut().insert(key.to_string(), raw.to_string());
        }
    }

    impl LockoutStore for RawStore {
        fn load(&self, sounding_id: &str) -> u32 {
            let map = self.0.borrow();
            parse_count(map.get(&storage_key(sounding_id)).map(String::as_str))
        }

        fn save(&self, sounding_id: &str, failures_total: u32) {
            self.set(&storage_key(sounding_id), &serialize_count(failures_total));
        }

        fn load_released(&self, sounding_id: &str) -> bool {
            let map = self.0.borrow();
            parse_released(map.get(&released_key(sounding_id)).map(String::as_str))
        }

        fn save_released(&self, sounding_id: &str) {
            self.set(&released_key(sounding_id), RELEASED);
        }
    }

    /// The key is the v2 key, byte for byte — the stable-key decision
    /// (module docs): a budget burnt under this key stays burnt when a
    /// deploy swaps the page mid-session.
    #[test]
    fn the_key_is_the_v2_key() {
        assert_eq!(storage_key("snd_1"), "sounding/pake-lockout/v2/snd_1");
    }

    /// The happy path round-trips through the v2 record shape, and a
    /// literal v2 record reads back as-is.
    #[test]
    fn a_stored_count_reads_back() {
        assert_eq!(serialize_count(3), r#"{"failuresTotal":3}"#);
        assert_eq!(parse_count(Some(r#"{"failuresTotal":3}"#)), 3);
        assert_eq!(parse_count(Some(&serialize_count(0))), 0);
    }

    /// The fail-open rules: absent, garbage, a missing or non-count
    /// field — every one is a fresh budget.
    #[test]
    fn anything_unreadable_is_a_fresh_budget() {
        assert_eq!(parse_count(None), 0, "no record at all");
        assert_eq!(parse_count(Some("not json")), 0, "garbage");
        assert_eq!(parse_count(Some("{}")), 0, "missing field");
        assert_eq!(parse_count(Some(r#"{"failuresTotal":"3"}"#)), 0, "a string");
        assert_eq!(parse_count(Some(r#"{"failuresTotal":-2}"#)), 0, "negative");
        assert_eq!(
            parse_count(Some(r#"{"failuresTotal":2.5}"#)),
            0,
            "fractional"
        );
        assert_eq!(parse_count(Some(r#"[1,2]"#)), 0, "not an object");
    }

    /// The store composes with the session crate's seeding (the count is
    /// checked on start): a stored cap is a hard lock before any
    /// confirm, straight through the shared v2 record.
    #[test]
    fn a_stored_cap_seeds_a_hard_lock() {
        let store = RawStore::new();
        store.set(
            &storage_key("snd_locked"),
            &format!(r#"{{"failuresTotal":{PAKE_MAX_FAILURES_PER_SOUNDING}}}"#),
        );
        assert!(seeded_lockout(&store, "snd_locked").status().hard_locked);
        assert!(
            !seeded_lockout(&store, "snd_other").status().hard_locked,
            "the budget is per-Sounding"
        );
    }

    /// The release record: its own key, and exactly one value that means
    /// released.
    #[test]
    fn the_release_record_round_trips_and_reads_nothing_else_as_released() {
        assert_eq!(released_key("snd_1"), "sounding/output-released/v1/snd_1");
        assert!(parse_released(Some(RELEASED)));
        for raw in [None, Some(""), Some("true"), Some("1"), Some("Released")] {
            assert!(!parse_released(raw), "{raw:?}");
        }
        let store = RawStore::new();
        store.save_released("snd_1");
        assert!(store.load_released("snd_1"));
        assert!(!store.load_released("snd_2"));
    }

    /// An absurd stored count still reads as a hard lock, never a parse
    /// panic — the one direction saturation must not fail.
    #[test]
    fn a_huge_count_saturates_locked() {
        let raw = format!(r#"{{"failuresTotal":{}}}"#, u64::MAX);
        assert_eq!(parse_count(Some(&raw)), u32::MAX);
    }
}
