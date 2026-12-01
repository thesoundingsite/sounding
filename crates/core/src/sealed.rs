//! The AEAD layer: a [`Transport`] wrapper that seals every engine frame.
//!
//! [`crate::run_handshake`] turns the two humans' shared code into
//! [`SessionKeys`]; this is what puts them to work. It wraps the ordinary
//! transport, so [`crate::engine`] and polytune underneath it are
//! untouched and never learn that anything was sealed.
//!
//! ```text
//! run_sounding ─► SealedTransport ─► Transport ─► relay
//!                 seals/opens        frames, numbers
//!                 with the           and hashes the
//!                 session keys       bytes it carries
//! ```
//!
//! Because the wrapper sits *above* the real transport, the transcript the
//! underlying transport accumulates is a transcript of the ciphertexts that
//! actually crossed the wire, which is what
//! [`sounding_protocol_core::TranscriptHasher`] documents and what the relay's own
//! comparison of acked hashes sees.
//!
//! # Sequence numbers
//!
//! The wrapper numbers frames itself, from [`FIRST_SEALED_SEQ`], per
//! direction. Those are the same numbers the underlying transport is about to
//! assign, because the handshake spent exactly the two frames before them
//! ([`sounding_protocol_core::PAKE_SEQ`] and
//! [`sounding_protocol_core::PAKE_CONFIRM_SEQ`]) in each direction. **Construct
//! this immediately after the handshake, on the transport the handshake ran
//! over, and send nothing else through that transport afterwards**; a frame
//! sealed under the wrong number does not open.
//!
//! # A frame that will not open
//!
//! [`sounding_protocol_core::HandshakeError::FrameCorrupt`] is surfaced as
//! [`CoreError::CounterpartyDeviation`] — never as a retryable transport
//! failure. Key confirmation has already succeeded by the time anything is
//! sealed, so we know exactly who is on the other end; a frame that does not
//! authenticate is therefore someone deviating (the peer, or the relay
//! between us) rather than a network flake. Retrying it would spend one of the
//! Sounding's metered attempts at an adversary's request, and would keep doing
//! so. This is the one place the taxonomy differs from
//! [`crate::handshake`]'s, which classifies the *pre*-confirmation failures,
//! where a mangled frame really is indistinguishable from a bad relay.
//!
//! polytune re-renders our transport errors into its own `ChannelError`
//! strings before [`CoreError`] ever sees them, so the bucket cannot be
//! carried out through the error value itself. The wrapper records that it saw
//! an unopenable frame instead, and [`SealedTransport::attribute`] puts the
//! bucket back at the call site.

use std::cell::Cell;
use std::fmt;

use sounding_protocol_core::{FIRST_SEALED_SEQ, Party, SessionKeys};

use crate::{error::CoreError, transport::Transport};

/// Seals what the engine sends and opens what it receives, over an ordinary
/// [`Transport`].
pub struct SealedTransport<'a, T: Transport> {
    inner: &'a T,
    keys: SessionKeys,
    /// Next sequence number to seal under, in the single outgoing direction.
    send_seq: Cell<u64>,
    /// Sequence number the next incoming frame must have been sealed under.
    recv_seq: Cell<u64>,
    /// The first frame that would not open, if any. The number is safe to
    /// render; the frame is not, and is not kept.
    corrupt_at: Cell<Option<u64>>,
}

impl<'a, T: Transport> SealedTransport<'a, T> {
    /// Wraps `inner` with the channel the handshake just confirmed over it.
    ///
    /// See the module docs: this must be built right after
    /// [`crate::run_handshake`] returns, on the same transport, because the
    /// two agree on the frame numbering only by construction.
    pub fn new(inner: &'a T, keys: SessionKeys) -> SealedTransport<'a, T> {
        SealedTransport {
            inner,
            keys,
            send_seq: Cell::new(FIRST_SEALED_SEQ),
            recv_seq: Cell::new(FIRST_SEALED_SEQ),
            corrupt_at: Cell::new(None),
        }
    }

    /// Whether a frame arrived that did not authenticate under the session
    /// key — tampered with, reordered, reflected, or lifted from another
    /// attempt or another Sounding.
    pub fn saw_a_corrupt_frame(&self) -> bool {
        self.corrupt_at.get().is_some()
    }

    /// Re-buckets an engine failure that was really a frame that would not
    /// open.
    ///
    /// Call it on whatever [`crate::run_sounding`] failed with: polytune wraps
    /// our receive error into its own channel error, which arrives here as a
    /// retryable [`CoreError::Transport`], and this is what turns it back into
    /// the deviation it is. Anything else is passed through untouched — a
    /// `PARTIAL`, an internal bug or a deviation polytune detected itself is
    /// already correctly bucketed.
    pub fn attribute(&self, e: CoreError) -> CoreError {
        match (self.corrupt_at.get(), &e) {
            (Some(seq), CoreError::Transport { .. }) => CoreError::counterparty_deviation(format!(
                "frame {seq} did not authenticate under the session key"
            )),
            _ => e,
        }
    }
}

/// How a sealed transport failed: either the pipe underneath it did, or a
/// frame did not open.
///
/// Carries no frame bytes, no key material and no Bound — only the underlying
/// failure's own rendering and a sequence number.
pub enum SealedError<E> {
    /// The transport underneath failed. Rendered exactly as it renders itself.
    Inner(E),
    /// The frame at `seq` did not authenticate under the session key.
    Corrupt { seq: u64 },
}

impl<E: fmt::Display> fmt::Display for SealedError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SealedError::Inner(e) => e.fmt(f),
            SealedError::Corrupt { seq } => {
                write!(f, "frame {seq} did not authenticate under the session key")
            }
        }
    }
}

