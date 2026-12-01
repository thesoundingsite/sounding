//! The accounting API, declared once.
//!
//! Eleven operations under one public prefix, `/account/`, which is what the
//! front proxy routes to accountingd: both services are served from one
//! origin, so nothing needs CORS. relayd keeps
//! `/api/`; the two prefixes never overlap, and no path here names a
//! Sounding's capability.
//!
//! **Credentials are bearer tokens**, out-of-schema exactly as relayd's
//! capabilities are: a session token or an API key arrives in
//! `Authorization: Bearer …`, never in a query string, because query strings
//! reach access logs (`docs/privacy.md` §1) and dropshot's own request log
//! prints the request URI verbatim, query string included. No endpoint below
//! declares a query parameter and `tests/contract.rs` refuses one.
//!
//! **An API key is accepted everywhere a session is, except account
//! deletion**, which needs a session. It is a credential
//! for a program: its secret starts with `sndk_`, it does not expire, and it
//! stops working when revoked. "The caller" below means whichever credential
//! the request presented.
//!
//! **Logging discipline**: an implementation may log the user id, the
//! Sounding id, an API key's id, and the event name. It may not log an email
//! address, a session token, an API key's secret, a magic-link token, or a
//! signup code.
//!
//! **Token discipline**: every token this API mints is 32 random bytes stored
//! as SHA-256 only; magic links expire in 15 minutes and are single-use,
//! consumed by a `UPDATE … WHERE used_at IS NULL` whose zero-rows answer is a
//! refusal; sessions expire in 30 days and are swept; API keys never expire
//! and are revoked rather than deleted.
//!
//! One formatting rule for the doc comments below, carried from
//! `sounding-api`: **the first line is a complete sentence.** dropshot splits
//! a doc comment there — first line into the document's `summary`, the rest
//! into its `description` — so a wrapped opening sentence becomes a summary
//! that stops mid-clause in the committed contract and in every generated
//! client's rustdoc.

use dropshot::{
    HttpError, HttpResponseCreated, HttpResponseDeleted, HttpResponseOk,
    HttpResponseUpdatedNoContent, Path, RequestContext, TypedBody,
};

use crate::dto::{
    Account, ApiKeyPath, ApiKeys, AuthorizeResponse, FeedbackRequest, MintApiKeyRequest,
    MintedApiKey, RedeemSignupCodeRequest, RequestLinkRequest, SoundingPath, VerifyRequest,
    VerifyResponse,
};

/// Accounts, credits, and the broker that spends one.
///
/// Errors are dropshot's [`HttpError`] throughout — the same decision, for the
/// same reason, as relayd's: a path no endpoint claims and a method a path does
/// not offer can never carry a custom error type, so adopting dropshot's own
/// body everywhere is what makes *every* error one shape. [`crate::error`]
/// owns the mapping from accounting's closed [`crate::AccountingErrorCode`]
/// vocabulary onto it.
///
/// [`crate::error`]: mod@crate::error
#[dropshot::api_description]
pub trait AccountingApi {
    type Context;

    /// Ask for a magic link.
    ///
    /// Answers **204 whatever happens**: whether the address is already an
    /// account, has never been seen, or is currently in backoff. That is the
    /// enumeration-resistant uniform response, and it is padded to a fixed
    /// minimum duration so the *timing* does not answer the question the body
    /// refuses to — an implementation sends the mail asynchronously and
    /// returns on the pad, not on the SMTP round trip.
    ///
    /// The signup-code gate, when the deployment runs it: an address with no
    /// account is mailed a link only if the request carries an **unredeemed**
    /// signup code; without one it is mailed nothing, and the answer is still
    /// 204. The single exception
    /// to "204 whatever happens" is a code that **does not exist**, refused
    /// with [`crate::AccountingErrorCode::InvalidSignupCode`] — after the
    /// same pad, and depending on the code alone, never on the address. A
    /// redeemed code answers 204 like an unredeemed one, so polling a code
    /// cannot tell anyone when its owner signed up.
    ///
    /// Apart from both, a request refused by the per-network limit (too many
    /// requests from one IP address) answers 429
    /// [`crate::AccountingErrorCode::RateLimited`] before any of the above is
    /// looked at: it depends on the caller's network alone, never on the
    /// address or the code asked about.
    ///
    /// Link requests are rate-limited per address with exponential backoff
    /// (60s · 2^n, capped). A refused request is indistinguishable from an
    /// accepted one, by design: the backoff protects the mailbox, and telling
    /// the caller about it would hand back the oracle the uniform response
    /// just closed.
    ///
    /// The link's token is 32 random bytes; only its SHA-256 is stored; it
    /// expires 15 minutes after minting and may be spent exactly once.
    #[endpoint { method = POST, path = "/account/request-link" }]
    async fn request_link(
        rqctx: RequestContext<Self::Context>,
        body: TypedBody<RequestLinkRequest>,
    ) -> Result<HttpResponseUpdatedNoContent, HttpError>;

