//! Shared wire types for the Sounding — the frozen contract between `relayd`,
//! `crates/core`, and the browser app (`web-rs`).
//!
//! Everything on both sides of the wire builds against it, so changing
//! anything here is a contract change for all of them.
//!
//! What lives here is only what two of those three sides must agree on. The
//! relay's Postgres row types do not: they are relayd's business, and putting
//! them here would make every schema decision a contract change.
//!
//! # Wire layout
//!
//! A Sounding's WebSocket carries two kinds of frames:
//!
//! - **Text frames**: JSON-serialized [`ClientMsg`] / [`ServerMsg`] control
//!   messages (internally tagged: a `"type"` field names the variant).
//! - **Binary frames**: [`Envelope`]-encoded opaque 2PC protocol payloads,
//!   relayed verbatim to the peer. The relay never inspects the payload; the
//!   [`Opaque`] wrapper's redacting `Debug` keeps payload bytes out of logs by
//!   construction.
//!
//! Envelope binary layout (little-endian):
//!
//! ```text
//! offset 0..8   seq      u64 LE, per (from → to) direction, starting at 0
//! offset 8      from     u8, party index (0 = Initiator, 1 = Respondent)
//! offset 9..    payload  raw polytune frame bytes
//! ```
//!
//! The *sender* assigns `seq` (monotonic per direction, no gaps); the receiver
//! deduplicates and asserts ordering. The relay preserves per-direction FIFO
//! order and never re-frames. The numbering belongs to the *connection*, not
//! to the Sounding or the attempt, and both directions of a pair restart at 0
//! whenever either connection is replaced — see "Binding, reconnect and
//! retry" below, which is where that rule earns its keep.
//!
//! The first two frames of every attempt are the PAKE handshake and the
//! frames after them are sealed under the key it produces — see [`pake`],
//! which owns that whole layer. To the relay this changes nothing: the
//! payloads were opaque before and are opaque now.
//!
//! # Binding, reconnect and retry
//!
//! A capability token binds a slot **while that slot is live**, not forever
//! (`docs/protocol.md` §6). A second *concurrent* [`ClientMsg::Hello`] with
//! the same token is refused with [`ErrorCode::SlotTaken`]; once the
//! connection is gone the same token re-auths and resumes the Sounding. That
//! is what makes the token resumable in the product's sense (`docs/product.md` §4,
//! "joiner gets a resumable client token") and what lets both clients recover
//! from a relay that died mid-`RUNNING`.
//!
//! The rules a client can rely on:
//!
//! - Every successful auth answers with [`ServerMsg::Welcome`], first
//!   connection or rejoin. It carries the party, the state, whether the peer
//!   is present, the client's [`Role`], the current `attempt`, and the seconds
//!   left before expiry. Nothing else is needed to rebuild the UI. It is the
//!   first frame on the connection by construction: relayd queues it under
//!   the room lock, before the peer's bind can see the new connection, so
//!   nothing the peer's arrival queues (`PeerJoined`, the attempt's `State`)
//!   can get in front of it.
//! - A `RUNNING` attempt that loses either connection before any output goes
//!   back to `LOBBY` ([`Transition::Retry`]) and the attempt counter goes up.
//!   The counter is the *server's*: it lives in Postgres, so a relayd restart
//!   cannot hand a client a fourth attempt.
//! - A client that reports [`ClientMsg::HandshakeFailed`] before it goes gets
//!   the same return to `LOBBY` with the attempt counter left alone
//!   ([`Transition::HandshakeRetry`]), so a retyped code resumes the *same*
//!   attempt. relayd is generous about this up to
//!   [`PAKE_MAX_FAILURES_PER_SOUNDING`] per room — one budget, no per-attempt
//!   dimension — and past it the disconnect spends an attempt as usual.
//! - A client that reports [`ClientMsg::Confirmed`] has done the opposite: key
//!   confirmation succeeded and it is about to ask a human for a Bound. The
//!   relay counts it, and from then on does not believe the *other* party's
//!   [`ClientMsg::HandshakeFailed`] for that attempt (confirmation is mutual).
//! - A Respondent that reports [`ClientMsg::OutputReleased`] is about to send
//!   the frame that lets the Initiator compute the result. A run that dies
//!   after that and before any ack ends `PARTIAL`
//!   ([`Transition::DroppedAfterRelease`]), never back in the `LOBBY`: a fresh
//!   attempt would be a second comparison against the same Respondent.
//! - `seq` is the *sender's connection's* numbering, so it restarts at 0 on
//!   every new connection — and a party that keeps its connection while the
//!   peer reopens theirs must restart *both* directions of that pair at 0 when
//!   it sees [`ServerMsg::PeerJoined`]. The relay sends that message before it
//!   can forward anything from the new connection, so it is the boundary. A
//!   survivor that went on numbering from where the dead connection left off
//!   would have its frames rejected as gapped by the peer's fresh receive
//!   side, and would itself drop the peer's first frame as a duplicate: both
//!   sides hang, and neither is wrong on its own reading of the old rule.
//! - Reconnecting into a higher `attempt` means the old attempt is dead:
//!   discard the engine, the [`TranscriptHasher`] and the session keys, and
//!   run a fresh handshake from [`pake::PAKE_SEQ`].
//! - When [`MAX_ATTEMPTS`] is spent the Sounding is `ABANDONED`
//!   ([`Transition::AttemptsExhausted`]).
//!
//! # Endpoints (served by `relayd`)
//!
//! REST bodies are JSON. Every endpoint below except create authenticates with
//! `Authorization: Bearer <capability token>` ([`BEARER_PREFIX`]) — never a
//! query parameter, which would land the capability in access logs. Non-2xx
//! replies carry dropshot's error body — `{error_code, message, request_id}`,
//! with this crate's [`ErrorCode`] vocabulary riding `error_code` — one shape
//! for the handlers, the router and the channel's pre-upgrade failures alike
//! (`api/relay`'s `error` module owns the mapping).
//!
//! - `POST /api/soundings` ([`SOUNDINGS_PATH`]) — [`CreateSoundingRequest`] →
//!   [`CreateSoundingResponse`], HTTP 200.
//! - `GET  /api/soundings/{id}/info` ([`info_path`]) → [`SessionInfo`]. Does
//!   not bind a slot.
//! - `POST /api/soundings/{id}/cancel` ([`cancel_path`], Initiator) →
//!   [`SoundingStatus`] `CANCELLED`.
//! - `POST /api/soundings/{id}/decline` ([`decline_path`], Respondent) →
//!   [`SoundingStatus`] `ABANDONED`.
//! - `POST /api/soundings/{id}/settle` ([`settle_path`], [`SettleRequest`],
//!   the operator token, the accounting token, or the creator key where no
//!   accounting token is configured) → [`SoundingStatus`] `READY` or `VOID`.
//! - `GET  /api/soundings/{id}/ws` ([`ws_path`]) → WebSocket upgrade. The
//!   first client message MUST be a text [`ClientMsg::Hello`]; the server
//!   replies [`ServerMsg::Welcome`] or [`ServerMsg::Error`] + close.
//! - `GET /` and static assets → the built web shell (`web/dist`).
//! - The invite link is [`join_url`]: `{base}/s/{sounding_id}#{join_secret}`
//!   — the secret rides the fragment so it never reaches server logs. The
//!   creator's *browser* may append the code to that fragment
//!   ([`fragment`]); nothing server-side ever does, which is why [`join_url`]
//!   has no code parameter and never will.

