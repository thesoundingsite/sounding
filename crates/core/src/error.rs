//! Error buckets. Six variants, and the split between the first two drives
//! product behaviour: a [`CoreError::Transport`] failure may be retried, a
//! [`CoreError::CounterpartyDeviation`] never is.
//!
//! **No error text may ever contain a Bound.** Every `detail` string here comes
//! from polytune (phases, instruction indices, register numbers, byte counts) or
//! is a fixed literal of ours. The one place where a source error could carry an
//! input value — `garble_lang`'s `EvalError::InvalidLiteralType`, which boxes the
//! rejected `Literal` — is deliberately discarded rather than formatted.

use std::fmt;

use polytune::{
    MpcError,
    channel::{Error as ChannelError, ErrorKind},
};

/// Everything `crates/core` can fail with. Nothing from polytune's API escapes
/// through this type — the `detail` strings are already rendered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoreError {
    /// The transport or the peer's liveness failed: socket died, relay dropped
    /// us, a frame never arrived, a frame was unreadable. Retryable — this is
    /// the path to `ABANDONED` + retry in the product's Outcome semantics.
    Transport { detail: String },
    /// A cryptographic check failed: the counterparty deviated from the
    /// protocol. WRK17b's whole point is that we detect this. Surface it
    /// honestly; **never** retry it silently.
    CounterpartyDeviation { detail: String },
    /// Key confirmation failed: the two sides used different codes
    /// (`docs/protocol.md` §6). Either a typo, or somebody in the middle
    /// guessing at the code.
    ///
    /// Its own bucket, not a `CounterpartyDeviation`, because the product does
    /// something completely different with it: this is the one failure a human
    /// can fix, by re-typing. The client-side lockout counts it, and also any
    /// other ending after this side's tag went out (the run layer's rule).
    /// It also carries **no detail** — there is nothing to say that would not
    /// be about the code, and the code never reaches an error string.
    ///
    /// Not retryable by the client on its own: what is owed is a human, not a
    /// reconnect.
    CodeMismatch,
    /// The two sides compiled different circuits: their circuit checks
    /// (`sounding_protocol_core::circuit_check`, the first sealed frame)
    /// disagree. In practice one side runs an older or newer build. Caught
    /// before any engine frame, so nothing about either Bound has left.
    ///
    /// Its own bucket because the product says something different: neither
    /// side cheated and nobody mistyped the code, so this is not a
    /// `CounterpartyDeviation` and the code lockout must not count it.
    /// What a human can do is reload. Not retryable by the client: the same
    /// two builds would disagree again.
    CircuitMismatch,
    /// Our bug: the circuit doesn't have the shape we assert, the output wasn't
    /// a boolean, polytune was called with arguments it rejects. Not retryable
    /// and not the counterparty's fault.
    Internal { detail: String },
    /// The Sounding's Outcome is `PARTIAL`: the 2PC ran but only one side
    /// acked, so at most one party holds the bit (`docs/protocol.md` §7).
    ///
    /// Not an error in the "something broke" sense and **not retryable by the
    /// client**: `PARTIAL` is final. The other party may hold the bit, so a
    /// further comparison in this Sounding could show it one more yes/no.
    Partial {
        /// The bit, if this party got it before the peer vanished. `None` on
        /// the unacked side — the party told that the *other* side may have
        /// seen the result.
        deal_possible: Option<bool>,
    },
}

impl CoreError {
    pub fn transport(detail: impl fmt::Display) -> CoreError {
        CoreError::Transport {
            detail: detail.to_string(),
        }
    }

    pub fn counterparty_deviation(detail: impl fmt::Display) -> CoreError {
        CoreError::CounterpartyDeviation {
            detail: detail.to_string(),
        }
    }

    pub fn internal(detail: impl fmt::Display) -> CoreError {
        CoreError::Internal {
            detail: detail.to_string(),
        }
    }

    /// The `PARTIAL` Outcome, from the side that holds the result bit.
    pub fn partial_with_result(deal_possible: bool) -> CoreError {
        CoreError::Partial {
            deal_possible: Some(deal_possible),
        }
    }

    /// The `PARTIAL` Outcome, from the side that does not hold the bit.
    pub fn partial_without_result() -> CoreError {
        CoreError::Partial {
            deal_possible: None,
        }
    }

    /// Whether re-running the Sounding could plausibly succeed. Only transport
    /// failures qualify; a detected deviation must be shown to the user, and a
    /// `PARTIAL` is a final Outcome, never retried.
    pub fn is_retryable(&self) -> bool {
        matches!(self, CoreError::Transport { .. })
    }

