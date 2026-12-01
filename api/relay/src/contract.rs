//! The four contract artifacts, and the code that emits them.
//!
//! Everything a non-Rust client needs to know about this system is generated
//! from Rust and committed under `contract/`, and `tests/contract.rs` fails if
//! regenerating any of it is not a no-op. The committed form is the published
//! contract for clients outside this workspace, and keeps `--locked` and nix
//! builds honest.
//!
//! | Artifact | Source | Consumers |
//! |---|---|---|
//! | `openapi.json` | the API trait | `clients/relay-client` (progenitor), consumed natively and on wasm |
//! | `ws-schema.json` | `ClientMsg`/`ServerMsg` | any non-Rust client of the relay channel |
//! | `sas-words.json` | `sounding_protocol::SAS_WORDS` | any non-Rust client's wordlist and code vocabulary |
//! | `protocol-constants.json` | protocol's `pub const`s | any non-Rust client's protocol constants |
//!
//! The relay channel's WebSocket messages need a pipeline of their own
//! because an OpenAPI document cannot carry them: a `#[channel]` endpoint
//! describes the upgrade, not the messages, and message schemas are
//! AsyncAPI's territory. The wordlist and the constants need one because no
//! OpenAPI artifact emits a named constant or a fixed list at all.
//!
//! All four are emitted from here, in the api workspace, even though
//! three of them are `sounding-protocol`'s content: this crate already
//! depends on protocol, so one emitter and one currency test cover the whole
//! contract instead of two of each split across two workspaces.

use std::path::{Path, PathBuf};

use schemars::r#gen::{SchemaGenerator, SchemaSettings};
use serde_json::{Value, json};
use sounding_protocol::{ClientMsg, ServerMsg};

/// Title of the generated OpenAPI document. Not the product name, not a
/// domain: the name of the interface.
pub const API_TITLE: &str = "Sounding API";

/// The document's declared version. Stated here rather than taken from
/// `CARGO_PKG_VERSION` so that bumping the crate is not silently a contract
/// change; moving this line is.
pub const API_VERSION: &str = "0.2.0";

/// The committed artifacts, relative to the repository root.
pub const OPENAPI_PATH: &str = "contract/openapi.json";
pub const WS_SCHEMA_PATH: &str = "contract/ws-schema.json";
pub const SAS_WORDS_PATH: &str = "contract/sas-words.json";
pub const PROTOCOL_CONSTANTS_PATH: &str = "contract/protocol-constants.json";

/// The OpenAPI document for the trait, pretty-printed and newline-terminated
/// — the exact bytes `contract/openapi.json` holds.
pub fn openapi_document() -> String {
    let description = crate::api::sounding_api_mod::stub_api_description()
        .expect("the API trait describes itself");
    let openapi = description.openapi(
        API_TITLE,
        API_VERSION.parse::<semver::Version>().expect("semver"),
    );
    let mut bytes = Vec::new();
    // `write` is pretty-printed and newline-terminated, which is what makes
    // the committed copy diffable and a drift readable.
    openapi
        .write(&mut bytes)
        .expect("the document serializes to JSON");
    String::from_utf8(bytes).expect("JSON is UTF-8")
}

/// The WebSocket control-message schemas.
///
/// Draft-07, the dialect common schema-to-code generators (such as
/// `json-schema-to-typescript`) speak. Both enums are internally tagged
/// (`#[serde(tag = "type")]`), which schemars renders as a discriminated
/// `oneOf` and such a generator turns back into a discriminated union.
pub fn ws_schema() -> String {
    let settings = SchemaSettings::draft07().with(|settings| {
        settings.definitions_path = "#/definitions/".to_string();
    });
    let mut generator = SchemaGenerator::new(settings);
    // Both named types land in `definitions`; the returned `$ref`s are what
    // the two properties below point at.
    let _ = generator.subschema_for::<ClientMsg>();
    let _ = generator.subschema_for::<ServerMsg>();
    let definitions = generator.take_definitions();
    let schema = json!({
        "$schema": "http://json-schema.org/draft-07/schema#",
        "title": "SoundingWireMessages",
        "description": "Control messages on a Sounding's WebSocket, as JSON text frames. \
                        Binary frames on the same socket carry Envelope-framed opaque 2PC \
                        payloads and are not described here: their layout is a binary codec \
                        (sounding_protocol's crate docs), pinned by cross-language frozen \
                        vectors rather than by a schema.",
        "type": "object",
        "properties": {
            "client_msg": { "$ref": "#/definitions/ClientMsg" },
            "server_msg": { "$ref": "#/definitions/ServerMsg" },
        },
        "definitions": definitions,
    });
    pretty(&schema)
}

