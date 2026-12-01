//! Attempt and presence bookkeeping: the pure half of the session's state
//! handling and connection state — new-attempt detection and reset, the
//! presence rules, and whether reconnecting is worth anything. No I/O, no clock: announcements go in, decisions come
//! out, so every rule is a plain unit test.
//!
//! What deliberately lives elsewhere: the confirm-side reset (engine state, key
//! material, the silent-re-confirm trigger — the session acts on the
//! [`StateUpdate`] this module returns), and the reconnect *loop*
//! (`reconnect.rs`), which asks this module whether reconnecting is worth
//! anything.

use sounding_protocol::{FIRST_ATTEMPT, SoundingState};

/// What one announcement meant for the attempt in progress.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StateUpdate {
    /// The previous attempt is dead and everything it computed with it
    /// Both signals feed this: a `LOBBY` state, because a handshake retry
    /// returns to the lobby on the *same* attempt number and a bare number
    /// check would miss it; and a changed attempt number, because a reconnect
    /// after a relay restart can be handed `RUNNING, attempt+1` directly,
    /// never passing through `LOBBY`.
    pub new_attempt: bool,
}

/// The session's view of the Sounding, as the relay has announced it.
pub struct Bookkeeping {
    /// `None` until the first `Welcome` — nothing is known before it.
    state: Option<SoundingState>,
    attempt: u32,
    peer_present: bool,
    expires_in_seconds: Option<u64>,
    result: Option<bool>,
    fatal: bool,
    deviation: bool,
}

impl Default for Bookkeeping {
    fn default() -> Self {
        Self::new()
    }
}

impl Bookkeeping {
    pub fn new() -> Bookkeeping {
        Bookkeeping {
            state: None,
            attempt: FIRST_ATTEMPT,
            peer_present: false,
            expires_in_seconds: None,
            result: None,
            fatal: false,
            deviation: false,
        }
    }

    /// A `Welcome`: presence and expiry refresh wholesale (one message
    /// rebuilds everything), and its state + attempt run the same
    /// new-attempt detection a `State` message does — a reconnect's
    /// Welcome is where the RUNNING-with-next-attempt case arrives.
    pub fn on_welcome(
        &mut self,
        state: SoundingState,
        attempt: u32,
        peer_present: bool,
        expires_in_seconds: u64,
    ) -> StateUpdate {
        self.peer_present = peer_present;
        self.expires_in_seconds = Some(expires_in_seconds);
        self.on_state(state, attempt)
    }

    /// A state announcement: the two-signal new-attempt detection and the
    /// parts of the new-attempt reset
    /// that live here (the result and deviation — what the dead attempt
    /// computed no longer applies; never the fatal flag, and never a
    /// lockout, whose budget is Sounding-wide).
    pub fn on_state(&mut self, state: SoundingState, attempt: u32) -> StateUpdate {
        let new_attempt = state == SoundingState::Lobby || attempt != self.attempt;
        if new_attempt {
            self.result = None;
            self.deviation = false;
        }
        self.state = Some(state);
        self.attempt = attempt;
        StateUpdate { new_attempt }
    }

    /// `PeerJoined`: presence only.
    pub fn on_peer_joined(&mut self) {
        self.peer_present = true;
    }

    /// `PeerLeft`: **non-terminal** — the peer may reconnect into
    /// the same attempt. Only the presence flag moves.
    pub fn on_peer_left(&mut self) {
        self.peer_present = false;
    }

    /// The 2PC's bit, once step 2 resolves. A session with a result in
    /// hand is done reconnecting.
    pub fn record_result(&mut self, deal_possible: bool) {
        self.result = Some(deal_possible);
    }

    /// A fatal error (`ServerMsg::Error`, a spent reconnect budget, an
    /// unclassified core failure). Permanent — never cleared by a new
    /// attempt.
    pub fn record_fatal(&mut self) {
        self.fatal = true;
    }

    /// A detected counterparty deviation — terminal for the session,
    /// never retried.
    pub fn record_deviation(&mut self) {
        self.deviation = true;
    }

    /// Whether a fresh connection could change anything. `false`
    /// once the session is over locally — fatal, deviation, a result in
    /// hand — or the Sounding is stopped (relayd answers a stopped Sounding
    /// with one Welcome and closes, so reconnecting into one is an endless
    /// connect/close loop). The stopped set is `is_terminal()` — relayd's
    /// own welcome-then-close condition — which includes `PARTIAL` and
    /// `COMPLETED`.
    pub fn should_reconnect(&self) -> bool {
        if self.fatal || self.deviation || self.result.is_some() {
            return false;
        }
        match self.state {
            Some(state) => !state.is_terminal(),
            None => true,
        }
    }

