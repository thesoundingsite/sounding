//! `sounding-api` — the Sounding API as a dropshot API trait, plus the
//! OpenAPI document generated from it.
//!
//! The trait is the contract: relayd implements it, and everything that
//! speaks to relayd is generated from the document this crate emits —
//! `clients/relay-client`, consumed natively by the house and on wasm by
//! the web app.
//!
//! It cannot live in `sounding-protocol`, which is in the wasm tree and where
//! dropshot does not build. It depends on protocol, native-only, and adds
//! nothing to the wire vocabulary: every type on these endpoints is
//! protocol's.

pub mod api;
pub mod contract;
pub mod error;

pub use api::{SoundingApi, SoundingPath, sounding_api_mod};
pub use contract::{API_TITLE, API_VERSION, artifacts, openapi_document};
pub use error::{error, error_message, error_with, status_for};