use std::fmt;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub mod metrics;

// The cryptographic layer, whole: the four modules and the types they are
// spelled in stand in `sounding-protocol-core` on their own, and every path
// that ever resolved here still does.
pub use sounding_protocol_core::{
    CircuitVariant, ENVELOPE_HEADER_BYTES, Envelope, EnvelopeDecodeError, FIRST_ATTEMPT, MAX_BOUND,
    MIN_BOUND, Opaque, Party, Role, fragment, is_valid_bound, pake, sas, transcript,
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

/// Largest single frame the relay accepts. The largest measured polytune frame
/// is 142 892 B (`docs/protocol.md` §4); this leaves ~1.8× headroom.
pub const MAX_FRAME_BYTES: usize = 256 * 1024;

/// Per-direction relay buffer cap. A full run carries ~628 KB in the heavier
/// direction (`docs/protocol.md` §4); 4 MB absorbs a retry without spilling to disk.
/// Overflow terminates the Sounding as `ABANDONED` — never spills to disk.
pub const MAX_BUFFERED_BYTES_PER_DIRECTION: usize = 4 * 1024 * 1024;

/// Seconds a party waits for the peer's result-ack before the Outcome becomes
/// `PARTIAL` (`docs/product.md` §3).
pub const ACK_GRACE_SECONDS: u64 = 30;

/// Protocol attempts one Sounding may spend before it is `ABANDONED`
/// (`docs/product.md` §3: "allow retry … up to 3 attempts").
pub const MAX_ATTEMPTS: u32 = 3;

/// Retries left after `attempt`. Saturates: a caller that has already spent
/// its budget is never offered a negative one.
pub fn attempts_remaining(attempt: u32) -> u32 {
    MAX_ATTEMPTS.saturating_sub(attempt)
}

/// Whether an attempt that died before any output may be retried.
pub fn may_retry(attempt: u32) -> bool {
    attempts_remaining(attempt) > 0
}

/// A room and every byte it holds are discarded this long after the Sounding
/// stops, whether or not it completed (`docs/privacy.md` §1: protocol
/// payloads live in relayd RAM and are gone within an hour).
pub const ROOM_GC_SECONDS: u64 = 3600;

/// Days an outcome record and its session metadata survive after a terminal
/// state, then hard-DELETE (`docs/privacy.md` §1).
pub const OUTCOME_RETENTION_DAYS: u32 = 30;

/// Days an `EXPIRED` or `VOID` row survives — shorter, because nothing
/// happened worth adjudicating (`docs/privacy.md` §1).
pub const UNUSED_RETENTION_DAYS: u32 = 7;

/// Sounding lifecycle states (`docs/product.md` §3). Serialized in
/// SCREAMING_SNAKE_CASE to match the docs' vocabulary.
///
/// `COMPLETED`, `PARTIAL`, `EXPIRED` and `ABANDONED` are the four Outcomes of
/// the glossary; `VOID` (payment never landed) and `CANCELLED` (Initiator
/// pulled the plug pre-`RUNNING`) are stops that never produced one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SoundingState {
    Draft,
    Ready,
    Lobby,
    Running,
    Completed,
    Partial,
    Expired,
    Void,
    Cancelled,
    Abandoned,
}

impl SoundingState {
    /// Every state, in lifecycle order. Lets callers (and tests) iterate the
    /// closed set.
    pub const ALL: [SoundingState; 10] = [
        SoundingState::Draft,
        SoundingState::Ready,
        SoundingState::Lobby,
        SoundingState::Running,
        SoundingState::Completed,
        SoundingState::Partial,
        SoundingState::Expired,
        SoundingState::Void,
        SoundingState::Cancelled,
        SoundingState::Abandoned,
    ];

    /// The wire spelling, also used as the `from`/`to` metric label value
    /// (see [`metrics`]).
    pub fn as_str(self) -> &'static str {
        match self {
            SoundingState::Draft => "DRAFT",
            SoundingState::Ready => "READY",
            SoundingState::Lobby => "LOBBY",
            SoundingState::Running => "RUNNING",
            SoundingState::Completed => "COMPLETED",
            SoundingState::Partial => "PARTIAL",
            SoundingState::Expired => "EXPIRED",
            SoundingState::Void => "VOID",
            SoundingState::Cancelled => "CANCELLED",
            SoundingState::Abandoned => "ABANDONED",
        }
    }

    /// The state this Sounding lands in when `transition` fires, or `None` if
    /// that transition is illegal here. The table is [`TRANSITIONS`].
    pub fn apply(self, transition: Transition) -> Option<SoundingState> {
        TRANSITIONS
            .iter()
            .find(|(from, t, _)| *from == self && *t == transition)
            .map(|(_, _, to)| *to)
    }

    /// Whether *some* transition leads from here to `to`. Cheap guard for a
    /// store that has a target state in hand; prefer [`apply`](Self::apply),
    /// which also names the reason.
    pub fn can_transition_to(self, to: SoundingState) -> bool {
        TRANSITIONS
            .iter()
            .any(|(from, _, target)| *from == self && *target == to)
    }

    /// No transition leads out of this state. Every Outcome is terminal,
    /// `PARTIAL` included: a Sounding runs one comparison, and a party that
    /// may have shown the other side the result is never asked again.
    pub fn is_terminal(self) -> bool {
        !TRANSITIONS.iter().any(|(from, _, _)| *from == self)
    }

    /// This state is one of the four Outcomes in the `docs/overview.md`
    /// glossary, i.e. the Sounding ran (or expired) and both parties are owed
    /// an outcome screen and an outcome record.
    pub fn is_outcome(self) -> bool {
        matches!(
            self,
            SoundingState::Completed
                | SoundingState::Partial
                | SoundingState::Expired
                | SoundingState::Abandoned
        )
    }
}

