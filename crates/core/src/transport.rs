//! The transport seam.
//!
//! [`Transport`] is *our* abstraction: raw polytune frames in and out, one peer
//! at a time. Everything that knows about WebSockets, JS promises or in-process
//! channels implements it; the engine only ever sees this trait. polytune's own
//! `Channel` trait is implemented over it in `PolytuneChannel`, which is
//! private — nothing from polytune's API escapes this crate.
//!
//! Two properties the implementation owes us:
//!
//! - **Strict FIFO per direction.** polytune matches frames positionally; a
//!   reorder is a protocol failure, not a slow path.
//! - **`recv` fails rather than hangs** when the session dies, so `mpc()`
//!   unwinds instead of stalling forever.
//!
//! Futures are deliberately **not** `Send`: polytune's aren't either, so that
//! the same code compiles for wasm32.

use sounding_protocol_core::Party;

use crate::error::CoreError;
use crate::trace::{TraceDir, TraceEvent, TraceObserver};

/// A per-Sounding, per-peer byte pipe carrying opaque 2PC frames.
///
/// Implementations must not buffer sends. The evaluator's final `lambda` send
/// happens inside `mpc()` before it returns, and that ordering is what keeps the
/// `PARTIAL` window narrow (`docs/protocol.md` §7).
pub trait Transport {
    /// Whatever the underlying pipe failed with. Rendered into
    /// [`CoreError::Transport`] detail, so it must not carry a Bound.
    type Error: std::fmt::Display;

    /// Hands one frame to the peer.
    // No `Send` bound on the returned future, matching polytune's `Channel`.
    #[allow(async_fn_in_trait)]
    async fn send(&self, to: Party, frame: Vec<u8>) -> Result<(), Self::Error>;

    /// Awaits the next frame from the peer, in send order.
    #[allow(async_fn_in_trait)]
    async fn recv(&self, from: Party) -> Result<Vec<u8>, Self::Error>;
}

/// polytune's label for the output-phase frame that carries a party's
/// output-wire shares (polytune's `src/mpc/protocol.rs`, the output
/// phase). The Respondent's frame with this label is the one that lets the
/// evaluator open the result. The label is advisory to polytune, so a
/// polytune bump could rename it; the core test
/// `each_side_hears_its_release_just_before_the_frame_that_lets_the_other_open_the_result`
/// fails if it does.
pub const OUTPUT_RELEASE_PHASE: &str = "output wire shares";

/// polytune's label for the evaluator's last frame, which lets every other
/// output party open the result. The Initiator is always the evaluator, so
/// this is the Initiator's release, as [`OUTPUT_RELEASE_PHASE`] is the
/// Respondent's. Pinned the same way, by
/// `each_side_hears_its_release_just_before_the_frame_that_lets_the_other_open_the_result`.
pub const EVALUATOR_RELEASE_PHASE: &str = "lambda";

/// The frame whose sending lets the other side open the result: the
/// Respondent's output-wire shares, the Initiator's `lambda`.
pub(crate) fn release_phase(party: Party) -> &'static str {
    match party {
        Party::Respondent => OUTPUT_RELEASE_PHASE,
        Party::Initiator => EVALUATOR_RELEASE_PHASE,
    }
}

/// Told once, just before this side sends the frame that lets the other side
/// open the result: the Respondent's [`OUTPUT_RELEASE_PHASE`] frame, the
/// Initiator's [`EVALUATOR_RELEASE_PHASE`] frame.
///
/// From that moment the other side can learn the bit whatever this side does
/// next, so a client must not run another comparison for the same Sounding:
/// each one could hand the other side one more bit about the same Bound.
/// Called synchronously, before the frame goes, so whatever it records is in
/// place before the other side can have the result.
pub trait ReleaseObserver {
    fn on_output_release(&self);
}

/// Adapts a [`Transport`] to the trait polytune actually consumes.
///
/// This is also the one place in the stack that sees a frame in the clear
/// *and* knows which phase polytune is in, which is why the display observer
/// ([`crate::trace`]) is called from here and nowhere else.
pub(crate) struct PolytuneChannel<'a, T: Transport> {
    transport: &'a T,
    /// Watches frames go by, for a local human. `None` on every run that did
    /// not ask for one, and then this type is what it was before it existed.
    trace: Option<&'a dyn TraceObserver>,
    /// Hears this side release the frame that lets the other side open the
    /// result, the one labelled `release_phase`. `None` for every run that
    /// did not ask.
    release: Option<&'a dyn ReleaseObserver>,
    release_phase: &'static str,
}

