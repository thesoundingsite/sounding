//! The run's half of the screen decision: what a party sees between "the
//! pipe to the other party is open" and "the result bit is known",
//! whoever carries the pipe. A client composes these three ranks with
//! its own pipe's screens (connecting, a lobby, a stopped Sounding) in
//! the order its table needs; the paid session's `compute_screen`
//! (`sounding-web-session`'s `screen` module) is the reference
//! composition, and its comments name each rule's rationale.
//!
//! No I/O, no clock: a driver owns a [`RunFlags`], mutates it as the
//! attempt moves, and recomputes.

use sounding_protocol_core::{Role, Sas};

/// One run screen — the kinds of the paid table's screens that do not
/// depend on the pipe.
#[derive(Debug, Clone, PartialEq)]
pub enum RunScreen {
    /// Step 1: the check-words box and a confirm control, gated non-empty
    /// (docs/product.md §2.6).
    ConfirmEntry,
    /// This side has pressed confirm; waiting on the handshake with the
    /// peer to resolve.
    ConfirmWaiting,
    /// Step 2: a Bound-only screen, reachable only once confirmed. The
    /// Role is the label's (display only — the state machine never
    /// branches on it).
    BoundEntry {
        role: Role,
        /// An earlier attempt reached this step and was lost before the
        /// comparison finished: the screen says the run is starting again.
        retried: bool,
    },
    Computing,
    /// `sas: None` when the words are not in hand (the acked side of a
    /// PARTIAL learns its bit without the transcript surfacing) —
    /// rendered as no SAS block.
    Result {
        deal_possible: bool,
        sas: Option<Sas>,
    },
    /// Key confirmation failed: nothing was revealed. `can_retry` is false
    /// only once the lockout cap is spent — unreachable through the paid
    /// composition today (the hard lock outranks a mismatch).
    CodeMismatch {
        can_retry: bool,
    },
    /// The per-Sounding lockout cap is spent: hard stop.
    CodeLocked,
    Deviation,
    /// The two sides run different circuits: one has an older or newer
    /// build (the engine's circuit check). Nothing was computed.
    OutOfDate,
}

/// Everything the run's screens read.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RunFlags {
    /// This side's Role; display only.
    pub role: Option<Role>,
    /// Step 1 in flight for the current attempt.
    pub confirming: bool,
    /// Step 1 done for the current attempt; reset on a new attempt.
    pub confirmed: bool,
    /// A valid Bound submitted; the run is running or ran.
    pub bound_submitted: bool,
    /// The last attempt had confirmed and was lost before a result: this one
    /// asks for the Bound again (see [`RunScreen::BoundEntry`]).
    pub retried: bool,
    /// deal_possible, once the run resolves.
    pub result: Option<bool>,
    /// The result SAS from the same resolution; `None` when not in
    /// hand.
    pub result_sas: Option<Sas>,
    /// Key confirmation failed on the most recent confirm; reset on a new
    /// attempt or a retry.
    pub code_mismatch: bool,
    /// The lockout cap was reached. Sticky: never reset.
    pub hard_locked: bool,
    /// The engine detected counterparty deviation.
    pub deviation: bool,
    /// The engine's circuit check failed: the peer runs a different build.
    pub out_of_date: bool,
}

impl RunFlags {
    /// The terminal screens, which outrank everything the pipe can say,
    /// its fatal error included: the hard lock, then deviation, then out
    /// of date.
    pub fn terminal(&self) -> Option<RunScreen> {
        if self.hard_locked {
            // The hard lock outranks everything — permanent, Sounding-wide,
            // survives a reload.
            return Some(RunScreen::CodeLocked);
        }
        if self.deviation {
            // Deviation: the most specific thing we know; a socket dying
            // afterwards must not overwrite it.
            return Some(RunScreen::Deviation);
        }
        if self.out_of_date {
            // Out of date sits above the pipe's fatal error: more specific
            // than a fatal error, and what to do about it (reload) differs, so
            // a socket dying afterwards must not overwrite it.
            return Some(RunScreen::OutOfDate);
        }
        None
    }

    /// The attempt's own outcomes, which outrank the pipe's stopped states
    /// but not its fatal error: a code mismatch, then a result in hand.
    pub fn outcome(&self) -> Option<RunScreen> {
        if self.code_mismatch {
            // A mismatch: step-1 failure is distinct from a network failure — a
            // human should re-type, not wait out a reconnect.
            return Some(RunScreen::CodeMismatch {
                can_retry: !self.hard_locked,
            });
        }
        if let Some(deal_possible) = self.result {
            // A result in hand: the party that computed the bit shows it
            // regardless of what the pipe later says about the Sounding as a
            // whole.
            return Some(RunScreen::Result {
                deal_possible,
                sas: self.result_sas,
            });
        }
        None
    }

    /// The two-step gate while the run is live:
    /// nobody is asked for a Bound until the check words are confirmed
    /// (docs/product.md §2.8). `None` when confirmed with no Role known — the
    /// caller renders its we-don't-know-enough screen rather than this
    /// inventing a Role (the no-Role guard, made total).
    pub fn gate(&self) -> Option<RunScreen> {
        if !self.confirmed {
            return Some(if self.confirming {
                RunScreen::ConfirmWaiting
            } else {
                RunScreen::ConfirmEntry
            });
        }
        if self.bound_submitted {
            return Some(RunScreen::Computing);
        }
        self.role.map(|role| RunScreen::BoundEntry {
            role,
            retried: self.retried,
        })
    }

