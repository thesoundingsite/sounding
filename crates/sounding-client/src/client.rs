//! The native client surface — [`Config`], the TLS stack,
//! [`create_and_settle`], [`play`], the [`demo`] glue, and their tests.
//! Everything here rides the `native` feature because it needs the native
//! transports and their closure; the shared, wasm32-clean layer is
//! `crate::peer`. The crate root re-exports this module wholesale, so
//! consumers address `crate::Config`, never `crate::client::Config`.

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use clap::Parser;
use relay_client::types as api;
use rustls::pki_types::{CertificateDer, pem::PemObject};
use sounding_core::{CoreError, ReleaseGuard};
use sounding_protocol::{
    Code, DEFAULT_EXPIRY_SECONDS, Fragment, GENERATED_CODE_WORDS, MAX_ATTEMPTS, Party, Role,
    SettlementOutcome, SoundingState, code_from_entropy, is_valid_bound, join_path, ws_path,
};

use crate::native_client::{Ended, hold_role, join_within_with_roots, withheld};

/// The house's configuration, from flags or environment. The Bound and the
/// credential come only from here — there is no other source, and no sink but
/// the process itself.
///
/// The credential is exactly one of two: the operator token, which settles on
/// relayd directly and spends nothing, or an account API key, with which the
/// house pays one of that account's credits through accountingd like any
/// customer.
#[derive(Clone, Parser)]
#[command(
    name = "house-demo",
    about = "Creates one Sounding, settles it with the operator token or pays for it with an account key, prints the invite URL, and plays the house's side",
    group(clap::ArgGroup::new("credential").required(true).args(["founder_token", "account_key"]))
)]
pub struct Config {
    /// Base URL the house itself talks to relayd on — API and WebSocket.
    /// Loopback by default, because a house beside relayd is the simplest
    /// deployment; `https://…` is equally supported and is what a house
    /// running *somewhere else* uses (a remote house is the point of this
    /// crate's TLS stack). The scheme decides both halves at once — `https`
    /// here means `wss` for the WebSocket.
    #[arg(long, env = "HOUSE_RELAY_URL", default_value = "http://127.0.0.1:8080")]
    pub relay_url: String,

    /// Origin the *printed invite URL* carries — the one other people can
    /// open, e.g. a `tailscale serve` hostname (`RELAYD_PUBLIC_BASE_URL`'s
    /// value). Defaults to `--relay-url`; an empty value counts as absent,
    /// because that is what an unset variable expands to in a wrapper script.
    #[arg(long, env = "HOUSE_PUBLIC_BASE_URL")]
    pub public_base_url: Option<String>,

    /// The operator settlement token, in plaintext — this process and the
    /// operator are the only places it exists; relayd's config holds its hash.
    /// Exactly one of this and `--account-key`.
    #[arg(long, env = "HOUSE_FOUNDER_TOKEN", hide_env_values = true)]
    pub founder_token: Option<String>,

    /// An account API key (`sndk_…`): the house pays one of that account's
    /// credits per Sounding through accountingd, as a customer would. Only its
    /// hash exists on the server. Exactly one of this and `--founder-token`.
    #[arg(long, env = "HOUSE_ACCOUNT_KEY", hide_env_values = true)]
    pub account_key: Option<String>,

    /// Base URL of accountingd's `/account/` API, used only with
    /// `--account-key`. Defaults to `--relay-url`, because the front routes
    /// `/account/*` to accountingd on the same origin; an empty value counts as
    /// absent.
    #[arg(long, env = "HOUSE_ACCOUNTING_URL")]
    pub accounting_url: Option<String>,

    /// The house's Bound. Lives in this process and the 2PC, nowhere else.
    #[arg(long, env = "HOUSE_BOUND", hide_env_values = true)]
    pub bound: u64,

    /// The house's role as Initiator: `ceiling` or `floor`.
    #[arg(long, env = "HOUSE_ROLE", value_parser = parse_role)]
    pub role: Role,

    /// Seconds the Sounding stays joinable.
    #[arg(long, env = "HOUSE_EXPIRY_SECONDS", default_value_t = DEFAULT_EXPIRY_SECONDS)]
    pub expiry_seconds: u64,

    /// Path to a PEM file of certificate authorities to trust *in addition
    /// to* the compiled-in webpki roots — curl's `--cacert` in shape, and
    /// additive rather than a replacement, so a house pointed at a private CA
    /// still trusts the public web.
    ///
    /// It feeds both stacks at once (there is one root store per run, shared
    /// by the REST client and the WebSocket), because a Sounding that could
    /// create over `https` and then fail to connect over `wss` would be a
    /// trap. Absent, the trusted set is exactly the webpki bundle: never the
    /// box's own store.
    #[arg(long, env = "HOUSE_EXTRA_CA")]
    pub extra_ca: Option<PathBuf>,
}

/// What the house settles its Sounding with ([`Config::credential`]).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Credential<'a> {
    /// The operator token: relayd's settle endpoint, no credit spent.
    FounderToken(&'a str),
    /// An account API key: accountingd's authorize endpoint, one credit spent.
    AccountKey(&'a str),
}

/// Never the secret, whichever it is.
impl fmt::Debug for Credential<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Credential::FounderToken(_) => f.write_str("FounderToken(<redacted>)"),
            Credential::AccountKey(_) => f.write_str("AccountKey(<redacted>)"),
        }
    }
}

fn parse_role(raw: &str) -> Result<Role, String> {
    match raw {
        "ceiling" => Ok(Role::Ceiling),
        "floor" => Ok(Role::Floor),
        other => Err(format!("role must be `ceiling` or `floor`, not `{other}`")),
    }
}

/// Redacting by construction: the Bound and the operator token are the two
/// values this process exists to keep to itself, and a stray `{:?}` must not
/// be the leak.
impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Config")
            .field("relay_url", &self.relay_url)
            .field("public_base_url", &self.public_base_url)
            .field(
                "founder_token",
                &self.founder_token.as_ref().map(|_| "<redacted>"),
            )
            .field(
                "account_key",
                &self.account_key.as_ref().map(|_| "<redacted>"),
            )
            .field("accounting_url", &self.accounting_url)
            .field("bound", &"<redacted>")
            .field("role", &self.role)
            .field("expiry_seconds", &self.expiry_seconds)
            .field("extra_ca", &self.extra_ca)
            .finish()
    }
}

impl Config {
    /// The house's Bound is a human's configuration, so the product domain
    /// applies (`docs/protocol.md` §5) — unlike the test-only native
    /// client entry points, which deliberately skip this.
    pub fn validate(&self) -> Result<(), HouseError> {
        if !is_valid_bound(self.bound) {
            return Err(HouseError::InvalidBound);
        }
        self.credential()?;
        Ok(())
    }

    /// The one credential this house settles with. The parser already refuses
    /// both and neither; this says the same for a config built by hand.
    pub fn credential(&self) -> Result<Credential<'_>, HouseError> {
        match (self.founder_token.as_deref(), self.account_key.as_deref()) {
            (Some(token), None) => Ok(Credential::FounderToken(token)),
            (None, Some(key)) => Ok(Credential::AccountKey(key)),
            (Some(_), Some(_)) => Err(HouseError::Setup(
                "give the operator token or an account key, not both".into(),
            )),
            (None, None) => Err(HouseError::Setup(
                "no credential: give --founder-token or --account-key".into(),
            )),
        }
    }

    /// Where accountingd's `/account/` API is: `--accounting-url` when set
    /// (and non-empty), the relay's origin otherwise.
    pub fn accounting_base(&self) -> &str {
        match self.accounting_url.as_deref() {
            Some(base) if !base.is_empty() => base,
            _ => &self.relay_url,
        }
    }

    /// The extra CA to trust, if one was named.
    ///
    /// Unlike `--public-base-url` there is no empty-means-absent rule here:
    /// clap's own `PathBuf` parser refuses an empty value outright, so
    /// `HOUSE_EXTRA_CA=` fails loudly at startup instead of quietly meaning
    /// something. That is the right end of the trade for a trust setting.
    pub fn extra_ca(&self) -> Option<&Path> {
        self.extra_ca.as_deref()
    }

    /// The origin the printed invite URL carries: `--public-base-url` when
    /// one is set (and non-empty), the API base otherwise. The fragment is
    /// origin-independent, so the two may name the same relayd through
    /// different fronts.
    pub fn printed_base(&self) -> &str {
        match self.public_base_url.as_deref() {
            Some(base) if !base.is_empty() => base,
            _ => &self.relay_url,
        }
    }

    /// Everything about this configuration that is not about one Sounding.
    pub fn endpoint(&self) -> Endpoint {
        Endpoint {
            relay_url: self.relay_url.clone(),
            extra_ca: self.extra_ca.clone(),
        }
    }
}

