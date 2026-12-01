//! The cryptographic layer of the Sounding wire protocol, on its own.
//!
//! What lives here is what two parties must agree on to run one attempt
//! without either trusting the relay: the PAKE-authenticated channel and the
//! sealed frames under it ([`pake`]), the transcript both sides hash and the
//! result-ack MAC over it ([`transcript`]), the check words ([`sas`]), the
//! invite link's fragment ([`fragment`]), and the handful of types those are
//! spelled in — [`Party`], [`Role`], [`CircuitVariant`], the [`Envelope`] and
//! its redacting [`Opaque`] payload. The relay's own vocabulary — the state
//! machine, the REST and WebSocket messages, the metric names — sits above
//! this crate in `sounding-protocol`, which re-exports everything here so a
//! caller of either sees one namespace.
//!
//! The boundary is the audit's: this crate and the engine that links it are
//! what a skeptic needs to check "we cannot see your number", and neither
//! carries a schema derive, a server framework or a wire DTO to read past. The
//! `schemars` feature exists for the crate above, whose dropshot-facing types
//! embed [`Party`], [`Role`] and the transcript newtypes and must be able to
//! describe them; it is off by default and pulls nothing otherwise.

use std::fmt;

use serde::{Deserialize, Serialize};

pub mod circuit_check;
pub mod fragment;
pub mod pake;
pub mod sas;
pub mod transcript;

pub use circuit_check::{
    CIRCUIT_CHECK_BYTES, CIRCUIT_CHECK_SEQ, FIRST_ENGINE_SEQ, circuit_check_frame,
};
pub use fragment::{FRAGMENT_CODE_DELIMITER, FRAGMENT_WORD_SEPARATOR, Fragment, FragmentError};
pub use pake::{
    Code, CodeError, FIRST_SEALED_SEQ, GENERATED_CODE_WORDS, Handshake, HandshakeError,
    PAKE_CONFIRM_BYTES, PAKE_CONFIRM_SEQ, PAKE_MAX_FAILURES_PER_SOUNDING, PAKE_SEQ,
    SEAL_OVERHEAD_BYTES, SUGGESTED_CODE_WORDS, SessionKeys, code_from_entropy,
};
pub use sas::{SAS_WORD_COUNT, SAS_WORDLIST_SHA256, SAS_WORDS, Sas};
pub use transcript::{
    AckMac, TranscriptHash, TranscriptHasher, result_ack_mac, verify_result_ack_mac,
};

/// Bound domain accepted by the UI: whole units of whatever the two parties
/// agreed on (the page never knows the unit), `1..=10^9`
/// (`docs/protocol.md` §5). The circuits run on their own full width — u32
/// for the one Soundings run — and every one holds this whole domain.
pub const MAX_BOUND: u64 = 1_000_000_000;

/// Smallest Bound the product accepts: a Sounding on a zero Bound is not a
/// negotiation (`docs/protocol.md` §5).
pub const MIN_BOUND: u64 = 1;

/// Whether `bound` is inside the product's Bound domain. A circuit accepts
/// anything its width holds; this is the rule applied where a human's input
/// arrives.
pub fn is_valid_bound(bound: u64) -> bool {
    (MIN_BOUND..=MAX_BOUND).contains(&bound)
}

/// Attempts are 1-based: the first `LOBBY → RUNNING` is attempt 1. The number
/// appears in the transcript hash and the result-ack, so both sides must count
/// the same way, and relayd is the authority (it keeps the counter in
/// Postgres so it survives a relay restart).
pub const FIRST_ATTEMPT: u32 = 1;

/// The two parties of a Sounding. Polytune party indices are fixed:
/// Initiator = 0 (also the evaluator, `docs/protocol.md` §5), Respondent = 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Party {
    Initiator,
    Respondent,
}

impl Party {
    /// Polytune party index. The Initiator is always the evaluator (`p_eval = 0`).
    pub fn index(self) -> usize {
        match self {
            Party::Initiator => 0,
            Party::Respondent => 1,
        }
    }

    pub fn from_index(index: usize) -> Option<Party> {
        match index {
            0 => Some(Party::Initiator),
            1 => Some(Party::Respondent),
            _ => None,
        }
    }

    pub fn peer(self) -> Party {
        match self {
            Party::Initiator => Party::Respondent,
            Party::Respondent => Party::Initiator,
        }
    }
}

/// Which Bound a party holds. The Initiator picks their own at creation
/// (`docs/product.md` §2: "I have a ceiling" = buyer-side, "I have a floor" =
/// seller-side); the Respondent gets the other one by construction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Ceiling,
    Floor,
}

