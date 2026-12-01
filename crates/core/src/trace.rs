//! The display observer: one bounded, one-way view of each plaintext frame.
//!
//! The "behind the curtain" drawer shows both layers of the exchange at once
//! — the sealed frames the relay carries *and* the polytune frames underneath
//! them. The outer layer the shell can already see for
//! itself; the inner one exists only inside this crate, between
//! `crate::transport::PolytuneChannel` and [`crate::SealedTransport`], which
//! is where this observer is called.
//!
//! It is display metadata and nothing else (`docs/privacy.md` §1, trace
//! display metadata). The rules are not negotiable:
//!
//! - **Bounded.** At most [`TRACE_PREFIX_LIMIT`] bytes of a frame ever reach an
//!   observer, and the bound is applied here, at the emission site, rather than
//!   trusted to whatever renders it.
//! - **A copy.** [`TraceEvent`] owns its prefix, so an observer is never handed
//!   a pointer into a frame that is still on its way out and cannot alter one.
//! - **Never the secrets.** An observer is not handed the code, a
//!   [`crate::SessionKeys`] or a Bound. It sees frames that are already this
//!   party's own — masked wire labels, preprocessing randomness, garbled
//!   tables, MACs.
//! - **Fire and forget.** [`TraceObserver::on_frame`] returns nothing, is never
//!   awaited, and is called *after* the send it describes is committed — never
//!   between the evaluator's `lambda` and the wire (`docs/protocol.md` §7).
//!   A frame that failed to go is not described at all.
//!
//! Nothing here persists or transmits anything: the observer is a call, and
//! where the events go is the caller's business (in the browser, a ring buffer
//! that dies with the tab).

/// The most of any frame an observer is ever shown.
///
/// Widening this is a security decision, not an implementation detail — the
/// bound is the one `docs/privacy.md` §1 states for trace display metadata.
pub const TRACE_PREFIX_LIMIT: usize = 32;

/// Which way the frame was travelling.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TraceDir {
    /// This party handed the frame to the peer.
    Send,
    /// This party received it.
    Recv,
}

impl TraceDir {
    /// The wire-facing spelling, which is also the one the contract froze.
    pub fn as_str(self) -> &'static str {
        match self {
            TraceDir::Send => "send",
            TraceDir::Recv => "recv",
        }
    }
}

/// One plaintext frame, as much of it as an observer may see.
///
/// Built at the emission site from the frame itself; the prefix is copied in,
/// so the event outlives nothing and borrows no bytes.
#[derive(Debug, Clone, Copy)]
pub struct TraceEvent<'a> {
    dir: TraceDir,
    phase: &'a str,
    plain_len: usize,
    prefix: [u8; TRACE_PREFIX_LIMIT],
    prefix_len: usize,
}

impl<'a> TraceEvent<'a> {
    /// Describes `frame`, keeping at most [`TRACE_PREFIX_LIMIT`] of its bytes.
    pub(crate) fn of(dir: TraceDir, phase: &'a str, frame: &[u8]) -> TraceEvent<'a> {
        let prefix_len = frame.len().min(TRACE_PREFIX_LIMIT);
        let mut prefix = [0u8; TRACE_PREFIX_LIMIT];
        prefix[..prefix_len].copy_from_slice(&frame[..prefix_len]);
        TraceEvent {
            dir,
            phase,
            plain_len: frame.len(),
            prefix,
            prefix_len,
        }
    }

    /// Which way the frame was travelling.
    pub fn dir(&self) -> TraceDir {
        self.dir
    }

    /// polytune's own label for the phase the frame belongs to, passed through
    /// untouched. The two handshake frames are not polytune's and carry
    /// [`HANDSHAKE_PHASE`](crate::handshake::HANDSHAKE_PHASE) instead.
    pub fn phase(&self) -> &'a str {
        self.phase
    }

    /// The whole frame's length in bytes, before sealing — the number the
    /// two-layer arithmetic (`plain + tag + envelope header`) is built from.
    pub fn plain_len(&self) -> usize {
        self.plain_len
    }

    /// The frame's first bytes, at most [`TRACE_PREFIX_LIMIT`] of them.
    pub fn prefix(&self) -> &[u8] {
        &self.prefix[..self.prefix_len]
    }
}

/// Something that watches plaintext frames go by, for a local human.
///
/// Implementations must return promptly and must not care about failing: the
/// caller neither awaits them nor looks at what they do.
pub trait TraceObserver {
    /// Called once per frame, after the frame has gone or arrived.
    fn on_frame(&self, event: TraceEvent<'_>);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_prefix_is_bounded_at_the_emission_site() {
        let frame = vec![7u8; 143_000];
        let event = TraceEvent::of(TraceDir::Send, "garble", &frame);
        assert_eq!(event.prefix().len(), TRACE_PREFIX_LIMIT);
        assert_eq!(
            event.plain_len(),
            143_000,
            "the length itself is not capped"
        );
    }

    #[test]
    fn a_short_frame_is_shown_whole_and_no_further() {
        let event = TraceEvent::of(TraceDir::Recv, "output", &[1, 2, 3]);
        assert_eq!(event.prefix(), &[1, 2, 3]);
        assert_eq!(event.plain_len(), 3);
        assert_eq!(event.dir(), TraceDir::Recv);
        assert_eq!(event.phase(), "output");
    }

    #[test]
    fn an_empty_frame_is_describable() {
        let event = TraceEvent::of(TraceDir::Send, "fpre", &[]);
        assert!(event.prefix().is_empty());
        assert_eq!(event.plain_len(), 0);
    }

    #[test]
    fn the_prefix_is_a_copy_and_not_a_window_onto_the_frame() {
        let frame = vec![9u8; 64];
        let event = TraceEvent::of(TraceDir::Send, "garble", &frame);
        assert!(
            !std::ptr::eq(event.prefix().as_ptr(), frame.as_ptr()),
            "an observer must never be handed the frame's own bytes"
        );
    }

    #[test]
    fn the_two_directions_spell_themselves_as_the_contract_froze_them() {
        assert_eq!(TraceDir::Send.as_str(), "send");
        assert_eq!(TraceDir::Recv.as_str(), "recv");
    }
}
