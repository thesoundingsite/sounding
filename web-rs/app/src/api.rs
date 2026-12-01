//! The page's REST seam: `info` (the consent read) and `decline` — the calls
//! the Respondent path makes. A trait so the
//! components and app shell are I/O-free (the render tests script it); the wasm
//! impl below is the typed `relay-client` on the fetch backend (the generator
//! fences its WebSocket-upgrade endpoint native-side, and everything else is
//! the generated, contract-checked client).

use sounding_protocol::{CreateSoundingResponse, Role, SessionInfo, SettlementOutcome};

/// The two calls, token-authenticated with the join secret.
#[allow(async_fn_in_trait)]
pub trait JoinApi {
    /// `GET info` — `None` distinguishes nothing beyond "not available"
    /// (a non-2xx and a network failure are the two approved error
    /// hints, told apart by the `Err` variant).
    async fn info(&self, sounding_id: &str, token: &str) -> Result<SessionInfo, ApiError>;
    /// `POST decline` — best effort: the decline screen shows either way.
    async fn decline(&self, sounding_id: &str, token: &str);
}

/// The Initiator's two pre-session calls: the unauthenticated create, and the
/// stub settle under the creator key. Same posture as [`JoinApi`]: a trait so
/// the components stay I/O-free; the wasm impl is the typed `relay-client`.
#[allow(async_fn_in_trait)]
pub trait InitiatorApi {
    /// `POST /api/soundings` — the response's `state` is the only
    /// branch input the shell reads.
    async fn create_sounding(
        &self,
        role: Role,
        expiry_seconds: u64,
    ) -> Result<CreateSoundingResponse, ApiError>;
    /// `POST settle` with the creator key: the reply's state is
    /// not consulted — the outcome the shell sent decides the stage.
    async fn settle(
        &self,
        sounding_id: &str,
        creator_key: &str,
        outcome: SettlementOutcome,
    ) -> Result<(), ApiError>;
}

/// Which approved error hint a failed `info` gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApiError {
    /// The server answered and said no: the invite is not valid.
    Refused,
    /// The server could not be reached at all.
    Network,
    /// The server answered `rate_limited`: too many requests from this
    /// network, for now. Not the invite's fault, and worth a retry later.
    RateLimited,
}

#[cfg(target_arch = "wasm32")]
pub use web::HttpApi;

#[cfg(target_arch = "wasm32")]
pub(crate) mod web {
    //! The typed impl: the generated `relay-client` on reqwest's fetch backend,
    //! its WebSocket-upgrade endpoint fenced native-side by the generator.
    //! Same-origin: trunk's dev proxy forwards `/api/` to relayd, and the
    //! packaged product serves the page from relayd itself.
    //!
    //! The generated struct types are progenitor's own (only the shared
    //! enums are `sounding-protocol`'s, `client-gen`'s
    //! `REPLACEMENTS`), so the two responses the rest of the page
    //! consumes are mapped field for field at this seam and nowhere
    //! else.

    use relay_client::types;
    use sounding_protocol::{CreateSoundingResponse, Role, SessionInfo, SettlementOutcome};

    use super::{ApiError, InitiatorApi, JoinApi};

    pub struct HttpApi;

    /// The page's own origin, or [`ApiError::Network`] when there is no
    /// window to ask (unreachable on a page). Shared with the accounting
    /// client's wiring (`crate::accounting`), which rides the same
    /// same-origin posture.
    pub(crate) fn origin() -> Result<String, ApiError> {
        web_sys::window()
            .and_then(|window| window.location().origin().ok())
            .ok_or(ApiError::Network)
    }

    /// The typed client with no capability: create is the one call made
    /// before any token exists.
    fn unauthenticated_client() -> Result<relay_client::Client, ApiError> {
        Ok(relay_client::Client::new(&origin()?))
    }