impl<'a, T: Transport> PolytuneChannel<'a, T> {
    pub(crate) fn new(transport: &'a T, trace: Option<&'a dyn TraceObserver>) -> Self {
        PolytuneChannel {
            transport,
            trace,
            release: None,
            release_phase: OUTPUT_RELEASE_PHASE,
        }
    }

    /// Installs the release observer, told before the frame labelled `phase`.
    pub(crate) fn guarding(
        mut self,
        release: Option<&'a dyn ReleaseObserver>,
        phase: &'static str,
    ) -> Self {
        self.release = release;
        self.release_phase = phase;
        self
    }

    /// Describes a frame for the observer, if there is one.
    ///
    /// The event is built from a borrowed frame but owns the bytes it keeps, so
    /// the caller can hand the frame on and emit afterwards.
    fn describe<'p>(&self, dir: TraceDir, phase: &'p str, frame: &[u8]) -> Option<TraceEvent<'p>> {
        self.trace.map(|_| TraceEvent::of(dir, phase, frame))
    }

    /// Hands a description over, once whatever it describes has happened.
    fn emit(&self, event: Option<TraceEvent<'_>>) {
        if let (Some(observer), Some(event)) = (self.trace, event) {
            observer.on_frame(event);
        }
    }
}

impl<T: Transport> polytune::channel::Channel for PolytuneChannel<'_, T> {
    type SendError = CoreError;
    type RecvError = CoreError;

    async fn send_bytes_to(
        &self,
        party: usize,
        data: Vec<u8>,
        // Advisory for the protocol — frames are matched positionally, not by
        // label — and passed through to the display observer and the
        // release guard, the only two things that read it.
        phase: &str,
    ) -> Result<(), Self::SendError> {
        let to = peer_index(party)?;
        // Taken beside the frame before it goes, handed over only once it has:
        // an observer must never sit between the evaluator's `lambda` and the
        // wire (`docs/protocol.md` §7).
        let described = self.describe(TraceDir::Send, phase, &data);
        if phase == self.release_phase
            && let Some(release) = self.release
        {
            release.on_output_release();
        }
        self.transport
            .send(to, data)
            .await
            .map_err(CoreError::transport)?;
        self.emit(described);
        Ok(())
    }

    async fn recv_bytes_from(&self, party: usize, phase: &str) -> Result<Vec<u8>, Self::RecvError> {
        let from = peer_index(party)?;
        let frame = self
            .transport
            .recv(from)
            .await
            .map_err(CoreError::transport)?;
        self.emit(self.describe(TraceDir::Recv, phase, &frame));
        Ok(frame)
    }
}