/// The pinned 256-word SAS list, plus the digest `sounding-protocol` freezes
/// it with so a consumer can check the list it loaded.
pub fn sas_words() -> String {
    pretty(&json!({
        "description": "The pinned SAS wordlist (sounding_protocol::SAS_WORDS). Four of these \
                        words are the result SAS; the same list is the vocabulary a browser \
                        generates a code from and the one the spoken-mode helper suggests.",
        // Lowercase hex; `tests/contract.rs` pins the emitted digest to
        // `sas_wordlist_sha256_hex()`, and any consumer wanting to check the
        // list it loaded compares against this field the same way.
        "sha256": sas_wordlist_sha256_hex(),
        "count": sounding_protocol::SAS_WORDS.len(),
        // Words per SAS — four 8-bit indices, the fingerprint two humans read
        // to each other. Not the length of the list above.
        "sas_word_count": sounding_protocol::SAS_WORD_COUNT,
        // `as_slice`: serde has no `Serialize` for a 256-element array.
        "words": sounding_protocol::SAS_WORDS.as_slice(),
    }))
}

/// The protocol constants a non-Rust client needs.
///
/// These exist because no OpenAPI artifact emits a named constant, and a
/// non-Rust client would otherwise hand-mirror them. Two path
/// *templates* ride along for the same reason: the WebSocket path and the
/// invite path are not REST, so no generated client carries them, and they
/// must still have exactly one source.
pub fn protocol_constants() -> String {
    use sounding_protocol as p;
    pretty(&json!({
        "description": "Protocol constants with one source (crates/protocol). Anything a \
                        non-Rust client would otherwise hand-mirror lives here.",
        "MAX_ATTEMPTS": p::MAX_ATTEMPTS,
        "FIRST_ATTEMPT": p::FIRST_ATTEMPT,
        "ACK_GRACE_SECONDS": p::ACK_GRACE_SECONDS,
        "DEFAULT_EXPIRY_SECONDS": p::DEFAULT_EXPIRY_SECONDS,
        "MAX_EXPIRY_SECONDS": p::MAX_EXPIRY_SECONDS,
        "MIN_EXPIRY_SECONDS": p::MIN_EXPIRY_SECONDS,
        "MIN_BOUND": p::MIN_BOUND,
        "MAX_BOUND": p::MAX_BOUND,
        "GENERATED_CODE_WORDS": p::GENERATED_CODE_WORDS,
        "SUGGESTED_CODE_WORDS": p::SUGGESTED_CODE_WORDS,
        "PAKE_MAX_FAILURES_PER_SOUNDING": p::PAKE_MAX_FAILURES_PER_SOUNDING,
        // The relay's frame ceiling, published so the web client's usability
        // gate reads the constant instead of mirroring a measured number.
        "MAX_FRAME_BYTES": p::MAX_FRAME_BYTES,
        "BEARER_PREFIX": p::BEARER_PREFIX,
        "PRIVACY_PATH": p::PRIVACY_PATH,
        "SECURITY_PATH": p::SECURITY_PATH,
        // The paths no generated client carries, as templates: the WebSocket
        // wire and the invite URL are not REST.
        "WS_PATH_TEMPLATE": p::ws_path("{sounding_id}"),
        "JOIN_PATH_TEMPLATE": p::join_path("{sounding_id}"),
    }))
}

/// Every artifact, as `(path, contents)` — what a regeneration writes and what
/// the currency test checks.
pub fn artifacts() -> Vec<(&'static str, String)> {
    vec![
        (OPENAPI_PATH, openapi_document()),
        (WS_SCHEMA_PATH, ws_schema()),
        (SAS_WORDS_PATH, sas_words()),
        (PROTOCOL_CONSTANTS_PATH, protocol_constants()),
    ]
}

/// The pinned wordlist digest as lowercase hex.
pub fn sas_wordlist_sha256_hex() -> String {
    sounding_protocol::SAS_WORDLIST_SHA256
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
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
        .expect("api/relay sits two levels under the source tree's root")
        .to_path_buf()
}
