//! The credit ledger's reason vocabulary — frozen here, enforced in Postgres.
//!
//! The ledger is append-only with reason codes: nothing ever updates or
//! deletes a row, a correction is a compensating entry, and every row names
//! its cause. Balance is `SUM(delta)`.
//!
//! These values are not on the wire — no endpoint carries a reason today —
//! but they are contract nonetheless: accountingd writes them, the operator CLI
//! reads them, and the migration's `CHECK` constraint is generated from exactly
//! this list (accountingd's migration tests assert the two agree, so a reason
//! added in Rust without a migration fails the build).
//!
//! Adding a value later — `stripe_payment`, `email_optin`,
//! `survey_completed` — is one variant here plus a one-line migration
//! replacing the constraint. It is deliberately *not* free: a reason that
//! reaches the ledger without anybody choosing it is how an append-only record
//! stops being a record.

/// Why a credit ledger row exists.
///
/// Positive deltas: [`Self::SignupCodeRedeemed`], [`Self::EmailValidated`],
/// [`Self::FounderGrant`], [`Self::FeedbackTopup`],
/// [`Self::SettleFailedReversal`]. Negative: [`Self::SoundingSpend`]. The sign
/// is the writer's business — the ledger stores what happened, and a reversal
/// is a new row rather than an edit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LedgerReason {
    /// An signup code was redeemed for its per-code amount.
    SignupCodeRedeemed,
    /// An address was validated for the first time: the signup grant, whose
    /// size is the `--signup-grant` rollout dial.
    EmailValidated,
    /// An operator granted credits by hand, from the CLI or the console.
    FounderGrant,
    /// A manual top-up after reading a feedback submission. Manual by design:
    /// every request is a customer interview.
    FeedbackTopup,
    /// One credit spent authorizing a Sounding. The only negative reason, and
    /// the only one that names a `sounding_id`.
    SoundingSpend,
    /// A spend given back because relayd definitively refused the settle.
    SettleFailedReversal,
}

impl LedgerReason {
    /// Every reason at launch, in the order the constraint lists them.
    pub const ALL: [LedgerReason; 6] = [
        LedgerReason::SignupCodeRedeemed,
        LedgerReason::EmailValidated,
        LedgerReason::FounderGrant,
        LedgerReason::FeedbackTopup,
        LedgerReason::SoundingSpend,
        LedgerReason::SettleFailedReversal,
    ];

    /// The stored spelling — what the `reason` column holds.
    pub fn as_str(self) -> &'static str {
        match self {
            LedgerReason::SignupCodeRedeemed => "signup_code_redeemed",
            LedgerReason::EmailValidated => "email_validated",
            LedgerReason::FounderGrant => "founder_grant",
            LedgerReason::FeedbackTopup => "feedback_topup",
            LedgerReason::SoundingSpend => "sounding_spend",
            LedgerReason::SettleFailedReversal => "settle_failed_reversal",
        }
    }

    /// Reasons that are *signals* rather than transactions: at most one row
    /// per account, deduplicated structurally by a partial unique index on
    /// `(user_id, reason)` so a button mashed twice writes once.
    ///
    /// The signup grant is one because an address validates once; a signup-code
    /// redemption is not, because a user may redeem several codes over time,
    /// and a spend certainly is not.
    pub const SIGNAL_REASONS: [LedgerReason; 1] = [LedgerReason::EmailValidated];

    /// Whether this reason is deduplicated per account.
    pub fn is_signal(self) -> bool {
        LedgerReason::SIGNAL_REASONS.contains(&self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_reason_has_one_spelling_and_appears_once() {
        let mut spellings: Vec<&str> = LedgerReason::ALL.iter().map(|r| r.as_str()).collect();
        let count = spellings.len();
        spellings.sort_unstable();
        spellings.dedup();
        assert_eq!(spellings.len(), count, "two reasons share a spelling");
    }

    #[test]
    fn the_signal_reasons_are_reasons() {
        for reason in LedgerReason::SIGNAL_REASONS {
            assert!(LedgerReason::ALL.contains(&reason));
            assert!(reason.is_signal());
        }
        assert!(!LedgerReason::SoundingSpend.is_signal());
    }
}