/// Where a client reaches a deployment: the half of a client's configuration
/// that is about the *deployment* rather than about one Sounding.
///
/// It is the argument [`play_side`] takes, so a non-browser party that is not
/// the house — the Respondent of a native pair, anything an operator builds on
/// this library — configures itself without borrowing the demo's flags.
#[derive(Clone, Debug)]
pub struct Endpoint {
    /// Base URL of the relay: API and relay channel alike. The scheme decides
    /// TLS for both at once.
    pub relay_url: String,
    /// Certificate authorities to trust on top of the webpki bundle.
    pub extra_ca: Option<PathBuf>,
}

impl Endpoint {
    /// A client of `relay_url` that trusts the webpki bundle alone.
    pub fn new(relay_url: &str) -> Endpoint {
        Endpoint {
            relay_url: relay_url.to_string(),
            extra_ca: None,
        }
    }

    fn extra_ca(&self) -> Option<&Path> {
        self.extra_ca.as_deref()
    }
}

/// One side of one Sounding: which slot, on which capability, with which Bound
/// and which check words.
///
/// The code is *input, not state*, exactly as it is at the wasm boundary: it
/// exists here, in the invite link's fragment, and nowhere else — never
/// logged, never stored, never put in a URL this client requests.
pub struct Side<'a> {
    pub sounding_id: &'a str,
    /// This party's capability token: the `creator_key` for the Initiator, the
    /// `join_secret` for the Respondent. It authenticates both channels.
    pub token: &'a str,
    pub party: Party,
    pub code: &'a Code,
    pub bound: u64,
    /// The role this side chose, when it chose one: the house's Initiator
    /// knows its own (`Config::role`); a Respondent learns its role from the
    /// relay. A `Welcome` naming any other role ends the session
    /// (`docs/protocol.md` §5).
    pub expected_role: Option<Role>,
}

/// An error and every `source` under it, colon-joined. reqwest's top-level
/// `Display` alone reads "error sending request for url (…)" with the actual
/// reason — no connector, DNS, refused — hidden in the chain.
fn error_chain(e: &(dyn std::error::Error + 'static)) -> String {
    let mut rendered = e.to_string();
    let mut source = e.source();
    while let Some(cause) = source {
        rendered.push_str(": ");
        rendered.push_str(&cause.to_string());
        source = cause.source();
    }
    rendered
}

#[derive(Debug)]
pub enum HouseError {
    /// The configured Bound is outside the product domain.
    InvalidBound,
    /// The check words this Sounding carries are not a usable code. Only
    /// reachable if a caller hand-built a [`HouseSounding`]: what
    /// [`generate_code`] produces always is one.
    InvalidCode,
    /// The relay could not be reached or answered outside its contract.
    Relay(String),
    /// accountingd could not be reached or answered outside its contract
    /// (only with `--account-key`).
    AccountingUnreachable(String),
    /// The relay or accountingd answered, but refused the request. `service`
    /// says which (`relay` or `accounting`). The other fields are the
    /// contract's error body: `error_code` is the closed vocabulary a client
    /// branches on, `message` is for a human, and `request_id` is what names
    /// this exchange in that service's own logs — which is worth printing
    /// because the house may be running somewhere else entirely. None of them
    /// carries anything secret; both services keep it that way, so all are
    /// printable.
    Refused {
        service: &'static str,
        status: u16,
        error_code: Option<String>,
        message: String,
        request_id: String,
    },
    /// The client stack could not be built at all: an `--extra-ca` that
    /// cannot be read or holds no certificate, or a capability token that
    /// cannot be an HTTP header. Never carries the token itself.
    Setup(String),
    /// The order was not settleable — most likely the operator token is wrong
    /// or the Sounding moved.
    NotSettled(String),
    /// The account behind `--account-key` has no credits left
    /// (`insufficient_credits`): nothing was spent and the Sounding stays
    /// unsettled. Top the account up and run again.
    OutOfCredits,
    /// The Sounding stopped without anybody completing it: nobody opened the
    /// URL before it expired, the joiner declined, the Initiator cancelled.
    /// One-shot means there is nothing to do but run the binary again.
    NoCounterparty(SoundingState),
    /// Key confirmation failed: whoever opened the URL held different check
    /// words. Against the house that means the joiner's box was edited (or
    /// somebody in the middle guessed), and the house exits like any other
    /// failed Sounding rather than retrying into a guessing game
    /// (`docs/protocol.md` §6).
    CodeMismatch,
    /// The Sounding ran, or tried to, and did not reach `COMPLETED`: a
    /// `PARTIAL` Outcome, a detected deviation, or a transport that never
    /// recovered.
    Incomplete(CoreError),
}

impl fmt::Display for HouseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HouseError::InvalidBound => {
                write!(f, "the configured Bound is outside the product domain")
            }
            HouseError::InvalidCode => write!(f, "the check words are not a usable code"),
            HouseError::Relay(e) => write!(f, "relay unreachable: {e}"),
            HouseError::AccountingUnreachable(e) => write!(f, "accounting unreachable: {e}"),
            HouseError::Refused {
                service,
                status,
                error_code,
                message,
                request_id,
            } => {
                write!(f, "the {service} refused ({status}")?;
                if let Some(code) = error_code {
                    write!(f, " {code}")?;
                }
                write!(f, "): {message}")?;
                if !request_id.is_empty() {
                    write!(f, " [request {request_id}]")?;
                }
                Ok(())
            }
            HouseError::Setup(e) => write!(f, "the client could not be set up: {e}"),
            HouseError::NotSettled(e) => write!(f, "the order did not settle: {e}"),
            HouseError::OutOfCredits => write!(
                f,
                "the account behind --account-key has no credits left; nothing was spent"
            ),
            HouseError::NoCounterparty(state) => write!(
                f,
                "nobody completed this Sounding; it ended {}",
                state.as_str()
            ),
            // Says only that they differed, like the `CoreError` it mirrors:
            // anything more specific would be about the code.
            HouseError::CodeMismatch => write!(
                f,
                "the joiner's check words did not match the house's; \
                 the Sounding stops here rather than guessing again"
            ),
            HouseError::Incomplete(e) => write!(f, "the Sounding did not complete: {e}"),
        }
    }
}

impl std::error::Error for HouseError {}

/// Demo glue: the `house-demo` binary's exit-code contract. Deliberately a
/// module of its own — a client *library* consumer needs none of this, and
/// keeping it fenced is what makes the client surface at the crate root
/// legible as exactly that.
pub mod demo {
    use super::HouseError;