    /// Spend a magic link and receive a session.
    ///
    /// **POST, not GET**, and the token travels in the body: a link followed
    /// from a mail client must not put a live credential in a request line
    /// that a proxy, a browser history, or dropshot's own request log would
    /// record. The emailed URL lands on a page in the web shell, which reads
    /// the token out of the URL and calls this.
    ///
    /// The consume is concurrency-safe and single-use — one `UPDATE … WHERE
    /// used_at IS NULL`, and zero rows affected is a refusal, so two tabs
    /// racing the same link produce one session and one
    /// [`crate::AccountingErrorCode::InvalidLink`].
    ///
    /// Unknown, expired, already-spent: one refusal, one code, no oracle.
    ///
    /// First validation of an address creates the account and grants the
    /// signup credits (`email_validated`) — the rollout dial's `--signup-grant`,
    /// configuration rather than code.
    ///
    /// A link that carried a signup code consumes it here, crediting it to
    /// the account and reporting `signup_code_applied`. Under the gate, an
    /// address with no account gets one only if that consume succeeds (or
    /// the link was minted by the operator's CLI); otherwise the answer is
    /// [`crate::AccountingErrorCode::InvalidSignupCode`] and no account is
    /// created. A returning user whose code was spent meanwhile still signs
    /// in, told it did not apply.
    #[endpoint { method = POST, path = "/account/verify" }]
    async fn verify(
        rqctx: RequestContext<Self::Context>,
        body: TypedBody<VerifyRequest>,
    ) -> Result<HttpResponseOk<VerifyResponse>, HttpError>;

    /// End the credential this request presents.
    ///
    /// For a session, deletes the session row named by the bearer token — the
    /// whole of logout, because a session *is* that row and there are no
    /// cookies to clear (bearer tokens in localStorage, so no CSRF machinery
    /// exists to unwind either). For an API key, revokes that key, and only
    /// that key: the account's sessions and other keys keep working.
    /// Idempotent: a token that names no session, or a key already revoked,
    /// still answers 204, since "that credential is gone" is what the caller
    /// asked for.
    #[endpoint { method = POST, path = "/account/logout" }]
    async fn logout(rqctx: RequestContext<Self::Context>)
    -> Result<HttpResponseDeleted, HttpError>;

    /// Delete the signed-in account (`docs/privacy.md`).
    ///
    /// The person goes, the record stays. The address, every session and sign-in link, the keys'
    /// labels (every key is revoked) and the feedback text are removed; the
    /// credit ledger keeps its rows under an id that no longer leads to
    /// anyone, and the balance is given up. The address can sign up again
    /// later as a new account.
    ///
    /// Needs a session: being signed in is what proves the address is the
    /// caller's. An API key is refused with
    /// [`crate::AccountingErrorCode::InvalidToken`] and nothing changes —
    /// deleting a person is not a program's act.
    #[endpoint { method = POST, path = "/account/delete" }]
    async fn delete_account(
        rqctx: RequestContext<Self::Context>,
    ) -> Result<HttpResponseDeleted, HttpError>;

    /// Who this credential belongs to, and what it may spend.
    ///
    /// The balance is `SUM(delta)` over the credit ledger, computed rather
    /// than stored: the ledger is the record, and a cached balance would be a
    /// second one that can disagree with it.
    #[endpoint { method = GET, path = "/account/me" }]
    async fn me(rqctx: RequestContext<Self::Context>)
    -> Result<HttpResponseOk<Account>, HttpError>;

    /// Redeem a signup code for its credits.
    ///
    /// Appends one `signup_code_redeemed` row for the code's amount and answers
    /// with the resulting account. Codes are single-use, consumed by the same
    /// `UPDATE … WHERE redeemed_by IS NULL` idiom the magic link uses, so two
    /// accounts racing one code produce one redemption. Unknown and
    /// already-redeemed are one refusal
    /// ([`crate::AccountingErrorCode::InvalidSignupCode`]) for the same reason a
    /// magic link's failures are: a distinguishing answer is a code oracle.
    #[endpoint { method = POST, path = "/account/redeem-signup-code" }]
    async fn redeem_signup_code(
        rqctx: RequestContext<Self::Context>,
        body: TypedBody<RedeemSignupCodeRequest>,
    ) -> Result<HttpResponseOk<Account>, HttpError>;

