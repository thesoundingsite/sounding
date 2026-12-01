//! The PAKE-authenticated channel: a short human-shared code turned into a
//! session key that wraps every engine frame end to end
//! (`docs/protocol.md` §6).
//!
//! Words compared at the end can only reach two humans *after* both Bounds
//! are in; a code agreed **before** the Sounding pins the counterparty before
//! a single engine frame moves, and pins it against our own relay rather than
//! merely making a splice visible after the fact.
//!
//! # The exchange
//!
//! Three frames per direction, in the transport's own numbering, so the
//! handshake is bookkept, sequenced and hashed exactly like every other frame
//! and needs no special case anywhere:
//!
//! ```text
//! seq 0   PAKE_SEQ           SPAKE2 message (A from the Initiator, B from
//!                            the Respondent)
//! seq 1   PAKE_CONFIRM_SEQ   key-confirmation tag
//! seq 2+  FIRST_SEALED_SEQ   AEAD-sealed: the circuit check at seq 2, then
//!                            engine frames (`crate::circuit_check`)
//! ```
//!
//! The Initiator is always SPAKE2's side A and the Respondent side B, which
//! is also why a relay cannot get anywhere by reflecting a client's own
//! message back at it.
//!
//! # What each layer buys
//!
//! - **SPAKE2** turns a low-entropy code into a high-entropy shared secret
//!   without ever putting the code on the wire. An attacker in the middle —
//!   including our own relay — gets exactly **one offline-useless online
//!   guess per handshake**. Our confirmation tag goes out before the peer's
//!   is read, so an attacker holding it can test its guess offline and then
//!   simply not answer; that is why every handshake that ends short of a
//!   confirmed channel after our tag went out counts, not only a wrong tag.
//!   That count, the client-side lockout ([`PAKE_MAX_FAILURES_PER_SOUNDING`]),
//!   is what turns the one guess per handshake into a security parameter.
//! - **Key confirmation** is what makes a wrong code fail *before* any Bound
//!   is fed to the engine. A wrong tag is the failure a human is shown
//!   ([`HandshakeError::is_code_mismatch`]); one that never arrives after
//!   ours went counts against the lockout too, and looks like a dropped
//!   connection.
//! - **The AEAD** binds every later frame to that key, its direction and its
//!   sequence number, so frames cannot be reordered, reflected, or replayed
//!   into another attempt or another Sounding.
//!
//! # Honest limitation
//!
//! A code carried in the invite link's fragment defeats *us*: it never
//! reaches a server. It does not defeat someone who reads the link channel
//! itself (a mail provider, a workspace admin, a forwarded message). Only a
//! code conveyed out of band does. No copy anywhere may claim more.
//!
//! # Hygiene
//!
//! The code is a human's shared secret and joins the Bound under the same
//! rule: it may exist in the box, in the fragment, and in the argument path of
//! the handshake, and nowhere else — no logs, no error strings, no storage, no
//! URL we request. [`Code`] and [`SessionKeys`] therefore redact themselves in
//! `Debug`, the way [`crate::Opaque`] does, so the guarantee survives a
//! careless `{:?}`.

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use hkdf::Hkdf;
use hmac::{Hmac, Mac};
use rand_core::{CryptoRng, RngCore};
use sha2::Sha256;
use spake2::{Ed25519Group, Identity, Password, Spake2};
use unicode_normalization::UnicodeNormalization;

use crate::{Party, SAS_WORDS};

/// The SPAKE2 message is the transport's frame 0 of an attempt.
pub const PAKE_SEQ: u64 = 0;

/// The key-confirmation tag is frame 1.
pub const PAKE_CONFIRM_SEQ: u64 = 1;

/// Every frame from frame 2 on is sealed: the circuit check first
/// ([`crate::CIRCUIT_CHECK_SEQ`]), then engine traffic.
pub const FIRST_SEALED_SEQ: u64 = 2;

/// Length of the key-confirmation frame.
pub const PAKE_CONFIRM_BYTES: usize = 32;

/// What sealing adds to a frame: the Poly1305 tag. The nonce is derived from
/// the sequence number rather than transmitted, so it costs nothing on the
/// wire. Well inside `sounding_protocol::MAX_FRAME_BYTES` for every polytune frame.
pub const SEAL_OVERHEAD_BYTES: usize = 16;