    /// The Sounding completed and both sides read the bit.
    pub const EXIT_COMPLETED: i32 = 0;
    /// There was never a Sounding to play: bad configuration, an unreachable
    /// relay, an order that would not settle.
    pub const EXIT_SETUP: i32 = 1;
    /// There was a Sounding and nobody completed it: it expired unopened, was
    /// declined, or was cancelled.
    pub const EXIT_NO_COUNTERPARTY: i32 = 2;
    /// It ran, or tried to, and produced no `COMPLETED` Outcome: `PARTIAL`,
    /// mismatched check words, a detected deviation, a transport that never
    /// came back.
    pub const EXIT_INCOMPLETE: i32 = 3;

    /// What this run exits with. Three kinds of nonzero, because an operator
    /// does something different about each: fix the configuration, hand the
    /// URL to somebody, or look at what went wrong mid-Sounding.
    pub fn exit_code(outcome: &Result<bool, HouseError>) -> i32 {
        match outcome {
            Ok(_) => EXIT_COMPLETED,
            Err(HouseError::NoCounterparty(_)) => EXIT_NO_COUNTERPARTY,
            Err(HouseError::CodeMismatch) | Err(HouseError::Incomplete(_)) => EXIT_INCOMPLETE,
            Err(HouseError::InvalidBound)
            | Err(HouseError::InvalidCode)
            | Err(HouseError::Relay(_))
            | Err(HouseError::Refused { .. })
            | Err(HouseError::AccountingUnreachable(_))
            | Err(HouseError::OutOfCredits)
            | Err(HouseError::Setup(_))
            | Err(HouseError::NotSettled(_)) => EXIT_SETUP,
        }
    }
}

/// Which kind of ending this was, from what the client reported and the state
/// relayd's own row settled in.
///
/// The row is the authority on *whether anybody came*: the house's socket may
/// have died before it heard anything, and a client-side transport error says
/// nothing about which side of the Sounding is missing. The client is the
/// authority on a code mismatch, which relayd cannot see at all.
pub fn classify(reported: Option<CoreError>, state: Option<SoundingState>) -> HouseError {
    if let Some(CoreError::CodeMismatch) = reported {
        return HouseError::CodeMismatch;
    }
    match state {
        Some(
            state @ (SoundingState::Expired
            | SoundingState::Abandoned
            | SoundingState::Cancelled
            | SoundingState::Void),
        ) => HouseError::NoCounterparty(state),
        _ => HouseError::Incomplete(
            reported.unwrap_or_else(|| CoreError::transport("the house made no attempt at all")),
        ),
    }
}

/// A created, settled Sounding: what the operator needs on stdout, plus what
/// the client loop needs to play the house's side.
pub struct HouseSounding {
    pub sounding_id: String,
    /// The house's own capability; authenticates its WebSocket slot.
    pub creator_key: String,
    /// The invite URL, code in the fragment, exactly as a creator's browser
    /// would compose it. The one place the code leaves this process — on
    /// paper, to the operator, never through a server.
    pub invite_url: String,
    /// The check words the house generated; `confirm(code)` uses them like
    /// any party's. Never printed except inside [`Self::invite_url`].
    pub code: String,
}

/// Generate the house's check words: [`GENERATED_CODE_WORDS`] words from the
/// wordlist, system entropy — the same shape a creator's browser generates.
pub fn generate_code() -> Result<String, HouseError> {
    let mut entropy = [0u8; GENERATED_CODE_WORDS];
    getrandom::fill(&mut entropy)
        .map_err(|e| HouseError::Relay(format!("no system entropy: {e}")))?;
    Ok(code_from_entropy(&entropy))
}

/// The invite URL a creator's browser would build: join path, then the join
/// secret and the code in the fragment (`sounding_protocol::fragment` is the
/// reference codec; a generated code is always linkable).
pub fn invite_url(relay_url: &str, sounding_id: &str, join_secret: &str, code: &str) -> String {
    let fragment = Fragment::encode(join_secret, Some(code))
        .expect("a generated code is wordlist-shaped and always linkable");
    let base = relay_url.trim_end_matches('/');
    format!("{base}{}#{fragment}", join_path(sounding_id))
}

/// The Sounding's WebSocket URL, on the scheme its base URL was configured
/// with — a TLS deployment (the only kind whose printed URL is any use to
/// anyone else) must be reached over `wss`.
pub fn ws_url(relay_url: &str, sounding_id: &str) -> String {
    format!("{}{}", ws_base(relay_url), ws_path(sounding_id))
}

/// The WebSocket origin behind a relay's base URL.
fn ws_base(relay_url: &str) -> String {
    let base = relay_url.trim_end_matches('/');
    match base.split_once("://") {
        Some(("http", rest)) => format!("ws://{rest}"),
        Some(("https", rest)) => format!("wss://{rest}"),
        // Already a WebSocket base, or something we should not second-guess.
        _ => base.to_string(),
    }
}

/// Make `ring` this process's rustls provider, once.
///
/// reqwest 0.13 has no "use these roots" feature any more — its `rustls`
/// feature means aws-lc-rs *and* the platform's certificate store, which is
/// the system store the house never trusts — so the house takes
/// `rustls-no-provider` and brings its own of both. The provider half is a
/// process-wide singleton in rustls, and reqwest **panics** while building any
/// client for which none is installed. So anything that builds one — this
/// crate's own client, and the test harness's raw ones — goes through here
/// first.
///
/// Idempotent: a second call, or a caller that installed its own provider
/// before us, is not an error.
pub fn install_crypto_provider() {
    use std::sync::Once;
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
}

/// Everything this process trusts to sign a TLS certificate: the webpki
/// bundle compiled into the binary, plus whatever `--extra-ca` names.
///
/// **Never the box's certificate store.** A house is a headless client that
/// may run anywhere, and a trusted set that changes with the machine it
/// happens to be on is one an operator cannot reason about.
///
/// One config serves both stacks — reqwest through
/// `tls_backend_preconfigured`, tokio-tungstenite through its connector — so
/// `https` and `wss` cannot disagree about what they trust.
pub fn tls_config(extra_ca: Option<&Path>) -> Result<rustls::ClientConfig, HouseError> {
    install_crypto_provider();
    Ok(rustls::ClientConfig::builder()
        .with_root_certificates(root_store(extra_ca)?)
        .with_no_client_auth())
}

/// The root store [`tls_config`] is built from, which is the half worth
/// looking at: what a config trusts is not readable back off it.
fn root_store(extra_ca: Option<&Path>) -> Result<rustls::RootCertStore, HouseError> {
    let mut roots = rustls::RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());

    if let Some(path) = extra_ca {
        let named =
            |e: &dyn fmt::Display| HouseError::Setup(format!("--extra-ca {}: {e}", path.display()));
        let certs = CertificateDer::pem_file_iter(path).map_err(|e| named(&e))?;
        let mut added = 0;
        for cert in certs {
            roots
                .add(cert.map_err(|e| named(&e))?)
                .map_err(|e| named(&e))?;
            added += 1;
        }
        // Trusting nothing extra, quietly, is how a TLS failure becomes an
        // hour of confusion: say so instead.
        if added == 0 {
            return Err(named(&"holds no certificate"));
        }
    }
    Ok(roots)
}

/// The generated REST client, on this house's own TLS stack.
///
/// `bearer` is the capability this client speaks with. The generated client
/// has no per-request authentication — the document declares no security
/// scheme — so the token rides the underlying reqwest client's default
/// headers, which is why a client is built per capability rather than once
/// per run. The header is marked
/// sensitive, so a `{:?}` of the client cannot print it.
fn api_client(
    relay_url: &str,
    tls: &rustls::ClientConfig,
    bearer: Option<&str>,
) -> Result<relay_client::Client, HouseError> {
    Ok(relay_client::Client::new_with_client(
        relay_url.trim_end_matches('/'),
        http_client(tls, bearer)?,
    ))
}

/// accountingd's generated client over the same TLS stack, with the account
/// key as its bearer.
fn accounting_api_client(
    accounting_url: &str,
    tls: &rustls::ClientConfig,
    key: &str,
) -> Result<accounting_client::Client, HouseError> {
    Ok(accounting_client::Client::new_with_client(
        accounting_url.trim_end_matches('/'),
        http_client(tls, Some(key))?,
    ))
}