/// Why a Sounding changed state. One per arrow in `docs/product.md` §3; the
/// value is the `reason` metric label (see [`metrics`]) and the vocabulary
/// relayd uses to drive the machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Transition {
    /// Payment settled — or, while the payments feature flag is off, creation
    /// itself: `DRAFT→READY` immediately.
    Pay,
    /// Checkout failed or was abandoned.
    PaymentFailed,
    /// Initiator cancelled before `RUNNING`.
    Cancel,
    /// Respondent bound the join secret for the first time.
    RespondentJoined,
    /// Respondent declined at the consent screen (`docs/product.md` §4).
    Decline,
    /// Both slots are live, so a protocol attempt can start.
    BothConnected,
    /// Both parties' result-acks are recorded.
    BothAcked,
    /// One party acked; the other stayed away past [`ACK_GRACE_SECONDS`].
    AckGraceExpired,
    /// The attempt died after the Respondent said it was releasing its output
    /// ([`ClientMsg::OutputReleased`]) and before either party acked. From
    /// that point the Initiator can compute the result, so a fresh attempt
    /// would be a second comparison against the same Respondent: the
    /// Sounding ends `PARTIAL` instead of going back to the lobby.
    DroppedAfterRelease,
    /// The attempt died before any output; a fresh attempt is allowed.
    Retry,
    /// The attempt died before any output *and* the client said why:
    /// [`ClientMsg::HandshakeFailed`], i.e. the two sides typed different
    /// codes. The pair goes back to the `LOBBY` to retype it **without**
    /// spending one of [`MAX_ATTEMPTS`] — a typo must not cost a metered
    /// attempt.
    ///
    /// relayd absorbs [`PAKE_MAX_FAILURES_PER_SOUNDING`] of these per room —
    /// one budget, counted per room and nowhere else; past it, the same
    /// disconnect is an ordinary [`Transition::Retry`]. It is a permissive
    /// backstop for honest users, never a security mechanism: the relay
    /// cannot check the claim, and is not asked to.
    HandshakeRetry,
    /// The attempt died before any output and [`MAX_ATTEMPTS`] is spent.
    AttemptsExhausted,
    /// TTL swept the Sounding.
    Expire,
    /// The relay killed the session: buffer overflow or protocol violation
    /// (`docs/design-decisions.md` — overflow ends the Sounding as `ABANDONED`).
    Fault,
}

impl Transition {
    pub const ALL: [Transition; 14] = [
        Transition::Pay,
        Transition::PaymentFailed,
        Transition::Cancel,
        Transition::RespondentJoined,
        Transition::Decline,
        Transition::BothConnected,
        Transition::BothAcked,
        Transition::AckGraceExpired,
        Transition::DroppedAfterRelease,
        Transition::Retry,
        Transition::HandshakeRetry,
        Transition::AttemptsExhausted,
        Transition::Expire,
        Transition::Fault,
    ];

    /// The `reason` metric label value; identical to the serde rendering.
    pub fn as_str(self) -> &'static str {
        match self {
            Transition::Pay => "pay",
            Transition::PaymentFailed => "payment_failed",
            Transition::Cancel => "cancel",
            Transition::RespondentJoined => "respondent_joined",
            Transition::Decline => "decline",
            Transition::BothConnected => "both_connected",
            Transition::BothAcked => "both_acked",
            Transition::AckGraceExpired => "ack_grace_expired",
            Transition::DroppedAfterRelease => "dropped_after_release",
            Transition::Retry => "retry",
            Transition::HandshakeRetry => "handshake_retry",
            Transition::AttemptsExhausted => "attempts_exhausted",
            Transition::Expire => "expire",
            Transition::Fault => "fault",
        }
    }
}

/// The legal-transition table: `docs/product.md` §3's arrows, exhaustively. A
/// `(from, transition, to)` triple absent from this table is a bug in the
/// caller, not a state the store may write.
pub const TRANSITIONS: &[(SoundingState, Transition, SoundingState)] = {
    use SoundingState::*;
    use Transition::*;
    &[
        (Draft, Pay, Ready),
        (Draft, PaymentFailed, Void),
        // An unpaid Sounding that simply rots is `VOID`, not `EXPIRED`: no
        // link was ever handed out and there is nothing to refund.
        (Draft, Expire, Void),
        (Draft, Cancel, Cancelled),
        (Ready, RespondentJoined, Lobby),
        (Ready, Decline, Abandoned),
        (Ready, Expire, Expired),
        (Ready, Cancel, Cancelled),
        (Lobby, BothConnected, Running),
        (Lobby, Decline, Abandoned),
        (Lobby, Expire, Expired),
        (Lobby, Cancel, Cancelled),
        (Lobby, Fault, Abandoned),
        (Running, BothAcked, Completed),
        (Running, AckGraceExpired, Partial),
        // A disconnect after the Respondent released its output and before
        // any ack: the Initiator may hold the result, so no fresh attempt.
        (Running, DroppedAfterRelease, Partial),
        // Disconnect before any output: back to the lobby for a fresh attempt.
        (Running, Retry, Lobby),
        // The same disconnect, reported as a failed key confirmation: back to
        // the lobby to retype the code, on the same attempt.
        (Running, HandshakeRetry, Lobby),
        (Running, AttemptsExhausted, Abandoned),
        (Running, Fault, Abandoned),
        // A run nobody is holding: a relay that died mid-attempt leaves the row
        // `RUNNING` with no socket on either side. Past the TTL, and only
        // while nobody is connected and no result-ack is pending, the sweeper
        // ends it like a `LOBBY` that timed out.
        (Running, Expire, Expired),
    ]
};

