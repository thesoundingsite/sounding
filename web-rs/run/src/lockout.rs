//! The client-side lockout on failed handshakes. The *binding* security
//! mechanism against code-guessing: the relay is the adversary this budget
//! exists for, so only the honest client's own count can enforce it;
//! relayd's own absorption of `HandshakeFailed` reports is accounting
//! generosity, not security.
//!
//! One budget, Sounding-wide, across every attempt: a mismatch on
//! attempt 1 counts exactly like one on attempt 4, retry is offered until
//! the hard lock, and the hard lock is the only stop — a fresh attempt
//! never buys back spent budget. This module only ever sees small
//! integers — the code itself is never stored anywhere.
//!
//! **In-memory, deliberately:** one `Lockout` lives exactly as long as its
//! session object. Persisting across a reload needs a storage seam wired to
//! sessionStorage; that is a shell concern ([`crate::lockout_store`]). Failing
//! toward a fresh budget is the safe direction — more permissive, never less
//! secure.

use std::cell::Cell;

use sounding_protocol_core::PAKE_MAX_FAILURES_PER_SOUNDING;

/// Where this Sounding's budget stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LockoutStatus {
    /// Cumulative failures across every attempt this Sounding has run.
    pub failures_total: u32,
    /// The per-Sounding cap is hit: hard-lock, no further confirm from
    /// this client.
    pub hard_locked: bool,
}

/// One Sounding's failure budget.
pub struct Lockout {
    failures_total: Cell<u32>,
}

impl Default for Lockout {
    fn default() -> Self {
        Self::new()
    }
}

impl Lockout {
    pub fn new() -> Lockout {
        Lockout {
            failures_total: Cell::new(0),
        }
    }

    /// The current status, without recording anything — the gate a
    /// session checks before it confirms.
    pub fn status(&self) -> LockoutStatus {
        let failures_total = self.failures_total.get();
        LockoutStatus {
            failures_total,
            hard_locked: failures_total >= PAKE_MAX_FAILURES_PER_SOUNDING,
        }
    }

    /// One more failed handshake, and where that leaves the budget.
    pub fn record_failure(&self) -> LockoutStatus {
        self.failures_total.set(self.failures_total.get() + 1);
        self.status()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The cap is the contract constant, the budget is cumulative,
    /// and the hard lock arrives exactly at the cap.
    #[test]
    fn the_hard_lock_arrives_exactly_at_the_cap() {
        let lockout = Lockout::new();
        for expected in 1..PAKE_MAX_FAILURES_PER_SOUNDING {
            let status = lockout.record_failure();
            assert_eq!(status.failures_total, expected);
            assert!(!status.hard_locked, "under the cap at {expected}");
        }
        assert!(lockout.record_failure().hard_locked, "at the cap");
    }

    /// The confirm gate reads without spending: status() records nothing.
    #[test]
    fn status_is_a_read_not_a_failure() {
        let lockout = Lockout::new();
        for _ in 0..10 {
            assert_eq!(lockout.status().failures_total, 0);
        }
        assert!(!lockout.status().hard_locked);
    }
}