/// Deliberately the same text as [`fmt::Display`], and deliberately keyed on
/// the inner error's `Display` rather than its `Debug`: a careless `{:?}` on a
/// frame-path failure must not be able to reach for anything a transport chose
/// not to render.
impl<E: fmt::Display> fmt::Debug for SealedError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl<T: Transport> Transport for SealedTransport<'_, T> {
    type Error = SealedError<T::Error>;

    async fn send(&self, to: Party, frame: Vec<u8>) -> Result<(), Self::Error> {
        let seq = self.send_seq.get();
        self.send_seq.set(seq + 1);
        self.inner
            .send(to, self.keys.seal(seq, &frame))
            .await
            .map_err(SealedError::Inner)
    }

    async fn recv(&self, from: Party) -> Result<Vec<u8>, Self::Error> {
        let seq = self.recv_seq.get();
        self.recv_seq.set(seq + 1);
        let sealed = self.inner.recv(from).await.map_err(SealedError::Inner)?;
        self.keys.open(seq, &sealed).map_err(|_| {
            // Remembered rather than returned, because polytune stringifies
            // this error before the caller can match on it (module docs).
            self.corrupt_at.set(Some(seq));
            SealedError::Corrupt { seq }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sounding_protocol_core::{Code, Handshake};

    /// Two confirmed halves of one channel, without a transport in sight.
    fn session_keys(attempt: u32) -> (SessionKeys, SessionKeys) {
        let code = Code::new("anchor bagel cactus dagger").expect("a non-empty code");
        let (i, msg_i) =
            Handshake::start(Party::Initiator, "snd_1", attempt, &code).expect("start");
        let (r, msg_r) =
            Handshake::start(Party::Respondent, "snd_1", attempt, &code).expect("start");
        let (i, tag_i) = i.confirm(&msg_r).expect("a well-formed peer message");
        let (r, tag_r) = r.confirm(&msg_i).expect("a well-formed peer message");
        (
            i.finish(&tag_r).expect("matching codes confirm"),
            r.finish(&tag_i).expect("matching codes confirm"),
        )
    }

    /// A transport that carries nothing: enough to own a wrapper and ask it
    /// how it classifies things.
    struct Nowhere;

    impl Transport for Nowhere {
        type Error = String;

        async fn send(&self, _to: Party, _frame: Vec<u8>) -> Result<(), String> {
            Ok(())
        }

        async fn recv(&self, _from: Party) -> Result<Vec<u8>, String> {
            Err("nothing ever arrives here".to_string())
        }
    }

    #[test]
    fn sealing_starts_where_the_handshake_stopped() {
        let (keys, _) = session_keys(1);
        let sealed = SealedTransport::new(&Nowhere, keys);
        assert_eq!(sealed.send_seq.get(), FIRST_SEALED_SEQ);
        assert_eq!(sealed.recv_seq.get(), FIRST_SEALED_SEQ);
        assert_eq!(FIRST_SEALED_SEQ, 2, "the handshake spends frames 0 and 1");
    }

    #[test]
    fn a_healthy_channel_changes_nothing_about_a_failure() {
        let (keys, _) = session_keys(1);
        let sealed = SealedTransport::new(&Nowhere, keys);
        assert!(!sealed.saw_a_corrupt_frame());
        // A relay that died is still a relay that died.
        let died = CoreError::transport("the relay closed the connection");
        assert_eq!(sealed.attribute(died.clone()), died);
        // And an Outcome is not a failure to re-bucket at all.
        let partial = CoreError::partial_with_result(true);
        assert_eq!(sealed.attribute(partial.clone()), partial);
    }

    #[tokio::test]
    async fn an_unopenable_frame_is_never_downgraded_to_a_flake() {
        let (keys, _) = session_keys(1);
        let sealed = SealedTransport::new(&Nowhere, keys);
        sealed.corrupt_at.set(Some(7));

        // Everything polytune hands back from a failed receive arrives as a
        // transport failure; only the wrapper knows better.
        let attributed = sealed.attribute(CoreError::transport("during input: receive failed"));
        assert_eq!(attributed.kind(), "counterparty_deviation");
        assert!(!attributed.is_retryable());
        assert!(attributed.to_string().contains("frame 7"));
        // A `PARTIAL` reached after a corrupt frame is still a `PARTIAL`: the
        // Outcome is the relay's to declare, not ours to overwrite.
        let partial = CoreError::partial_without_result();
        assert_eq!(sealed.attribute(partial.clone()), partial);
    }

    #[test]
    fn a_sealed_failure_renders_without_bytes_or_keys() {
        let inner: SealedError<String> = SealedError::Inner("the socket closed".to_string());
        assert_eq!(inner.to_string(), "the socket closed");
        let corrupt: SealedError<String> = SealedError::Corrupt { seq: 9 };
        assert_eq!(
            corrupt.to_string(),
            "frame 9 did not authenticate under the session key"
        );
    }
}