/// Failed handshakes one Sounding tolerates over its whole life before the
/// client hard-locks it with "someone may be guessing at this session".
///
/// The **only** guessing budget, and the binding security parameter: a 4-word
/// code is 32 bits, so ten guesses is a 1-in-429-million chance of hitting it.
/// Enforced **client-side**, because the relay is the adversary the cap exists
/// for; relayd's own tolerance is a courtesy to honest users and never the
/// security argument. Every guess costs the attacker one of the ten, whether
/// it shows as a mismatch or as a dropped connection.
///
/// There is deliberately no second, per-attempt cap beside this one: keyed to
/// the engine attempt number, which a browser's same-socket retry never
/// advances, it would strand a pair who mistyped three times with no retry
/// control and no way out. Confirmation is its own step, with one
/// sounding-wide budget and a retry offered until that budget is spent.
pub const PAKE_MAX_FAILURES_PER_SOUNDING: u32 = 10;

/// Words in a code the creator's browser generates: 32 bits, never spoken in
/// the default flow.
pub const GENERATED_CODE_WORDS: usize = 4;

/// Words the spoken-mode "suggest words" helper offers — shorter, because a
/// human is going to say it out loud.
pub const SUGGESTED_CODE_WORDS: usize = 3;

const PAKE_ID_DOMAIN: &str = "sounding/pake-id/v1";
const HKDF_SALT: &[u8] = b"sounding/pake-hkdf/v1";
const CONFIRM_DOMAIN: &[u8] = b"sounding/pake-confirm/v1";
const FRAME_AD_DOMAIN: &[u8] = b"sounding/pake-frame/v1";
const LABEL_INITIATOR_TO_RESPONDENT: &[u8] = b"sounding/pake/v1 key initiator-to-respondent";
const LABEL_RESPONDENT_TO_INITIATOR: &[u8] = b"sounding/pake/v1 key respondent-to-initiator";
const LABEL_CONFIRM_INITIATOR: &[u8] = b"sounding/pake/v1 confirm initiator";
const LABEL_CONFIRM_RESPONDENT: &[u8] = b"sounding/pake/v1 confirm respondent";

/// The human-shared code, normalized into the bytes the key schedule uses.
///
/// Redacting `Debug` by construction: this is the secret the whole channel
/// rests on and it must never reach a log line, an error string or storage.
#[derive(Clone, PartialEq, Eq)]
pub struct Code(String);

impl std::fmt::Debug for Code {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Code(redacted)")
    }
}

/// Why a code box could not become a [`Code`]. One variant, because the
/// product's only rule is "not empty": two humans may agree on anything, and
/// a wordlist is a nudge, not a validator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeError {
    Empty,
}

impl std::fmt::Display for CodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Names the box, never its contents.
        f.write_str("the code box is empty")
    }
}

impl std::error::Error for CodeError {}

impl Code {
    /// Normalizes what a human typed.
    ///
    /// Two people reading a code to each other must not fail on presentation:
    /// leading and trailing space is dropped, any run of whitespace inside
    /// becomes one ASCII space, the text is lowercased, and the result is
    /// normalized to Unicode NFC so a composed `é` and a decomposed `e´` are
    /// the same code.
    ///
    /// Lowercasing is `str::to_lowercase`, i.e. Unicode simple lowercase
    /// rather than full case folding: `ß` and `SS` remain different codes.
    /// Every word the product generates is lowercase ASCII, so this only ever
    /// matters to two humans who invented their own.
    pub fn new(raw: &str) -> Result<Code, CodeError> {
        let normalized: String = raw
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
            .nfc()
            .collect();
        if normalized.is_empty() {
            return Err(CodeError::Empty);
        }
        Ok(Code(normalized))
    }

    /// The normalized text — what the PAKE keys from, and what
    /// [`crate::fragment`] puts in a link. Deliberately not public outside
    /// this crate: a normalized code is still the code.
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

/// A code made of `entropy.len()` words from [`SAS_WORDS`], one word per byte
/// — the same hash-pinned list the SAS uses, so the product has exactly one
/// vocabulary a human has to recognize.
///
/// The caller supplies the randomness: this crate takes no view on where a
/// browser's `crypto.getRandomValues` comes from, and a test wants a fixed
/// answer. Four bytes is the generated code ([`GENERATED_CODE_WORDS`]), three
/// the spoken suggestion ([`SUGGESTED_CODE_WORDS`]).
pub fn code_from_entropy(entropy: &[u8]) -> String {
    entropy
        .iter()
        .map(|byte| SAS_WORDS[*byte as usize])
        .collect::<Vec<_>>()
        .join(" ")
}

/// How a handshake or a sealed frame failed.
///
/// The split is load-bearing: the shell renders [`Self::CodeMismatch`] as
/// "the codes didn't match" and everything else as a network failure. The
/// lockout counts a mismatch, and the run layer also counts any other ending
/// once this side's confirmation tag has gone out, since a peer holding that
/// tag could test a guess offline and then send garbage or nothing
/// (`sounding_web_run::attempt`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandshakeError {
    /// Key confirmation failed: the two sides used different codes. Either a
    /// typo, or somebody in the middle guessing.
    CodeMismatch,
    /// A handshake frame was not a well-formed message of the right length —
    /// a corrupt or truncated relay frame, or a peer on the wrong side.
    /// **Not** a code failure in itself: before this side's tag has gone out
    /// it is never counted, so garbage alone cannot burn an honest client's
    /// guessing budget. After the tag, the run layer counts it like any
    /// other unconfirmed ending.
    MalformedHandshake,
    /// A sealed frame did not authenticate under the session key.
    FrameCorrupt,
    /// The system RNG would not produce an ephemeral key. Nothing was sent.
    Rng,
}