/// Control messages, client → server, as WebSocket text frames.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMsg {
    /// Must be the first message on the socket. `token` is the `creator_key`
    /// (Initiator) or `join_secret` (Respondent); the server infers the role
    /// and binds one live socket per party: a second socket for a slot whose
    /// socket is still live is refused (`slot_taken`), and a dead slot
    /// authenticates again.
    Hello { token: String },
    /// Sent once the client has obtained the result bit. The Sounding is
    /// `COMPLETED` when both acks are recorded; a missing second ack after
    /// [`ACK_GRACE_SECONDS`] makes it `PARTIAL`.
    ///
    /// `mac` is [`result_ack_mac`] over this party's own capability token, so
    /// neither the peer nor a bystander can ack on its behalf, and the ack is
    /// pinned to one transcript of one attempt. relayd rejects a mismatch with
    /// [`ErrorCode::ProtocolViolation`] rather than recording the ack.
    ResultAck {
        attempt: u32,
        transcript_hash: TranscriptHash,
        mac: AckMac,
    },
    /// Sent, immediately before this client closes the socket, when key
    /// confirmation failed ([`pake::HandshakeError::CodeMismatch`]) — i.e. the
    /// two sides typed different codes, or somebody in the middle guessed
    /// wrong. The client will retry the *same* attempt with a re-typed code.
    ///
    /// This exists so relayd can tell that disconnect apart from a mid-2PC
    /// death, which spends one of [`MAX_ATTEMPTS`]. A typo must not cost a
    /// metered attempt.
    ///
    /// **Chosen over a WebSocket close code**: close codes in the application
    /// range are a second, parallel vocabulary to the one relayd already
    /// parses, they are dropped whenever
    /// the socket dies badly or an intermediary rewrites the close, and they
    /// cannot be logged, counted and tested through the same path as every
    /// other client message. A control frame arrives in order, in band, and
    /// is already covered by the malformed-message handling.
    ///
    /// It carries nothing but the attempt: **never** the code, never a hash of
    /// the code, never a count that a relay could use to tell how close a
    /// human is to their lockout. The relay is the adversary this whole
    /// exchange exists to defeat.
    ///
    /// relayd's own tolerance is [`PAKE_MAX_FAILURES_PER_SOUNDING`] of these
    /// per room before it stops being generous and lets further retries spend
    /// attempts — a permissive backstop for honest users, never the security
    /// argument. The security argument is the client-side lockout at the same
    /// constant, which is the only one an adversarial relay cannot relax.
    HandshakeFailed { attempt: u32 },
    /// Sent, immediately after key confirmation succeeded, by a client that is
    /// about to enter its Bound. The mirror image of
    /// [`ClientMsg::HandshakeFailed`], and volunteered on exactly the same
    /// terms.
    ///
    /// It exists because the relay cannot see confirmation rounds for itself.
    /// The envelope `seq` is the *socket's* numbering and does not restart when
    /// a browser retries a handshake over the same connection, so retry
    /// handshake frames are indistinguishable from engine frames on the wire. A client that wants
    /// the relay to know says so, in band, the way it already says the
    /// opposite.
    ///
    /// It carries nothing but the attempt: **never** the code, never a hash of
    /// the code, never a count of how many times this client has tried. The
    /// relay is the adversary this whole exchange exists to defeat.
    ///
    /// relayd counts it into [`metrics::HANDSHAKE_CONFIRMS_TOTAL`] and checks it
    /// against the running attempt exactly as it checks a failure report. It
    /// does not **verify** it — it cannot; the message carries no evidence by
    /// construction — and no peer ever sees it: a party's own `confirm`
    /// resolving already proves the counterparty participated with matching
    /// words.
    ///
    /// The state machine turns on it in one way only. Key confirmation is
    /// mutual, so once one party has confirmed an attempt, the *other* party's
    /// [`ClientMsg::HandshakeFailed`] for that attempt is not believed: its
    /// disconnect is an ordinary one, never a free
    /// [`Transition::HandshakeRetry`]. Sending it costs the sender nothing:
    /// all it does is stop the counterparty's later failure claim for the same
    /// attempt from buying a free retry.
    Confirmed { attempt: u32 },
    /// Sent by the Respondent immediately before the engine frame that lets
    /// the Initiator compute the result: the Respondent's output-wire shares
    /// (the Initiator is always the evaluator). From that frame on, a fresh
    /// attempt would be a second comparison against this Respondent, so relayd
    /// ends a run that then dies without an ack as `PARTIAL`
    /// ([`Transition::DroppedAfterRelease`]) instead of retrying it.
    ///
    /// It goes out on the same socket as the frame, before it, and relayd
    /// handles a socket's text and binary messages in one ordered loop, so the
    /// release is recorded before the frame is forwarded.
    ///
    /// It carries nothing but the attempt: never a share, never a hash of one.
    /// relayd cannot verify it and does not need to: a Respondent that sends
    /// it early only ends its own Sounding sooner, and the Respondent's own
    /// client refuses a further comparison regardless
    /// (`sounding_core::release`).
    OutputReleased { attempt: u32 },
}

/// Machine-readable error codes, shared by the WebSocket's
/// [`ServerMsg::Error`] and the REST error body.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    SoundingNotFound,
    InvalidToken,
    /// Single-bind-while-live violation: this token's slot already has a
    /// *live* connection (`docs/protocol.md` §6). A dead slot re-auths.
    SlotTaken,
    /// A REST body failed validation — see [`CreateSoundingError`].
    InvalidRequest,
    /// The Sounding's TTL passed; it is `EXPIRED`.
    SoundingExpired,
    /// Legal request, wrong lifecycle state (cancelling a `RUNNING` Sounding,
    /// joining a terminal one). The transition table is [`TRANSITIONS`].
    WrongState,
    /// A frame exceeded [`MAX_FRAME_BYTES`] or a direction exceeded
    /// [`MAX_BUFFERED_BYTES_PER_DIRECTION`].
    BufferOverflow,
    /// Malformed message, out-of-order Hello, binary frame before RUNNING, etc.
    ProtocolViolation,
    /// Too many requests or connections from this client's address
    /// (relayd's per-IP limits). Retry after the `Retry-After` the refusal
    /// carries; nothing about the Sounding changed.
    RateLimited,
}

impl ErrorCode {
    /// Every code, so callers (and tests) can iterate the closed set.
    pub const ALL: [ErrorCode; 9] = [
        ErrorCode::SoundingNotFound,
        ErrorCode::InvalidToken,
        ErrorCode::SlotTaken,
        ErrorCode::InvalidRequest,
        ErrorCode::SoundingExpired,
        ErrorCode::WrongState,
        ErrorCode::BufferOverflow,
        ErrorCode::ProtocolViolation,
        ErrorCode::RateLimited,
    ];

    /// The wire spelling, identical to the serde rendering (pinned by test).
    ///
    /// The REST error body carries this code as a plain string in dropshot's
    /// `error_code` field, so there has to be one place
    /// that spells it and it has to be this one.
    pub fn as_str(self) -> &'static str {
        match self {
            ErrorCode::SoundingNotFound => "sounding_not_found",
            ErrorCode::InvalidToken => "invalid_token",
            ErrorCode::SlotTaken => "slot_taken",
            ErrorCode::InvalidRequest => "invalid_request",
            ErrorCode::SoundingExpired => "sounding_expired",
            ErrorCode::WrongState => "wrong_state",
            ErrorCode::BufferOverflow => "buffer_overflow",
            ErrorCode::ProtocolViolation => "protocol_violation",
            ErrorCode::RateLimited => "rate_limited",
        }
    }
}