    /// Ask for more credits, and say what the service was worth.
    ///
    /// The other half of the out-of-credits screen. The requested amount is
    /// required and is the point: it frames the worth question, and the queue
    /// an operator reads is a demand signal rather than a support inbox. No
    /// credit is granted here — grants are manual by design, every request is
    /// a customer interview, and they simply appear in the ledger afterwards.
    ///
    /// 204: the exchange needs no receipt, and the shell's answer to a
    /// successful send is settled copy.
    #[endpoint { method = POST, path = "/account/feedback" }]
    async fn submit_feedback(
        rqctx: RequestContext<Self::Context>,
        body: TypedBody<FeedbackRequest>,
    ) -> Result<HttpResponseUpdatedNoContent, HttpError>;

    /// Spend one credit to make a `DRAFT` Sounding `READY`.
    ///
    /// This is the web-facing surface of **broker mode**: accounting settles
    /// the Sounding on the user's behalf through relayd's existing settle
    /// endpoint, authorized by a service token relayd knows only the hash of.
    /// How accounting convinces relayd is deliberately internal — if
    /// correlation-resistance or runtime-coupling ever starts to matter,
    /// voucher minting (and eventually blind tokens) replaces the internals
    /// behind this same call, and no code anticipates that beyond this
    /// sentence.
    ///
    /// **The failure ordering is frozen**, and it resolves every ambiguity
    /// toward not double-charging:
    ///
    /// 1. In one transaction: lock the user, check the balance is at least 1,
    ///    append the `sounding_spend` row, commit. The partial unique index on
    ///    `(sounding_id) WHERE reason = 'sounding_spend'` makes a retry collide
    ///    with its own earlier spend instead of charging twice.
    /// 2. Then call relayd's settle with the accounting token.
    /// 3. A **definitive** failure — relayd answered: wrong state, no such
    ///    Sounding — appends a `settle_failed_reversal` row and reports the
    ///    error, so the credit comes back.
    /// 4. An **ambiguous** failure — timeout, 5xx, connection refused — leaves
    ///    the spend in place and reports
    ///    [`crate::AccountingErrorCode::SettleUnavailable`]. The client may
    ///    retry: a retry finds its own spend row and re-attempts the settle
    ///    without spending again.
    /// 5. A `WrongState` answer on a retry *whose spend row already exists* is
    ///    our own earlier success, and is reported as success.
    ///
    /// The residual case — a Sounding that expired between the spend and the
    /// retry — costs one credit and is fixed by a operator CLI reversal. At
    /// launch scale that is a support event, not machinery.
    ///
    /// No proof of Sounding ownership is required: the caller spends *their
    /// own* credit, and the creator key that would prove ownership is a relay
    /// capability accounting has no business holding.
    #[endpoint { method = POST, path = "/account/soundings/{sounding_id}/authorize" }]
    async fn authorize_sounding(
        rqctx: RequestContext<Self::Context>,
        path: Path<SoundingPath>,
    ) -> Result<HttpResponseOk<AuthorizeResponse>, HttpError>;

    /// The caller's API keys, newest first, revoked ones included.
    ///
    /// Never a secret: only each key's hash is stored. Who minted or revoked a
    /// key is a kind `session`, `key` or `operator`, never an operator's login.
    #[endpoint { method = GET, path = "/account/api-keys" }]
    async fn list_api_keys(
        rqctx: RequestContext<Self::Context>,
    ) -> Result<HttpResponseOk<ApiKeys>, HttpError>;

    /// Mint an API key for the caller's account.
    ///
    /// The answer carries the secret, once: it is the only answer that ever
    /// does, and nothing can show it again. A key may mint keys too. Not
    /// idempotent: a retried request mints a second
    /// key, visible in the list. An account holds at most ten live keys it
    /// minted itself ([`crate::AccountingErrorCode::TooManyKeys`]).
    #[endpoint { method = POST, path = "/account/api-keys" }]
    async fn mint_api_key(
        rqctx: RequestContext<Self::Context>,
        body: TypedBody<MintApiKeyRequest>,
    ) -> Result<HttpResponseCreated<MintedApiKey>, HttpError>;

    /// Revoke one of the caller's API keys.
    ///
    /// It stops working at once and stays in the list, revoked. Idempotent: a
    /// key already revoked answers 204 and keeps its first mark. Revoking the
    /// key the request is made with is the same as logging out with it. A key
    /// id that is not the caller's, unknown or another account's, is
    /// [`crate::AccountingErrorCode::NoSuchKey`].
    #[endpoint { method = DELETE, path = "/account/api-keys/{key_id}" }]
    async fn revoke_api_key(
        rqctx: RequestContext<Self::Context>,
        path: Path<ApiKeyPath>,
    ) -> Result<HttpResponseDeleted, HttpError>;
}