    /// Stable machine-readable bucket name, for the JS boundary and for metrics.
    pub fn kind(&self) -> &'static str {
        match self {
            CoreError::Transport { .. } => "transport",
            CoreError::CounterpartyDeviation { .. } => "counterparty_deviation",
            CoreError::CodeMismatch => "code_mismatch",
            CoreError::CircuitMismatch => "circuit_mismatch",
            CoreError::Internal { .. } => "internal",
            CoreError::Partial { .. } => "partial",
        }
    }

    /// Maps a polytune failure into our buckets.
    pub(crate) fn from_polytune(e: polytune::Error) -> CoreError {
        use polytune::Error as E;
        match e {
            E::ChannelError(e) => CoreError::from_channel_error(e),
            // The peer sent a frame with no bytes in it. Liveness, not cheating.
            E::EmptyMsg => CoreError::transport("the peer sent an empty message"),
            E::MpcError(e) => CoreError::from_mpc_error(e),
            E::PreprocessingError(e) => classify_preprocessing(&format!("{e:?}")),
            E::GarblingError(e) => classify_opaque(
                &format!("{e:?}"),
                GARBLING_TRANSPORT_PREFIXES,
                GARBLING_INTERNAL_PREFIXES,
                "garbling",
            ),
            // Everything below is a misuse of the API by us: a bad circuit, a
            // bad party index, a bad output-party list, a tmp-file path we never
            // pass. If any of these fire, we shipped a bug.
            other => CoreError::internal(other),
        }
    }

    fn from_channel_error(e: ChannelError) -> CoreError {
        // Our own transport errors arrive here re-rendered by polytune into
        // `SendError`/`RecvError` strings: liveness, retryable. A frame that
        // does not decode, or decodes to the wrong length, has already passed
        // the channel's AEAD (`crate::sealed`), so only the counterparty
        // holding the code can have written it: a deviation, as an
        // unopenable frame is. polytune also reports a message it could not
        // serialize as `SerdeError`, on a phase it names "sending …": ours.
        let ChannelError { phase, reason } = e;
        match reason {
            ErrorKind::RecvError(detail) => {
                CoreError::transport(format!("during {phase}: receive failed: {detail}"))
            }
            ErrorKind::SendError(detail) => {
                CoreError::transport(format!("during {phase}: send failed: {detail}"))
            }
            ErrorKind::SerdeError(detail) if phase.starts_with("sending") => {
                CoreError::internal(format!("during {phase}: could not serialize: {detail}"))
            }
            ErrorKind::SerdeError(detail) => CoreError::CounterpartyDeviation {
                detail: format!("during {phase}: frame was not decodable: {detail}"),
            },
            ErrorKind::InvalidLength => CoreError::CounterpartyDeviation {
                detail: format!("during {phase}: frame had the wrong length"),
            },
        }
    }

    fn from_mpc_error(e: MpcError) -> CoreError {
        match e {
            // Failed cryptographic checks. These are exactly the detections
            // WRK17b's malicious security buys us: a MAC or an output label the
            // counterparty could only have produced by deviating.
            MpcError::InvalidInputMacForInst(_)
            | MpcError::InvalidOutputMac(_)
            | MpcError::InvalidOutputLabel(_)
            // A garbled row that does not decrypt fails the same kind of
            // check: an authentication tag only the garbler could have broken.
            | MpcError::InvalidGarbledRowForInst(_)
            // Two masks for one input instruction, or a mask for something
            // that is not the sender's input: with two parties, only the peer
            // can cause this.
            | MpcError::ConflictingInputMask(_)
            | MpcError::UnexpectedInputMask(_) => {
                CoreError::counterparty_deviation(format!("mpc: {e:?}"))
            }
            // Missing shares, missing gates, instructions without inputs: these
            // mean the message stream did not carry what the protocol requires.
            // A deviating peer can cause them, but so can a circuit or wiring
            // bug on our side — and wrongly telling a user that the other side
            // cheated is the worse mistake. Not retryable either way.
            _ => CoreError::internal(format!("mpc: {e:?}")),
        }
    }
}