/// Control messages, server → client, as WebSocket text frames.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMsg {
    /// Successful auth reply to `Hello`, on a first connection and on every
    /// rejoin alike — a client that reconnects learns everything it needs from
    /// this one message.
    Welcome {
        party: Party,
        state: SoundingState,
        peer_present: bool,
        /// This client's role, i.e. which Bound it will be asked for. The
        /// client must take it from here and infer it from nothing else
        /// (`docs/protocol.md` §5).
        role: Role,
        /// The attempt now in progress (or about to start). A client that
        /// reconnects into a higher number knows its earlier attempt is dead:
        /// discard any engine state and start over.
        attempt: u32,
        expires_in_seconds: u64,
    },
    PeerJoined,
    PeerLeft,
    /// State transition announcement (both present ⇒ `RUNNING`, both acked ⇒
    /// `COMPLETED`, grace expired ⇒ `PARTIAL`, …), carrying the attempt it
    /// belongs to. `RUNNING` with a new attempt number is the signal to
    /// restart the engine and the transcript hasher.
    State {
        state: SoundingState,
        attempt: u32,
    },
    Error {
        code: ErrorCode,
        message: String,
    },
}

/// Default time a Sounding stays joinable (`docs/product.md` §2, step 1).
pub const DEFAULT_EXPIRY_SECONDS: u64 = 72 * 3600;

/// Longest expiry the API accepts. The paid page itself offers none: its
/// Soundings last a fixed hour.
pub const MAX_EXPIRY_SECONDS: u64 = 7 * 24 * 3600;

/// Shortest expiry the API accepts. One second, deliberately: the paid page
/// asks for a fixed hour, but the integration tests need to drive a real TTL
/// sweep to `EXPIRED` without sleeping for minutes.
pub const MIN_EXPIRY_SECONDS: u64 = 1;

/// `POST /api/soundings` body. Only the role is required; the expiry carries
/// the product's default so a minimal client can post `{"role":"ceiling"}`.
///
/// There is deliberately no free text here — no label and no self-declared
/// inviter name — because context travels out of band with the invite link
/// and a self-declared name on an unauthenticated invite is a spoofing
/// surface dressed up as trust. Nothing a human types about the *Sounding*
/// reaches us — only the role, the expiry, and hashes of the
/// capability tokens (`docs/privacy.md` §1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CreateSoundingRequest {
    /// Which Bound the *Initiator* holds. The Respondent gets the other.
    pub role: Role,
    #[serde(default = "default_expiry_seconds")]
    pub expiry_seconds: u64,
}

fn default_expiry_seconds() -> u64 {
    DEFAULT_EXPIRY_SECONDS
}

impl CreateSoundingRequest {
    /// A request carrying nothing but the role, i.e. every product default.
    pub fn new(role: Role) -> CreateSoundingRequest {
        CreateSoundingRequest {
            role,
            expiry_seconds: DEFAULT_EXPIRY_SECONDS,
        }
    }

    /// Applies the product's limits. Both sides run this: the web shell to
    /// give a human a decent message, relayd because it trusts no client.
    pub fn validate(&self) -> Result<(), CreateSoundingError> {
        if self.expiry_seconds < MIN_EXPIRY_SECONDS {
            return Err(CreateSoundingError::ExpiryTooShort);
        }
        if self.expiry_seconds > MAX_EXPIRY_SECONDS {
            return Err(CreateSoundingError::ExpiryTooLong);
        }
        Ok(())
    }
}

/// Why a [`CreateSoundingRequest`] was refused. Rendered into a refusal
/// carrying [`ErrorCode::InvalidRequest`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreateSoundingError {
    ExpiryTooShort,
    ExpiryTooLong,
}

impl fmt::Display for CreateSoundingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CreateSoundingError::ExpiryTooShort => {
                write!(f, "expiry must be at least {MIN_EXPIRY_SECONDS} second")
            }
            CreateSoundingError::ExpiryTooLong => {
                write!(f, "expiry may be at most {MAX_EXPIRY_SECONDS} seconds")
            }
        }
    }
}

impl std::error::Error for CreateSoundingError {}

/// Response to `POST /api/soundings`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CreateSoundingResponse {
    pub sounding_id: String,
    /// Initiator's capability token. Shown once; never derivable again.
    pub creator_key: String,
    /// Respondent's capability token; rides the invite URL fragment only.
    pub join_secret: String,
    /// Convenience: the full invite link, per [`join_url`].
    pub join_url: String,
    /// The state the Sounding was created in. `READY` while payments are
    /// off; `DRAFT` when settlement is still owed — which is how the shell
    /// knows to show the checkout instead of the link page, without ever
    /// being told the server's payments flag.
    pub state: SoundingState,
}

/// How an order settled. The vocabulary is closed and maps one-to-one onto
/// the state machine's payment arrows: an order
/// settles or it does not, and everything else (abandonment, cancellation,
/// expiry) is already some other transition's business.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SettlementOutcome {
    Succeeded,
    Failed,
}

impl SettlementOutcome {
    /// The state-machine arrow this outcome drives out of `DRAFT`.
    pub fn transition(self) -> Transition {
        match self {
            SettlementOutcome::Succeeded => Transition::Pay,
            SettlementOutcome::Failed => Transition::PaymentFailed,
        }
    }
}

/// `POST /api/soundings/{id}/settle` body (see [`settle_path`]). The reply is
/// a [`SoundingStatus`], like cancel/decline: the state the Sounding
/// landed in is the whole answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SettleRequest {
    pub outcome: SettlementOutcome,
}

/// What the join/consent screen may render (`docs/product.md` §2, step 4) —
/// and nothing more. There is no peer identity here, no token, and nothing
/// Bound-adjacent. There is no free text either: the consent screen tells a
/// Respondent what role they hold and what will be revealed, and is honest
/// that it carries no context about the deal, because we hold none.
///
/// Served by `GET /api/soundings/{id}/info` (see [`info_path`]) to a caller
/// that presents a capability token. Reading it does **not** bind a slot:
/// binding happens at WebSocket auth, so a Respondent can read the terms,
/// decline, and never occupy the Sounding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SessionInfo {
    pub sounding_id: String,
    pub state: SoundingState,
    /// Which party the presented token makes the caller.
    pub party: Party,
    /// The caller's own role — the Bound *they* will be asked for.
    pub role: Role,
    /// RFC 3339, UTC. For display.
    pub expires_at: String,
    /// Seconds left, server-computed. For the countdown, so a skewed client
    /// clock cannot make the deadline look wrong (`docs/product.md` §4).
    pub expires_in_seconds: u64,
    pub attempt: u32,
}

/// Reply to cancel, decline and settle: the Sounding's state afterwards.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SoundingStatus {
    pub sounding_id: String,
    pub state: SoundingState,
}

/// Collection path: `POST` creates a Sounding.
pub const SOUNDINGS_PATH: &str = "/api/soundings";