/// The reqwest client both generated clients ride: the one root store, the
/// bearer (marked sensitive) when there is one, and progenitor's timeouts.
fn http_client(
    tls: &rustls::ClientConfig,
    bearer: Option<&str>,
) -> Result<reqwest::Client, HouseError> {
    let mut headers = reqwest::header::HeaderMap::new();
    if let Some(token) = bearer {
        let mut value = reqwest::header::HeaderValue::from_str(&format!("Bearer {token}"))
            // Deliberately not `{e}` and never the token: what a bad header
            // value renders is the value.
            .map_err(|_| HouseError::Setup("a capability token is not a usable header".into()))?;
        value.set_sensitive(true);
        headers.insert(reqwest::header::AUTHORIZATION, value);
    }
    // The timeouts progenitor's own `Client::new` would have configured, kept
    // because building the client here is what replaces that constructor.
    let timeout = Duration::from_secs(15);
    reqwest::Client::builder()
        .connect_timeout(timeout)
        .timeout(timeout)
        .default_headers(headers)
        .tls_backend_preconfigured(tls.clone())
        .build()
        .map_err(|e| HouseError::Setup(error_chain(&e)))
}

/// How many times the house asks accountingd to authorize before giving up.
/// Retrying is safe by contract: a retry finds its own spend and re-attempts
/// the settle without spending again.
const AUTHORIZE_ATTEMPTS: u32 = 4;

/// The accounting error codes the house branches on, spelled as
/// `contract/accounting-error-codes.json` spells them.
const INSUFFICIENT_CREDITS: &str = "insufficient_credits";
const SETTLE_UNAVAILABLE: &str = "settle_unavailable";

/// Pay for the Sounding: accountingd spends one of the account's credits and
/// settles it on relayd with its own token. Returns the state relayd left the
/// Sounding in. An ambiguous failure (`settle_unavailable`, or accountingd not
/// answering) is retried with [`play`]'s doubling pause; an empty account is
/// [`HouseError::OutOfCredits`]; anything else is reported as it came.
async fn authorize_with_retry(
    accounting: &accounting_client::Client,
    sounding_id: &str,
) -> Result<SoundingState, HouseError> {
    let mut delay = RETRY_DELAY;
    let mut attempt = 1;
    loop {
        let answer = accounting
            .authorize_sounding()
            .sounding_id(sounding_id)
            .send()
            .await
            .map_err(|e| from_service_error(Service::Accounting, e));
        let error = match answer {
            Ok(authorized) => return Ok(authorized.into_inner().state),
            Err(HouseError::Refused {
                error_code: Some(code),
                ..
            }) if code == INSUFFICIENT_CREDITS => return Err(HouseError::OutOfCredits),
            Err(error) => error,
        };
        let ambiguous = match &error {
            HouseError::AccountingUnreachable(_) => true,
            HouseError::Refused {
                error_code: Some(code),
                ..
            } => code == SETTLE_UNAVAILABLE,
            _ => false,
        };
        if !ambiguous || attempt >= AUTHORIZE_ATTEMPTS {
            return Err(error);
        }
        tokio::time::sleep(delay).await;
        delay = (delay * 2).min(MAX_RETRY_DELAY);
        attempt += 1;
    }
}

/// The generated client's error, classified the way this crate's exit codes
/// need it. Every REST failure lands in `Relay`, `Refused` or `Setup`, and
/// [`exit_code`] sends all three to [`EXIT_SETUP`].
fn from_api_error(e: relay_client::Error<api::Error>) -> HouseError {
    from_service_error(Service::Relay, e)
}

/// Which of the two services a REST failure came from.
#[derive(Clone, Copy)]
enum Service {
    Relay,
    Accounting,
}

impl Service {
    /// The name [`HouseError::Refused`] carries.
    fn name(self) -> &'static str {
        match self {
            Service::Relay => "relay",
            Service::Accounting => "accounting",
        }
    }

    /// The error for a service that could not be reached at all.
    fn unreachable(self, reason: String) -> HouseError {
        match self {
            Service::Relay => HouseError::Relay(reason),
            Service::Accounting => HouseError::AccountingUnreachable(reason),
        }
    }
}

/// The contract error body both services answer with — the same three fields,
/// minted as two types by the two generated clients.
trait ErrorBody {
    fn into_parts(self) -> (Option<String>, String, String);
}

impl ErrorBody for api::Error {
    fn into_parts(self) -> (Option<String>, String, String) {
        (self.error_code, self.message, self.request_id)
    }
}

impl ErrorBody for accounting_client::types::Error {
    fn into_parts(self) -> (Option<String>, String, String) {
        (self.error_code, self.message, self.request_id)
    }
}

/// [`from_api_error`] for either service. Both generated clients raise
/// progenitor's one error type, so the classification is written once.
fn from_service_error<E: ErrorBody>(service: Service, e: relay_client::Error<E>) -> HouseError {
    use relay_client::Error;
    match e {
        // Never reachable through the calls below — a required field the
        // builder was not given — but a request this client cannot even build
        // is this process's problem, not the service's.
        Error::InvalidRequest(e) | Error::Custom(e) => HouseError::Setup(e),
        // The chain, not just the top: reqwest's own `Display` reads "error
        // sending request for url (…)" with the actual reason — refused, DNS,
        // certificate — hidden underneath it.
        Error::CommunicationError(e) | Error::InvalidUpgrade(e) => {
            service.unreachable(error_chain(&e))
        }
        Error::ErrorResponse(response) => {
            let status = response.status().as_u16();
            let (error_code, message, request_id) = response.into_inner().into_parts();
            HouseError::Refused {
                service: service.name(),
                status,
                error_code,
                message,
                request_id,
            }
        }
        Error::ResponseBodyError(e) => service.unreachable(format!("unreadable reply: {e}")),
        Error::InvalidResponsePayload(_body, e) => {
            service.unreachable(format!("unparseable reply: {e}"))
        }
        // A status the document does not describe. It is still an answer, so
        // it reads as a refusal rather than as an unreachable service.
        Error::UnexpectedResponse(response) => HouseError::Refused {
            service: service.name(),
            status: response.status().as_u16(),
            error_code: None,
            message: format!("the {} answered outside its contract", service.name()),
            request_id: String::new(),
        },
    }
}

/// Create the Sounding through the ordinary API and settle it — with the
/// operator token, or by paying one of the account's credits with its API key.
/// The first half of a run; [`play`] is the second.
pub async fn create_and_settle(config: &Config) -> Result<HouseSounding, HouseError> {
    config.validate()?;
    let credential = config.credential()?;
    let tls = tls_config(config.extra_ca())?;

    let created = api_client(&config.relay_url, &tls, None)?
        .create_sounding()
        .body(api::CreateSoundingRequest {
            role: config.role,
            expiry_seconds: config.expiry_seconds,
        })
        .send()
        .await
        .map_err(from_api_error)?
        .into_inner();

    // With payments enabled the row is the unsettled order; settle it with
    // the operator token, or pay for it with the account key. Against a
    // payments-off relay creation already minted `READY` and there is no
    // order to settle.
    if created.state == SoundingState::Draft {
        let state = match credential {
            Credential::FounderToken(token) => {
                api_client(&config.relay_url, &tls, Some(token))?
                    .settle()
                    .sounding_id(&created.sounding_id)
                    .body(api::SettleRequest {
                        outcome: SettlementOutcome::Succeeded,
                    })
                    .send()
                    .await
                    .map_err(from_api_error)?
                    .into_inner()
                    .state
            }
            Credential::AccountKey(key) => {
                let accounting = accounting_api_client(config.accounting_base(), &tls, key)?;
                authorize_with_retry(&accounting, &created.sounding_id).await?
            }
        };
        if state != SoundingState::Ready {
            return Err(HouseError::NotSettled(format!(
                "settlement left the Sounding {state:?}"
            )));
        }
    }

    let code = generate_code()?;
    Ok(HouseSounding {
        invite_url: invite_url(
            config.printed_base(),
            &created.sounding_id,
            &created.join_secret,
            &code,
        ),
        sounding_id: created.sounding_id,
        creator_key: created.creator_key,
        code,
    })
}