    /// The flag half of abandoning an attempt, run when a new attempt is
    /// detected: everything the dead attempt computed no longer applies.
    /// Never the hard lock. Returns whether a silent re-confirm is owed
    /// (the dead attempt had confirmed).
    pub fn on_new_attempt(&mut self) -> bool {
        let owed = self.confirmed;
        self.retried = owed;
        self.confirmed = false;
        // The silent re-confirm's screen half: an owed re-confirm means the
        // human is not consulted, so the new attempt is already confirming —
        // set the flag in this same mutation, before the one refresh that
        // follows, or the check-words box flashes in the gap between the
        // supersede and the silent confirm (a live-walk finding). Owed ⇒ the
        // dead attempt confirmed ⇒ the driver holds the last code, so the
        // flag never promises a gate that will not be skipped.
        self.confirming = owed;
        self.bound_submitted = false;
        self.result = None;
        self.result_sas = None;
        self.code_mismatch = false;
        owed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The terminal rank's own order: the lock, then deviation, then out
    /// of date.
    #[test]
    fn the_terminal_rank_orders_lock_deviation_out_of_date() {
        let all = RunFlags {
            hard_locked: true,
            deviation: true,
            out_of_date: true,
            ..RunFlags::default()
        };
        assert_eq!(all.terminal(), Some(RunScreen::CodeLocked));
        let no_lock = RunFlags {
            hard_locked: false,
            ..all.clone()
        };
        assert_eq!(no_lock.terminal(), Some(RunScreen::Deviation));
        let only_date = RunFlags {
            deviation: false,
            ..no_lock
        };
        assert_eq!(only_date.terminal(), Some(RunScreen::OutOfDate));
        assert_eq!(RunFlags::default().terminal(), None);
    }

    /// An attempt lost after its check words matched comes back to the Bound
    /// screen saying it is starting again; one lost before (a mismatch, say)
    /// does not.
    #[test]
    fn an_attempt_lost_after_confirming_asks_again_and_says_why() {
        let mut flags = RunFlags {
            role: Some(Role::Ceiling),
            confirmed: true,
            bound_submitted: true,
            ..RunFlags::default()
        };
        assert!(flags.on_new_attempt(), "a silent re-confirm is owed");
        flags.confirming = false;
        flags.confirmed = true;
        assert_eq!(
            flags.gate(),
            Some(RunScreen::BoundEntry {
                role: Role::Ceiling,
                retried: true,
            })
        );

        let mut unconfirmed = RunFlags {
            role: Some(Role::Ceiling),
            ..RunFlags::default()
        };
        assert!(!unconfirmed.on_new_attempt());
        unconfirmed.confirmed = true;
        assert_eq!(
            unconfirmed.gate(),
            Some(RunScreen::BoundEntry {
                role: Role::Ceiling,
                retried: false,
            })
        );
    }

    /// A mismatch outranks a result in hand.
    #[test]
    fn a_mismatch_outranks_a_result() {
        let flags = RunFlags {
            code_mismatch: true,
            result: Some(true),
            ..RunFlags::default()
        };
        assert_eq!(
            flags.outcome(),
            Some(RunScreen::CodeMismatch { can_retry: true })
        );
        assert_eq!(RunFlags::default().outcome(), None);
    }

    /// The gate's four cells, and the no-Role case left to the caller.
    #[test]
    fn the_gate_walks_its_four_cells() {
        let base = RunFlags {
            role: Some(Role::Floor),
            ..RunFlags::default()
        };
        assert_eq!(base.gate(), Some(RunScreen::ConfirmEntry));
        let confirming = RunFlags {
            confirming: true,
            ..base.clone()
        };
        assert_eq!(confirming.gate(), Some(RunScreen::ConfirmWaiting));
        let confirmed = RunFlags {
            confirmed: true,
            ..base.clone()
        };
        assert_eq!(
            confirmed.gate(),
            Some(RunScreen::BoundEntry {
                role: Role::Floor,
                retried: false
            })
        );
        let submitted = RunFlags {
            bound_submitted: true,
            ..confirmed.clone()
        };
        assert_eq!(submitted.gate(), Some(RunScreen::Computing));
        let roleless = RunFlags {
            role: None,
            ..confirmed
        };
        assert_eq!(roleless.gate(), None);
    }

    /// A new attempt clears what the dead one computed, keeps the lock,
    /// and owes a silent re-confirm exactly when the dead one had
    /// confirmed (already confirming).
    #[test]
    fn a_new_attempt_clears_the_dead_ones_work_but_not_the_lock() {
        let mut flags = RunFlags {
            role: Some(Role::Ceiling),
            confirmed: true,
            bound_submitted: true,
            result: Some(true),
            code_mismatch: true,
            hard_locked: true,
            ..RunFlags::default()
        };
        assert!(flags.on_new_attempt());
        assert_eq!(
            flags,
            RunFlags {
                role: Some(Role::Ceiling),
                confirming: true,
                hard_locked: true,
                retried: true,
                ..RunFlags::default()
            }
        );
        assert!(!flags.on_new_attempt(), "nothing confirmed, nothing owed");
        assert!(!flags.confirming);
        assert!(
            !flags.retried,
            "a second loss before confirming is not a retry"
        );
    }
}
