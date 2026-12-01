//! The per-peer frame router. The pull-based ordering/backpressure rules
//! Polytune's `Channel` trait requires, decoupled from any socket so every
//! rule is unit-tested directly — the receive rules and the halves of the
//! envelope-numbering rules that live on the receive side.
//!
//! No protocol/crypto logic lives here: payload bytes in, payload bytes
//! out, in sender order, with the numbering rules enforced.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::future::Future;

use futures_util::future::{self, Either};
use sounding_protocol::{MAX_BUFFERED_BYTES_PER_DIRECTION, Party};
use tokio::sync::oneshot;

use sounding_web_run::ChannelError;

/// What one peer's receive side holds between pulls.
struct PeerState {
    frames: VecDeque<Vec<u8>>,
    /// The sequence number the next incoming frame must carry.
    next_seq: u64,
    /// The parked recv, when one is waiting (at most one per peer).
    pending: Option<oneshot::Sender<Result<Vec<u8>, ChannelError>>>,
}

impl PeerState {
    fn new() -> PeerState {
        PeerState {
            frames: VecDeque::new(),
            next_seq: 0,
            pending: None,
        }
    }
}

/// Everything the router mutates, behind one `RefCell`: the seam above is
/// `&self` (the pump delivers while the engine pulls), and no borrow is
/// held across an await — the parked recv waits on a `oneshot`, not on
/// the cell.
struct Inner {
    peers: [PeerState; 2],
    /// Set once, by [`Router::fail`]; every later recv replays it.
    closed: Option<ChannelError>,
}

/// Per-peer FIFO receive queue with at most one outstanding recv per peer.
pub struct Router {
    inner: RefCell<Inner>,
}

impl Default for Router {
    fn default() -> Self {
        Self::new()
    }
}

impl Router {
    pub fn new() -> Router {
        Router {
            inner: RefCell::new(Inner {
                peers: [PeerState::new(), PeerState::new()],
                closed: None,
            }),
        }
    }

    /// Feed one decoded frame in from the socket. A duplicate (seq below
    /// expectation) is dropped silently — the receiver deduplicates, per
    /// the protocol crate docs — and a gap fails the whole router:
    /// polytune matches frames positionally, so a missing frame is
    /// a correctness failure, never something to reorder around.
    pub fn deliver(&self, from: Party, seq: u64, payload: Vec<u8>) {
        let overflow = {
            let mut inner = self.inner.borrow_mut();
            if inner.closed.is_some() {
                return; // Closed: nobody will ever read it.
            }
            let state = &mut inner.peers[from.index()];
            if seq < state.next_seq {
                return; // Duplicate, drop silently.
            }
            if seq == state.next_seq {
                state.next_seq += 1;
                if let Some(pending) = state.pending.take() {
                    // A receiver that dropped its recv future mid-park is
                    // gone, not wrong; the frame it never took is dropped
                    // with it.
                    let _ = pending.send(Ok(payload));
                    return;
                }
                // Held for a reader not there yet, but never more than the
                // relay's own per-direction buffer: past that the relay is
                // breaking the wire contract, and the tab is what it would
                // exhaust.
                let queued: usize = state.frames.iter().map(Vec::len).sum();
                if queued + payload.len() > MAX_BUFFERED_BYTES_PER_DIRECTION {
                    true
                } else {
                    state.frames.push_back(payload);
                    return;
                }
            } else {
                false
            }
        };
        if overflow {
            self.fail(ChannelError(format!(
                "more than {MAX_BUFFERED_BYTES_PER_DIRECTION} bytes buffered from {from:?} with nobody reading"
            )));
            return;
        }
        // A gap, failed outside the borrow because fail() takes it again.
        self.fail(ChannelError(format!(
            "out-of-order envelope from {from:?}: got seq {seq} with a gap before it"
        )));
    }

    /// The next queued frame from `from`, or a future that parks until one
    /// arrives. The checks run synchronously — a second concurrent recv
    /// for the same peer is a programming error and panics at *call* time,
    /// rather than silently queuing.
    pub fn recv(&self, from: Party) -> impl Future<Output = Result<Vec<u8>, ChannelError>> {
        let mut inner = self.inner.borrow_mut();
        if let Some(error) = &inner.closed {
            return Either::Left(future::ready(Err(error.clone())));
        }
        let state = &mut inner.peers[from.index()];
        assert!(
            state.pending.is_none(),
            "recv({from:?}) called while a previous recv for that peer is still pending"
        );
        if let Some(frame) = state.frames.pop_front() {
            return Either::Left(future::ready(Ok(frame)));
        }
        let (sender, receiver) = oneshot::channel();
        state.pending = Some(sender);
        Either::Right(async move {
            receiver
                .await
                // The router was dropped with a recv still parked; nothing
                // will ever resolve it, which is a close in every way that
                // matters.
                .unwrap_or_else(|_| Err(ChannelError("the frame router is gone".into())))
        })
    }