/// Capability tokens travel in `Authorization: Bearer <token>` — never in a
/// query string, which would put them in access logs
/// (`docs/privacy.md` §1).
pub const BEARER_PREFIX: &str = "Bearer ";

/// Path of the public "what we store" page (`docs/product.md` §2, step 4;
/// `docs/privacy.md` §3). The consent screen links here. The about pages
/// share the `/about/` directory, each a directory of its own.
pub const PRIVACY_PATH: &str = "/about/privacy";

/// Path of the public security-model page — the privacy page's companion:
/// the design's guarantees and honest limitations, sourced from
/// `docs/protocol.md` §3/§6/§7. No copy behind this path may claim "even
/// we can't sit in the middle" before the external review; the embargo is
/// itself test-pinned in the web shell.
pub const SECURITY_PATH: &str = "/about/security";

/// Path of the "How it works" page: the animated walk through a Sounding
/// (`web/how/`). Not in the published contract: no client but the web app
/// links to it.
pub const HOW_PATH: &str = "/about/how";

/// WebSocket path for a Sounding, relative to the relayd origin.
pub fn ws_path(sounding_id: &str) -> String {
    format!("/api/soundings/{sounding_id}/ws")
}

/// `GET` — [`SessionInfo`] for the consent screen and the link page.
pub fn info_path(sounding_id: &str) -> String {
    format!("/api/soundings/{sounding_id}/info")
}

/// `POST` — Initiator pulls a pre-`RUNNING` Sounding: `CANCELLED`.
pub fn cancel_path(sounding_id: &str) -> String {
    format!("/api/soundings/{sounding_id}/cancel")
}

/// `POST` — Respondent declines at the consent screen: `ABANDONED`.
pub fn decline_path(sounding_id: &str) -> String {
    format!("/api/soundings/{sounding_id}/decline")
}

/// `POST` — settles the order a `DRAFT` Sounding *is* ([`SettleRequest`] →
/// [`SoundingStatus`]). Webhook-shaped: an event about an order, authorized
/// by a capability — the operator token (the house client), the accounting
/// service's token (broker mode), or the creator key (the stub checkout's
/// buttons) on a deployment with no accounting token configured, since
/// create is unauthenticated. A provider's signed webhook would be one more
/// authorization behind the same seam. Any other token is refused. The join
/// secret settles nothing: a Respondent is never a payer.
pub fn settle_path(sounding_id: &str) -> String {
    format!("/api/soundings/{sounding_id}/settle")
}

/// Path of the join/consent page for a Sounding. The id is a path segment,
/// not a query parameter: query strings reach access logs and referrers, and
/// this URL gets pasted into other people's chat windows.
pub fn join_path(sounding_id: &str) -> String {
    format!("/s/{sounding_id}")
}