    /// The reqwest client a capability rides: the bearer token in the
    /// default headers, marked sensitive so a debug render cannot print
    /// it. Shared with the accounting client's wiring — one
    /// header-building discipline for both typed clients.
    pub(crate) fn bearer_http(token: &str) -> Result<reqwest::Client, ApiError> {
        let mut value = reqwest::header::HeaderValue::from_str(&format!("Bearer {token}"))
            // Deliberately not the error and never the token: what a bad
            // header value renders is the value.
            .map_err(|_| ApiError::Refused)?;
        value.set_sensitive(true);
        let mut headers = reqwest::header::HeaderMap::new();
        headers.insert(reqwest::header::AUTHORIZATION, value);
        reqwest::Client::builder()
            .default_headers(headers)
            .build()
            .map_err(|_| ApiError::Network)
    }

    /// The typed client on this page's own origin. Built per call: the
    /// capability token rides the underlying reqwest client's default headers
    /// (the relay's bearer scheme takes no per-request header param), and the
    /// fetch backend makes construction cheap.
    fn client(token: &str) -> Result<relay_client::Client, ApiError> {
        Ok(relay_client::Client::new_with_client(
            &origin()?,
            bearer_http(token)?,
        ))
    }

    /// The generated error folded onto the seam's two hints: only a
    /// request that never got an answer is `Network`; everything the
    /// relay actually said — an error response, an undocumented status,
    /// an unparseable body — is `Refused`, exactly the split the
    /// hand-rolled `http_json` drew.
    fn classify(e: relay_client::Error<types::Error>) -> ApiError {
        match e {
            relay_client::Error::CommunicationError(_) => ApiError::Network,
            relay_client::Error::ErrorResponse(body)
                if body.error_code.as_deref()
                    == Some(sounding_protocol::ErrorCode::RateLimited.as_str()) =>
            {
                ApiError::RateLimited
            }
            _ => ApiError::Refused,
        }
    }

    /// progenitor's `SessionInfo`, field for field; the enums are
    /// already protocol's own.
    fn session_info(info: types::SessionInfo) -> SessionInfo {
        SessionInfo {
            sounding_id: info.sounding_id,
            state: info.state,
            party: info.party,
            role: info.role,
            expires_at: info.expires_at,
            expires_in_seconds: info.expires_in_seconds,
            attempt: info.attempt,
        }
    }

    /// progenitor's `CreateSoundingResponse`, field for field (the
    /// enums are already protocol's own) — the [`session_info`]
    /// posture: mapped at this seam and nowhere else.
    fn create_sounding_response(created: types::CreateSoundingResponse) -> CreateSoundingResponse {
        CreateSoundingResponse {
            sounding_id: created.sounding_id,
            creator_key: created.creator_key,
            join_secret: created.join_secret,
            join_url: created.join_url,
            state: created.state,
        }
    }

    impl InitiatorApi for HttpApi {
        async fn create_sounding(
            &self,
            role: Role,
            expiry_seconds: u64,
        ) -> Result<CreateSoundingResponse, ApiError> {
            unauthenticated_client()?
                .create_sounding()
                .body(types::CreateSoundingRequest {
                    role,
                    expiry_seconds,
                })
                .send()
                .await
                .map(|response| create_sounding_response(response.into_inner()))
                .map_err(classify)
        }

        async fn settle(
            &self,
            sounding_id: &str,
            creator_key: &str,
            outcome: SettlementOutcome,
        ) -> Result<(), ApiError> {
            client(creator_key)?
                .settle()
                .sounding_id(sounding_id)
                .body(types::SettleRequest { outcome })
                .send()
                .await
                .map(|_| ())
                .map_err(classify)
        }
    }

    impl JoinApi for HttpApi {
        async fn info(&self, sounding_id: &str, token: &str) -> Result<SessionInfo, ApiError> {
            client(token)?
                .info()
                .sounding_id(sounding_id)
                .send()
                .await
                .map(|response| session_info(response.into_inner()))
                .map_err(classify)
        }

        async fn decline(&self, sounding_id: &str, token: &str) {
            let Ok(client) = client(token) else { return };
            let _ = client.decline().sounding_id(sounding_id).send().await;
        }
    }
}
