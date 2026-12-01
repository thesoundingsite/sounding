//! `accounting-api` — the Sounding accounting API as a dropshot API trait,
//! plus the artifacts generated from it.
//!
//! The trait is the contract: accountingd implements it, and
//! everything that speaks to accountingd is generated from the document this
//! crate emits — `clients/accounting-client`, for the tests and the
//! house-side tooling natively, and for the web app on wasm.
//!
//! Accounting is the second Dropshot service (`docs/architecture.md` §1): it
//! owns users, magic-link email validation, and an append-only credit ledger,
//! in its own Postgres database under its own role. It settles Soundings on an
//! authorized user's behalf through relayd's existing settle endpoint — broker
//! mode — which is why the only relay type this crate names is
//! `SoundingState`.
//!
//! What lives here and nowhere else: the eleven operations ([`api`]), their
//! bodies ([`dto`]), the closed error vocabulary ([`error`]), and the credit
//! ledger's reason codes ([`ledger`]) — the last of which never reaches the
//! wire but is contract all the same, since the migration's `CHECK` constraint
//! is generated from it.
//!
//! [`error`]: mod@error

pub mod api;
pub mod contract;
pub mod dto;
pub mod error;
pub mod ledger;

pub use api::{AccountingApi, accounting_api_mod};
pub use contract::{API_TITLE, API_VERSION, artifacts, openapi_document};
pub use dto::{
    Account, ApiKey, ApiKeyActor, ApiKeyPath, ApiKeys, AuthorizeResponse, FeedbackRequest,
    MintApiKeyRequest, MintedApiKey, RedeemSignupCodeRequest, RequestLinkRequest, SoundingPath,
    VerifyRequest, VerifyResponse,
};
pub use error::{AccountingErrorCode, error, error_message, error_with, status_for};
pub use ledger::LedgerReason;
