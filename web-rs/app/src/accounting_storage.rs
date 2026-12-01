//! The accounting flow's localStorage twins: the session-token record and the
//! pending-checkout record, under fixed versioned keys and byte-exact shapes
//! (the lockout-store precedent), plus the consume half of the verify-hash
//! read. Best-effort throughout: a storage exception is swallowed, never
//! thrown at a caller; a malformed or missing record is treated as absent,
//! never repaired.
//!
//! The JSON halves are pure and native-tested against literal
//! fixtures; the localStorage and location/history glue is
//! wasm-only, with native no-op twins so every component renders under
//! ssr (the `fill_entropy` pattern). The stored records are camelCase,
//! while `sounding_protocol::CreateSoundingResponse` serializes
//! snake_case — so the record shapes here are their own serde mirrors,
//! converted at this seam and nowhere else.

use serde::{Deserialize, Serialize};
use sounding_protocol::{Role, SoundingState};

use crate::checkout_step::{hash_has_verify_prefix, verify_token_from_hash};
use crate::stage::PendingCheckout;

/// The bearer session token's key.
pub const SESSION_KEY: &str = "sounding/accounting-session/v1";

/// The pending-checkout record's key.
pub const PENDING_CHECKOUT_KEY: &str = "sounding/accounting-pending-checkout/v1";

/// The session record's shape: `{ token }`. No
/// `deny_unknown_fields`: extras are ignored — only a missing or
/// non-string `token` makes the record absent.
#[derive(Debug, Serialize, Deserialize)]
struct StoredSession {
    token: String,
}

/// The pending record's `data` half: a camelCase
/// `CreateSoundingResponse`, mirrored field for field.
/// `SoundingState` itself serializes SCREAMING_SNAKE on both sides.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredCreateSoundingResponse {
    sounding_id: String,
    creator_key: String,
    join_secret: String,
    join_url: String,
    state: SoundingState,
}

/// The pending-checkout record's shape: `{ data, code, spokenMode, role }` —
/// the DRAFT Sounding plus the box state and the chosen role that in-memory
/// state alone would lose across the magic-link navigation.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredPendingCheckout {
    data: StoredCreateSoundingResponse,
    code: String,
    spoken_mode: bool,
    /// The role chosen on the create form, `ceiling` or `floor`. Absent from
    /// a record written before it was kept, which still loads, as `None`;
    /// any other value makes the record absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    role: Option<Role>,
}

/// The parse half of the session-token read: the stored `token`
/// string, with malformed JSON or a wrong-shaped record counting as
/// absent.
pub fn session_token_from_json(raw: &str) -> Option<String> {
    serde_json::from_str::<StoredSession>(raw)
        .ok()
        .map(|stored| stored.token)
}

/// The serialize half of the session-token write: compact
/// `{"token":…}`, byte for byte.
pub fn session_token_to_json(token: &str) -> String {
    serde_json::to_string(&StoredSession {
        token: token.to_string(),
    })
    .expect("a string field serializes")
}

/// The parse half of the pending-checkout read: malformed or
/// wrong-shaped counts as absent. Every field is checked — absence is the
/// safe direction for a record whose only consumer resumes a checkout.
pub fn pending_checkout_from_json(raw: &str) -> Option<PendingCheckout> {
    let stored = serde_json::from_str::<StoredPendingCheckout>(raw).ok()?;
    Some(PendingCheckout {
        data: sounding_protocol::CreateSoundingResponse {
            sounding_id: stored.data.sounding_id,
            creator_key: stored.data.creator_key,
            join_secret: stored.data.join_secret,
            join_url: stored.data.join_url,
            state: stored.data.state,
        },
        code: stored.code,
        spoken_mode: stored.spoken_mode,
        role: stored.role,
    })
}

/// The serialize half of the pending-checkout write: the record's shape
/// (JSON key order is not load-bearing; the fixtures pin the names and
/// values).
pub fn pending_checkout_to_json(pending: &PendingCheckout) -> String {
    serde_json::to_string(&StoredPendingCheckout {
        data: StoredCreateSoundingResponse {
            sounding_id: pending.data.sounding_id.clone(),
            creator_key: pending.data.creator_key.clone(),
            join_secret: pending.data.join_secret.clone(),
            join_url: pending.data.join_url.clone(),
            state: pending.data.state,
        },
        code: pending.code.clone(),
        spoken_mode: pending.spoken_mode,
        role: pending.role,
    })
    .expect("string and bool fields serialize")
}

