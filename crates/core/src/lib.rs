//! The Sounding 2PC engine.
//!
//! This is the only crate in the workspace that links against polytune, and
//! nothing from polytune's API is re-exported: churn in an alpha dependency
//! stops here (`docs/design-decisions.md`, risks). Callers see [`run_sounding`], the
//! [`Transport`] seam, and [`CoreError`].
//!
//! # Layout
//!
//! - [`engine`] — compiles the pinned circuit the Sounding's roles call for
//!   ([`DEFAULT_CIRCUIT`]'s ceiling-first or floor-first source under
//!   `circuits/`) and runs one party.
//! - [`handshake`] — the pre-2PC PAKE over the parties' shared code.
//! - [`sealed`] — the AEAD wrapper that seals every frame after it, so the
//!   engine and polytune never learn the channel is protected.
//! - [`trace`] — the optional display observer over the plaintext frames, for
//!   the shell's "behind the curtain" panel. One-way, bounded, and off unless
//!   a caller asks for it.
//! - [`transport`] — our async byte-pipe trait; polytune's `Channel` is
//!   implemented over it internally.
//!
//! The clients live above this crate: the browser runs it as plain Rust inside
//! the web-rs app's wasm module (`web-rs/session`), and the headless client
//! that speaks the `relayd` wire protocol — for the e2e suites and the house —
//! is `sounding_client::native_client`. There is no I/O in here.
//!
//! # Building
//!
//! Native (tests) — needs a C compiler on `PATH`:
//!
//! ```sh
//! nix-shell -p gcc --run 'cargo test -p sounding-core'
//! ```
//!
//! For wasm32 `RUSTFLAGS` is mandatory; without it `getrandom` fails to build
//! (`RUSTFLAGS='--cfg getrandom_backend="wasm_js"'`, the line nix/ci.sh's
//! wasm checks and nix/join-dist.nix carry).
//!
//! # Handling of the Bound, and of the code
//!
//! A Bound enters at an API boundary and is turned into circuit input bits
//! immediately. It is never logged, stored, or formatted into an error string —
//! including in this crate's tests, which identify sweep cases by index.
//!
//! **The code is under the same rule** (`docs/privacy.md` §1): it may exist
//! in the argument path of [`run_handshake`] and in the key schedule, and
//! nowhere else. [`sounding_protocol_core::Code`] redacts itself
//! in `Debug` so that survives a careless format string, and
//! [`CoreError::CodeMismatch`] deliberately carries no detail.
//!
//! # Contract notes for the integrator
//!
//! polytune's `PreprocessingError` and `GarblingError` payloads live in private
//! modules at the pinned tag, so their variants cannot be matched from outside
//! polytune. [`CoreError`]'s classifier falls back to their `Debug` rendering.
//! If those types are ever made public upstream, replace the string prefixes in
//! `error.rs` with real matches.

pub mod engine;
pub mod error;
pub mod handshake;
pub mod release;
pub mod sealed;
pub mod trace;
pub mod transport;

pub use engine::{
    CIRCUIT_CHECK_PHASE, CIRCUIT_SOURCE_CEILING_FIRST, CIRCUIT_SOURCE_FLOOR_FIRST,
    ComparisonCircuit, DEFAULT_CIRCUIT, circuit_variant, run_sounding, run_sounding_guarded,
    run_sounding_traced, run_sounding_with,
};
pub use error::CoreError;
pub use handshake::{HANDSHAKE_PHASE, run_handshake, run_handshake_traced};
pub use release::ReleaseGuard;
pub use sealed::{SealedError, SealedTransport};
pub use sounding_protocol_core::{
    CircuitVariant, Code, CodeError, MAX_BOUND, Party, Role, Sas, SessionKeys,
};
pub use trace::{TRACE_PREFIX_LIMIT, TraceDir, TraceEvent, TraceObserver};
pub use transport::{EVALUATOR_RELEASE_PHASE, OUTPUT_RELEASE_PHASE, ReleaseObserver, Transport};

/// Smallest Bound the product accepts. Zero is rejected: a Sounding on a zero
/// Bound is not a negotiation (`docs/protocol.md` §5).
pub const MIN_BOUND: u64 = 1;

/// A Bound outside the product's `1..=10^9` domain was supplied.
///
/// Deliberately valueless: rendering it must never reveal the rejected Bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BoundOutOfRange;

impl std::fmt::Display for BoundOutOfRange {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "a Bound must be a whole number from {MIN_BOUND} to {MAX_BOUND}"
        )
    }
}

impl std::error::Error for BoundOutOfRange {}

/// Enforces the product's Bound domain at a user-facing boundary.
///
/// The circuit and [`run_sounding`] accept any Bound the circuit's width holds
/// ([`ComparisonCircuit::max_bound`]); this cap is a product rule, applied where a human's input arrives (the browser session layer,
/// `web-rs/session`). Callers that are not user-facing — the headless client,
/// the boundary sweep — deliberately bypass it.
pub fn validate_bound(bound: u64) -> Result<(), BoundOutOfRange> {
    if (MIN_BOUND..=MAX_BOUND).contains(&bound) {
        Ok(())
    } else {
        Err(BoundOutOfRange)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bound_domain_is_one_to_a_billion() {
        assert_eq!(validate_bound(0), Err(BoundOutOfRange));
        assert_eq!(validate_bound(1), Ok(()));
        assert_eq!(validate_bound(1_000_000_000), Ok(()));
        assert_eq!(validate_bound(1_000_000_001), Err(BoundOutOfRange));
        assert_eq!(validate_bound(u64::MAX), Err(BoundOutOfRange));
    }

    #[test]
    fn rejection_never_reveals_the_rejected_bound() {
        // The message may name the domain's own limits and nothing else.
        let rendered = BoundOutOfRange.to_string();
        assert_eq!(
            rendered,
            "a Bound must be a whole number from 1 to 1000000000"
        );
    }
}