    pub fn state(&self) -> Option<SoundingState> {
        self.state
    }

    pub fn attempt(&self) -> u32 {
        self.attempt
    }

    pub fn peer_present(&self) -> bool {
        self.peer_present
    }

    pub fn expires_in_seconds(&self) -> Option<u64> {
        self.expires_in_seconds
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use SoundingState::*;

    /// First signal: LOBBY means a fresh attempt even when the
    /// counter did not move — a handshake retry keeps the attempt number.
    #[test]
    fn lobby_is_a_new_attempt_even_with_the_same_number() {
        let mut books = Bookkeeping::new();
        books.on_state(Running, 1);
        assert!(books.on_state(Lobby, 1).new_attempt);
    }

    /// Second signal: a changed attempt number is a fresh attempt
    /// even when LOBBY was never announced — the reconnect-after-restart
    /// case that would otherwise sit on a dead engine run forever.
    #[test]
    fn a_changed_attempt_number_is_a_new_attempt_without_lobby() {
        let mut books = Bookkeeping::new();
        books.on_state(Running, 1);
        assert!(books.on_state(Running, 2).new_attempt);
    }

    /// The quiet cases move nothing: the same attempt progressing is not a
    /// reset.
    #[test]
    fn the_same_attempt_progressing_is_not_new() {
        let mut books = Bookkeeping::new();
        books.on_state(Running, 1);
        assert!(!books.on_state(Running, 1).new_attempt);
        assert!(!books.on_state(Partial, 1).new_attempt);
    }

    /// A Welcome runs the same detection, and refreshes presence and
    /// expiry wholesale.
    #[test]
    fn a_welcome_detects_attempts_and_refreshes_presence() {
        let mut books = Bookkeeping::new();
        books.on_state(Running, 1);
        let update = books.on_welcome(Running, 2, true, 120);
        assert!(update.new_attempt);
        assert!(books.peer_present());
        assert_eq!(books.expires_in_seconds(), Some(120));
        assert_eq!(books.attempt(), 2);
    }

    /// This module's slice of the reset: the dead attempt's result and
    /// deviation go with it; the fatal flag never does.
    #[test]
    fn a_new_attempt_clears_result_and_deviation_but_not_fatal() {
        let mut books = Bookkeeping::new();
        books.on_state(Running, 1);
        books.record_result(true);
        books.record_deviation();
        books.on_state(Lobby, 2);
        assert!(books.should_reconnect(), "result and deviation cleared");

        books.record_fatal();
        books.on_state(Lobby, 3);
        assert!(!books.should_reconnect(), "fatal survives every reset");
    }

    /// PeerLeft flips presence and nothing else — reconnect stays
    /// worthwhile, the attempt stays the attempt.
    #[test]
    fn peer_left_is_presence_only() {
        let mut books = Bookkeeping::new();
        books.on_welcome(Running, 1, true, 300);
        books.on_peer_left();
        assert!(!books.peer_present());
        assert!(books.should_reconnect());
        books.on_peer_joined();
        assert!(books.peer_present());
    }

    /// The live states reconnect; the stopped set — the terminal states,
    /// PARTIAL and COMPLETED included — does not.
    #[test]
    fn reconnect_is_pointless_into_a_stopped_sounding() {
        for state in SoundingState::ALL {
            let mut books = Bookkeeping::new();
            books.on_state(state, 1);
            let stopped = state.is_terminal();
            assert_eq!(stopped, !matches!(state, Draft | Ready | Lobby | Running));
            assert_eq!(
                books.should_reconnect(),
                !stopped,
                "{state:?} should {}reconnect",
                if stopped { "not " } else { "" }
            );
        }
    }

    /// The local half: a result in hand, a deviation, or a fatal error
    /// each end the reconnecting on their own.
    #[test]
    fn local_endings_stop_the_reconnecting() {
        for ending in [
            (&|b: &mut Bookkeeping| b.record_result(false)) as &dyn Fn(&mut Bookkeeping),
            &|b: &mut Bookkeeping| b.record_deviation(),
            &|b: &mut Bookkeeping| b.record_fatal(),
        ] {
            let mut books = Bookkeeping::new();
            books.on_state(Running, 1);
            assert!(books.should_reconnect());
            ending(&mut books);
            assert!(!books.should_reconnect());
        }
    }
}
