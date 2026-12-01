//! Any frame transport, with the attempt's `TranscriptHasher` wrapped
//! around it — the native `Recorded`'s twin. One copy of this
//! bookkeeping serves whichever pipe the attempt chose: it is the layer
//! that sees every frame in both directions — the handshake's two
//! included, since the same wrapper spans confirm and run — and both
//! parties' hashers agree because the hash is per direction, not per
//! interleaving.
//!
//! Its sequence numbers are its own count of the frames it has seen,
//! which is what the transcript is defined over. They track the envelope
//! numbering underneath exactly, because a transport that reordered or
//! dropped a frame fails the receive rather than delivering it.

use std::cell::{Cell, RefCell};

use sounding_core::Transport;
use sounding_protocol_core::{Party, TranscriptHash, TranscriptHasher};

/// The recording wrapper. `party` is whose sends it records — this
/// client's own index, from `Welcome`.
pub struct Recorded<T: Transport> {
    inner: T,
    party: Party,
    send_seq: Cell<u64>,
    recv_seq: Cell<u64>,
    transcript: RefCell<TranscriptHasher>,
}

impl<T: Transport> Recorded<T> {
    pub fn new(inner: T, party: Party) -> Recorded<T> {
        Recorded {
            inner,
            party,
            send_seq: Cell::new(0),
            recv_seq: Cell::new(0),
            transcript: RefCell::new(TranscriptHasher::new()),
        }
    }

    /// The transcript over everything this wrapper carried, pinned to one
    /// attempt of one Sounding — what the result ack MACs and the
    /// SAS is derived from.
    pub fn transcript_hash(&self, sounding_id: &str, attempt: u32) -> TranscriptHash {
        self.transcript.borrow().finish(sounding_id, attempt)
    }

    /// How many frames this side has handed to the pipe, counting one whose
    /// send then failed: whether it reached the far end is unknowable here,
    /// so a caller asking "could the peer have it?" must assume it did.
    pub fn sent(&self) -> u64 {
        self.send_seq.get()
    }
}

impl<T: Transport> Transport for Recorded<T> {
    type Error = T::Error;

    async fn send(&self, to: Party, frame: Vec<u8>) -> Result<(), T::Error> {
        let seq = self.send_seq.get();
        self.send_seq.set(seq + 1);
        self.transcript.borrow_mut().record(self.party, seq, &frame);
        self.inner.send(to, frame).await
    }

    async fn recv(&self, from: Party) -> Result<Vec<u8>, T::Error> {
        let frame = self.inner.recv(from).await?;
        let seq = self.recv_seq.get();
        self.recv_seq.set(seq + 1);
        self.transcript.borrow_mut().record(from, seq, &frame);
        Ok(frame)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_pair::pair;

    /// The transcript agreement property: after an exchange, the two parties'
    /// transcripts are identical — each recorded its own sends and the
    /// peer's frames under the same per-direction numbering.
    #[tokio::test]
    async fn both_parties_transcripts_agree() {
        let (a, b) = pair();
        let a = Recorded::new(a, Party::Initiator);
        let b = Recorded::new(b, Party::Respondent);

        a.send(Party::Respondent, vec![1]).await.unwrap();
        b.send(Party::Initiator, vec![2]).await.unwrap();
        a.send(Party::Respondent, vec![3]).await.unwrap();
        assert_eq!(b.recv(Party::Initiator).await.unwrap(), vec![1]);
        assert_eq!(a.recv(Party::Respondent).await.unwrap(), vec![2]);
        assert_eq!(b.recv(Party::Initiator).await.unwrap(), vec![3]);

        assert_eq!(a.transcript_hash("snd_1", 1), b.transcript_hash("snd_1", 1));
    }

    /// The hash is over content, sounding and attempt: change any one and
    /// the transcripts no longer match.
    #[tokio::test]
    async fn the_hash_pins_content_sounding_and_attempt() {
        let (a, b) = pair();
        let a = Recorded::new(a, Party::Initiator);
        let b = Recorded::new(b, Party::Respondent);

        a.send(Party::Respondent, vec![1]).await.unwrap();
        b.recv(Party::Initiator).await.unwrap();

        let agreed = a.transcript_hash("snd_1", 1);
        assert_eq!(agreed, b.transcript_hash("snd_1", 1));
        assert_ne!(agreed, a.transcript_hash("snd_2", 1), "another Sounding");
        assert_ne!(agreed, a.transcript_hash("snd_1", 2), "another attempt");

        b.send(Party::Initiator, vec![9]).await.unwrap();
        a.recv(Party::Respondent).await.unwrap();
        assert_ne!(agreed, a.transcript_hash("snd_1", 1), "another frame");
    }
}