impl Role {
    pub fn opposite(self) -> Role {
        match self {
            Role::Ceiling => Role::Floor,
            Role::Floor => Role::Ceiling,
        }
    }

    /// The role `party` holds in a Sounding whose Initiator chose
    /// `initiator_role`.
    pub fn of(party: Party, initiator_role: Role) -> Role {
        match party {
            Party::Initiator => initiator_role,
            Party::Respondent => initiator_role.opposite(),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Role::Ceiling => "ceiling",
            Role::Floor => "floor",
        }
    }
}

/// Which argument order of the pinned comparison circuit a Sounding runs.
///
/// polytune ties input slot *i* to party *i*, and party indices are fixed
/// (Initiator = 0 = evaluator — see [`Party::index`] and
/// `docs/protocol.md` §4/§7). So the only way to let the Initiator hold the
/// Floor is to run a circuit whose first argument *is* the floor. Both
/// variants compute the same function, `ceiling >= floor`; they differ only in
/// argument order:
///
/// - [`CircuitVariant::CeilingFirst`] — e.g. `circuits/compare.garble.rs`,
///   `main(ceiling, floor)`; the Initiator holds the Ceiling.
/// - [`CircuitVariant::FloorFirst`] — e.g. `circuits/compare_floor_first.garble.rs`,
///   `main(floor, ceiling)`; the Initiator holds the Floor.
///
/// Every compiled-in circuit (`ComparisonCircuit` in `crates/core`) has both
/// variants; all are compiled into the bundle and published, so a party can
/// read the exact function being computed either way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CircuitVariant {
    CeilingFirst,
    FloorFirst,
}

impl CircuitVariant {
    pub fn for_initiator_role(initiator_role: Role) -> CircuitVariant {
        match initiator_role {
            Role::Ceiling => CircuitVariant::CeilingFirst,
            Role::Floor => CircuitVariant::FloorFirst,
        }
    }

    /// The role whose Bound feeds circuit input slot `index` — which is also
    /// party `index`'s role, since slots and parties are the same indices.
    pub fn role_at(self, index: usize) -> Role {
        let first = match self {
            CircuitVariant::CeilingFirst => Role::Ceiling,
            CircuitVariant::FloorFirst => Role::Floor,
        };
        if index == 0 { first } else { first.opposite() }
    }
}

/// Opaque 2PC payload bytes. `Debug` is redacting by construction so payloads
/// can never leak into logs via formatting — a retention guarantee
/// (`docs/privacy.md`), not a convenience.
#[derive(Clone, PartialEq, Eq)]
pub struct Opaque(pub Vec<u8>);

impl fmt::Debug for Opaque {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Opaque({} bytes)", self.0.len())
    }
}

/// One relayed protocol frame. See the crate docs for the binary layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Envelope {
    pub seq: u64,
    pub from: Party,
    pub payload: Opaque,
}

/// Byte length of the envelope header (`seq` + `from`).
pub const ENVELOPE_HEADER_BYTES: usize = 9;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvelopeDecodeError {
    /// Fewer than [`ENVELOPE_HEADER_BYTES`] bytes.
    TooShort(usize),
    /// `from` byte was not a valid party index.
    BadParty(u8),
}

impl fmt::Display for EnvelopeDecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EnvelopeDecodeError::TooShort(len) => {
                write!(
                    f,
                    "envelope too short: {len} bytes, need {ENVELOPE_HEADER_BYTES}"
                )
            }
            EnvelopeDecodeError::BadParty(b) => write!(f, "invalid party index byte: {b}"),
        }
    }
}

impl std::error::Error for EnvelopeDecodeError {}

