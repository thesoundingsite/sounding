//! Transcript hashing and the result-ack MAC.
//!
//! # Canonical transcript
//!
//! Both clients must arrive at the same 32 bytes without agreeing on an
//! interleaving, because each sees its own sends and receives in its own
//! order. So the transcript is hashed **per direction**, in `seq` order —
//! which both sides agree on, since the relay preserves per-direction FIFO —
//! and the two direction hashes are then combined:
//!
//! ```text
//! dir(d)     = SHA-256( "sounding/transcript-dir/v1" || d
//!                       || for each frame in seq order: seq || len || payload )
//! transcript = SHA-256( "sounding/transcript/v1"
//!                       || len(sounding_id) || sounding_id || attempt
//!                       || dir(0) || dir(1) )
//! ```
//!
//! All integers are little-endian; `seq` and `len` are `u64`, `attempt` and the
//! direction byte are `u32`/`u8`. Every relayed frame counts, including the
//! handshake frames at [`crate::pake::PAKE_SEQ`] and
//! [`crate::pake::PAKE_CONFIRM_SEQ`], and the engine frames from
//! [`crate::pake::FIRST_SEALED_SEQ`] on are counted as the ciphertexts that
//! actually crossed the wire. The attempt number is in the hash so a retry can
//! never reuse a previous attempt's transcript.
//!
//! The transcript hash is the one protocol-path artefact we persist: 32 bytes
//! that reveal nothing about either Bound (`docs/privacy.md` §2.3). The
//! frames themselves die with the room.
//!
//! # Result-ack MAC
//!
//! `HMAC-SHA-256`, keyed by the party's own capability token, over the same
//! session identity the transcript covers. relayd stores only token *hashes*
//! at rest, but it sees the raw token at WebSocket auth and may keep it in
//! room RAM for the session's lifetime — never on disk — which is what lets it
//! verify the ack. See [`verify_result_ack_mac`].

use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};

use crate::Party;

macro_rules! hex32_newtype {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Clone, Copy, PartialEq, Eq, Hash)]
        pub struct $name([u8; 32]);

        impl $name {
            pub const fn from_bytes(bytes: [u8; 32]) -> $name {
                $name(bytes)
            }

            pub const fn as_bytes(&self) -> &[u8; 32] {
                &self.0
            }

            /// Parses the lowercase-hex wire form.
            pub fn from_hex(hex: &str) -> Option<$name> {
                if hex.len() != 64 {
                    return None;
                }
                let mut bytes = [0u8; 32];
                for (byte, pair) in bytes.iter_mut().zip(hex.as_bytes().chunks_exact(2)) {
                    let hi = (pair[0] as char).to_digit(16)?;
                    let lo = (pair[1] as char).to_digit(16)?;
                    *byte = (hi * 16 + lo) as u8;
                }
                Some($name(bytes))
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                for byte in self.0 {
                    write!(f, "{byte:02x}")?;
                }
                Ok(())
            }
        }

        impl std::fmt::Debug for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(f, "{}({self})", stringify!($name))
            }
        }

        impl serde::Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(&self.to_string())
            }
        }

        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<$name, D::Error> {
                let hex = <&str as serde::Deserialize>::deserialize(deserializer)?;
                $name::from_hex(hex).ok_or_else(|| {
                    serde::de::Error::custom(concat!(
                        stringify!($name),
                        " must be 64 lowercase hex characters"
                    ))
                })
            }
        }

        // Hand-written to match the hand-written serde impls above. The derive
        // cannot see through the newtype's byte array to the hex string that
        // actually goes on the wire, so it would emit an array schema and
        // every generated client would then be wrong about the type. This is
        // the one place a schema could lie about a codec, so the frozen-vector
        // tests stay the authority on actual bytes and this impl is checked
        // against a real serialized value below.
        #[cfg(feature = "schemars")]
        impl schemars::JsonSchema for $name {
            fn schema_name() -> String {
                stringify!($name).to_string()
            }

            fn json_schema(
                // `r#gen`: `gen` became a reserved keyword in edition 2024,
                // and schemars 0.8 named the module before that was true.
                _gen: &mut schemars::r#gen::SchemaGenerator,
            ) -> schemars::schema::Schema {
                schemars::schema::SchemaObject {
                    instance_type: Some(schemars::schema::InstanceType::String.into()),
                    string: Some(Box::new(schemars::schema::StringValidation {
                        min_length: Some(64),
                        max_length: Some(64),
                        pattern: Some("^[0-9a-f]{64}$".to_string()),
                    })),
                    metadata: Some(Box::new(schemars::schema::Metadata {
                        description: Some(
                            concat!(
                                stringify!($name),
                                ": 32 bytes as 64 lowercase hex characters."
                            )
                            .to_string(),
                        ),
                        ..Default::default()
                    })),
                    ..Default::default()
                }
                .into()
            }
        }
    };
}