impl HandshakeError {
    /// Whether this is the codes disagreeing: the failure a human is shown as
    /// a mismatch. (The lockout also counts other endings after this side's
    /// tag went out; see the type's docs.)
    pub fn is_code_mismatch(&self) -> bool {
        matches!(self, HandshakeError::CodeMismatch)
    }
}

impl std::fmt::Display for HandshakeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HandshakeError::CodeMismatch => f.write_str("the two sides used different codes"),
            HandshakeError::MalformedHandshake => {
                f.write_str("the peer's handshake frame was not readable")
            }
            HandshakeError::FrameCorrupt => {
                f.write_str("a frame did not authenticate under the session key")
            }
            HandshakeError::Rng => f.write_str("the system RNG would not produce an ephemeral key"),
        }
    }
}

impl std::error::Error for HandshakeError {}

/// A handshake that has sent its SPAKE2 message and is waiting for the peer's.
pub struct Handshake {
    party: Party,
    sounding_id: String,
    attempt: u32,
    spake2: Spake2<Ed25519Group>,
}

impl Handshake {
    /// Begins an attempt's handshake. The returned bytes are the frame to send
    /// at [`PAKE_SEQ`].
    ///
    /// Fresh ephemerals every call: a retry re-runs this, exactly as the lobby
    /// nonce was re-drawn per attempt.
    pub fn start(
        party: Party,
        sounding_id: &str,
        attempt: u32,
        code: &Code,
    ) -> Result<(Handshake, Vec<u8>), HandshakeError> {
        let mut rng = SystemRng::new();
        let started = Handshake::start_with_rng(party, sounding_id, attempt, code, &mut rng);
        // The ephemeral is the one thing here that must be unpredictable. If
        // the RNG failed we throw the message away unsent rather than send one
        // built from zeroes.
        if rng.failed {
            return Err(HandshakeError::Rng);
        }
        Ok(started)
    }

    fn start_with_rng(
        party: Party,
        sounding_id: &str,
        attempt: u32,
        code: &Code,
        rng: impl CryptoRng + RngCore,
    ) -> (Handshake, Vec<u8>) {
        let password = Password::new(code.as_str().as_bytes());
        let id_initiator = identity(Party::Initiator, sounding_id);
        let id_respondent = identity(Party::Respondent, sounding_id);
        // Sides are pinned to parties, like the polytune indices are: the
        // Initiator is A, the Respondent is B.
        let (spake2, message) = match party {
            Party::Initiator => Spake2::<Ed25519Group>::start_a_with_rng(
                &password,
                &id_initiator,
                &id_respondent,
                rng,
            ),
            Party::Respondent => Spake2::<Ed25519Group>::start_b_with_rng(
                &password,
                &id_initiator,
                &id_respondent,
                rng,
            ),
        };
        (
            Handshake {
                party,
                sounding_id: sounding_id.to_string(),
                attempt,
                spake2,
            },
            message,
        )
    }

    /// Consumes the peer's [`PAKE_SEQ`] frame and returns the key-confirmation
    /// frame to send at [`PAKE_CONFIRM_SEQ`].
    ///
    /// Succeeding here means only that the peer sent a well-formed message —
    /// **not** that the codes match. Nothing may be sealed, and no Bound may
    /// reach the engine, until [`Confirming::finish`] returns.
    pub fn confirm(self, peer_message: &[u8]) -> Result<(Confirming, Vec<u8>), HandshakeError> {
        let shared = self
            .spake2
            .finish(peer_message)
            .map_err(|_| HandshakeError::MalformedHandshake)?;
        let secrets = SessionSecrets::derive(&shared, &self.sounding_id, self.attempt);
        let tag = confirmation_tag(&secrets.confirm(self.party));
        Ok((
            Confirming {
                party: self.party,
                secrets,
            },
            tag.to_vec(),
        ))
    }
}