/// `polytune::Error::PreprocessingError` and `::GarblingError` wrap types that
/// live in private modules (`crate::mpc::faand`, `crate::mpc::garble`), so their
/// variants cannot be matched from outside polytune. `Debug` is the only handle
/// the pinned API gives us — see the contract note in the crate docs.
fn classify_opaque(
    debug: &str,
    transport_prefixes: &[&str],
    internal_prefixes: &[&str],
    phase: &str,
) -> CoreError {
    let detail = format!("{phase}: {debug}");
    if transport_prefixes.iter().any(|p| debug.starts_with(p)) {
        CoreError::transport(detail)
    } else if internal_prefixes.iter().any(|p| debug.starts_with(p)) {
        CoreError::internal(detail)
    } else {
        // The remaining preprocessing/garbling failures are the WRK17b
        // integrity checks (wrong MACs, inconsistent broadcast, unopenable
        // commitments, KOS consistency, decryption of a garbled row).
        CoreError::counterparty_deviation(detail)
    }
}

/// Classifies a preprocessing failure from its `Debug` rendering. A wrapped
/// channel failure goes through the same rules as an unwrapped one.
fn classify_preprocessing(debug: &str) -> CoreError {
    if let Some(e) = wrapped_channel_error(debug) {
        return CoreError::from_channel_error(e);
    }
    classify_opaque(
        debug,
        PREPROCESSING_TRANSPORT_PREFIXES,
        PREPROCESSING_INTERNAL_PREFIXES,
        "preprocessing",
    )
}

/// Recovers the `channel::Error` inside `faand::Error::ChannelErr(..)` from
/// its derived `Debug` rendering, `ChannelErr(Error { phase: "..", reason: .. })`.
/// The phase is one of polytune's own constants; the first `", reason: ` ends
/// it, so a detail string cannot move the split. Anything that does not parse
/// is left to the prefix rules, which call it transport.
fn wrapped_channel_error(debug: &str) -> Option<ChannelError> {
    let rest = debug.strip_prefix("ChannelErr(Error { phase: \"")?;
    let (phase, reason) = rest.split_once("\", reason: ")?;
    let reason = reason.strip_suffix(" })")?;
    let detail = |name: &str| {
        reason
            .strip_prefix(name)
            .and_then(|d| d.strip_prefix('('))
            .and_then(|d| d.strip_suffix(')'))
            .map(str::to_string)
    };
    let reason = if reason == "InvalidLength" {
        ErrorKind::InvalidLength
    } else if let Some(d) = detail("SerdeError") {
        ErrorKind::SerdeError(d)
    } else if let Some(d) = detail("RecvError") {
        ErrorKind::RecvError(d)
    } else {
        ErrorKind::SendError(detail("SendError")?)
    };
    Some(ChannelError {
        phase: phase.to_string(),
        reason,
    })
}

/// `faand::Error::ChannelErr` — a transport failure wrapped by preprocessing.
const PREPROCESSING_TRANSPORT_PREFIXES: &[&str] = &["ChannelErr", "EmptyMsg"];
/// `faand::Error` variants that indicate a bad call rather than a bad peer.
const PREPROCESSING_INTERNAL_PREFIXES: &[&str] =
    &["EmptyVector", "ConversionErr", "InvalidHashLength"];
/// Garbling has no transport-wrapping variant.
const GARBLING_TRANSPORT_PREFIXES: &[&str] = &[];
/// `garble::Error::Serde` / `::EncryptionFailed` happen on our own side.
const GARBLING_INTERNAL_PREFIXES: &[&str] = &["Serde", "EncryptionFailed"];

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CoreError::Transport { detail } => write!(f, "transport failure: {detail}"),
            CoreError::CounterpartyDeviation { detail } => {
                write!(f, "the counterparty deviated from the protocol: {detail}")
            }
            // Says only that they differed. Anything more specific would be
            // about the code, and the code never reaches a string that could
            // be logged.
            CoreError::CodeMismatch => write!(f, "the two sides used different codes"),
            CoreError::CircuitMismatch => {
                write!(f, "the two sides are running different circuits")
            }
            CoreError::Internal { detail } => write!(f, "internal error: {detail}"),
            // The bit is deliberately not rendered: this string reaches logs,
            // and what a Sounding said is nobody's business but the parties'.
            CoreError::Partial {
                deal_possible: Some(_),
            } => write!(
                f,
                "the Sounding ended PARTIAL: this party has the result, the counterparty never acked"
            ),
            CoreError::Partial {
                deal_possible: None,
            } => write!(
                f,
                "the Sounding ended PARTIAL: the counterparty may have the result, this party does not"
            ),
        }
    }
}