/// The invite link (`docs/privacy.md` §2.1). The `join_secret` is in the
/// fragment: browsers never send fragments over the wire, so it cannot reach
/// server logs.
pub fn join_url(base: &str, sounding_id: &str, join_secret: &str) -> String {
    format!("{base}{}#{join_secret}", join_path(sounding_id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_serialization_matches_pack_vocabulary() {
        for (state, name) in [
            (SoundingState::Draft, "\"DRAFT\""),
            (SoundingState::Ready, "\"READY\""),
            (SoundingState::Lobby, "\"LOBBY\""),
            (SoundingState::Running, "\"RUNNING\""),
            (SoundingState::Completed, "\"COMPLETED\""),
            (SoundingState::Partial, "\"PARTIAL\""),
            (SoundingState::Expired, "\"EXPIRED\""),
            (SoundingState::Void, "\"VOID\""),
            (SoundingState::Cancelled, "\"CANCELLED\""),
            (SoundingState::Abandoned, "\"ABANDONED\""),
        ] {
            assert_eq!(serde_json::to_string(&state).unwrap(), name);
            assert_eq!(serde_json::from_str::<SoundingState>(name).unwrap(), state);
        }
        // The set is closed: every state the product spec names, and no others.
        assert_eq!(SoundingState::ALL.len(), 10);
    }

    #[test]
    fn state_and_transition_labels_match_their_serde_renderings() {
        // relayd emits these as metric label values; the wire and the metrics
        // must not drift apart.
        for state in SoundingState::ALL {
            assert_eq!(
                serde_json::to_string(&state).unwrap(),
                format!("\"{}\"", state.as_str())
            );
        }
        for transition in Transition::ALL {
            assert_eq!(
                serde_json::to_string(&transition).unwrap(),
                format!("\"{}\"", transition.as_str())
            );
        }
        // The REST error body carries the code as a plain string, so the same
        // rule holds for one more set.
        for code in ErrorCode::ALL {
            assert_eq!(
                serde_json::to_string(&code).unwrap(),
                format!("\"{}\"", code.as_str())
            );
        }
        assert_eq!(ErrorCode::ALL.len(), 9);
    }

    #[test]
    fn transition_table_matches_the_product_spec() {
        use SoundingState::*;
        use Transition::*;
        // `docs/product.md` §3, one row per arrow. Anything not listed is illegal.
        let expected = [
            (Draft, Pay, Ready),
            (Draft, PaymentFailed, Void),
            (Draft, Expire, Void),
            (Draft, Cancel, Cancelled),
            (Ready, RespondentJoined, Lobby),
            (Ready, Decline, Abandoned),
            (Ready, Expire, Expired),
            (Ready, Cancel, Cancelled),
            (Lobby, BothConnected, Running),
            (Lobby, Decline, Abandoned),
            (Lobby, Expire, Expired),
            (Lobby, Cancel, Cancelled),
            (Lobby, Fault, Abandoned),
            (Running, BothAcked, Completed),
            (Running, AckGraceExpired, Partial),
            (Running, DroppedAfterRelease, Partial),
            (Running, Retry, Lobby),
            (Running, HandshakeRetry, Lobby),
            (Running, AttemptsExhausted, Abandoned),
            (Running, Fault, Abandoned),
            (Running, Expire, Expired),
        ];
        assert_eq!(TRANSITIONS, expected.as_slice());
        for (from, transition, to) in expected {
            assert_eq!(from.apply(transition), Some(to));
            assert!(from.can_transition_to(to));
        }
    }

    #[test]
    fn illegal_transitions_are_rejected() {
        assert_eq!(SoundingState::Ready.apply(Transition::BothAcked), None);
        assert_eq!(SoundingState::Completed.apply(Transition::Retry), None);
        // A Sounding never leaves RUNNING for READY, and never un-cancels.
        assert!(!SoundingState::Running.can_transition_to(SoundingState::Ready));
        assert!(!SoundingState::Cancelled.can_transition_to(SoundingState::Lobby));
        // COMPLETED is not reachable from LOBBY without a RUNNING attempt.
        assert!(!SoundingState::Lobby.can_transition_to(SoundingState::Completed));
    }

    #[test]
    fn terminal_states_have_no_exit_and_every_outcome_is_terminal() {
        for state in SoundingState::ALL {
            let has_exit = TRANSITIONS.iter().any(|(from, _, _)| *from == state);
            assert_eq!(state.is_terminal(), !has_exit, "{state:?}");
        }
        // PARTIAL is final: no arrow leads back to the lobby.
        assert!(SoundingState::Partial.is_outcome());
        for state in [
            SoundingState::Partial,
            SoundingState::Completed,
            SoundingState::Expired,
            SoundingState::Void,
            SoundingState::Cancelled,
            SoundingState::Abandoned,
        ] {
            assert!(state.is_terminal(), "{state:?}");
        }
        // Outcomes per the glossary: VOID/CANCELLED are stops, not Outcomes.
        assert!(!SoundingState::Void.is_outcome());
        assert!(!SoundingState::Cancelled.is_outcome());
        assert!(SoundingState::Completed.is_outcome());
        assert!(SoundingState::Expired.is_outcome());
        assert!(SoundingState::Abandoned.is_outcome());
    }

    #[test]
    fn attempts_are_capped_at_three() {
        assert_eq!(MAX_ATTEMPTS, 3);
        assert_eq!(FIRST_ATTEMPT, 1);
        assert_eq!(attempts_remaining(1), 2);
        assert_eq!(attempts_remaining(3), 0);
        // A fourth attempt is never offered, and the counter cannot underflow.
        assert_eq!(attempts_remaining(4), 0);
        assert!(may_retry(1));
        assert!(may_retry(2));
        assert!(!may_retry(3));
    }

    #[test]
    fn client_msg_json_shapes_are_frozen() {
        // Exact JSON shapes: `contract/ws-schema.json` is generated from
        // these, and clients build on the frozen shapes.
        let hello = ClientMsg::Hello {
            token: "tok123".into(),
        };
        assert_eq!(
            serde_json::to_string(&hello).unwrap(),
            r#"{"type":"hello","token":"tok123"}"#
        );
        let ack = ClientMsg::ResultAck {
            attempt: FIRST_ATTEMPT,
            transcript_hash: TranscriptHash::from_bytes([0xab; 32]),
            mac: AckMac::from_bytes([0xcd; 32]),
        };
        assert_eq!(
            serde_json::to_string(&ack).unwrap(),
            format!(
                r#"{{"type":"result_ack","attempt":1,"transcript_hash":"{}","mac":"{}"}}"#,
                "ab".repeat(32),
                "cd".repeat(32)
            )
        );
        let failed = ClientMsg::HandshakeFailed { attempt: 2 };
        assert_eq!(
            serde_json::to_string(&failed).unwrap(),
            r#"{"type":"handshake_failed","attempt":2}"#
        );
        let confirmed = ClientMsg::Confirmed { attempt: 2 };
        assert_eq!(
            serde_json::to_string(&confirmed).unwrap(),
            r#"{"type":"confirmed","attempt":2}"#
        );
        // Both carry the attempt and nothing else — no code, no digest of
        // one, no failure count for the relay to reason about.
        assert_eq!(
            serde_json::from_str::<ClientMsg>(r#"{"type":"handshake_failed","attempt":2}"#)
                .unwrap(),
            failed
        );
        assert_eq!(
            serde_json::from_str::<ClientMsg>(r#"{"type":"confirmed","attempt":2}"#).unwrap(),
            confirmed
        );
        let released = ClientMsg::OutputReleased { attempt: 2 };
        assert_eq!(
            serde_json::to_string(&released).unwrap(),
            r#"{"type":"output_released","attempt":2}"#
        );
        assert_eq!(
            serde_json::from_str::<ClientMsg>(r#"{"type":"output_released","attempt":2}"#).unwrap(),
            released
        );

        let parsed: ClientMsg =
            serde_json::from_str(r#"{"type":"hello","token":"tok123"}"#).unwrap();
        assert_eq!(parsed, hello);
        let round: ClientMsg = serde_json::from_str(&serde_json::to_string(&ack).unwrap()).unwrap();
        assert_eq!(round, ack);
    }

    #[test]
    fn server_msg_json_shapes_are_frozen() {
        let welcome = ServerMsg::Welcome {
            party: Party::Initiator,
            state: SoundingState::Lobby,
            peer_present: false,
            role: Role::Ceiling,
            attempt: FIRST_ATTEMPT,
            expires_in_seconds: 3600,
        };
        assert_eq!(
            serde_json::to_string(&welcome).unwrap(),
            r#"{"type":"welcome","party":"initiator","state":"LOBBY","peer_present":false,"role":"ceiling","attempt":1,"expires_in_seconds":3600}"#
        );
        assert_eq!(
            serde_json::to_string(&ServerMsg::PeerJoined).unwrap(),
            r#"{"type":"peer_joined"}"#
        );
        assert_eq!(
            serde_json::to_string(&ServerMsg::State {
                state: SoundingState::Running,
                attempt: 2,
            })
            .unwrap(),
            r#"{"type":"state","state":"RUNNING","attempt":2}"#
        );
        let err = ServerMsg::Error {
            code: ErrorCode::SlotTaken,
            message: "slot already bound".into(),
        };
        assert_eq!(
            serde_json::to_string(&err).unwrap(),
            r#"{"type":"error","code":"slot_taken","message":"slot already bound"}"#
        );
        let round: ServerMsg = serde_json::from_str(&serde_json::to_string(&err).unwrap()).unwrap();
        assert_eq!(round, err);
    }

    #[test]
    fn create_request_json_shape_is_frozen() {
        let request = CreateSoundingRequest {
            role: Role::Ceiling,
            expiry_seconds: DEFAULT_EXPIRY_SECONDS,
        };
        assert_eq!(
            serde_json::to_string(&request).unwrap(),
            r#"{"role":"ceiling","expiry_seconds":259200}"#
        );
        // Everything but the role is optional; the default is the product's.
        let minimal: CreateSoundingRequest = serde_json::from_str(r#"{"role":"floor"}"#).unwrap();
        assert_eq!(
            minimal,
            CreateSoundingRequest {
                role: Role::Floor,
                expiry_seconds: DEFAULT_EXPIRY_SECONDS,
            }
        );
    }

    #[test]
    fn a_create_request_carries_no_free_text_at_all() {
        // There is no label, self-declared inviter name or currency. A client
        // that still sends them is not accommodated: the text is dropped at
        // the parse, so there is no field for it to reach, no column for it to
        // land in, and nothing to encrypt at rest.
        let stale = r#"{"role":"ceiling","label":"Sr. RE role comp check",
                        "inviter_name":"Dana at Northwind","currency":"USD"}"#;
        let parsed: CreateSoundingRequest = serde_json::from_str(stale).unwrap();
        assert_eq!(parsed, CreateSoundingRequest::new(Role::Ceiling));
        let round = serde_json::to_string(&parsed).unwrap();
        assert!(!round.contains("Dana"), "{round}");
        assert!(!round.contains("label"), "{round}");
        assert!(!round.contains("currency"), "{round}");
    }

    #[test]
    fn create_request_validation_enforces_the_product_limits() {
        let ok = CreateSoundingRequest::new(Role::Ceiling);
        assert_eq!(ok.validate(), Ok(()));
        assert_eq!(DEFAULT_EXPIRY_SECONDS, 72 * 3600);
        assert_eq!(MAX_EXPIRY_SECONDS, 7 * 24 * 3600);

        let too_long = CreateSoundingRequest {
            expiry_seconds: MAX_EXPIRY_SECONDS + 1,
            ..CreateSoundingRequest::new(Role::Ceiling)
        };
        assert_eq!(too_long.validate(), Err(CreateSoundingError::ExpiryTooLong));

        let none = CreateSoundingRequest {
            expiry_seconds: 0,
            ..CreateSoundingRequest::new(Role::Ceiling)
        };
        assert_eq!(none.validate(), Err(CreateSoundingError::ExpiryTooShort));

        // The expiry is the only limit left to enforce: with the free-text
        // fields gone there is nothing else a human types at creation.
        let minimum = CreateSoundingRequest {
            expiry_seconds: MIN_EXPIRY_SECONDS,
            ..CreateSoundingRequest::new(Role::Floor)
        };
        assert_eq!(minimum.validate(), Ok(()));
    }

    #[test]
    fn session_info_json_shape_is_frozen() {
        // What the consent screen may render, and nothing else: no token, no
        // peer identity, no free text, no Bound-adjacent field.
        let info = SessionInfo {
            sounding_id: "abc".into(),
            state: SoundingState::Ready,
            party: Party::Respondent,
            role: Role::Floor,
            expires_at: "2026-08-13T09:00:00Z".into(),
            expires_in_seconds: 3600,
            attempt: FIRST_ATTEMPT,
        };
        assert_eq!(
            serde_json::to_string(&info).unwrap(),
            r#"{"sounding_id":"abc","state":"READY","party":"respondent","role":"floor","expires_at":"2026-08-13T09:00:00Z","expires_in_seconds":3600,"attempt":1}"#
        );
        let back: SessionInfo =
            serde_json::from_str(&serde_json::to_string(&info).unwrap()).unwrap();
        assert_eq!(back, info);
    }

    #[test]
    fn status_shape_is_frozen() {
        let status = SoundingStatus {
            sounding_id: "abc".into(),
            state: SoundingState::Cancelled,
        };
        assert_eq!(
            serde_json::to_string(&status).unwrap(),
            r#"{"sounding_id":"abc","state":"CANCELLED"}"#
        );
    }

    #[test]
    fn rest_paths_are_frozen() {
        assert_eq!(SOUNDINGS_PATH, "/api/soundings");
        assert_eq!(info_path("abc123"), "/api/soundings/abc123/info");
        assert_eq!(cancel_path("abc123"), "/api/soundings/abc123/cancel");
        assert_eq!(decline_path("abc123"), "/api/soundings/abc123/decline");
        assert_eq!(settle_path("abc123"), "/api/soundings/abc123/settle");
        assert_eq!(BEARER_PREFIX, "Bearer ");
        assert_eq!(PRIVACY_PATH, "/about/privacy");
        assert_eq!(SECURITY_PATH, "/about/security");
        assert_eq!(HOW_PATH, "/about/how");
    }

    #[test]
    fn settlement_shapes_are_frozen() {
        // The stub checkout's two buttons and, later, a real provider's
        // webhook handler both drive this one request shape. The outcome
        // vocabulary is closed: an order settles or it does not.
        let succeeded = SettleRequest {
            outcome: SettlementOutcome::Succeeded,
        };
        assert_eq!(
            serde_json::to_string(&succeeded).unwrap(),
            r#"{"outcome":"succeeded"}"#
        );
        let failed = SettleRequest {
            outcome: SettlementOutcome::Failed,
        };
        assert_eq!(
            serde_json::to_string(&failed).unwrap(),
            r#"{"outcome":"failed"}"#
        );
        let round: SettleRequest =
            serde_json::from_str(&serde_json::to_string(&failed).unwrap()).unwrap();
        assert_eq!(round, failed);
        // The reply is `SoundingStatus`, like cancel/decline: the state
        // the Sounding landed in is the whole answer.
        assert_eq!(SettlementOutcome::Succeeded.transition(), Transition::Pay);
        assert_eq!(
            SettlementOutcome::Failed.transition(),
            Transition::PaymentFailed
        );
    }

    #[test]
    fn create_response_round_trips() {
        let resp = CreateSoundingResponse {
            sounding_id: "abc".into(),
            creator_key: "ck".into(),
            join_secret: "js".into(),
            join_url: join_url("http://127.0.0.1:8080", "abc", "js"),
            state: SoundingState::Ready,
        };
        let json = serde_json::to_string(&resp).unwrap();
        let back: CreateSoundingResponse = serde_json::from_str(&json).unwrap();
        assert_eq!(back, resp);
    }

    #[test]
    fn create_response_json_shape_is_frozen() {
        // The shell branches checkout-vs-link on `state` alone: `DRAFT` means
        // an unsettled order waiting on the checkout, `READY` (payments off)
        // means the link page. No client needs to know the payments flag.
        let resp = CreateSoundingResponse {
            sounding_id: "abc".into(),
            creator_key: "ck".into(),
            join_secret: "js".into(),
            join_url: "http://x/s/abc#js".into(),
            state: SoundingState::Draft,
        };
        assert_eq!(
            serde_json::to_string(&resp).unwrap(),
            r#"{"sounding_id":"abc","creator_key":"ck","join_secret":"js","join_url":"http://x/s/abc#js","state":"DRAFT"}"#
        );
    }

    #[test]
    fn url_helpers() {
        assert_eq!(ws_path("abc123"), "/api/soundings/abc123/ws");
        assert_eq!(join_path("abc123"), "/s/abc123");
        assert_eq!(
            join_url("https://example.test", "abc123", "s3cret"),
            "https://example.test/s/abc123#s3cret"
        );
    }
}
