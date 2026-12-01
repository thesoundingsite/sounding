//! The circuit check: the first sealed frame of every attempt.
//!
//! Each client compiles its own circuit, and polytune has no notion of the
//! two sides disagreeing about it — two different circuits do not fail, they
//! wait for frames the other side never sends, and the Sounding hangs
//! (`docs/protocol.md` §6). So before the engine starts, each side
//! sends a hash of the circuit it compiled, sealed like every frame after the
//! handshake, and compares it with the one it receives. A mismatch ends the
//! attempt with an error of its own: it is neither a wrong code nor the
//! counterparty cheating, and it never counts toward the code lockout.
//!
//! ```text
//! seq 0   PAKE_SEQ            SPAKE2 message
//! seq 1   PAKE_CONFIRM_SEQ    key-confirmation tag
//! seq 2   CIRCUIT_CHECK_SEQ   circuit check, sealed (this module)
//! seq 3+  FIRST_ENGINE_SEQ    engine frames, sealed
//! ```
//!
//! Sealed, so the relay can neither read nor forge it; hashed, so it says
//! which circuit without carrying it. What is hashed is the engine's own
//! serialization of the compiled gate list (`crates/core`), not the source, so
//! two builds whose compilers emit different gates also disagree here.

use sha2::{Digest, Sha256};

use crate::pake::FIRST_SEALED_SEQ;

/// The circuit check is the first sealed frame of an attempt.
pub const CIRCUIT_CHECK_SEQ: u64 = FIRST_SEALED_SEQ;

/// Engine traffic starts on the frame after the circuit check.
pub const FIRST_ENGINE_SEQ: u64 = CIRCUIT_CHECK_SEQ + 1;

/// Length of the circuit-check frame's plaintext.
pub const CIRCUIT_CHECK_BYTES: usize = 32;

/// Domain-separates this hash from every other SHA-256 in the protocol.
const CIRCUIT_CHECK_DOMAIN: &[u8] = b"sounding/circuit-check/v1";

/// The circuit-check frame for a compiled circuit: `SHA-256(domain ‖
/// compiled)`. Two sides agree exactly when their frames are equal.
pub fn circuit_check_frame(compiled_circuit: &[u8]) -> [u8; CIRCUIT_CHECK_BYTES] {
    let mut hasher = Sha256::new();
    hasher.update(CIRCUIT_CHECK_DOMAIN);
    hasher.update(compiled_circuit);
    hasher.finalize().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_frame_slots_follow_the_handshake() {
        assert_eq!(CIRCUIT_CHECK_SEQ, 2, "the first sealed frame");
        assert_eq!(
            FIRST_ENGINE_SEQ, 3,
            "polytune traffic starts after the check"
        );
    }

    #[test]
    fn the_check_frame_is_a_frozen_vector() {
        // Computed independently: printf 'sounding/circuit-check/v1example circuit' | sha256sum
        let frame = circuit_check_frame(b"example circuit");
        let hex: String = frame.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(
            hex,
            "1445b21b2fac6a9b41d2cbdd0f1c6d8721de5f7769d1d75f4ec337eb66452d73"
        );
    }

    #[test]
    fn different_circuits_give_different_frames() {
        assert_ne!(circuit_check_frame(b"one"), circuit_check_frame(b"two"));
        assert_eq!(circuit_check_frame(b"one"), circuit_check_frame(b"one"));
    }
}
