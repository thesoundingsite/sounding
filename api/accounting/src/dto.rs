//! The bodies the accounting API carries.
//!
//! Unlike `sounding-api`, which adds nothing to the wire vocabulary because
//! every type on relayd's endpoints is `sounding-protocol`'s, accounting owns
//! its own: `sounding-protocol` is an engine-workspace crate that builds for
//! wasm and is the *protocol's* vocabulary, and an account has nothing to do
//! with the protocol. The one type borrowed from there is
//! [`sounding_protocol::SoundingState`], because [`AuthorizeResponse`] reports
//! the state relayd's settle left the Sounding in and inventing a second
//! spelling of `READY` would be exactly the mirror this repository deletes.
//!
//! Nothing here carries a Bound, a code, or a result — accounting is further
//! from those than relayd is, and it never sees them at all.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sounding_protocol::SoundingState;

/// `{sounding_id}` — the Sounding an authorize is for.
#[derive(Deserialize, JsonSchema)]
pub struct SoundingPath {
    pub sounding_id: String,
}

/// The address to send a magic link to.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct RequestLinkRequest {
    /// The email address. It is stored (accounts are durable business
    /// records) but never logged: accountingd logs user ids and event names.
    pub email: String,
    /// A signup code, as typed — optional. Needed for an address with no
    /// account while the gate is on; a returning user may bring one for its
    /// credits. A code that does not
    /// exist is refused (`invalid_signup_code`); every other answer is the
    /// same 204, so neither the code's state nor the address's leaks. Never
    /// logged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signup_code: Option<String>,
}

/// The magic-link token from the emailed URL's query-free path.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct VerifyRequest {
    /// The 32-byte token as it appeared in the link, base64url or hex per the
    /// minting side — opaque here. Only its SHA-256 is ever stored, and it is
    /// consumed by this call.
    pub token: String,
}

/// A session, minted by [`crate::AccountingApi::verify`].
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct VerifyResponse {
    /// The bearer token for every subsequent call. The only time it appears
    /// in plaintext anywhere: the server stores its SHA-256 only, exactly as
    /// relayd stores capability tokens.
    pub session_token: String,
    /// RFC 3339, like every timestamp on the relay's wire.
    pub expires_at: String,
    /// The account it belongs to, so a client needs no second call.
    pub account: Account,
    /// Whether the signup code this link carried was applied: `true` when its
    /// credits landed, `false` when somebody else spent it first, absent when
    /// the link carried none. The shell says so plainly rather than letting a
    /// code vanish.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signup_code_applied: Option<bool>,
}

/// What an account holder may see about themselves.
///
/// The whole of it. There is no endpoint that shows one account to another,
/// and none that lists accounts.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct Account {
    /// Opaque id. This is the identifier accountingd logs; the address below
    /// is not.
    pub user_id: String,
    /// The validated address, returned to its own owner and to nobody else.
    pub email: String,
    /// `SUM(delta)` over the credit ledger — the balance, recomputed rather
    /// than stored, because the ledger is the record.
    pub credits: i64,
    /// Whether an out-of-credits ask is already open: feedback newer than the
    /// account's last credit grant and younger than a day. The out-of-credits
    /// screen shows its "sent" line instead of the form while this is true,
    /// and `submit_feedback` answers `rate_limited` for as long.
    pub feedback_pending: bool,
}

/// An signup code, as typed.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct RedeemSignupCodeRequest {
    pub code: String,
}

/// The out-of-credits exchange: what the user asked for, and what they said.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct FeedbackRequest {
    /// "How many more do you want?" — required, and the point of the form:
    /// the request size is what frames the worth question.
    pub requested_credits: u32,
    /// What they sounded out, what worked, what it would be worth.
    pub message: String,
}

/// The result of spending a credit on a Sounding.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct AuthorizeResponse {
    pub sounding_id: String,
    /// The state relayd's settle left it in — `READY` on success. Accounting
    /// reports it rather than asserting it so the shell branches on one
    /// answer instead of two.
    pub state: SoundingState,
    /// The balance after the spend, so the shell need not re-fetch `me`.
    pub credits: i64,
}

/// `{key_id}` — one of the caller's API keys.
#[derive(Deserialize, JsonSchema)]
pub struct ApiKeyPath {
    pub key_id: String,
}

/// What a new API key is for.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct MintApiKeyRequest {
    /// The holder's own words: what the key is for. 1 to 100 characters
    /// after trimming. Shown back to the account holder; never logged.
    pub label: String,
}

/// Who minted or revoked a key, as its account holder may see it: a kind,
/// never an operator's login.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ApiKeyActor {
    /// The account's own signed-in session.
    Session,
    /// One of the account's own keys (named beside this field).
    Key,
    /// An operator, on the account holder's behalf.
    Operator,
}

/// One API key, as its account holder sees it. Never the secret: only its
/// hash is stored.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct ApiKey {
    /// Opaque and public: `key_…`. Never derived from the secret.
    pub id: String,
    pub label: String,
    /// RFC 3339.
    pub created_at: String,
    pub minted_by: ApiKeyActor,
    /// The key that minted this one, when `minted_by` is `key`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minted_by_key: Option<String>,
    /// The last day (`YYYY-MM-DD`, UTC) the key authenticated; absent if never.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_used_on: Option<String>,
    /// RFC 3339; absent while the key is live.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revoked_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revoked_by: Option<ApiKeyActor>,
    /// The key that revoked this one, when `revoked_by` is `key`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revoked_by_key: Option<String>,
}

/// The caller's keys, newest first, revoked ones included.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct ApiKeys {
    pub keys: Vec<ApiKey>,
}

/// A key just minted, with its secret. The only answer that ever carries a
/// secret: it is shown here once and kept nowhere.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct MintedApiKey {
    pub key: ApiKey,
    /// `sndk_…`. A credential: whoever holds it can spend this account's
    /// credits. Use it as `Authorization: Bearer …`.
    pub secret: String,
}