hex32_newtype! {
    /// A 32-byte hash of one attempt's relayed frames. Safe to store and to
    /// log: it says nothing about either Bound.
    TranscriptHash
}

hex32_newtype! {
    /// The result-ack MAC. Proves the acking party holds the capability token
    /// and saw the same transcript.
    AckMac
}

/// Accumulates the canonical transcript as frames pass through a transport.
///
/// Feed it every frame in both directions — the ones this party sends and the
/// ones it receives — and both parties end up with the same 32 bytes.
#[derive(Debug, Clone)]
pub struct TranscriptHasher {
    directions: [Sha256; 2],
}

impl Default for TranscriptHasher {
    fn default() -> TranscriptHasher {
        TranscriptHasher::new()
    }
}

impl TranscriptHasher {
    pub fn new() -> TranscriptHasher {
        let mut directions = [Sha256::new(), Sha256::new()];
        for (index, hasher) in directions.iter_mut().enumerate() {
            hasher.update(b"sounding/transcript-dir/v1");
            hasher.update([index as u8]);
        }
        TranscriptHasher { directions }
    }

    /// Records one frame. `from` is the party that *sent* it, so both sides
    /// file the same frame in the same direction.
    pub fn record(&mut self, from: Party, seq: u64, payload: &[u8]) {
        let hasher = &mut self.directions[from.index()];
        hasher.update(seq.to_le_bytes());
        hasher.update((payload.len() as u64).to_le_bytes());
        hasher.update(payload);
    }

    /// The transcript hash for `attempt` of `sounding_id`. Cloning the
    /// direction hashers leaves the accumulator usable, which keeps this
    /// callable at the natural moment (right after the engine returns)
    /// without ending the transport's life.
    pub fn finish(&self, sounding_id: &str, attempt: u32) -> TranscriptHash {
        let mut hasher = Sha256::new();
        hasher.update(b"sounding/transcript/v1");
        hasher.update((sounding_id.len() as u64).to_le_bytes());
        hasher.update(sounding_id.as_bytes());
        hasher.update(attempt.to_le_bytes());
        for direction in &self.directions {
            hasher.update(direction.clone().finalize());
        }
        TranscriptHash(hasher.finalize().into())
    }
}

/// The MAC a client puts in `sounding_protocol::ClientMsg::ResultAck`.
///
/// `token` is that client's own capability token (`creator_key` or
/// `join_secret`) — the same secret it authenticated the WebSocket with, and
/// the reason relayd can tell a real ack from one a peer or a bystander made
/// up.
pub fn result_ack_mac(
    token: &str,
    sounding_id: &str,
    attempt: u32,
    transcript: &TranscriptHash,
) -> AckMac {
    let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(token.as_bytes())
        .expect("HMAC accepts a key of any length");
    mac.update(b"sounding/result-ack/v1");
    mac.update(&(sounding_id.len() as u64).to_le_bytes());
    mac.update(sounding_id.as_bytes());
    mac.update(&attempt.to_le_bytes());
    mac.update(transcript.as_bytes());
    AckMac(mac.finalize().into_bytes().into())
}

