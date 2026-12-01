//! Each side's guard against a second comparison.
//!
//! The Initiator is always the evaluator. Once the Respondent has sent its
//! output-wire shares the Initiator can compute the bit, and the Respondent
//! learns it only if the Initiator sends its last message, its `lambda`. An
//! Initiator that withholds that message and starts another attempt would get
//! a second comparison against the same Respondent, and could change its own
//! number between them: a binary search on the Respondent's Bound. The same
//! holds the other way: once the Initiator has sent its `lambda` the
//! Respondent can open the result, and a relay that then names another
//! attempt would hand the Respondent a second comparison against the
//! Initiator's Bound.
//!
//! So once this client has released, it never runs another comparison in the
//! same Sounding. The engine tells the guard the moment before the release
//! ([`ReleaseObserver`]); every client checks [`ReleaseGuard::released`]
//! before it lets an attempt start, beside the lockout's hard lock.
//!
//! Unlike the lockout, this guard fails *closed* within a client: forgetting
//! a release is the unsafe direction, and nothing ever clears it. A shell
//! that can persist it passes a `persist` callback, called synchronously at
//! the release, before the frame goes. The browser persists it in the tab's
//! `sessionStorage`, so a reload keeps it but a new tab or window starts
//! without it; across tabs, only the relay's `PARTIAL` on the Respondent's
//! announced release stops a second comparison.

use std::cell::Cell;

use crate::transport::ReleaseObserver;

/// One Sounding's record that this client sent the frame that lets the other
/// side open the result.
pub struct ReleaseGuard<'a> {
    released: Cell<bool>,
    persist: Option<Box<dyn Fn() + 'a>>,
}

impl Default for ReleaseGuard<'_> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'a> ReleaseGuard<'a> {
    /// Nothing released yet, and nowhere to persist it.
    pub fn new() -> ReleaseGuard<'a> {
        ReleaseGuard {
            released: Cell::new(false),
            persist: None,
        }
    }

    /// Seeded from what a shell persisted, with the callback that persists
    /// the release when it happens.
    pub fn seeded(released: bool, persist: Box<dyn Fn() + 'a>) -> ReleaseGuard<'a> {
        ReleaseGuard {
            released: Cell::new(released),
            persist: Some(persist),
        }
    }

    /// Whether this client has released in this Sounding: if so, no further
    /// attempt may run.
    pub fn released(&self) -> bool {
        self.released.get()
    }
}

impl ReleaseObserver for ReleaseGuard<'_> {
    fn on_output_release(&self) {
        self.released.set(true);
        if let Some(persist) = &self.persist {
            persist();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::*;

    #[test]
    fn a_fresh_guard_has_released_nothing() {
        assert!(!ReleaseGuard::new().released());
    }

    #[test]
    fn the_release_sticks_and_is_persisted_at_once() {
        let saved = Rc::new(Cell::new(0));
        let counter = Rc::clone(&saved);
        let guard = ReleaseGuard::seeded(false, Box::new(move || counter.set(counter.get() + 1)));
        guard.on_output_release();
        assert!(guard.released());
        assert_eq!(saved.get(), 1, "persisted synchronously, at the release");
    }

    #[test]
    fn a_persisted_release_is_released_before_anything_runs() {
        assert!(ReleaseGuard::seeded(true, Box::new(|| {})).released());
    }
}