/// Pause before the second and third attempt, doubling — `connect_and_run`'s
/// shape and its numbers (`crates/sounding-client/src/native_client.rs`), for the same
/// reason: the relay is normally back within a second, and the pause also
/// gives it the moment it needs to release this party's slot.
const RETRY_DELAY: Duration = Duration::from_millis(100);
const MAX_RETRY_DELAY: Duration = Duration::from_millis(800);

/// Play the house's side: connect, confirm the check words the house
/// generated, run the 2PC, and report the bit.
///
/// **The house confirms like anyone else**: it generated the code, so it
/// calls the ordinary `confirm(code)` — there is no auto-confirm path
/// anywhere in core, the shell, or here.
///
/// **Waiting.** The counterparty is a human who opens a printed URL minutes or
/// hours after the operator shares it, so the house sits in the lobby on one
/// held socket for as long as the Sounding is joinable, and gives up when it
/// stops being joinable. relayd is the authority on both halves of that: the
/// countdown comes from [`api::SessionInfo`], which the server computes so a skewed
/// clock cannot move the deadline, and an expiry that lands while the house is
/// waiting arrives on the socket as a state announcement, which ends the
/// attempt before the local deadline is reached.
///
/// **Retries** are [`MAX_ATTEMPTS`] and `connect_and_run`'s shape: a transport
/// failure is worth another attempt inside the remaining time, and everything
/// else — a code mismatch above all — is not. The house never retries into a
/// guessing game.
pub async fn play(config: &Config, sounding: &HouseSounding) -> Result<bool, HouseError> {
    // `ConfirmedSession::run` does not range-check a Bound — it is not the
    // user-facing boundary, and this is (`crates/core`'s crate docs). Already
    // done at creation; done again because this entry point stands alone.
    config.validate()?;
    let code = Code::new(&sounding.code).map_err(|_| HouseError::InvalidCode)?;
    let joinable = joinable_for(config, sounding).await?;
    let outcome = play_side(
        &config.endpoint(),
        &Side {
            sounding_id: &sounding.sounding_id,
            token: &sounding.creator_key,
            party: Party::Initiator,
            code: &code,
            bound: config.bound,
            expected_role: Some(config.role),
        },
        joinable,
    )
    .await;
    match outcome {
        Ok(deal_possible) => Ok(deal_possible),
        Err(reported) => {
            // The row says whether anybody ever came; the client says what it
            // saw.
            let state = session_info(config, sounding).await.ok().map(|i| i.state);
            Err(classify(reported, state))
        }
    }
}

/// Play one side of a Sounding to completion over the relay: confirm the
/// check words, run the 2PC, report the bit.
///
/// This is the client library's own entry point — [`play`] is the house's
/// Initiator-shaped wrapper around it. `joinable_for` is how long the Sounding
/// is worth waiting on, which the *relay* is the authority on
/// (`SessionInfo::expires_in_seconds`, server-computed so a skewed clock
/// cannot move the deadline).
///
/// **Retries** are [`MAX_ATTEMPTS`] and `connect_and_run`'s shape: a transport
/// failure is worth another attempt inside the remaining time, and everything
/// else — a code mismatch above all — is not. A relay socket that drops
/// mid-attempt is exactly that transport failure.
///
/// The `Err` is what this client saw, unclassified: a caller that can also ask
/// the relay what state the row settled in should hand both to [`classify`].
pub async fn play_side(
    endpoint: &Endpoint,
    side: &Side<'_>,
    joinable_for: Duration,
) -> Result<bool, Option<CoreError>> {
    let url = ws_url(&endpoint.relay_url, side.sounding_id);
    // The same roots the REST half used, on the sockets that carry the
    // Sounding itself. A `ws://` URL never reaches them.
    let tls = match tls_config(endpoint.extra_ca()) {
        Ok(tls) => Arc::new(tls),
        Err(e) => return Err(Some(CoreError::transport(e.to_string()))),
    };
    let deadline = Instant::now() + joinable_for;

    let mut reported: Option<CoreError> = None;
    let mut delay = RETRY_DELAY;
    let release = ReleaseGuard::new();
    // The role this side chose, or else the first Welcome's, held across
    // every attempt (`hold_role`).
    let mut held_role = side.expected_role;
    for attempt in 1..=MAX_ATTEMPTS {
        // After a release the other side may hold the result: no second
        // comparison against this Bound.
        if release.released() {
            return Err(Some(withheld()));
        }
        if attempt > 1 {
            tokio::time::sleep(delay).await;
            delay = (delay * 2).min(MAX_RETRY_DELAY);
        }
        if time_left(deadline).is_none() {
            break;
        }
        match one_attempt(&url, side, deadline, &tls, &release, &mut held_role).await {
            Ok(deal_possible) => return Ok(deal_possible),
            Err(Ended::Retry(e)) => reported = Some(e),
            Err(Ended::Over(e)) => {
                reported = Some(e);
                break;
            }
        }
    }
    Err(reported)
}

/// One attempt on its own relay socket: bind the slot, confirm the check words
/// for the attempt the relay named, run the 2PC. The role the relay names is
/// held to the one `held_role` holds (`hold_role`).
///
/// One deadline — the end of the Sounding's life — bounds everything up to
/// the other side's first engine frame: joining, confirming, and the wait for
/// a number. A counterparty who binds their slot and then never confirms, or
/// confirms and never enters a number, leaves the Sounding in `RUNNING`, and
/// the TTL sweeper leaves a `RUNNING` room alone while either party is
/// connected (`sounding_protocol::TRANSITIONS` and relayd's `Room::expire`),
/// so nothing but this bound would ever end the wait. The 2PC itself, once
/// the first frame is in, is deliberately *not* bounded by it — it takes
/// seconds, and a Respondent who enters a number a moment before the deadline
/// deserves their result rather than a race with it
/// ([`ConfirmedSession::run_guarded_until`](crate::native_client::ConfirmedSession::run_guarded_until)).
async fn one_attempt(
    url: &str,
    side: &Side<'_>,
    deadline: Instant,
    tls: &Arc<rustls::ClientConfig>,
    release: &ReleaseGuard<'_>,
    held_role: &mut Option<Role>,
) -> Result<bool, Ended> {
    let remaining = deadline.saturating_duration_since(Instant::now());
    let deadline = tokio::time::Instant::from_std(deadline);
    let joining = join_within_with_roots(
        url,
        side.sounding_id,
        side.token,
        side.party,
        remaining,
        Some(Arc::clone(tls)),
    );
    let joined = match tokio::time::timeout_at(deadline, joining).await {
        Ok(joined) => joined?,
        Err(_elapsed) => return Err(out_of_time()),
    };
    hold_role(held_role, joined.role())?;
    let confirming = joined.confirm(side.code);
    match tokio::time::timeout_at(deadline, confirming).await {
        Ok(session) => {
            session?
                .run_guarded_until(side.bound, release, deadline)
                .await
        }
        Err(_elapsed) => Err(out_of_time()),
    }
}

/// The Sounding stopped being joinable before this attempt could confirm.
///
/// Retryable because it is the loop's own deadline check, not this attempt's
/// verdict, that decides whether there is anything left to retry into.
fn out_of_time() -> Ended {
    Ended::Retry(CoreError::transport(
        "the Sounding stopped being joinable before the check words were confirmed",
    ))
}