/// Constant-time check of a received ack.
///
/// relayd holds the raw token in room RAM from WebSocket auth until the room
/// dies; it never reads one back from Postgres, which stores hashes only
/// (`docs/privacy.md` §1). If the room was rehydrated after a relay
/// restart, the token arrives again with the client's re-auth `Hello`, so the
/// ack for the current attempt is always verifiable.
pub fn verify_result_ack_mac(
    token: &str,
    sounding_id: &str,
    attempt: u32,
    transcript: &TranscriptHash,
    presented: &AckMac,
) -> bool {
    let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(token.as_bytes())
        .expect("HMAC accepts a key of any length");
    mac.update(b"sounding/result-ack/v1");
    mac.update(&(sounding_id.len() as u64).to_le_bytes());
    mac.update(sounding_id.as_bytes());
    mac.update(&attempt.to_le_bytes());
    mac.update(transcript.as_bytes());
    mac.verify_slice(presented.as_bytes()).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FIRST_ATTEMPT;

    fn transcript_of(frames: &[(Party, u64, &[u8])]) -> TranscriptHash {
        let mut hasher = TranscriptHasher::new();
        for (from, seq, payload) in frames {
            hasher.record(*from, *seq, payload);
        }
        hasher.finish("snd_1", FIRST_ATTEMPT)
    }

    #[test]
    fn both_parties_hash_the_same_transcript_from_different_orders() {
        // The Initiator saw its own send first; the Respondent saw the
        // receive first. Same frames, same hash.
        let initiator_view = transcript_of(&[
            (Party::Initiator, 0, b"a"),
            (Party::Respondent, 0, b"b"),
            (Party::Initiator, 1, b"c"),
        ]);
        let respondent_view = transcript_of(&[
            (Party::Respondent, 0, b"b"),
            (Party::Initiator, 0, b"a"),
            (Party::Initiator, 1, b"c"),
        ]);
        assert_eq!(initiator_view, respondent_view);
    }

    #[test]
    fn direction_seq_and_payload_all_bind() {
        let base = transcript_of(&[(Party::Initiator, 0, b"a"), (Party::Respondent, 1, b"b")]);
        // Same bytes, other direction.
        assert_ne!(
            base,
            transcript_of(&[(Party::Respondent, 0, b"a"), (Party::Initiator, 1, b"b")])
        );
        // Same direction, different order within it.
        assert_ne!(
            base,
            transcript_of(&[(Party::Initiator, 1, b"a"), (Party::Respondent, 0, b"b")])
        );
        // Frame boundaries are not slippery: "a","b" is not "ab".
        assert_ne!(
            transcript_of(&[(Party::Initiator, 0, b"a"), (Party::Initiator, 1, b"b")]),
            transcript_of(&[(Party::Initiator, 0, b"ab")])
        );
    }

    #[test]
    fn the_sounding_and_the_attempt_bind() {
        let mut hasher = TranscriptHasher::new();
        hasher.record(Party::Initiator, 0, b"a");
        assert_ne!(hasher.finish("snd_1", 1), hasher.finish("snd_2", 1));
        assert_ne!(hasher.finish("snd_1", 1), hasher.finish("snd_1", 2));
        // finish() does not consume the accumulator.
        assert_eq!(hasher.finish("snd_1", 1), hasher.finish("snd_1", 1));
    }

    #[test]
    fn transcript_hash_is_frozen_hex_on_the_wire() {
        let hash = TranscriptHash::from_bytes([0xab; 32]);
        let json = serde_json::to_string(&hash).unwrap();
        assert_eq!(json, format!("\"{}\"", "ab".repeat(32)));
        assert_eq!(
            serde_json::from_str::<TranscriptHash>(&json).unwrap(),
            hash,
            "round trip"
        );
        assert!(serde_json::from_str::<TranscriptHash>("\"abcd\"").is_err());
        assert!(TranscriptHash::from_hex(&"zz".repeat(32)).is_none());
        // Debug is safe to log: it is the same 32 bytes, which reveal nothing.
        assert_eq!(format!("{hash:?}"), format!("TranscriptHash({hash})"));
    }

    /// The one place a schema could lie about a codec: these two types
    /// serialize through hand-written serde impls, so their `JsonSchema` impls
    /// are hand-written too. This checks the schema against a *real*
    /// serialized value rather than against itself.
    #[cfg(feature = "schemars")]
    #[test]
    fn the_hand_written_schema_describes_what_the_hand_written_codec_emits() {
        for schema in [
            serde_json::to_value(schemars::schema_for!(TranscriptHash)).unwrap(),
            serde_json::to_value(schemars::schema_for!(AckMac)).unwrap(),
        ] {
            assert_eq!(schema["type"], "string");
            assert_eq!(schema["minLength"], 64);
            assert_eq!(schema["maxLength"], 64);
            assert_eq!(schema["pattern"], "^[0-9a-f]{64}$");
        }

        // A value the codec actually produced, checked against the claims.
        let wire = serde_json::to_value(TranscriptHash::from_bytes([0x0f; 32])).unwrap();
        let wire = wire.as_str().expect("the schema says string");
        assert_eq!(wire.len(), 64);
        assert!(
            wire.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
            "the schema says lowercase hex: {wire}"
        );
        let mac = serde_json::to_value(result_ack_mac(
            "tok",
            "snd_1",
            1,
            &TranscriptHash::from_bytes([0u8; 32]),
        ))
        .unwrap();
        assert_eq!(mac.as_str().expect("string").len(), 64);
    }

    #[test]
    fn the_ack_mac_binds_token_sounding_attempt_and_transcript() {
        let transcript = TranscriptHash::from_bytes([1u8; 32]);
        let other = TranscriptHash::from_bytes([2u8; 32]);
        let mac = result_ack_mac("tok", "snd_1", 1, &transcript);

        assert!(verify_result_ack_mac("tok", "snd_1", 1, &transcript, &mac));
        assert!(!verify_result_ack_mac(
            "other-token",
            "snd_1",
            1,
            &transcript,
            &mac
        ));
        assert!(!verify_result_ack_mac("tok", "snd_2", 1, &transcript, &mac));
        assert!(!verify_result_ack_mac("tok", "snd_1", 2, &transcript, &mac));
        assert!(!verify_result_ack_mac("tok", "snd_1", 1, &other, &mac));
    }

    #[test]
    fn the_ack_mac_is_a_frozen_test_vector() {
        // Pins the exact HMAC input encoding across implementations.
        let mac = result_ack_mac("tok", "snd_1", 1, &TranscriptHash::from_bytes([0u8; 32]));
        assert_eq!(
            mac.to_string(),
            "6b0fbb9ffcb5f0a43b7100cbc1ddf36e22cd51f4fa033dfea6efc48819edbee8"
        );
    }
}