impl std::fmt::Debug for Handshake {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Handshake({:?}, attempt {})", self.party, self.attempt)
    }
}

/// A handshake waiting for the peer's key-confirmation frame. Holds live key
/// material, so it renders redacted.
pub struct Confirming {
    party: Party,
    secrets: SessionSecrets,
}

impl Confirming {
    /// Checks the peer's [`PAKE_CONFIRM_SEQ`] frame.
    ///
    /// [`HandshakeError::CodeMismatch`] here is the whole point of the
    /// PAKE: it fires before any engine frame exists, so a client that
    /// sees it has revealed nothing to whoever is on the other end.
    pub fn finish(self, peer_tag: &[u8]) -> Result<SessionKeys, HandshakeError> {
        if peer_tag.len() != PAKE_CONFIRM_BYTES {
            // A truncated frame is the relay mangling bytes, not a wrong code.
            return Err(HandshakeError::MalformedHandshake);
        }
        let expected = self.secrets.confirm(self.party.peer());
        let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(&expected)
            .expect("HMAC accepts a key of any length");
        mac.update(CONFIRM_DOMAIN);
        mac.verify_slice(peer_tag)
            .map_err(|_| HandshakeError::CodeMismatch)?;

        let (send, recv) = match self.party {
            Party::Initiator => (
                self.secrets.initiator_to_respondent,
                self.secrets.respondent_to_initiator,
            ),
            Party::Respondent => (
                self.secrets.respondent_to_initiator,
                self.secrets.initiator_to_respondent,
            ),
        };
        Ok(SessionKeys {
            party: self.party,
            send,
            recv,
        })
    }
}

impl std::fmt::Debug for Confirming {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Confirming(redacted)")
    }
}

/// The confirmed channel: one AEAD key per direction, plus the party whose
/// view this is.
///
/// Redacting `Debug`, like [`Code`]: these keys are what stands between the
/// relay and the frames.
pub struct SessionKeys {
    party: Party,
    send: [u8; 32],
    recv: [u8; 32],
}

impl SessionKeys {
    /// Seals one outgoing frame for the sequence number the transport will
    /// give it.
    ///
    /// `seq` is the frame's own number in this direction, so it is never
    /// reused under one key and the nonce needs no transmitting.
    pub fn seal(&self, seq: u64, plaintext: &[u8]) -> Vec<u8> {
        cipher(&self.send)
            .encrypt(
                &nonce(seq),
                Payload {
                    msg: plaintext,
                    aad: &associated_data(self.party, seq),
                },
            )
            // ChaCha20-Poly1305 refuses only absurd lengths; every frame this
            // protocol produces is under `MAX_FRAME_BYTES`.
            .expect("a frame under 256 KiB always seals")
    }

    /// Opens one incoming frame, which must be the peer's frame `seq`.
    ///
    /// Fails for a frame that was reordered, reflected, tampered with, or
    /// lifted from another attempt or another Sounding — every one of those
    /// changes either the key or the associated data.
    pub fn open(&self, seq: u64, sealed: &[u8]) -> Result<Vec<u8>, HandshakeError> {
        cipher(&self.recv)
            .decrypt(
                &nonce(seq),
                Payload {
                    msg: sealed,
                    aad: &associated_data(self.party.peer(), seq),
                },
            )
            .map_err(|_| HandshakeError::FrameCorrupt)
    }
}

impl std::fmt::Debug for SessionKeys {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SessionKeys(redacted)")
    }
}

/// Everything HKDF derives from one successful PAKE run.
struct SessionSecrets {
    initiator_to_respondent: [u8; 32],
    respondent_to_initiator: [u8; 32],
    confirm_initiator: [u8; 32],
    confirm_respondent: [u8; 32],
}