/// How much of the Sounding is left, or `None` once none of it is.
fn time_left(deadline: Instant) -> Option<Duration> {
    let left = deadline.saturating_duration_since(Instant::now());
    (!left.is_zero()).then_some(left)
}

/// Slack on the local deadline.
///
/// relayd is the authority on expiry: it sweeps the row and announces the new
/// state on the socket the house is holding. That announcement necessarily
/// lands *after* the countdown reaches zero — `expires_in_seconds` is floored
/// to whole seconds, and the sweeper runs on its own interval. The local
/// deadline exists only for a relay that has gone quiet, so it must not beat
/// the relay's own word; a belt that fired first would report every ordinary
/// expiry as a client-side failure instead of "nobody came".
const EXPIRY_GRACE: Duration = Duration::from_secs(5);

/// How long this Sounding stays joinable, as the *relay* counts it
/// (`SessionInfo::expires_in_seconds`, server-computed for exactly this
/// reason), plus [`EXPIRY_GRACE`]. The house's own `--expiry-seconds` is what
/// it asked for, not what is left of it by the time somebody is waiting.
async fn joinable_for(config: &Config, sounding: &HouseSounding) -> Result<Duration, HouseError> {
    let left = session_info(config, sounding).await?.expires_in_seconds;
    Ok(Duration::from_secs(left) + EXPIRY_GRACE)
}

/// `GET /api/soundings/{id}/info`, on the house's own capability.
async fn session_info(
    config: &Config,
    sounding: &HouseSounding,
) -> Result<api::SessionInfo, HouseError> {
    let tls = tls_config(config.extra_ca())?;
    Ok(
        api_client(&config.relay_url, &tls, Some(&sounding.creator_key))?
            .info()
            .sounding_id(&sounding.sounding_id)
            .send()
            .await
            .map_err(from_api_error)?
            .into_inner(),
    )
}

#[cfg(test)]
mod tests {
    use super::demo::*;
    use super::*;

    fn config(args: &[&str]) -> Config {
        let mut argv = vec![
            "house",
            "--founder-token",
            "ft-secret-token",
            "--bound",
            "425000",
            "--role",
            "floor",
        ];
        argv.extend(args);
        Config::try_parse_from(argv).expect("parse")
    }

    /// A config holding an account API key instead of the operator token.
    fn keyed_config(args: &[&str]) -> Config {
        let mut argv = vec![
            "house",
            "--account-key",
            "sndk_secret-key",
            "--bound",
            "425000",
            "--role",
            "floor",
        ];
        argv.extend(args);
        Config::try_parse_from(argv).expect("parse")
    }

    #[test]
    fn the_house_settles_with_exactly_one_credential() {
        let founder = config(&[]);
        assert!(matches!(
            founder.credential(),
            Ok(Credential::FounderToken("ft-secret-token"))
        ));
        let keyed = keyed_config(&[]);
        assert!(matches!(
            keyed.credential(),
            Ok(Credential::AccountKey("sndk_secret-key"))
        ));

        // Both at once is refused by the parser...
        Config::try_parse_from([
            "house",
            "--founder-token",
            "ft",
            "--account-key",
            "sndk_k",
            "--bound",
            "425000",
            "--role",
            "floor",
        ])
        .expect_err("two credentials");

        // ...and so is a config built by hand with both or neither, which is
        // how the e2e suites build one.
        let mut both = keyed_config(&[]);
        both.founder_token = Some("ft".into());
        assert!(matches!(both.credential(), Err(HouseError::Setup(_))));
        assert!(matches!(both.validate(), Err(HouseError::Setup(_))));
        let mut neither = keyed_config(&[]);
        neither.account_key = None;
        assert!(matches!(neither.credential(), Err(HouseError::Setup(_))));
        assert!(matches!(neither.validate(), Err(HouseError::Setup(_))));
    }

    /// The credential flags read their variables, which are hidden from
    /// `--help` output like every other secret here.
    #[test]
    fn the_account_key_is_read_from_its_variable_and_hidden() {
        use clap::CommandFactory;
        let command = Config::command();
        let arg = command
            .get_arguments()
            .find(|arg| arg.get_long() == Some("account-key"))
            .expect("--account-key exists");
        assert_eq!(
            arg.get_env().map(|env| env.to_string_lossy().into_owned()),
            Some("HOUSE_ACCOUNT_KEY".to_string())
        );
        assert!(arg.is_hide_env_values_set());
    }

    #[test]
    fn debug_redacts_the_account_key() {
        let rendered = format!("{:?}", keyed_config(&[]));
        assert!(!rendered.contains("sndk_secret-key"), "{rendered}");
        assert!(rendered.contains("<redacted>"));
    }

    /// accountingd is reached where the front routes `/account/*`: the relay's
    /// origin unless told otherwise, and an empty value counts as absent, as
    /// `--public-base-url`'s does.
    #[test]
    fn accounting_is_on_the_relay_origin_unless_told_otherwise() {
        // "Without the flag" is a cleared field, never a missing argument:
        // an argument left off falls back to HOUSE_ACCOUNTING_URL.
        let mut plain = keyed_config(&[]);
        plain.accounting_url = None;
        assert_eq!(plain.accounting_base(), plain.relay_url);
        let mut empty = keyed_config(&[]);
        empty.accounting_url = Some(String::new());
        assert_eq!(empty.accounting_base(), empty.relay_url);
        let split = keyed_config(&["--accounting-url", "http://127.0.0.1:8081"]);
        assert_eq!(split.accounting_base(), "http://127.0.0.1:8081");
    }

    #[test]
    fn config_parses_and_validates() {
        let config = config(&[]);
        assert_eq!(config.role, Role::Floor);
        assert_eq!(config.bound, 425_000);
        config.validate().expect("in the product domain");

        let zero = config_with_bound("0");
        assert!(matches!(zero.validate(), Err(HouseError::InvalidBound)));
    }

    /// The declared defaults, read off the command definition rather than
    /// by parsing: an argument left off a parse falls back to its HOUSE_*
    /// variable, so what a parse yields depends on the surrounding shell —
    /// and no test outcome may.
    #[test]
    fn the_declared_defaults_are_loopback_and_the_product_expiry() {
        use clap::CommandFactory;

        let command = Config::command();
        let declared = |long: &str| {
            command
                .get_arguments()
                .find(|arg| arg.get_long() == Some(long))
                .unwrap_or_else(|| panic!("--{long} exists"))
                .get_default_values()
                .first()
                .unwrap_or_else(|| panic!("--{long} declares a default"))
                .to_string_lossy()
                .into_owned()
        };
        assert_eq!(declared("relay-url"), "http://127.0.0.1:8080");
        assert_eq!(
            declared("expiry-seconds"),
            DEFAULT_EXPIRY_SECONDS.to_string()
        );
    }

    fn config_with_bound(bound: &str) -> Config {
        Config::try_parse_from([
            "house",
            "--founder-token",
            "ft",
            "--bound",
            bound,
            "--role",
            "ceiling",
        ])
        .expect("parse")
    }

    /// The fixture is a throwaway self-signed CA — a certificate and no key,
    /// trusted by nothing. `--extra-ca` is a path, so this test hands it one.
    const EXTRA_CA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/extra-ca.pem");