fn peer_index(party: usize) -> Result<Party, CoreError> {
    Party::from_index(party)
        .ok_or_else(|| CoreError::internal(format!("no such party in a Sounding: {party}")))
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use polytune::channel::Channel;

    use super::*;
    use crate::trace::{TRACE_PREFIX_LIMIT, TraceDir, TraceEvent, TraceObserver};

    #[test]
    fn only_the_two_sounding_parties_exist() {
        assert_eq!(peer_index(0), Ok(Party::Initiator));
        assert_eq!(peer_index(1), Ok(Party::Respondent));
        assert!(peer_index(2).is_err());
    }

    /// A transport that keeps what it was handed and returns what it was given,
    /// so a test can compare the bytes on the wire against the bytes an
    /// observer was shown.
    #[derive(Default)]
    struct Loopback {
        sent: RefCell<Vec<Vec<u8>>>,
        inbox: RefCell<Vec<Vec<u8>>>,
        refuse: bool,
    }

    impl Loopback {
        fn holding(frames: &[&[u8]]) -> Loopback {
            Loopback {
                inbox: RefCell::new(frames.iter().map(|f| f.to_vec()).collect()),
                ..Loopback::default()
            }
        }
    }

    impl Transport for Loopback {
        type Error = String;

        async fn send(&self, _to: Party, frame: Vec<u8>) -> Result<(), String> {
            if self.refuse {
                return Err("the wire is gone".to_string());
            }
            self.sent.borrow_mut().push(frame);
            Ok(())
        }

        async fn recv(&self, _from: Party) -> Result<Vec<u8>, String> {
            let mut inbox = self.inbox.borrow_mut();
            if inbox.is_empty() {
                return Err("nothing more arrives".to_string());
            }
            Ok(inbox.remove(0))
        }
    }

    /// One event, flattened into what a test can compare.
    #[derive(Debug, PartialEq, Eq)]
    struct Seen {
        dir: TraceDir,
        phase: String,
        plain_len: usize,
        prefix: Vec<u8>,
    }

    #[derive(Default)]
    struct Recorder {
        seen: RefCell<Vec<Seen>>,
    }

    impl TraceObserver for Recorder {
        fn on_frame(&self, event: TraceEvent<'_>) {
            self.seen.borrow_mut().push(Seen {
                dir: event.dir(),
                phase: event.phase().to_string(),
                plain_len: event.plain_len(),
                prefix: event.prefix().to_vec(),
            });
        }
    }

    #[tokio::test]
    async fn each_frame_is_described_by_its_phase_its_length_and_its_head() {
        let wire = Loopback::holding(&[b"a frame that came back"]);
        let watching = Recorder::default();
        let channel = PolytuneChannel::new(&wire, Some(&watching));

        channel
            .send_bytes_to(1, b"a frame that went out".to_vec(), "fpre")
            .await
            .expect("the wire took it");
        channel
            .recv_bytes_from(1, "garble")
            .await
            .expect("the wire had one");

        let seen = watching.seen.borrow();
        assert_eq!(
            *seen,
            vec![
                Seen {
                    dir: TraceDir::Send,
                    phase: "fpre".to_string(),
                    plain_len: 21,
                    prefix: b"a frame that went out".to_vec(),
                },
                Seen {
                    dir: TraceDir::Recv,
                    phase: "garble".to_string(),
                    plain_len: 22,
                    prefix: b"a frame that came back".to_vec(),
                },
            ]
        );
    }

    #[tokio::test]
    async fn no_frame_is_shown_beyond_its_first_thirty_two_bytes() {
        let big = vec![0xabu8; 142_892];
        let wire = Loopback::holding(&[&big]);
        let watching = Recorder::default();
        let channel = PolytuneChannel::new(&wire, Some(&watching));

        channel
            .send_bytes_to(1, big.clone(), "garble")
            .await
            .expect("the wire took it");
        channel
            .recv_bytes_from(1, "garble")
            .await
            .expect("the wire had one");

        for event in watching.seen.borrow().iter() {
            assert_eq!(event.prefix.len(), TRACE_PREFIX_LIMIT);
            assert_eq!(
                event.plain_len,
                big.len(),
                "the length is reported in full; only the bytes are bounded"
            );
        }
    }

    #[tokio::test]
    async fn watching_a_frame_does_not_change_the_frame() {
        // The security-sensitive half: what the observer sees is a copy taken
        // beside the frame, never the frame, and the bytes that reach the
        // transport are the bytes polytune handed over.
        let frame = b"the exact bytes polytune produced".to_vec();
        let watched = Loopback::default();
        let unwatched = Loopback::default();
        let watching = Recorder::default();

        PolytuneChannel::new(&watched, Some(&watching))
            .send_bytes_to(1, frame.clone(), "garble")
            .await
            .expect("the wire took it");
        PolytuneChannel::new(&unwatched, None)
            .send_bytes_to(1, frame.clone(), "garble")
            .await
            .expect("the wire took it");

        assert_eq!(*watched.sent.borrow(), *unwatched.sent.borrow());
        assert_eq!(watched.sent.borrow()[0], frame);
    }

    #[tokio::test]
    async fn a_frame_that_never_went_is_never_described() {
        // The observer describes what happened, not what was attempted: it is
        // called after the send is committed, so a refused send emits nothing.
        let wire = Loopback {
            refuse: true,
            ..Loopback::default()
        };
        let watching = Recorder::default();
        let channel = PolytuneChannel::new(&wire, Some(&watching));

        channel
            .send_bytes_to(1, b"a frame".to_vec(), "fpre")
            .await
            .expect_err("the wire is gone");
        assert!(watching.seen.borrow().is_empty());
    }

    #[tokio::test]
    async fn an_unwatched_channel_is_the_channel_we_had() {
        let wire = Loopback::holding(&[b"inbound"]);
        let channel = PolytuneChannel::new(&wire, None);
        channel
            .send_bytes_to(1, b"outbound".to_vec(), "fpre")
            .await
            .expect("the wire took it");
        assert_eq!(
            channel
                .recv_bytes_from(1, "fpre")
                .await
                .expect("the wire had one"),
            b"inbound"
        );
        assert_eq!(*wire.sent.borrow(), vec![b"outbound".to_vec()]);
    }
}