    /// End the current attempt's claim without closing: reject the
    /// parked recvs, drop frames nobody will ever read, and deliberately
    /// keep the per-peer sequence counters running — envelope seq is the
    /// socket's numbering, not the attempt's. The relay runs the retry
    /// over this same socket, so the abandoned engine run has to let go or
    /// the next attempt's first recv trips the one-recv-per-peer check.
    pub fn discard_attempt(&self, error: &ChannelError) {
        let mut inner = self.inner.borrow_mut();
        if inner.closed.is_some() {
            return;
        }
        for state in &mut inner.peers {
            if let Some(pending) = state.pending.take() {
                let _ = pending.send(Err(error.clone()));
            }
            state.frames.clear();
        }
    }

    /// The peer came back on a *new* connection: forget everything
    /// the old one left behind and expect its numbering to start again at
    /// 0 — a receiver that kept the old expectation reads the new
    /// connection's first frame as a duplicate and drops it in silence
    /// (observed in a live walk).
    pub fn peer_reconnected(&self, from: Party) {
        let mut inner = self.inner.borrow_mut();
        if inner.closed.is_some() {
            return;
        }
        let state = &mut inner.peers[from.index()];
        if let Some(pending) = state.pending.take() {
            let _ = pending.send(Err(ChannelError(format!("peer {from:?} reconnected"))));
        }
        state.frames.clear();
        state.next_seq = 0;
    }

    /// Reject every pending and all future recvs. Idempotent: the
    /// first error wins and is what every later recv replays.
    pub fn fail(&self, error: ChannelError) {
        let mut inner = self.inner.borrow_mut();
        if inner.closed.is_some() {
            return;
        }
        for state in &mut inner.peers {
            if let Some(pending) = state.pending.take() {
                let _ = pending.send(Err(error.clone()));
            }
        }
        inner.closed = Some(error);
    }
}

#[cfg(test)]
mod tests {
    use futures_util::FutureExt;

    use super::*;

    const PEER: Party = Party::Respondent;

    /// Frames queue FIFO and recv drains them in sender order.
    #[tokio::test]
    async fn frames_queue_fifo_and_recv_drains_in_order() {
        let router = Router::new();
        router.deliver(PEER, 0, vec![1]);
        router.deliver(PEER, 1, vec![2]);
        assert_eq!(router.recv(PEER).await, Ok(vec![1]));
        assert_eq!(router.recv(PEER).await, Ok(vec![2]));
    }

    /// An empty queue parks the recv until the frame arrives.
    #[tokio::test]
    async fn recv_parks_until_a_frame_arrives() {
        let router = Router::new();
        let mut parked = Box::pin(router.recv(PEER));
        assert!((&mut parked).now_or_never().is_none());
        router.deliver(PEER, 0, vec![7]);
        assert_eq!(parked.await, Ok(vec![7]));
    }

    /// A second concurrent recv for the same peer is a programming
    /// error and fails at call time.
    #[tokio::test]
    #[should_panic(expected = "still pending")]
    async fn a_second_concurrent_recv_for_one_peer_panics() {
        let router = Router::new();
        let mut parked = Box::pin(router.recv(PEER));
        assert!((&mut parked).now_or_never().is_none());
        let _second = router.recv(PEER);
    }

    /// The one-recv rule's boundary: one recv per *peer* — the other peer's
    /// recv may park concurrently, and each direction numbers independently.
    #[tokio::test]
    async fn each_peer_parks_and_numbers_independently() {
        let router = Router::new();
        let mut a = Box::pin(router.recv(Party::Initiator));
        let mut b = Box::pin(router.recv(Party::Respondent));
        assert!((&mut a).now_or_never().is_none());
        assert!((&mut b).now_or_never().is_none());
        router.deliver(Party::Respondent, 0, vec![2]);
        router.deliver(Party::Initiator, 0, vec![1]);
        assert_eq!(a.await, Ok(vec![1]));
        assert_eq!(b.await, Ok(vec![2]));
    }

    /// A duplicate (seq below expectation) is dropped silently and
    /// the stream continues undisturbed.
    #[tokio::test]
    async fn a_duplicate_frame_is_dropped_silently() {
        let router = Router::new();
        router.deliver(PEER, 0, vec![1]);
        assert_eq!(router.recv(PEER).await, Ok(vec![1]));
        router.deliver(PEER, 0, vec![9]); // the duplicate
        router.deliver(PEER, 1, vec![2]);
        assert_eq!(router.recv(PEER).await, Ok(vec![2]));
    }