    #[test]
    fn the_extra_ca_is_read_from_the_flag_or_its_variable() {
        use clap::CommandFactory;

        // Declared, not parsed: an argument left off a parse falls back to its
        // HOUSE_* variable, and no test outcome may depend on what the
        // surrounding shell exports.
        let command = Config::command();
        let arg = command
            .get_arguments()
            .find(|arg| arg.get_long() == Some("extra-ca"))
            .expect("--extra-ca exists");
        assert_eq!(
            arg.get_env().map(|env| env.to_string_lossy().into_owned()),
            Some("HOUSE_EXTRA_CA".to_string())
        );
        assert_eq!(
            arg.get_default_values(),
            &[] as &[std::ffi::OsString],
            "no CA by default: the webpki roots are the default"
        );

        let with = config(&["--extra-ca", EXTRA_CA]);
        assert_eq!(with.extra_ca(), Some(Path::new(EXTRA_CA)));

        // An empty value is refused at the parser rather than quietly meaning
        // "no extra CA": for a trust setting, `HOUSE_EXTRA_CA=` failing to
        // start beats a house that silently trusted less than it was told to.
        Config::try_parse_from([
            "house",
            "--founder-token",
            "ft",
            "--bound",
            "425000",
            "--role",
            "floor",
            "--extra-ca",
            "",
        ])
        .expect_err("an empty path is not a CA file");

        // "Without the flag" is spelled by clearing the field on a parsed
        // config, never by leaving the argument off: an argument left off
        // falls back to HOUSE_EXTRA_CA, and this test must not read the
        // surrounding shell's.
        let mut none = config(&[]);
        none.extra_ca = None;
        assert_eq!(none.extra_ca(), None);
    }

    #[test]
    fn the_extra_ca_is_trusted_on_top_of_the_webpki_roots() {
        // curl's `--cacert` shape, with the roots *added* rather than
        // swapped: a house pointed at a private CA still trusts the public
        // web, and a house without the flag trusts exactly the compiled-in
        // bundle and nothing the box happens to have installed.
        let default = root_store(None).expect("the webpki roots alone");
        let extended = root_store(Some(Path::new(EXTRA_CA))).expect("webpki plus the fixture");
        assert!(
            default.roots.len() > 50,
            "only {} webpki roots: the bundle is not being loaded",
            default.roots.len(),
        );
        assert_eq!(
            extended.roots.len(),
            default.roots.len() + 1,
            "the fixture CA is one root on top of the bundle, not a replacement for it",
        );
        // And the config really is built from it — the store above is not a
        // thing this crate computes and then forgets.
        tls_config(Some(Path::new(EXTRA_CA))).expect("a usable client config");
    }