impl SessionSecrets {
    /// The key schedule.
    ///
    /// `shared` is SPAKE2's output, which already binds the code, both
    /// identities and both messages. The attempt is what this adds: it is in
    /// every `info`, so a frame from attempt 1 cannot be replayed into
    /// attempt 2 even though the code and the Sounding are the same. The
    /// Sounding id is in there too rather than only inside the identities,
    /// belt and braces.
    fn derive(shared: &[u8], sounding_id: &str, attempt: u32) -> SessionSecrets {
        let hkdf = Hkdf::<Sha256>::new(Some(HKDF_SALT), shared);
        let expand = |label: &[u8]| {
            let mut info = Vec::with_capacity(label.len() + sounding_id.len() + 12);
            info.extend_from_slice(label);
            info.extend_from_slice(&(sounding_id.len() as u64).to_le_bytes());
            info.extend_from_slice(sounding_id.as_bytes());
            info.extend_from_slice(&attempt.to_le_bytes());
            let mut key = [0u8; 32];
            hkdf.expand(&info, &mut key)
                .expect("32 bytes is well inside HKDF's output limit");
            key
        };
        SessionSecrets {
            initiator_to_respondent: expand(LABEL_INITIATOR_TO_RESPONDENT),
            respondent_to_initiator: expand(LABEL_RESPONDENT_TO_INITIATOR),
            confirm_initiator: expand(LABEL_CONFIRM_INITIATOR),
            confirm_respondent: expand(LABEL_CONFIRM_RESPONDENT),
        }
    }

    /// The key `party` confirms with — each side proves it holds the shared
    /// secret with its own, so neither can replay the other's tag.
    fn confirm(&self, party: Party) -> [u8; 32] {
        match party {
            Party::Initiator => self.confirm_initiator,
            Party::Respondent => self.confirm_respondent,
        }
    }
}

/// The SPAKE2 identity of a party in this Sounding. Binding the Sounding id
/// here is what stops a relay from splicing two live Soundings that happen to
/// share a code.
fn identity(party: Party, sounding_id: &str) -> Identity {
    let label = match party {
        Party::Initiator => "initiator",
        Party::Respondent => "respondent",
    };
    Identity::new(format!("{PAKE_ID_DOMAIN}/{label}/{sounding_id}").as_bytes())
}

/// `HMAC-SHA-256(confirmation key, domain)`. Verified with `verify_slice`,
/// which compares in constant time.
fn confirmation_tag(key: &[u8; 32]) -> [u8; PAKE_CONFIRM_BYTES] {
    let mut mac =
        <Hmac<Sha256> as Mac>::new_from_slice(key).expect("HMAC accepts a key of any length");
    mac.update(CONFIRM_DOMAIN);
    mac.finalize().into_bytes().into()
}

fn cipher(key: &[u8; 32]) -> ChaCha20Poly1305 {
    ChaCha20Poly1305::new(Key::from_slice(key))
}

/// The 96-bit nonce for frame `seq`. Keys are per-direction and `seq` is
/// unique within a direction, so no nonce is ever reused under one key.
fn nonce(seq: u64) -> Nonce {
    let mut bytes = [0u8; 12];
    bytes[4..].copy_from_slice(&seq.to_le_bytes());
    *Nonce::from_slice(&bytes)
}

/// Authenticated (unencrypted) framing: who sent this frame and where it sits
/// in the stream. Redundant with the nonce and the per-direction key by
/// design — it makes the binding explicit to anyone reading the layer.
fn associated_data(from: Party, seq: u64) -> Vec<u8> {
    let mut ad = Vec::with_capacity(FRAME_AD_DOMAIN.len() + 9);
    ad.extend_from_slice(FRAME_AD_DOMAIN);
    ad.push(from.index() as u8);
    ad.extend_from_slice(&seq.to_le_bytes());
    ad
}

/// The system RNG, as `rand_core 0.6` wants it: `getrandom` natively, the
/// browser's `crypto.getRandomValues` on wasm32 — the same backend
/// `crates/core` asks for.
///
/// `RngCore::fill_bytes` cannot fail, so a failing system RNG is recorded and
/// [`Handshake::start`] turns it into [`HandshakeError::Rng`] before anything
/// built from those bytes leaves the process.
struct SystemRng {
    failed: bool,
}

impl SystemRng {
    fn new() -> SystemRng {
        SystemRng { failed: false }
    }
}

impl RngCore for SystemRng {
    fn next_u32(&mut self) -> u32 {
        let mut bytes = [0u8; 4];
        self.fill_bytes(&mut bytes);
        u32::from_le_bytes(bytes)
    }

    fn next_u64(&mut self) -> u64 {
        let mut bytes = [0u8; 8];
        self.fill_bytes(&mut bytes);
        u64::from_le_bytes(bytes)
    }

    fn fill_bytes(&mut self, dest: &mut [u8]) {
        if getrandom::fill(dest).is_err() {
            self.failed = true;
            dest.fill(0);
        }
    }

    fn try_fill_bytes(&mut self, dest: &mut [u8]) -> Result<(), rand_core::Error> {
        let failed = core::num::NonZeroU32::new(rand_core::Error::CUSTOM_START)
            .expect("CUSTOM_START is non-zero");
        getrandom::fill(dest).map_err(|_| rand_core::Error::from(failed))
    }
}