/// The pure half of the verify-hash consume: `None` means the hash
/// is not a verify hash — leave the URL alone; `Some(token)` means the
/// wiring must scrub the URL (the hash is consumed even when the
/// remainder is empty and `token` is `None`: the prefix alone decides
/// the scrub).
/// Consumed by the wasm glue below; native builds keep only its tests.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn consume_hash(hash: &str) -> Option<Option<String>> {
    if !hash_has_verify_prefix(hash) {
        return None;
    }
    Some(verify_token_from_hash(hash).map(str::to_string))
}

#[cfg(target_arch = "wasm32")]
pub use web::{
    clear_pending_checkout, clear_session_token, get_pending_checkout, get_session_token,
    hash_is_verify, set_pending_checkout, set_session_token, take_verify_token,
};

#[cfg(target_arch = "wasm32")]
mod web {
    //! The browser glue: localStorage under the shared keys, and the
    //! hash consume against the real location/history.

    use leptos::wasm_bindgen::JsValue;

    use super::*;

    /// The store, or `None` where storage itself throws (private
    /// browsing) — every caller shrugs.
    fn storage() -> Option<web_sys::Storage> {
        web_sys::window()?.local_storage().ok().flatten()
    }

    fn read(key: &str) -> Option<String> {
        storage()?.get_item(key).ok().flatten()
    }

    /// Reads the session token.
    pub fn get_session_token() -> Option<String> {
        session_token_from_json(&read(SESSION_KEY)?)
    }

    /// Writes the session token — best effort.
    pub fn set_session_token(token: &str) {
        if let Some(storage) = storage() {
            let _ = storage.set_item(SESSION_KEY, &session_token_to_json(token));
        }
    }

    /// Clears the session token — called on `invalid_token` and sign-out;
    /// never touches the pending record.
    pub fn clear_session_token() {
        if let Some(storage) = storage() {
            let _ = storage.remove_item(SESSION_KEY);
        }
    }

    /// Reads the pending-checkout record.
    pub fn get_pending_checkout() -> Option<PendingCheckout> {
        pending_checkout_from_json(&read(PENDING_CHECKOUT_KEY)?)
    }

    /// Writes the pending-checkout record — the create fork's write, before
    /// the stage flips.
    pub fn set_pending_checkout(pending: &PendingCheckout) {
        if let Some(storage) = storage() {
            let _ = storage.set_item(PENDING_CHECKOUT_KEY, &pending_checkout_to_json(pending));
        }
    }

    /// Clears the pending-checkout record — authorize success and the
    /// discard arm, and nothing else.
    pub fn clear_pending_checkout() {
        if let Some(storage) = storage() {
            let _ = storage.remove_item(PENDING_CHECKOUT_KEY);
        }
    }

    /// The boot rule's presence check against the real location:
    /// reads only, never consumes.
    pub fn hash_is_verify() -> bool {
        web_sys::window()
            .and_then(|window| window.location().hash().ok())
            .is_some_and(|hash| hash_has_verify_prefix(&hash))
    }