    #[test]
    fn an_unusable_extra_ca_is_a_setup_error_that_names_the_file() {
        let missing = match tls_config(Some(Path::new("/nonexistent/ca.pem"))) {
            Err(e) => e,
            Ok(_) => panic!("a CA file that is not there cannot be trusted"),
        };
        assert!(
            missing.to_string().contains("/nonexistent/ca.pem"),
            "{missing}"
        );
        assert_eq!(
            exit_code(&Err(missing)),
            EXIT_SETUP,
            "a CA file that cannot be read is a configuration problem, like a \
             relay that cannot be reached",
        );

        // A readable file with no certificate in it is the other half:
        // silently trusting nothing extra is how a TLS failure becomes a
        // mystery an hour long.
        let empty = tls_config(Some(Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/Cargo.toml"
        ))));
        assert!(empty.is_err(), "a manifest is not a certificate");
    }

    /// The regression this whole package exists to prevent: an `https` URL
    /// that dies at the client rather than on the wire, because the TLS
    /// features got dropped from a manifest. It reaches loopback port 1 and
    /// nothing else — a refused connection is the *success* here, because
    /// only a client that can speak TLS gets as far as being refused.
    #[tokio::test]
    async fn an_https_url_gets_a_connector_rather_than_a_shrug() {
        let mut config = config(&["--relay-url", "https://127.0.0.1:1"]);
        config.extra_ca = None;
        // `expect_err` is not available here: a `HouseSounding` holds a code,
        // so it deliberately has no `Debug` to print.
        let failure = match create_and_settle(&config).await {
            Err(e) => e,
            Ok(_) => panic!("nothing is listening on port 1"),
        };
        let rendered = failure.to_string();
        assert!(
            matches!(failure, HouseError::Relay(_)),
            "the relay was unreachable, not misconfigured: {rendered}",
        );
        assert!(
            rendered.contains("connect"),
            "expected a connection failure, got: {rendered}",
        );
        // What a missing TLS connector reads like — "URL scheme is not
        // allowed", "scheme has no connector" — and the reason `error_chain`
        // exists at all.
        assert!(
            !rendered.contains("scheme"),
            "the https scheme has no connector: {rendered}",
        );
    }

    #[test]
    fn a_refusal_carries_the_contracts_error_code() {
        use relay_client::{Error, ResponseValue, types};

        let refused = from_api_error(Error::ErrorResponse(ResponseValue::new(
            types::Error {
                error_code: Some("INVALID_TOKEN".into()),
                message: "not the founder token".into(),
                request_id: "0123456789".into(),
            },
            reqwest::StatusCode::UNAUTHORIZED,
            reqwest::header::HeaderMap::new(),
        )));
        let HouseError::Refused {
            service,
            status,
            error_code,
            message,
            request_id,
        } = &refused
        else {
            panic!("{refused:?}");
        };
        assert_eq!(*service, "relay");
        assert_eq!(*status, 401);
        // `error_code`, not `code`: the contract's field, and the one a client
        // branches on.
        assert_eq!(error_code.as_deref(), Some("INVALID_TOKEN"));
        assert_eq!(message, "not the founder token");
        assert_eq!(request_id, "0123456789");
        assert_eq!(exit_code(&Err(refused)), EXIT_SETUP);
    }

    #[test]
    fn every_way_the_rest_client_can_fail_still_exits_one() {
        use relay_client::{Error, ResponseValue, types};

        // The hand-rolled client had two REST failure kinds and both exited 1.
        // The generated one has more of them; none may exit anything else.
        let errors = vec![
            Error::<types::Error>::InvalidRequest("no sounding_id".into()),
            Error::Custom("a hook said no".into()),
            Error::ErrorResponse(ResponseValue::new(
                types::Error {
                    error_code: None,
                    message: "gone".into(),
                    request_id: "r".into(),
                },
                reqwest::StatusCode::GONE,
                reqwest::header::HeaderMap::new(),
            )),
        ];
        for error in errors {
            let mapped = from_api_error(error);
            let rendered = mapped.to_string();
            assert_eq!(exit_code(&Err(mapped)), EXIT_SETUP, "{rendered}");
        }
    }

    #[test]
    fn a_bad_role_is_refused_at_the_parser() {
        Config::try_parse_from([
            "house",
            "--founder-token",
            "ft",
            "--bound",
            "1",
            "--role",
            "middle",
        ])
        .expect_err("`middle` is not a role");
    }

    #[test]
    fn debug_redacts_the_bound_and_the_founder_token() {
        let config = config(&[]);
        let rendered = format!("{config:?}");
        assert!(!rendered.contains("ft-secret-token"), "{rendered}");
        assert!(!rendered.contains("425000"), "{rendered}");
        assert!(rendered.contains("<redacted>"));
    }

    #[test]
    fn the_printed_origin_can_differ_from_the_api_origin() {
        // The house talks to relayd where it actually is (loopback, same
        // box), while the printed URL carries the origin *other people* can
        // open — a TLS front like tailscale serve. Without the flag the two
        // are the same; an empty env value counts as absent, because that is
        // what `HOUSE_PUBLIC_BASE_URL=` in a wrapper script expands to.
        //
        // "Without the flag" is spelled by clearing the field on a parsed
        // config, never by leaving the argument off — an argument left off
        // falls back to its HOUSE_* variable, and this test must not read
        // the surrounding shell's.
        let mut plain = config(&[]);
        plain.public_base_url = None;
        assert_eq!(plain.printed_base(), plain.relay_url);

        let split = config(&[
            "--relay-url",
            "http://127.0.0.1:8080",
            "--public-base-url",
            "https://relay.example",
        ]);
        assert_eq!(split.printed_base(), "https://relay.example");
        assert_eq!(split.relay_url, "http://127.0.0.1:8080");

        let emptied = config(&["--public-base-url", ""]);
        assert_eq!(emptied.printed_base(), emptied.relay_url);
    }

    #[test]
    fn a_relay_error_names_its_cause_chain() {
        // "relay unreachable: error sending request" with the cause dropped
        // is how a missing TLS connector read as a mystery. Every layer of
        // the failure gets named.
        #[derive(Debug)]
        struct Inner;
        impl fmt::Display for Inner {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("scheme has no connector")
            }
        }
        impl std::error::Error for Inner {}
        #[derive(Debug)]
        struct Outer(Inner);
        impl fmt::Display for Outer {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("error sending request")
            }
        }
        impl std::error::Error for Outer {
            fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
                Some(&self.0)
            }
        }
        assert_eq!(
            error_chain(&Outer(Inner)),
            "error sending request: scheme has no connector"
        );
    }

    #[test]
    fn the_invite_url_is_the_one_a_creators_browser_would_build() {
        // The frozen fragment vector (`sounding_protocol::fragment`): secret,
        // delimiter, hyphen-separated words.
        let url = invite_url(
            "http://relay.test:8080/",
            "abc123",
            "s3cret",
            "anchor bagel cactus dagger",
        );
        assert_eq!(
            url,
            "http://relay.test:8080/s/abc123#s3cret.anchor-bagel-cactus-dagger"
        );
    }

    #[test]
    fn the_ws_url_keeps_the_relay_urls_scheme_and_authority() {
        assert_eq!(
            ws_url("http://127.0.0.1:8080", "abc123"),
            "ws://127.0.0.1:8080/api/soundings/abc123/ws"
        );
        // A deployment behind TLS — the only shape a printed URL is any use
        // in — must upgrade the scheme with it.
        assert_eq!(
            ws_url("https://sounding.example/", "abc123"),
            "wss://sounding.example/api/soundings/abc123/ws"
        );
        // Somebody who configured a WebSocket base already gets it back.
        assert_eq!(
            ws_url("wss://sounding.example", "abc123"),
            "wss://sounding.example/api/soundings/abc123/ws"
        );
    }

    #[test]
    fn exit_codes_say_which_kind_of_ending_this_was() {
        assert_eq!(exit_code(&Ok(true)), EXIT_COMPLETED);
        assert_eq!(exit_code(&Ok(false)), EXIT_COMPLETED);

        // Never got as far as a Sounding.
        assert_eq!(exit_code(&Err(HouseError::InvalidBound)), EXIT_SETUP);
        assert_eq!(exit_code(&Err(HouseError::InvalidCode)), EXIT_SETUP);
        assert_eq!(
            exit_code(&Err(HouseError::Relay("connection refused".into()))),
            EXIT_SETUP
        );
        assert_eq!(
            exit_code(&Err(HouseError::Refused {
                service: "relay",
                status: 401,
                error_code: Some("INVALID_TOKEN".into()),
                message: String::new(),
                request_id: String::new(),
            })),
            EXIT_SETUP
        );
        assert_eq!(
            exit_code(&Err(HouseError::Setup("no such CA file".into()))),
            EXIT_SETUP
        );
        assert_eq!(
            exit_code(&Err(HouseError::NotSettled("VOID".into()))),
            EXIT_SETUP
        );

        // Had a Sounding, nobody completed it.
        assert_eq!(
            exit_code(&Err(HouseError::NoCounterparty(SoundingState::Expired))),
            EXIT_NO_COUNTERPARTY
        );
        assert_eq!(
            exit_code(&Err(HouseError::NoCounterparty(SoundingState::Abandoned))),
            EXIT_NO_COUNTERPARTY
        );

        // Ran, or tried to, and produced no Outcome we can call COMPLETED.
        assert_eq!(exit_code(&Err(HouseError::CodeMismatch)), EXIT_INCOMPLETE);
        assert_eq!(
            exit_code(&Err(HouseError::Incomplete(
                sounding_core::CoreError::partial_with_result(true)
            ))),
            EXIT_INCOMPLETE
        );

        // Whatever else arrives, it is not a success.
        for code in [EXIT_SETUP, EXIT_NO_COUNTERPARTY, EXIT_INCOMPLETE] {
            assert_ne!(code, EXIT_COMPLETED);
        }
    }

    #[test]
    fn the_ending_is_classified_from_the_row_relayd_settled_on() {
        use sounding_core::CoreError;

        // Nobody opened the URL, or whoever did declined: the state says so,
        // and it is the authority — the house's own socket may have died
        // before it heard anything.
        for state in [
            SoundingState::Expired,
            SoundingState::Abandoned,
            SoundingState::Cancelled,
            SoundingState::Void,
        ] {
            assert!(
                matches!(
                    classify(Some(CoreError::transport("closed")), Some(state)),
                    HouseError::NoCounterparty(got) if got == state
                ),
                "{state:?} is nobody having completed the Sounding"
            );
        }

        // A code mismatch is the joiner's box having been edited (or somebody
        // in the middle). It outranks the state: the house never retries into
        // a guessing game, whatever the row says.
        assert!(matches!(
            classify(Some(CoreError::CodeMismatch), Some(SoundingState::Lobby)),
            HouseError::CodeMismatch
        ));
        assert!(matches!(
            classify(Some(CoreError::CodeMismatch), None),
            HouseError::CodeMismatch
        ));

        // It ran and did not complete.
        assert!(matches!(
            classify(
                Some(CoreError::partial_with_result(true)),
                Some(SoundingState::Partial)
            ),
            HouseError::Incomplete(_)
        ));
        // The state could not be read at all: say what the client said.
        assert!(matches!(
            classify(Some(CoreError::transport("closed")), None),
            HouseError::Incomplete(_)
        ));
        // Nothing to report from either side — the loop never made an attempt.
        assert!(matches!(classify(None, None), HouseError::Incomplete(_)));
    }

    /// The Bound and the code are the two things this process exists to keep
    /// to itself, and the operator token is the third. None may appear in a
    /// message a human (or a log) would ever see — the code's one exception is
    /// the invite URL's fragment, which is the whole distribution mechanism.
    #[test]
    fn no_error_this_crate_renders_can_carry_a_bound_or_a_code() {
        use sounding_core::CoreError;

        let rendered = [
            HouseError::InvalidBound.to_string(),
            HouseError::InvalidCode.to_string(),
            // The two the generated client feeds: a refusal renders the
            // relay's own words, and a setup failure renders ours. Neither
            // may be handed a secret to print — which is why the header
            // failure below is built without the token in it.
            HouseError::Refused {
                service: "relay",
                status: 401,
                error_code: Some("INVALID_TOKEN".into()),
                message: "the founder token did not match".into(),
                request_id: "0123456789".into(),
            }
            .to_string(),
            HouseError::Setup("a capability token is not a usable header".into()).to_string(),
            HouseError::NoCounterparty(SoundingState::Expired).to_string(),
            HouseError::CodeMismatch.to_string(),
            HouseError::Incomplete(CoreError::partial_with_result(true)).to_string(),
            HouseError::Incomplete(CoreError::CodeMismatch).to_string(),
        ]
        .join("\n");
        for needle in ["425000", "anchor", "ft-secret-token"] {
            assert!(!rendered.contains(needle), "{needle} in:\n{rendered}");
        }
    }

    #[test]
    fn a_generated_code_is_four_wordlist_words() {
        let code = generate_code().expect("entropy");
        let words: Vec<&str> = code.split(' ').collect();
        assert_eq!(words.len(), GENERATED_CODE_WORDS);
        for word in words {
            assert!(sounding_protocol::SAS_WORDS.contains(&word), "{word}");
        }
        // And it always rides a link — that is the house's distribution rule.
        Fragment::encode("js", Some(&code)).expect("linkable");
    }
}