impl CryptoRng for SystemRng {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Party, SAS_WORDS};

    const CODE: &str = "anchor bagel cactus dagger";

    // Frozen vectors. They pin the deterministic half of this layer — the key
    // schedule, the AEAD framing and the normalization rules — independently
    // of the PAKE's own randomness, which is checked by round trip instead.
    // Moving any of them is a protocol break, exactly as in `sas.rs`.
    const VECTOR_KEY_I2R: &str = "41f45975446df7f7d4c082924b8cca771227b74a745c2f92a7d83024e732f477";
    const VECTOR_KEY_R2I: &str = "0f2ec24174f5a8965c750401baaf70bedc06f86096df9f9d31fdfd99798b1098";
    const VECTOR_CONFIRM_I: &str =
        "92482ccb5788d4e193b52760ee6e1baa801c684c207e5961691074c0927b5eaa";
    const VECTOR_CONFIRM_R: &str =
        "c03b9e2b0db05f87ecd6698660286825ca25b460f7f511676287ecef72532135";
    const VECTOR_SEALED: &str = "1b01ff705df3b34ead3777741e7301fba662568cdb";
    const VECTOR_NORMALIZED_CODE: &str =
        "61b8a1e5d928eeaf621610fd9ee8efcba529958ab0cb1dde061338626ea62a72";

    fn code(text: &str) -> Code {
        Code::new(text).expect("a non-empty code")
    }

    /// Both sides of one handshake, run to completion against each other.
    fn handshake_pair(
        initiator_code: &str,
        respondent_code: &str,
        sounding_id: &str,
        attempt: u32,
    ) -> Result<(SessionKeys, SessionKeys), HandshakeError> {
        let (i, msg_i) = Handshake::start(
            Party::Initiator,
            sounding_id,
            attempt,
            &code(initiator_code),
        )?;
        let (r, msg_r) = Handshake::start(
            Party::Respondent,
            sounding_id,
            attempt,
            &code(respondent_code),
        )?;
        let (i, confirm_i) = i.confirm(&msg_r)?;
        let (r, confirm_r) = r.confirm(&msg_i)?;
        Ok((i.finish(&confirm_r)?, r.finish(&confirm_i)?))
    }

    #[test]
    fn matching_codes_agree_on_a_channel() {
        let (initiator, respondent) =
            handshake_pair(CODE, CODE, "snd_1", 1).expect("the handshake completes");

        let sealed = initiator.seal(FIRST_SEALED_SEQ, b"a polytune frame");
        assert_eq!(
            respondent
                .open(FIRST_SEALED_SEQ, &sealed)
                .expect("the peer opens it"),
            b"a polytune frame"
        );
        let back = respondent.seal(FIRST_SEALED_SEQ, b"the reply");
        assert_eq!(
            initiator
                .open(FIRST_SEALED_SEQ, &back)
                .expect("the peer opens it"),
            b"the reply"
        );
    }

    #[test]
    fn a_wrong_code_fails_key_confirmation() {
        let wrong = handshake_pair(CODE, "anchor bagel cactus donkey", "snd_1", 1);
        assert_eq!(wrong.unwrap_err(), HandshakeError::CodeMismatch);
    }

    #[test]
    fn only_key_confirmation_counts_against_the_lockout() {
        assert!(HandshakeError::CodeMismatch.is_code_mismatch());
        // A frame the relay mangled is a transport failure. Counting it would
        // let a relay exhaust an honest client's guessing budget for free.
        assert!(!HandshakeError::MalformedHandshake.is_code_mismatch());
        assert!(!HandshakeError::FrameCorrupt.is_code_mismatch());
        assert!(!HandshakeError::Rng.is_code_mismatch());
    }

    #[test]
    fn a_malformed_peer_frame_is_not_a_code_mismatch() {
        let (i, _) = Handshake::start(Party::Initiator, "snd_1", 1, &code(CODE)).expect("start");
        assert_eq!(
            i.confirm(b"not a group element").unwrap_err(),
            HandshakeError::MalformedHandshake
        );

        let (i, msg_i) =
            Handshake::start(Party::Initiator, "snd_1", 1, &code(CODE)).expect("start");
        let (r, msg_r) =
            Handshake::start(Party::Respondent, "snd_1", 1, &code(CODE)).expect("start");
        let (i, _) = i.confirm(&msg_r).expect("a well-formed peer message");
        let (_, confirm_r) = r.confirm(&msg_i).expect("a well-formed peer message");
        // A truncated confirmation is the relay mangling bytes. Only a
        // full-length tag that fails to verify accuses the code.
        assert_eq!(
            i.finish(&confirm_r[..PAKE_CONFIRM_BYTES - 1]).unwrap_err(),
            HandshakeError::MalformedHandshake
        );
    }

    #[test]
    fn two_clients_on_the_same_side_cannot_handshake() {
        // SPAKE2 is asymmetric: the Initiator is always A, the Respondent B.
        // A relay that reflects a client's own message back at it must not
        // produce a working channel.
        let (a, msg_a) =
            Handshake::start(Party::Initiator, "snd_1", 1, &code(CODE)).expect("start");
        assert_eq!(
            a.confirm(&msg_a).unwrap_err(),
            HandshakeError::MalformedHandshake
        );
    }

    #[test]
    fn the_code_is_normalized_before_it_becomes_a_key() {
        // Case, surrounding space and collapsed inner space must not decide
        // whether two humans reading a code to each other succeed.
        handshake_pair(CODE, "  Anchor   BAGEL\tcactus  Dagger ", "snd_1", 1)
            .expect("the same code, typed by a human");
        // NFC: the same text composed and decomposed is the same code.
        handshake_pair("café latte", "cafe\u{0301} latte", "snd_1", 1).expect("NFC-equal codes");
    }

    #[test]
    fn an_empty_code_is_refused_before_any_frame_is_built() {
        assert_eq!(Code::new(""), Err(CodeError::Empty));
        assert_eq!(Code::new("   \t\n "), Err(CodeError::Empty));
        assert!(Code::new("x").is_ok());
        // The rendering names the box, never its contents.
        assert_eq!(CodeError::Empty.to_string(), "the code box is empty");
    }

    #[test]
    fn a_channel_is_fresh_per_attempt_and_per_sounding() {
        let (initiator, _) = handshake_pair(CODE, CODE, "snd_1", 1).expect("handshake");
        let (_, respondent_next) = handshake_pair(CODE, CODE, "snd_1", 2).expect("handshake");
        let (_, respondent_other) = handshake_pair(CODE, CODE, "snd_2", 1).expect("handshake");

        let sealed = initiator.seal(FIRST_SEALED_SEQ, b"frame");
        assert_eq!(
            respondent_next.open(FIRST_SEALED_SEQ, &sealed),
            Err(HandshakeError::FrameCorrupt),
            "a frame must not replay into another attempt"
        );
        assert_eq!(
            respondent_other.open(FIRST_SEALED_SEQ, &sealed),
            Err(HandshakeError::FrameCorrupt),
            "a frame must not replay into another Sounding"
        );
    }

    #[test]
    fn a_sealed_frame_binds_its_sequence_number_and_its_direction() {
        let (initiator, respondent) = handshake_pair(CODE, CODE, "snd_1", 1).expect("handshake");
        let sealed = initiator.seal(FIRST_SEALED_SEQ, b"frame");

        assert_eq!(
            respondent.open(FIRST_SEALED_SEQ + 1, &sealed),
            Err(HandshakeError::FrameCorrupt),
            "frames must not be reordered"
        );
        assert_eq!(
            initiator.open(FIRST_SEALED_SEQ, &sealed),
            Err(HandshakeError::FrameCorrupt),
            "a frame must not be reflected back at its sender"
        );
        let mut tampered = sealed.clone();
        *tampered.last_mut().expect("non-empty") ^= 0xff;
        assert_eq!(
            respondent.open(FIRST_SEALED_SEQ, &tampered),
            Err(HandshakeError::FrameCorrupt)
        );
        assert_eq!(
            respondent.open(FIRST_SEALED_SEQ, b"short"),
            Err(HandshakeError::FrameCorrupt)
        );
    }

    #[test]
    fn a_sealed_frame_never_carries_its_plaintext() {
        let (initiator, _) = handshake_pair(CODE, CODE, "snd_1", 1).expect("handshake");
        let plaintext = b"424242 the shape of a Bound";
        let sealed = initiator.seal(FIRST_SEALED_SEQ, plaintext);
        assert!(
            !sealed
                .windows(plaintext.len())
                .any(|window| window == plaintext)
        );
        assert_eq!(sealed.len(), plaintext.len() + SEAL_OVERHEAD_BYTES);
    }

    #[test]
    fn nothing_here_renders_the_code_or_the_keys() {
        // The code joins the Bound under the never-log rule
        // (`docs/privacy.md` §1), so redaction is by
        // construction rather than by reviewer discipline.
        let code = code("anchor bagel cactus dagger");
        let rendered = format!("{code:?}");
        assert_eq!(rendered, "Code(redacted)");
        assert!(!rendered.contains("anchor"));

        let (initiator, _) = handshake_pair(CODE, CODE, "snd_1", 1).expect("handshake");
        assert_eq!(format!("{initiator:?}"), "SessionKeys(redacted)");
    }

    #[test]
    fn the_frame_slots_are_frozen() {
        assert_eq!(PAKE_SEQ, 0, "the PAKE message is the transport's frame 0");
        assert_eq!(PAKE_CONFIRM_SEQ, 1);
        assert_eq!(FIRST_SEALED_SEQ, 2, "polytune traffic starts at frame 2");
        assert_eq!(PAKE_CONFIRM_BYTES, 32);
        assert_eq!(SEAL_OVERHEAD_BYTES, 16);
    }

    #[test]
    fn the_lockout_constant_is_frozen_and_alone() {
        // One budget, for the whole Sounding. There is deliberately no second
        // dimension to compose wrongly with this one.
        assert_eq!(PAKE_MAX_FAILURES_PER_SOUNDING, 10);
    }

    #[test]
    fn the_key_schedule_is_a_frozen_vector() {
        // Pins the HKDF inputs independently of the curve, so a change to the
        // derivation is visible here even though the PAKE itself is random.
        let keys = SessionSecrets::derive(&[7u8; 32], "snd_1", 1);
        assert_eq!(hex(&keys.initiator_to_respondent), VECTOR_KEY_I2R);
        assert_eq!(hex(&keys.respondent_to_initiator), VECTOR_KEY_R2I);
        assert_eq!(hex(&keys.confirm(Party::Initiator)), VECTOR_CONFIRM_I);
        assert_eq!(hex(&keys.confirm(Party::Respondent)), VECTOR_CONFIRM_R);
        // The attempt and the Sounding are in every `info`.
        assert_ne!(
            SessionSecrets::derive(&[7u8; 32], "snd_1", 2).initiator_to_respondent,
            keys.initiator_to_respondent
        );
        assert_ne!(
            SessionSecrets::derive(&[7u8; 32], "snd_2", 1).initiator_to_respondent,
            keys.initiator_to_respondent
        );
        // All four are distinct: domain separation is the whole point.
        let all = [
            keys.initiator_to_respondent,
            keys.respondent_to_initiator,
            keys.confirm(Party::Initiator),
            keys.confirm(Party::Respondent),
        ];
        for (i, key) in all.iter().enumerate() {
            assert!(!all[i + 1..].contains(key), "two derivations collided");
        }
    }

    #[test]
    fn a_sealed_frame_is_a_frozen_vector() {
        // A second implementation of this layer (the adversarial harness, a
        // future audit) must be able to check itself against these bytes.
        let keys = SessionKeys {
            party: Party::Initiator,
            send: [1u8; 32],
            recv: [2u8; 32],
        };
        assert_eq!(hex(&keys.seal(FIRST_SEALED_SEQ, b"frame")), VECTOR_SEALED);
    }

    #[test]
    fn the_normalized_code_is_a_frozen_vector() {
        // Hashed rather than asserted verbatim, so the vector itself is not a
        // plausible-looking code sitting in the repository.
        let code = Code::new("  Anchor   BAGEL\u{00a0}cactus ").expect("a code");
        assert_eq!(
            hex(&sha256(code.as_str().as_bytes())),
            VECTOR_NORMALIZED_CODE
        );
        assert_eq!(
            code,
            Code::new("anchor bagel cactus").expect("the same code, plainly typed")
        );
    }

    #[test]
    fn a_generated_code_is_wordlist_shaped() {
        let generated = code_from_entropy(&[0, 1, 255, 128]);
        assert_eq!(generated, "anchor antler zipper muffin");
        for word in generated.split(' ') {
            assert!(SAS_WORDS.contains(&word), "{word} is not on the list");
        }
        assert_eq!(
            code_from_entropy(&[0, 0, 0]).split(' ').count(),
            SUGGESTED_CODE_WORDS
        );
        assert_eq!(
            code_from_entropy(&[0; GENERATED_CODE_WORDS])
                .split(' ')
                .count(),
            GENERATED_CODE_WORDS
        );
        assert_eq!(GENERATED_CODE_WORDS, 4, "32 bits of entropy");
        assert_eq!(SUGGESTED_CODE_WORDS, 3, "spoken mode");
        assert_eq!(code_from_entropy(&[]), "");
    }

    fn sha256(bytes: &[u8]) -> [u8; 32] {
        use sha2::{Digest, Sha256};
        Sha256::digest(bytes).into()
    }

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }
}