impl std::error::Error for CoreError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_mismatch_is_its_own_bucket_and_says_nothing_about_the_code() {
        assert_eq!(CoreError::CodeMismatch.kind(), "code_mismatch");
        assert!(!CoreError::CodeMismatch.is_retryable());
        // The shell must be able to tell this apart from a network flake
        // without parsing prose — that is what the distinct bucket is for.
        assert_ne!(
            CoreError::CodeMismatch.kind(),
            CoreError::transport("closed").kind()
        );
        assert_eq!(
            CoreError::CodeMismatch.to_string(),
            "the two sides used different codes"
        );
    }

    #[test]
    fn buckets_decide_retryability() {
        assert!(CoreError::transport("socket closed").is_retryable());
        assert!(!CoreError::counterparty_deviation("bad mac").is_retryable());
        assert!(!CoreError::CodeMismatch.is_retryable());
        assert!(!CoreError::internal("our bug").is_retryable());
        // A `PARTIAL` is a final Outcome, not a blip: the client must not run
        // another attempt after it.
        assert!(!CoreError::partial_with_result(true).is_retryable());
        assert!(!CoreError::partial_without_result().is_retryable());
    }

    #[test]
    fn partial_carries_the_bit_without_rendering_it() {
        let held = CoreError::partial_with_result(true);
        assert_eq!(held.kind(), "partial");
        assert_eq!(
            held,
            CoreError::Partial {
                deal_possible: Some(true)
            }
        );
        // Whichever way the bit went, the rendering is the same string.
        assert_eq!(
            held.to_string(),
            CoreError::partial_with_result(false).to_string()
        );
        assert!(!held.to_string().contains("true"));

        let unheld = CoreError::partial_without_result();
        assert_eq!(unheld.kind(), "partial");
        assert_ne!(held.to_string(), unheld.to_string());
    }

    #[test]
    fn a_channel_that_failed_is_transport() {
        for reason in [
            ErrorKind::RecvError("closed".into()),
            ErrorKind::SendError("closed".into()),
        ] {
            let mapped = CoreError::from_polytune(polytune::Error::ChannelError(ChannelError {
                phase: "input".into(),
                reason,
            }));
            assert!(mapped.is_retryable(), "{mapped} should be retryable");
            assert_eq!(mapped.kind(), "transport");
        }
    }

    /// Every frame polytune receives has already passed the channel's AEAD,
    /// so only the counterparty holding the code can have written one that
    /// does not decode or has the wrong length: a deviation, never a retry
    /// spent on it. A message we could not serialize is our own bug.
    #[test]
    fn an_undecodable_frame_accuses_the_counterparty() {
        for reason in [
            ErrorKind::SerdeError("truncated".into()),
            ErrorKind::InvalidLength,
        ] {
            let mapped = CoreError::from_polytune(polytune::Error::ChannelError(ChannelError {
                phase: "receiving input".into(),
                reason,
            }));
            assert_eq!(mapped.kind(), "counterparty_deviation", "{mapped}");
            assert!(!mapped.is_retryable());
        }
        let ours = CoreError::from_polytune(polytune::Error::ChannelError(ChannelError {
            phase: "sending input".into(),
            reason: ErrorKind::SerdeError("unserializable".into()),
        }));
        assert_eq!(ours.kind(), "internal", "{ours}");
    }

    #[test]
    fn mac_and_label_failures_accuse_the_counterparty() {
        for e in [
            MpcError::InvalidInputMacForInst(3),
            MpcError::ConflictingInputMask(3),
            MpcError::UnexpectedInputMask(3),
            MpcError::InvalidGarbledRowForInst(3),
        ] {
            let mapped = CoreError::from_polytune(polytune::Error::MpcError(e));
            assert_eq!(mapped.kind(), "counterparty_deviation");
            assert!(!mapped.is_retryable());
        }
    }

    #[test]
    fn unexplained_mpc_failures_are_ours_not_theirs() {
        let mapped =
            CoreError::from_polytune(polytune::Error::MpcError(MpcError::MissingGarbledGate(7)));
        assert_eq!(mapped.kind(), "internal");
    }

    #[test]
    fn api_misuse_is_internal() {
        let mapped = CoreError::from_polytune(polytune::Error::PartyDoesNotExist);
        assert_eq!(mapped.kind(), "internal");
        let mapped = CoreError::from_polytune(polytune::Error::WrongInputSize {
            expected: 64,
            actual: 32,
        });
        assert_eq!(mapped.kind(), "internal");
    }

    // The two classifiers below work on `Debug` renderings because polytune's
    // preprocessing and garbling error types are not nameable outside that
    // crate. These cases are the exact strings its `#[derive(Debug)]` produces.
    #[test]
    fn preprocessing_channel_failures_stay_transport() {
        let debug = "ChannelErr(Error { phase: \"aBit\", reason: RecvError(\"closed\") })";
        let mapped = classify_opaque(
            debug,
            PREPROCESSING_TRANSPORT_PREFIXES,
            PREPROCESSING_INTERNAL_PREFIXES,
            "preprocessing",
        );
        assert_eq!(mapped.kind(), "transport");
    }

    // Inside preprocessing every channel failure arrives wrapped as
    // `faand::Error::ChannelErr(channel::Error)`. A frame that did not decode,
    // or decoded to the wrong length, passed our AEAD and so came from the
    // counterparty: the same deviation as outside preprocessing. These build
    // the string from the real `channel::Error` Debug rendering.
    fn wrapped(phase: &str, reason: ErrorKind) -> String {
        let inner = ChannelError {
            phase: phase.to_string(),
            reason,
        };
        format!("ChannelErr({inner:?})")
    }

    #[test]
    fn a_malformed_frame_in_preprocessing_accuses_the_counterparty() {
        let mapped =
            classify_preprocessing(&wrapped("receiving fashare ver", ErrorKind::InvalidLength));
        assert_eq!(mapped.kind(), "counterparty_deviation");
        let mapped = classify_preprocessing(&wrapped(
            "receiving aBit",
            ErrorKind::SerdeError("Io(UnexpectedEof)".to_string()),
        ));
        assert_eq!(mapped.kind(), "counterparty_deviation");
    }

    #[test]
    fn wrapped_channel_failures_keep_their_other_buckets() {
        let mapped = classify_preprocessing(&wrapped(
            "sending aBit",
            ErrorKind::SerdeError("bad".to_string()),
        ));
        assert_eq!(mapped.kind(), "internal");
        // A detail that imitates the rendering must not change the bucket.
        let mapped = classify_preprocessing(&wrapped(
            "aBit",
            ErrorKind::RecvError("closed\", reason: InvalidLength".to_string()),
        ));
        assert_eq!(mapped.kind(), "transport");
        let mapped =
            classify_preprocessing(&wrapped("aBit", ErrorKind::SendError("x".to_string())));
        assert_eq!(mapped.kind(), "transport");
    }

    #[test]
    fn preprocessing_integrity_checks_accuse_the_counterparty() {
        for debug in [
            "ABitWrongMAC",
            "AShareWrongMAC",
            "AANDWrongMAC",
            "BeaverWrongMAC",
            "KOSConsistencyCheckFailed",
            "LaANDXorNotZero",
            "CommitmentCouldNotBeOpened",
            "InconsistentBroadcast",
        ] {
            let mapped = classify_opaque(
                debug,
                PREPROCESSING_TRANSPORT_PREFIXES,
                PREPROCESSING_INTERNAL_PREFIXES,
                "preprocessing",
            );
            assert_eq!(mapped.kind(), "counterparty_deviation", "{debug}");
        }
    }

    // polytune raises `InvalidBitValue` in one place only: fashare step 3c,
    // when a peer's decommitted bit byte is neither 0 nor 1. The byte comes
    // from the counterparty, so it is a deviation, not our bug.
    #[test]
    fn a_peers_invalid_bit_value_accuses_the_counterparty() {
        let mapped = classify_opaque(
            "InvalidBitValue",
            PREPROCESSING_TRANSPORT_PREFIXES,
            PREPROCESSING_INTERNAL_PREFIXES,
            "preprocessing",
        );
        assert_eq!(mapped.kind(), "counterparty_deviation");
    }

    #[test]
    fn garbling_decryption_failure_accuses_the_counterparty() {
        let mapped = classify_opaque(
            "DecryptionFailed",
            GARBLING_TRANSPORT_PREFIXES,
            GARBLING_INTERNAL_PREFIXES,
            "garbling",
        );
        assert_eq!(mapped.kind(), "counterparty_deviation");
        let mapped = classify_opaque(
            "Serde(\"bad\")",
            GARBLING_TRANSPORT_PREFIXES,
            GARBLING_INTERNAL_PREFIXES,
            "garbling",
        );
        assert_eq!(mapped.kind(), "internal");
    }
}
