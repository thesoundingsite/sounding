//! The PAKE handshake, run over the ordinary [`Transport`] before the engine.
//!
//! Each client's first two frames of an attempt are its SPAKE2 message and its
//! key confirmation, which puts them at [`PAKE_SEQ`] and [`PAKE_CONFIRM_SEQ`]
//! and leaves `seq` 2 onwards to polytune (`docs/protocol.md` §6). Because
//! they travel through the same [`Transport`] as everything else, they are
//! numbered and hashed by the same bookkeeping — they are part of the
//! transcript, with no special case anywhere.
//!
//! The protocol work itself is [`sounding_protocol_core::pake`]; this module is the
//! two sends and two receives that carry it.

use sounding_protocol_core::{
    Code, Handshake, HandshakeError, PAKE_CONFIRM_SEQ, PAKE_SEQ, Party, SessionKeys,
};

use crate::{
    error::CoreError,
    trace::{TraceDir, TraceEvent, TraceObserver},
    transport::Transport,
};

/// What the display observer is told these frames' phase is.
///
/// Not one of polytune's labels — no engine has started yet — and deliberately
/// spelled as the product spells it, because it is what the trace panel prints
/// above the first two rows of a run.
pub const HANDSHAKE_PHASE: &str = "handshake";

/// Runs the handshake for one attempt and returns the confirmed channel.
///
/// **Call this before the engine and on a fresh transport**: the two frames
/// must be the ones at [`PAKE_SEQ`] and [`PAKE_CONFIRM_SEQ`], and a retry gets
/// fresh ephemerals because the engine, the hasher and the sequence counters
/// are all discarded with the failed attempt.
///
/// A [`CoreError::CodeMismatch`] here means the two sides used different codes
/// — a typo, or somebody in the middle. It happens before any engine frame
/// exists, so a client that sees it has revealed nothing.
///
/// Not an `async fn`, for the reason [`crate::run_sounding`] is not one.
pub fn run_handshake(
    party: Party,
    sounding_id: &str,
    attempt: u32,
    code: &Code,
    transport: &impl Transport,
) -> impl Future<Output = Result<SessionKeys, CoreError>> {
    run_handshake_traced(party, sounding_id, attempt, code, transport, None)
}

/// [`run_handshake`], with a local human watching the two frames go by.
///
/// These are the frames before [`sounding_protocol_core::FIRST_SEALED_SEQ`], and
/// they travel unsealed by construction — they *are* the key exchange — so
/// what the observer is shown of them is what the relay carried. They are
/// labelled [`HANDSHAKE_PHASE`] rather than with one of polytune's phases.
///
/// The code never reaches the observer: what crosses here is a SPAKE2 message
/// and a confirmation tag, and the observer is handed frames, not arguments.
pub async fn run_handshake_traced(
    party: Party,
    sounding_id: &str,
    attempt: u32,
    code: &Code,
    transport: &impl Transport,
    trace: Option<&dyn TraceObserver>,
) -> Result<SessionKeys, CoreError> {
    debug_assert_eq!(
        PAKE_SEQ, 0,
        "the PAKE message is the transport's first frame"
    );
    debug_assert_eq!(PAKE_CONFIRM_SEQ, 1);

    let (handshake, message) = Handshake::start(party, sounding_id, attempt, code).map_err(from)?;
    send(transport, party, message, HANDSHAKE_PHASE, trace).await?;
    let peer_message = recv(transport, party, HANDSHAKE_PHASE, trace).await?;

    let (confirming, tag) = handshake.confirm(&peer_message).map_err(from)?;
    send(transport, party, tag, HANDSHAKE_PHASE, trace).await?;
    let peer_tag = recv(transport, party, HANDSHAKE_PHASE, trace).await?;

    confirming.finish(&peer_tag).map_err(from)
}

/// One frame to the peer, described to the observer once it has gone and
/// labelled `phase`. For the frames that go before polytune's own channel
/// takes over: the handshake's, and the engine's circuit check.
pub(crate) async fn send(
    transport: &impl Transport,
    party: Party,
    frame: Vec<u8>,
    phase: &str,
    trace: Option<&dyn TraceObserver>,
) -> Result<(), CoreError> {
    let described = trace.map(|_| TraceEvent::of(TraceDir::Send, phase, &frame));
    transport
        .send(party.peer(), frame)
        .await
        .map_err(CoreError::transport)?;
    if let (Some(observer), Some(event)) = (trace, described) {
        observer.on_frame(event);
    }
    Ok(())
}

/// One frame from the peer, described to the observer once it has arrived and
/// labelled `phase`.
pub(crate) async fn recv(
    transport: &impl Transport,
    party: Party,
    phase: &str,
    trace: Option<&dyn TraceObserver>,
) -> Result<Vec<u8>, CoreError> {
    let frame = transport
        .recv(party.peer())
        .await
        .map_err(CoreError::transport)?;
    if let Some(observer) = trace {
        observer.on_frame(TraceEvent::of(TraceDir::Recv, phase, &frame));
    }
    Ok(frame)
}

/// Handshake failures in this crate's buckets. Only a failed key confirmation
/// accuses the code; everything else is reported as the transport failing.
/// Whether the lockout counts it is the run layer's call, made on whether
/// this side's tag had gone out (`sounding_protocol_core::pake`).
fn from(e: HandshakeError) -> CoreError {
    match e {
        HandshakeError::CodeMismatch => CoreError::CodeMismatch,
        HandshakeError::MalformedHandshake | HandshakeError::FrameCorrupt => {
            CoreError::transport(e)
        }
        HandshakeError::Rng => CoreError::internal(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_failed_confirmation_accuses_the_code() {
        assert_eq!(from(HandshakeError::CodeMismatch), CoreError::CodeMismatch);
        assert_eq!(from(HandshakeError::MalformedHandshake).kind(), "transport");
        assert_eq!(from(HandshakeError::FrameCorrupt).kind(), "transport");
        assert_eq!(from(HandshakeError::Rng).kind(), "internal");
    }

    #[test]
    fn a_code_mismatch_is_never_retried_silently() {
        // Retrying spends a metered attempt on a Sounding whose codes did not
        // match. What is owed is a human re-typing the code.
        assert!(!CoreError::CodeMismatch.is_retryable());
    }
}
