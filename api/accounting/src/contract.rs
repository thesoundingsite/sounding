//! Accounting's two contract artifacts, and the code that emits them.
//!
//! The relay's pipeline (`sounding_api::contract`), mirrored: everything a
//! non-Rust client needs is generated from Rust, committed under `contract/`,
//! and `tests/contract.rs` fails if regenerating it is not a no-op.
//!
//! | Artifact | Source | Consumers |
//! |---|---|---|
//! | `accounting-openapi.json` | the API trait | `clients/accounting-client` (progenitor), consumed natively and on wasm |
//! | `accounting-error-codes.json` | [`crate::AccountingErrorCode`] | the web shell, which branches on `insufficient_credits` |
//!
//! The error-code artifact exists for the reason the relay's
//! `protocol-constants.json` does: `error_code` reaches a client as a plain
//! string inside dropshot's error body, so an OpenAPI document cannot carry
//! the closed set, and the alternative to emitting it is the web shell
//! hand-mirroring the vocabulary — the exact thing the generation discipline
//! deletes. relayd's copy of this problem is solved by `ws-schema.json`, which
//! carries `ErrorCode` because a control message happens to contain one;
//! accounting has no WebSocket, so it says the list plainly.
//!
//! Two accounting artifacts, two relay-side generators, one rule: the emitter
//! is a **binary**, never an environment variable, so no shell export can turn
//! a currency check into a silent rewrite.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::error::{AccountingErrorCode, error_message, status_for};

/// Title of the generated document. The name of the interface, not the
/// product and not a domain.
pub const API_TITLE: &str = "Sounding Accounting API";

/// The document's declared version, stated here rather than taken from
/// `CARGO_PKG_VERSION` so that bumping the crate is not silently a contract
/// change; moving this line is.
pub const API_VERSION: &str = "0.1.0";

/// The committed artifacts, relative to the repository root.
///
/// They sit beside the relay's four in one flat `contract/` directory, prefixed
/// rather than nested: a second service is a second set of files, not a second
/// layout.
pub const ACCOUNTING_OPENAPI_PATH: &str = "contract/accounting-openapi.json";
pub const ACCOUNTING_ERROR_CODES_PATH: &str = "contract/accounting-error-codes.json";

/// The OpenAPI document for the trait, pretty-printed and newline-terminated
/// — the exact bytes `contract/accounting-openapi.json` holds.
pub fn openapi_document() -> String {
    let description = crate::api::accounting_api_mod::stub_api_description()
        .expect("the API trait describes itself");
    let openapi = description.openapi(
        API_TITLE,
        API_VERSION.parse::<semver::Version>().expect("semver"),
    );
    let mut bytes = Vec::new();
    openapi
        .write(&mut bytes)
        .expect("the document serializes to JSON");
    String::from_utf8(bytes).expect("JSON is UTF-8")
}

/// The closed error vocabulary, with the status each code answers with.
pub fn error_codes() -> String {
    let codes: Vec<Value> = AccountingErrorCode::ALL
        .iter()
        .map(|code| {
            json!({
                "code": code.as_str(),
                "status": status_for(*code).as_status().as_u16(),
                "message": error_message(*code),
            })
        })
        .collect();
    pretty(&json!({
        "description": "The closed set of `error_code` values accounting's error body can \
                        carry (accounting_api::AccountingErrorCode). dropshot's error body \
                        types this field as a plain string, so the vocabulary cannot ride the \
                        OpenAPI document; a client that branches on a code reads it here. \
                        `status` is a hint — the code is the thing to branch on.",
        "codes": codes,
    }))
}

/// Every artifact, as `(path, contents)` — what a regeneration writes and what
/// the currency test checks.
pub fn artifacts() -> Vec<(&'static str, String)> {
    vec![
        (ACCOUNTING_OPENAPI_PATH, openapi_document()),
        (ACCOUNTING_ERROR_CODES_PATH, error_codes()),
    ]
}

/// Pretty JSON with a trailing newline: diffable, and readable in a failure.
fn pretty(value: &Value) -> String {
    let mut json = serde_json::to_string_pretty(value).expect("JSON");
    json.push('\n');
    json
}

/// The source tree's root (the directory holding `api/`), where `contract/`
/// lives — worked out from this crate's manifest: the anchor every artifact
/// path is relative to.
pub fn public_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("api/accounting sits two levels under the source tree's root")
        .to_path_buf()
}