    /// The verify-hash consume, the sole reader and scrubber: a
    /// verify hash is *consumed* — scrubbed from the URL bar and
    /// history via `replaceState` — so a reload of the same tab cannot
    /// resubmit an already-spent single-use token.
    pub fn take_verify_token() -> Option<String> {
        let window = web_sys::window()?;
        let location = window.location();
        let token = consume_hash(&location.hash().ok()?)?;
        let scrubbed = format!(
            "{}{}",
            location.pathname().unwrap_or_default(),
            location.search().unwrap_or_default()
        );
        if let Ok(history) = window.history() {
            let _ = history.replace_state_with_url(&JsValue::NULL, "", Some(&scrubbed));
        }
        token
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use native::{
    clear_pending_checkout, clear_session_token, get_pending_checkout, get_session_token,
    hash_is_verify, set_pending_checkout, set_session_token, take_verify_token,
};

#[cfg(not(target_arch = "wasm32"))]
mod native {
    //! Native builds render (the ssr tests), they never carry a
    //! session: no store, no location — every read is absent and every
    //! write is the same shrug the wasm arms give a throwing store.

    use super::PendingCheckout;

    pub fn get_session_token() -> Option<String> {
        None
    }

    pub fn set_session_token(_token: &str) {}

    pub fn clear_session_token() {}

    pub fn get_pending_checkout() -> Option<PendingCheckout> {
        None
    }

    pub fn set_pending_checkout(_pending: &PendingCheckout) {}

    pub fn clear_pending_checkout() {}

    pub fn hash_is_verify() -> bool {
        false
    }

    pub fn take_verify_token() -> Option<String> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sounding_protocol::CreateSoundingResponse;

    /// A literal pending-checkout record as compact JSON: camelCase keys,
    /// SCREAMING_SNAKE state.
    const PENDING_FIXTURE: &str = r#"{"data":{"soundingId":"snd_1","creatorKey":"ck-1","joinSecret":"js","joinUrl":"http://x/s/snd_1#js","state":"DRAFT"},"code":"alfa bravo","spokenMode":false,"role":"floor"}"#;

    /// The same record as written before the chosen role was kept: no
    /// `role` key at all.
    const PENDING_FIXTURE_WITHOUT_ROLE: &str = r#"{"data":{"soundingId":"snd_1","creatorKey":"ck-1","joinSecret":"js","joinUrl":"http://x/s/snd_1#js","state":"DRAFT"},"code":"alfa bravo","spokenMode":false}"#;

    fn fixture_pending() -> PendingCheckout {
        PendingCheckout {
            data: CreateSoundingResponse {
                sounding_id: "snd_1".into(),
                creator_key: "ck-1".into(),
                join_secret: "js".into(),
                join_url: "http://x/s/snd_1#js".into(),
                state: sounding_protocol::SoundingState::Draft,
            },
            code: "alfa bravo".into(),
            spoken_mode: false,
            role: Some(sounding_protocol::Role::Floor),
        }
    }

    /// A literal session record parses, and the record this side writes
    /// is byte-identical to it.
    #[test]
    fn the_session_record_has_its_fixed_shape() {
        assert_eq!(
            session_token_from_json(r#"{"token":"tok-abc"}"#),
            Some("tok-abc".to_string())
        );
        assert_eq!(session_token_to_json("tok-abc"), r#"{"token":"tok-abc"}"#);
    }

    /// Malformed JSON and a wrong-shaped record are absent, never
    /// an error.
    #[test]
    fn a_malformed_session_record_is_absent() {
        assert_eq!(session_token_from_json("not json"), None);
        assert_eq!(session_token_from_json(r#"{"notToken":1}"#), None);
        assert_eq!(session_token_from_json(r#"{"token":1}"#), None);
        // Extra fields are ignored.
        assert_eq!(
            session_token_from_json(r#"{"token":"t","extra":true}"#),
            Some("t".to_string())
        );
    }

    /// A literal pending record parses field for field — the format
    /// pinned on literal bytes.
    #[test]
    fn the_fixture_pending_record_parses() {
        assert_eq!(
            pending_checkout_from_json(PENDING_FIXTURE),
            Some(fixture_pending())
        );
    }

    /// The record this side writes round-trips, and reads back
    /// under the record's key names (key order aside, which a JSON parse
    /// never sees).
    #[test]
    fn the_written_pending_record_keeps_the_fixture_key_names() {
        let written = pending_checkout_to_json(&fixture_pending());
        assert_eq!(
            pending_checkout_from_json(&written),
            Some(fixture_pending())
        );
        let value: serde_json::Value = serde_json::from_str(&written).unwrap();
        let fixture: serde_json::Value = serde_json::from_str(PENDING_FIXTURE).unwrap();
        assert_eq!(value, fixture, "camelCase keys and SCREAMING_SNAKE state");
    }

    /// A record written before the role was kept still loads: the role is
    /// `None`, and the session holds the relay to the role its first
    /// Welcome names instead of the one chosen (`docs/protocol.md` §5).
    #[test]
    fn a_pending_record_without_a_role_still_loads() {
        assert_eq!(
            pending_checkout_from_json(PENDING_FIXTURE_WITHOUT_ROLE),
            Some(PendingCheckout {
                role: None,
                ..fixture_pending()
            })
        );
    }

    /// Malformed and wrong-shaped pending records are absent.
    #[test]
    fn a_malformed_pending_record_is_absent() {
        assert_eq!(pending_checkout_from_json("not json"), None);
        assert_eq!(pending_checkout_from_json("{}"), None);
        // A role that is not one of the two is not this record.
        assert_eq!(
            pending_checkout_from_json(&PENDING_FIXTURE.replace("\"floor\"", "\"middle\"")),
            None
        );
        // A record whose data half is snake_case is not this record.
        assert_eq!(
            pending_checkout_from_json(
                r#"{"data":{"sounding_id":"x","creator_key":"c","join_secret":"j","join_url":"u","state":"DRAFT"},"code":"","spokenMode":false}"#
            ),
            None
        );
    }

    /// The consume rule — a verify hash is consumed (scrub
    /// ordered) whether or not a token remains; any other hash is left
    /// alone.
    #[test]
    fn consume_takes_the_verify_hash_and_nothing_else() {
        assert_eq!(
            consume_hash("#verify=abc123"),
            Some(Some("abc123".to_string()))
        );
        // The empty remainder still scrubs — the scrub keys on the
        // prefix, then finds no token.
        assert_eq!(consume_hash("#verify="), Some(None));
        assert_eq!(consume_hash("#other=abc"), None);
        assert_eq!(consume_hash(""), None);
    }
}