impl Envelope {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(ENVELOPE_HEADER_BYTES + self.payload.0.len());
        out.extend_from_slice(&self.seq.to_le_bytes());
        out.push(self.from.index() as u8);
        out.extend_from_slice(&self.payload.0);
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<Envelope, EnvelopeDecodeError> {
        if bytes.len() < ENVELOPE_HEADER_BYTES {
            return Err(EnvelopeDecodeError::TooShort(bytes.len()));
        }
        let seq = u64::from_le_bytes(bytes[0..8].try_into().expect("8-byte slice"));
        let from_byte = bytes[8];
        let from = Party::from_index(from_byte as usize)
            .ok_or(EnvelopeDecodeError::BadParty(from_byte))?;
        Ok(Envelope {
            seq,
            from,
            payload: Opaque(bytes[ENVELOPE_HEADER_BYTES..].to_vec()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn party_indices_are_fixed() {
        assert_eq!(Party::Initiator.index(), 0);
        assert_eq!(Party::Respondent.index(), 1);
        assert_eq!(Party::from_index(0), Some(Party::Initiator));
        assert_eq!(Party::from_index(1), Some(Party::Respondent));
        assert_eq!(Party::from_index(2), None);
        assert_eq!(Party::Initiator.peer(), Party::Respondent);
        assert_eq!(Party::Respondent.peer(), Party::Initiator);
    }

    #[test]
    fn opaque_debug_never_shows_payload() {
        let secret = Opaque(b"424242 super secret bytes".to_vec());
        let rendered = format!("{secret:?}");
        assert_eq!(rendered, "Opaque(25 bytes)");
        // The redaction is the security property: no payload byte may appear.
        assert!(!rendered.contains("secret"));
        assert!(!rendered.contains("424242"));
    }

    #[test]
    fn envelope_round_trips() {
        let env = Envelope {
            seq: 0x0102_0304_0506_0708,
            from: Party::Respondent,
            payload: Opaque(vec![0xde, 0xad, 0xbe, 0xef]),
        };
        let bytes = env.encode();
        assert_eq!(bytes.len(), ENVELOPE_HEADER_BYTES + 4);
        assert_eq!(Envelope::decode(&bytes), Ok(env));
    }

    #[test]
    fn envelope_byte_layout_is_frozen() {
        // The cross-language test vector: a second implementation of this
        // codec must produce exactly these bytes.
        let env = Envelope {
            seq: 7,
            from: Party::Initiator,
            payload: Opaque(vec![0xab, 0xcd]),
        };
        assert_eq!(env.encode(), vec![7, 0, 0, 0, 0, 0, 0, 0, 0, 0xab, 0xcd]);
    }

    #[test]
    fn envelope_empty_payload_is_valid() {
        let env = Envelope {
            seq: 0,
            from: Party::Initiator,
            payload: Opaque(vec![]),
        };
        let bytes = env.encode();
        assert_eq!(bytes.len(), ENVELOPE_HEADER_BYTES);
        assert_eq!(Envelope::decode(&bytes), Ok(env));
    }

    #[test]
    fn envelope_decode_rejects_garbage() {
        assert_eq!(
            Envelope::decode(&[1, 2, 3]),
            Err(EnvelopeDecodeError::TooShort(3))
        );
        let mut bad_party = Envelope {
            seq: 1,
            from: Party::Initiator,
            payload: Opaque(vec![]),
        }
        .encode();
        bad_party[8] = 9;
        assert_eq!(
            Envelope::decode(&bad_party),
            Err(EnvelopeDecodeError::BadParty(9))
        );
    }

    #[test]
    fn role_json_shapes_are_frozen() {
        assert_eq!(
            serde_json::to_string(&Role::Ceiling).unwrap(),
            "\"ceiling\""
        );
        assert_eq!(serde_json::to_string(&Role::Floor).unwrap(), "\"floor\"");
        assert_eq!(Role::Ceiling.opposite(), Role::Floor);
        assert_eq!(Role::Floor.opposite(), Role::Ceiling);
    }

    #[test]
    fn party_indices_do_not_move_when_the_initiator_holds_the_floor() {
        // The fairness property (`docs/protocol.md` §4, §7): the Initiator
        // is party 0 and therefore the evaluator, whichever Bound they hold.
        for initiator_role in [Role::Ceiling, Role::Floor] {
            assert_eq!(Party::Initiator.index(), 0);
            assert_eq!(Role::of(Party::Initiator, initiator_role), initiator_role);
            assert_eq!(
                Role::of(Party::Respondent, initiator_role),
                initiator_role.opposite()
            );
        }
    }

    #[test]
    fn circuit_variant_follows_the_initiators_role() {
        assert_eq!(
            CircuitVariant::for_initiator_role(Role::Ceiling),
            CircuitVariant::CeilingFirst
        );
        assert_eq!(
            CircuitVariant::for_initiator_role(Role::Floor),
            CircuitVariant::FloorFirst
        );
        // Input slot 0 belongs to party 0 in both variants; the variant is
        // what makes slot 0 mean "ceiling" or "floor".
        assert_eq!(CircuitVariant::CeilingFirst.role_at(0), Role::Ceiling);
        assert_eq!(CircuitVariant::CeilingFirst.role_at(1), Role::Floor);
        assert_eq!(CircuitVariant::FloorFirst.role_at(0), Role::Floor);
        assert_eq!(CircuitVariant::FloorFirst.role_at(1), Role::Ceiling);
    }
}