    /// Frames nobody is reading yet (a human on the check-words screen) are
    /// held only up to the relay's own per-direction buffer: a relay that
    /// streams more is violating the wire contract, and an unbounded queue
    /// would let it exhaust the tab.
    #[tokio::test]
    async fn the_queue_holds_no_more_than_the_relays_own_buffer() {
        use sounding_protocol::{MAX_BUFFERED_BYTES_PER_DIRECTION, MAX_FRAME_BYTES};

        let router = Router::new();
        let frames = MAX_BUFFERED_BYTES_PER_DIRECTION / MAX_FRAME_BYTES;
        for seq in 0..frames as u64 {
            router.deliver(PEER, seq, vec![0; MAX_FRAME_BYTES]);
        }
        assert!(
            router.recv(PEER).await.is_ok(),
            "exactly the buffer is held"
        );
        router.deliver(PEER, frames as u64, vec![0; MAX_FRAME_BYTES]);
        router.deliver(PEER, frames as u64 + 1, vec![0; MAX_FRAME_BYTES]);
        // Drain without parking: the queue must end in the failure, not in
        // an empty wait.
        let failed = loop {
            match router.recv(PEER).now_or_never() {
                Some(Ok(_)) => continue,
                Some(Err(e)) => break e,
                None => panic!("past the buffer and nothing failed: the queue is unbounded"),
            }
        };
        assert!(failed.0.contains("buffered"), "{failed:?}");
    }

    /// A gap fails the whole router — parked and future recvs see it.
    #[tokio::test]
    async fn a_gap_fails_the_router() {
        let router = Router::new();
        let mut parked = Box::pin(router.recv(PEER));
        assert!((&mut parked).now_or_never().is_none());
        router.deliver(PEER, 1, vec![9]);
        assert!(parked.await.unwrap_err().0.contains("out-of-order"));
        assert!(
            router
                .recv(PEER)
                .await
                .unwrap_err()
                .0
                .contains("out-of-order")
        );
    }

    /// Discarding the attempt rejects the parked recv and
    /// drops queued frames, but the router stays open and the sequence
    /// counters keep running — the retry rides the same socket.
    #[tokio::test]
    async fn discard_attempt_lets_go_but_keeps_the_numbering() {
        let router = Router::new();
        router.deliver(PEER, 0, vec![1]); // queued, never read
        let mut parked = Box::pin(router.recv(Party::Initiator));
        assert!((&mut parked).now_or_never().is_none());

        router.discard_attempt(&ChannelError("this attempt was abandoned".into()));
        assert!(parked.await.unwrap_err().0.contains("abandoned"));

        // The queued frame is gone, the numbering is not: the next frame
        // must carry seq 1, and seq 0 is still a duplicate.
        router.deliver(PEER, 0, vec![9]);
        router.deliver(PEER, 1, vec![2]);
        assert_eq!(router.recv(PEER).await, Ok(vec![2]));
    }

    /// A peer on a new connection restarts at 0, and the old
    /// leftovers are gone.
    #[tokio::test]
    async fn peer_reconnected_resets_that_peers_numbering_to_zero() {
        let router = Router::new();
        router.deliver(PEER, 0, vec![1]);
        router.deliver(PEER, 1, vec![2]); // both queued, never read
        router.peer_reconnected(PEER);
        router.deliver(PEER, 0, vec![3]); // the new connection's first frame
        assert_eq!(router.recv(PEER).await, Ok(vec![3]));
    }

    /// The parked recv is rejected too — the frame it waited for is
    /// never coming on the numbering it expected.
    #[tokio::test]
    async fn peer_reconnected_rejects_the_parked_recv() {
        let router = Router::new();
        let mut parked = Box::pin(router.recv(PEER));
        assert!((&mut parked).now_or_never().is_none());
        router.peer_reconnected(PEER);
        assert!(parked.await.unwrap_err().0.contains("reconnected"));
    }

    /// Fail rejects the parked recv and every future one, and the
    /// first error is the one that sticks.
    #[tokio::test]
    async fn fail_is_terminal_and_the_first_error_wins() {
        let router = Router::new();
        let mut parked = Box::pin(router.recv(PEER));
        assert!((&mut parked).now_or_never().is_none());
        router.fail(ChannelError("socket closed".into()));
        router.fail(ChannelError("a later, different error".into()));
        assert_eq!(parked.await.unwrap_err().0, "socket closed");
        assert_eq!(router.recv(PEER).await.unwrap_err().0, "socket closed");
    }

    /// Frames delivered after close are dropped, not queued.
    #[tokio::test]
    async fn frames_after_close_are_dropped() {
        let router = Router::new();
        router.fail(ChannelError("socket closed".into()));
        router.deliver(PEER, 0, vec![1]);
        assert_eq!(router.recv(PEER).await.unwrap_err().0, "socket closed");
    }
}
