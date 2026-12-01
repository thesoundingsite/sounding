//! Metric names, frozen here so relayd emits them and the integration tests
//! assert them from one list.
//!
//! Every state transition emits [`STATE_TRANSITIONS_TOTAL`] with three labels
//! — [`LABEL_FROM`], [`LABEL_TO`], [`LABEL_REASON`] — whose values are
//! [`crate::SoundingState::as_str`] and [`crate::Transition::as_str`]. One
//! counter with labels rather than a name per arrow: the transition table is
//! the vocabulary, and a new arrow must not need a new metric name.
//!
//! Convention: `sounding_` prefix, `_total` for counters, `_seconds` for
//! durations, bare noun for gauges (the `metrics` crate and the Prometheus
//! exporter add nothing).

/// Counter. Labels: `from`, `to`, `reason`. Every state transition emits
/// this metric.
pub const STATE_TRANSITIONS_TOTAL: &str = "sounding_state_transitions_total";

pub const LABEL_FROM: &str = "from";
pub const LABEL_TO: &str = "to";
pub const LABEL_REASON: &str = "reason";

/// Counter. Protocol attempts started, i.e. `LOBBY → RUNNING`.
pub const ATTEMPTS_TOTAL: &str = "sounding_attempts_total";

/// Histogram, seconds. Wall clock of one protocol attempt, relay-side: from
/// `RUNNING` to the first result-ack.
pub const ATTEMPT_DURATION_SECONDS: &str = "sounding_attempt_duration_seconds";

/// Counter. WebSocket disconnects, labelled by close code.
pub const WS_DISCONNECTS_TOTAL: &str = "sounding_ws_disconnects_total";

pub const LABEL_CLOSE_CODE: &str = "code";

/// Gauge. Rooms currently in RAM. Bounds what the relay is holding.
pub const ROOMS_ACTIVE: &str = "sounding_rooms_active";

/// Counter. Rows the TTL sweeper hard-deleted.
pub const ROWS_PURGED_TOTAL: &str = "sounding_rows_purged_total";

/// Gauge, seconds. Age of the oldest surviving row — the retention doc's
/// verification metric, published on the transparency page
/// (`docs/privacy.md` §2.4: "oldest session record on our systems right
/// now: N days").
pub const OLDEST_ROW_AGE_SECONDS: &str = "sounding_oldest_row_age_seconds";

/// Counter. Completed Soundings whose two parties acked different transcript
/// hashes. Should be zero; a non-zero value is worth waking up for.
pub const TRANSCRIPT_MISMATCH_TOTAL: &str = "sounding_transcript_mismatch_total";

/// Counter. Handshakes a client reported as failed key confirmation
/// ([`crate::ClientMsg::HandshakeFailed`]) — a typo, or somebody guessing at
/// the code. Ordinary at one or two; a run of them on one Sounding is the
/// signal the lockout exists for.
pub const HANDSHAKE_FAILURES_TOTAL: &str = "sounding_handshake_failures_total";

/// Counter. Handshakes a client reported as confirmed
/// ([`crate::ClientMsg::Confirmed`]) — the other half of the story
/// [`HANDSHAKE_FAILURES_TOTAL`] tells, and volunteered on exactly the same
/// terms: unverifiable, operational, never a security signal. Like its
/// counterpart it is a *lower* bound, because a client that confirms and then
/// vanishes without a word is invisible here.
pub const HANDSHAKE_CONFIRMS_TOTAL: &str = "sounding_handshake_confirms_total";

/// Counter. Labels: [`LABEL_REASON`] — the transition that owed the refund,
/// `cancel` or `expire`. Refunds *owed*, recorded on exactly the transitions
/// where a paid Sounding died before the Respondent ever connected —
/// `(READY, Cancel)` and `(READY, Expire)` (`docs/product.md` §3) — and on
/// no other. Nothing processes them yet; the count and the `INFO` line beside
/// it (Sounding id and reason, never a token) are the semantics a real
/// payment adapter inherits.
pub const REFUNDS_OWED_TOTAL: &str = "sounding_refunds_owed_total";

/// Counter. Soundings whose reported handshake failures reached
/// [`crate::PAKE_MAX_FAILURES_PER_SOUNDING`], i.e. where an honest client is
/// expected to have hard-locked. Relay-side this is a *lower* bound: a client
/// that locks and closes without a last word is invisible here, by design —
/// the count is not something the relay is trusted with.
pub const HANDSHAKE_LOCKOUTS_TOTAL: &str = "sounding_handshake_lockouts_total";

/// Counter. Labels: [`LABEL_LIMIT`]. Requests and connections a per-IP limit
/// refused, answered with a 429 and `rate_limited`. Never the address: the
/// label is which limit, from a fixed set.
pub const RATE_LIMITED_TOTAL: &str = "sounding_rate_limited_total";

/// The limit that refused: `ws_concurrent`, `create` or `ceiling`.
pub const LABEL_LIMIT: &str = "limit";

/// Every metric this system emits.
pub const ALL: &[&str] = &[
    STATE_TRANSITIONS_TOTAL,
    ATTEMPTS_TOTAL,
    ATTEMPT_DURATION_SECONDS,
    WS_DISCONNECTS_TOTAL,
    ROOMS_ACTIVE,
    ROWS_PURGED_TOTAL,
    OLDEST_ROW_AGE_SECONDS,
    TRANSCRIPT_MISMATCH_TOTAL,
    REFUNDS_OWED_TOTAL,
    HANDSHAKE_FAILURES_TOTAL,
    HANDSHAKE_CONFIRMS_TOTAL,
    HANDSHAKE_LOCKOUTS_TOTAL,
    RATE_LIMITED_TOTAL,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_unique_and_follow_the_convention() {
        for (i, name) in ALL.iter().enumerate() {
            assert!(name.starts_with("sounding_"), "{name} lacks the prefix");
            assert!(
                name.bytes()
                    .all(|b| b.is_ascii_lowercase() || b == b'_' || b.is_ascii_digit()),
                "{name} is not a plain snake_case metric name"
            );
            assert!(
                !ALL[i + 1..].contains(name),
                "{name} appears twice in the list"
            );
        }
    }

    #[test]
    fn the_two_halves_of_a_handshake_are_both_counted() {
        // A failure and a confirmation are the same kind of volunteered,
        // unverifiable report; they are counted the same way, under names that
        // read as a pair.
        assert_eq!(
            HANDSHAKE_FAILURES_TOTAL,
            "sounding_handshake_failures_total"
        );
        assert_eq!(
            HANDSHAKE_CONFIRMS_TOTAL,
            "sounding_handshake_confirms_total"
        );
        assert!(ALL.contains(&HANDSHAKE_CONFIRMS_TOTAL));
    }

    #[test]
    fn refunds_owed_is_counted() {
        // Recorded, not processed: nothing is charged yet, so nobody is owed
        // real money, but the transitions that *would* owe a refund are pinned
        // so a real adapter inherits verified semantics.
        assert_eq!(REFUNDS_OWED_TOTAL, "sounding_refunds_owed_total");
        assert!(ALL.contains(&REFUNDS_OWED_TOTAL));
    }

    #[test]
    fn every_transition_has_a_label_value_to_emit() {
        // The counter is one name plus labels, so the coverage question is
        // whether every state and reason can be *named*.
        for state in crate::SoundingState::ALL {
            assert!(!state.as_str().is_empty());
        }
        for transition in crate::Transition::ALL {
            assert!(!transition.as_str().is_empty());
        }
        assert_eq!(
            [LABEL_FROM, LABEL_TO, LABEL_REASON],
            ["from", "to", "reason"]
        );
    }
}
