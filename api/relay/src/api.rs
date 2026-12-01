//! The Sounding API, declared once.
//!
//! This trait is the single place a REST path is spelled. The frozen path
//! helpers (`sounding_protocol::info_path(…)` and friends) exist so that no
//! path is hand-written and drifts; dropshot's `#[endpoint]` attribute needs a
//! string literal, so the helpers cannot be called here, and
//! `tests/contract.rs` asserts instead that every path in the generated
//! document is exactly what the helper produces. Drift fails the build.
//!
//! `ws_path`/`join_path` and the fragment codec stay in `sounding-protocol`:
//! the WebSocket wire and the invite URL are not REST.
//!
//! Capability tokens arrive in `Authorization: Bearer …` and never in a query
//! string, because query strings reach access logs
//! (`docs/privacy.md` §1) — and dropshot's own request log prints the
//! request URI verbatim, query string included, so the rule has teeth on our
//! own server as well as on a front proxy. No endpoint below declares a
//! query parameter, and `tests/contract.rs` refuses one.
//!
//! Logging discipline: an implementation may log the Sounding id and the
//! state it moved to. It may not log a token.
//!
//! One formatting rule for the doc comments below: **the first line is a
//! complete sentence.** dropshot splits a doc comment there — first line into
//! the document's `summary`, the rest into its `description` — so a wrapped
//! opening sentence becomes a summary that stops mid-clause, in the committed
//! contract and in every generated client's rustdoc.

use dropshot::{
    HttpError, HttpResponseOk, Path, RequestContext, TypedBody, WebsocketChannelResult,
    WebsocketConnection,
};
use schemars::JsonSchema;
use serde::Deserialize;
use sounding_protocol::{
    CreateSoundingRequest, CreateSoundingResponse, SessionInfo, SettleRequest, SoundingStatus,
};

/// `{sounding_id}` — every per-Sounding path's one parameter.
#[derive(Deserialize, JsonSchema)]
pub struct SoundingPath {
    pub sounding_id: String,
}

/// The five REST endpoints and the relay channel.
///
/// Errors are dropshot's [`HttpError`] throughout, which is what makes the
/// error body one shape across the handlers, the router, and the channel's
/// pre-upgrade failures — see [`crate::error`], which owns the mapping from
/// our closed [`sounding_protocol::ErrorCode`] vocabulary onto it.
///
/// [`crate::error`]: mod@crate::error
#[dropshot::api_description]
pub trait SoundingApi {
    type Context;

    /// Create a Sounding.
    ///
    /// Returns the two capability tokens in plaintext — the only time they
    /// ever appear that way (`docs/privacy.md` §1).
    ///
    /// The Sounding is inserted in `DRAFT`. While the payments flag is off it
    /// is driven straight to `READY`, through the same transition a
    /// settlement event uses, so the seam is a feature flag rather than a
    /// rewrite. Either way the response carries the resulting state, which is
    /// the only thing the shell branches checkout-vs-link on.
    #[endpoint { method = POST, path = "/api/soundings" }]
    async fn create_sounding(
        rqctx: RequestContext<Self::Context>,
        body: TypedBody<CreateSoundingRequest>,
    ) -> Result<HttpResponseOk<CreateSoundingResponse>, HttpError>;

    /// What the join/consent screen and the link page may render.
    ///
    /// Authorized by either party's capability (`Authorization: Bearer` with
    /// the creator key or the join secret), and answered for that party.
    ///
    /// Reading this does **not** bind a slot: binding happens at WebSocket
    /// auth, so a Respondent can read the terms and decline without ever
    /// occupying the Sounding.
    #[endpoint { method = GET, path = "/api/soundings/{sounding_id}/info" }]
    async fn info(
        rqctx: RequestContext<Self::Context>,
        path: Path<SoundingPath>,
    ) -> Result<HttpResponseOk<SessionInfo>, HttpError>;

    /// The Initiator pulls a pre-`RUNNING` Sounding: `CANCELLED`.
    ///
    /// Authorized by the creator key (`Authorization: Bearer`).
    #[endpoint { method = POST, path = "/api/soundings/{sounding_id}/cancel" }]
    async fn cancel(
        rqctx: RequestContext<Self::Context>,
        path: Path<SoundingPath>,
    ) -> Result<HttpResponseOk<SoundingStatus>, HttpError>;

    /// The Respondent declines at the consent screen: `ABANDONED`.
    ///
    /// Authorized by the join secret (`Authorization: Bearer`).
    ///
    /// `docs/product.md` §4. No partial information leaks: the Sounding stops
    /// before anything ran.
    #[endpoint { method = POST, path = "/api/soundings/{sounding_id}/decline" }]
    async fn decline(
        rqctx: RequestContext<Self::Context>,
        path: Path<SoundingPath>,
    ) -> Result<HttpResponseOk<SoundingStatus>, HttpError>;

    /// A settlement event about the order a `DRAFT` Sounding is.
    ///
    /// The Sounding lands in `READY` or `VOID`. Webhook-shaped — an event
    /// about an order, authorized by a capability, as `Authorization: Bearer`:
    /// the operator token (the house client), the accounting service's token
    /// (it settles on a user's behalf after spending their credit), or the
    /// creator key (the stub checkout's buttons). The creator key settles
    /// only on a deployment with no accounting token configured: create is
    /// unauthenticated, so where a credit pays for a Sounding the creator key
    /// cannot be what settles it. A provider's signed webhook would be one
    /// more authorization behind the same seam. Anything else — the join
    /// secret included, a Respondent is never a payer — is refused before the
    /// order is touched.
    #[endpoint { method = POST, path = "/api/soundings/{sounding_id}/settle" }]
    async fn settle(
        rqctx: RequestContext<Self::Context>,
        path: Path<SoundingPath>,
        body: TypedBody<SettleRequest>,
    ) -> Result<HttpResponseOk<SoundingStatus>, HttpError>;

    /// The relay channel: an upgrade to the Sounding's WebSocket.
    ///
    /// The first client message MUST be a text `ClientMsg::Hello`; the server
    /// replies `ServerMsg::Welcome`, or `ServerMsg::Error` and a close. Text
    /// frames carry `ClientMsg`/`ServerMsg`; binary frames carry
    /// `Envelope`-framed opaque 2PC payloads, relayed verbatim. None of that
    /// is describable in OpenAPI — a channel endpoint documents the upgrade,
    /// not the messages — so the message schemas ride their own artifact,
    /// `contract/ws-schema.json`, generated from the same Rust types.
    #[channel { protocol = WEBSOCKETS, path = "/api/soundings/{sounding_id}/ws" }]
    async fn sounding_ws(
        rqctx: RequestContext<Self::Context>,
        path: Path<SoundingPath>,
        upgraded: WebsocketConnection,
    ) -> WebsocketChannelResult;
}
