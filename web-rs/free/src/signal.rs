//! The signaler seam: a room that carries opaque byte messages between the two
//! browsers sharing a link, once each, in whatever order they arrive. Pairing
//! (the exchange, the sealing) is written against it; one DERP server
//! implements it ([`crate::derp::DerpRoom`]).

/// Why the room cannot carry anything any more.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignalError {
    /// The server's socket closed, or there was no server to open.
    Unreachable,
}

impl std::fmt::Display for SignalError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SignalError::Unreachable => "no DERP server could be reached".fmt(f),
        }
    }
}

/// A room on one topic.
#[allow(async_fn_in_trait)]
pub trait Signaler {
    /// Publishes one message to the room. Best effort: a room that will
    /// not carry it says so on the next [`next`](Self::next).
    fn publish(&self, message: Vec<u8>);

    /// The next message the other side published, once each.
    async fn next(&self) -> Result<Vec<u8>, SignalError>;

    /// Leaves the room. Idempotent.
    fn close(&self);
}

/// What a room and the pairing need from their surroundings: randomness
/// (the joiner's throwaway DERP key, the login's nonce, the sealing
/// nonces). The page supplies `crypto.getRandomValues`; a test supplies a
/// fixed sequence.
pub trait SignalEnv {
    fn fill(&self, bytes: &mut [u8]);
}

/// A borrowed environment is one too: pairing lends the room the one it
/// seals with.
impl<T: SignalEnv> SignalEnv for &T {
    fn fill(&self, bytes: &mut [u8]) {
        (**self).fill(bytes)
    }
}
