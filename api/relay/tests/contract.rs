//! The contract's currency tests, and the properties the artifacts exist to
//! hold.
//!
//! Regenerating any of the four artifacts under `contract/` is a no-op or
//! these fail naming the drift. To adopt a deliberate change, regenerate:
//!
//! ```sh
//! # from the source tree's root (the directory holding `api/`)
//! cargo run --locked --manifest-path api/Cargo.toml --bin emit-contract
//! ```
//!
//! …and say in the change what moved and why. An artifact that moves without
//! an argument is exactly what these tests exist to stop.
//!
//! **These tests read nothing from the environment.** Writing an artifact is
//! the emitter binary's job and only its job, so no shell export can turn a
//! currency check into a silent rewrite.

use std::fs;

use serde_json::Value;
use sounding_api::contract::{
    OPENAPI_PATH, PROTOCOL_CONSTANTS_PATH, SAS_WORDS_PATH, WS_SCHEMA_PATH, artifacts,
    openapi_document, protocol_constants, public_root, sas_words, ws_schema,
};

/// The committed artifact must be what the emitter would write. The whole
/// discipline in one function: the artifact is a build output that happens to
/// be committed, and the only way to change it is to change what generates it.
fn assert_current(relative: &str, generated: &str) {
    let path = public_root().join(relative);
    let committed = fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{relative} is missing or unreadable ({e}); regenerate it"));
    if committed == generated {
        return;
    }
    // Name the drift: the first differing line, with both sides.
    let mut detail = String::new();
    for (line, (was, now)) in committed.lines().zip(generated.lines()).enumerate() {
        if was != now {
            detail = format!(
                "\n  first difference at line {}:\n    committed: {was}\n    generated: {now}",
                line + 1
            );
            break;
        }
    }
    if detail.is_empty() {
        detail = format!(
            "\n  no line differs; the committed copy has {} lines and the generated one {}",
            committed.lines().count(),
            generated.lines().count()
        );
    }
    panic!(
        "{relative} is out of date — the Rust source and the committed contract disagree.{detail}\n  \
         Regenerate, from the source tree's root, with \
         `cargo run --locked --manifest-path api/Cargo.toml --bin emit-contract`, \
         and say in the change what moved and why."
    );
}

/// The currency test: regenerating every artifact is a no-op.
#[test]
fn the_committed_artifacts_are_current() {
    for (relative, generated) in artifacts() {
        assert_current(relative, &generated);
    }
}

/// The set is closed, so an artifact cannot be added without a consumer and a
/// check — or, worse, silently dropped from the regeneration.
#[test]
fn the_contract_is_exactly_four_artifacts() {
    let paths: Vec<&str> = artifacts().into_iter().map(|(path, _)| path).collect();
    assert_eq!(
        paths,
        [
            OPENAPI_PATH,
            WS_SCHEMA_PATH,
            SAS_WORDS_PATH,
            PROTOCOL_CONSTANTS_PATH
        ]
    );
}

fn spec() -> Value {
    serde_json::from_str(&openapi_document()).expect("the document is JSON")
}

/// The frozen path-helper discipline, transferred to the trait: dropshot needs
/// string literals, so this is where the helpers still get the last word.
#[test]
fn every_path_is_the_one_the_frozen_helper_produces() {
    const ID: &str = "{sounding_id}";
    let expected = [
        sounding_protocol::SOUNDINGS_PATH.to_string(),
        sounding_protocol::info_path(ID),
        sounding_protocol::cancel_path(ID),
        sounding_protocol::decline_path(ID),
        sounding_protocol::settle_path(ID),
        sounding_protocol::ws_path(ID),
    ];
    let spec = spec();
    let mut paths: Vec<String> = spec["paths"]
        .as_object()
        .expect("paths")
        .keys()
        .cloned()
        .collect();
    paths.sort();
    let mut expected: Vec<String> = expected.to_vec();
    expected.sort();
    assert_eq!(
        paths, expected,
        "the trait's paths and sounding-protocol's helpers disagree"
    );
}

/// The endpoint set is closed: the five REST endpoints and the relay channel.
/// No signaling channel and no TURN credential endpoint: the paid service is
/// relay-only (`docs/signaling.md`). An operation appearing or disappearing
/// here is a deliberate contract change, made by editing this list.
#[test]
fn the_endpoint_set_is_the_one_relayd_already_serves() {
    let spec = spec();
    let mut operations: Vec<String> = spec["paths"]
        .as_object()
        .expect("paths")
        .iter()
        .flat_map(|(path, item)| {
            item.as_object()
                .expect("path item")
                .keys()
                .filter(|method| {
                    ["get", "post", "put", "delete", "patch"].contains(&method.as_str())
                })
                .map(move |method| format!("{} {path}", method.to_uppercase()))
        })
        .collect();
    operations.sort();
    assert_eq!(
        operations,
        [
            "GET /api/soundings/{sounding_id}/info",
            "GET /api/soundings/{sounding_id}/ws",
            "POST /api/soundings",
            "POST /api/soundings/{sounding_id}/cancel",
            "POST /api/soundings/{sounding_id}/decline",
            "POST /api/soundings/{sounding_id}/settle",
        ]
    );
}

/// **The security rule.** dropshot's request log prints the request URI
/// verbatim, query string included, so a capability in a query parameter
/// would be written to our own logs by the server itself. Today none rides
/// one — the bearer header and the URL fragment carry them all
/// (`docs/privacy.md` §1) — and this refuses the first endpoint that would
/// introduce one.
#[test]
fn no_capability_can_ride_a_query_string() {
    let spec = spec();
    for (path, item) in spec["paths"].as_object().expect("paths") {
        for (method, operation) in item.as_object().expect("path item") {
            let Some(parameters) = operation.get("parameters") else {
                continue;
            };
            for parameter in parameters.as_array().expect("parameters") {
                assert_eq!(
                    parameter["in"], "path",
                    "{method} {path} declares a non-path parameter {parameter}; \
                     capabilities and everything near them stay out of query strings"
                );
            }
        }
    }
}

/// One error shape for the whole surface. Every endpoint —
/// the channel included, whose pre-upgrade failures can never carry a custom
/// type — answers errors with dropshot's native body, so a client needs one
/// error mapping and not two.
#[test]
fn every_endpoint_answers_errors_in_the_one_shape() {
    let spec = spec();
    let mut seen = 0;
    for (path, item) in spec["paths"].as_object().expect("paths") {
        for (method, operation) in item.as_object().expect("path item") {
            for status in ["4XX", "5XX"] {
                let response = &operation["responses"][status];
                assert_eq!(
                    response["$ref"], "#/components/responses/Error",
                    "{method} {path} answers {status} in some other shape"
                );
                seen += 1;
            }
        }
    }
    assert_eq!(seen, 12, "six operations, two error classes each");

    // And the body is dropshot's own: the machine-readable code in
    // `error_code`, the message, and the request id. `error_code` is optional
    // because the router's own answers — a path no endpoint claims, a method a
    // path does not offer — genuinely omit it.
    let schema = &spec["components"]["schemas"]["Error"];
    let mut properties: Vec<&String> = schema["properties"]
        .as_object()
        .expect("properties")
        .keys()
        .collect();
    properties.sort();
    assert_eq!(properties, ["error_code", "message", "request_id"]);
    assert_eq!(
        schema["required"],
        serde_json::json!(["message", "request_id"])
    );
}

/// The relay channel is in the document, described as an upgrade rather
/// than as a request/response pair. Its generated client method goes
/// unused — the house's WS half stays on `native_client`, which is the
/// code-parity proof — but a third party programming against the API has to
/// be able to find them.
#[test]
fn the_channel_is_described_as_an_upgrade() {
    let spec = spec();
    let channel = &spec["paths"]["/api/soundings/{sounding_id}/ws"]["get"];
    assert!(channel.get("x-dropshot-websocket").is_some());
    assert!(channel["responses"]["101"].is_object());
}

// ---------------------------------------------------------------------------
// ws-schema.json — the control messages the OpenAPI document cannot carry
// ---------------------------------------------------------------------------

fn ws() -> Value {
    serde_json::from_str(&ws_schema()).expect("the schema is JSON")
}

/// Both message enums are internally tagged, which is what lets a client
/// discriminate on `type` — the shape any generated client turns back into
/// a discriminated union.
#[test]
fn the_control_messages_are_discriminated_unions() {
    let ws = ws();
    let tags = |name: &str| -> Vec<String> {
        ws["definitions"][name]["oneOf"]
            .as_array()
            .unwrap_or_else(|| panic!("{name} is an internally tagged enum, i.e. a oneOf"))
            .iter()
            .map(|variant| {
                variant["properties"]["type"]["enum"][0]
                    .as_str()
                    .expect("each variant pins its own tag to one literal")
                    .to_string()
            })
            .collect()
    };
    // The message vocabulary, exhaustively, so a variant appearing or
    // disappearing here is a deliberate wire change, made by editing this list.
    assert_eq!(
        tags("ClientMsg"),
        [
            "hello",
            "result_ack",
            "handshake_failed",
            "confirmed",
            "output_released"
        ]
    );
    assert_eq!(
        tags("ServerMsg"),
        ["welcome", "peer_joined", "peer_left", "state", "error"]
    );
}

/// The hex newtypes reach the schema as strings, because that is what the
/// hand-written serde impls put on the wire. Checked against a value the real
/// codec produced — the schema could otherwise lie about a codec, which is the
/// one thing this pipeline must not do.
#[test]
fn the_hex_newtypes_are_described_as_the_codec_writes_them() {
    let ws = ws();
    for name in ["TranscriptHash", "AckMac"] {
        let schema = &ws["definitions"][name];
        assert_eq!(schema["type"], "string", "{name}");
        assert_eq!(schema["minLength"], 64, "{name}");
        assert_eq!(schema["maxLength"], 64, "{name}");
        assert_eq!(schema["pattern"], "^[0-9a-f]{64}$", "{name}");
    }

    let hash = sounding_protocol::TranscriptHash::from_bytes([0xab; 32]);
    let written = serde_json::to_value(hash).expect("the codec emits JSON");
    let written = written.as_str().expect("…a JSON string, per the schema");
    assert_eq!(written.len(), 64);
    assert!(
        written
            .chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()),
        "the codec's output does not satisfy the schema's pattern: {written}"
    );
    // The result-ack MAC too, from the real HMAC rather than a literal.
    let mac =
        sounding_protocol::result_ack_mac("tok", "snd_1", sounding_protocol::FIRST_ATTEMPT, &hash);
    let mac = serde_json::to_value(mac).expect("JSON");
    assert_eq!(mac.as_str().expect("a string").len(), 64);
}

/// The `ErrorCode` vocabulary reaches non-Rust clients through this artifact —
/// the REST error body carries the code as a plain string, so this is the one
/// place outside Rust the closed set is expressed as a type.
#[test]
fn the_error_code_vocabulary_is_in_the_ws_schema() {
    let ws = ws();
    // schemars splits a documented unit variant into its own `oneOf` branch so
    // the doc comment has somewhere to live, and groups the undocumented ones;
    // either way each branch is a closed `enum` of string literals, which is
    // what a schema-to-code generator turns into a union.
    let codes: Vec<&str> = ws["definitions"]["ErrorCode"]["oneOf"]
        .as_array()
        .expect("a union of closed string sets")
        .iter()
        .flat_map(|branch| {
            branch["enum"]
                .as_array()
                .expect("each branch is a closed set")
                .iter()
                .map(|value| value.as_str().expect("a string"))
        })
        .collect();
    let expected: Vec<&str> = sounding_protocol::ErrorCode::ALL
        .iter()
        .map(|code| code.as_str())
        .collect();
    assert_eq!(codes, expected);
}

// ---------------------------------------------------------------------------
// sas-words.json and protocol-constants.json — what no schema can emit
// ---------------------------------------------------------------------------

#[test]
fn the_wordlist_is_the_pinned_one() {
    let words: Value = serde_json::from_str(&sas_words()).expect("JSON");
    assert_eq!(
        words["sha256"],
        sounding_api::contract::sas_wordlist_sha256_hex()
    );
    assert_eq!(words["count"], sounding_protocol::SAS_WORDS.len());
    assert_eq!(
        words["sas_word_count"],
        sounding_protocol::SAS_WORD_COUNT,
        "words per SAS, not the length of the list"
    );
    let list = words["words"].as_array().expect("an array of words");
    assert_eq!(list.len(), 256);
    assert_eq!(list[0], sounding_protocol::SAS_WORDS[0]);
    assert_eq!(list[255], sounding_protocol::SAS_WORDS[255]);
}

/// Every constant the shell reads from `contract/protocol-constants.json`,
/// pinned by name so none of them can silently drop out of the artifact.
#[test]
fn the_constants_are_the_ones_the_shell_reads() {
    let constants: Value = serde_json::from_str(&protocol_constants()).expect("JSON");
    let object = constants.as_object().expect("an object");
    let mut names: Vec<&str> = object
        .keys()
        .map(String::as_str)
        .filter(|name| *name != "description")
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            "ACK_GRACE_SECONDS",
            "BEARER_PREFIX",
            "DEFAULT_EXPIRY_SECONDS",
            "FIRST_ATTEMPT",
            "GENERATED_CODE_WORDS",
            "JOIN_PATH_TEMPLATE",
            "MAX_ATTEMPTS",
            "MAX_BOUND",
            "MAX_EXPIRY_SECONDS",
            "MAX_FRAME_BYTES",
            "MIN_BOUND",
            "MIN_EXPIRY_SECONDS",
            "PAKE_MAX_FAILURES_PER_SOUNDING",
            "PRIVACY_PATH",
            "SECURITY_PATH",
            "SUGGESTED_CODE_WORDS",
            "WS_PATH_TEMPLATE",
        ]
    );
    // Values, against the Rust source rather than against literals.
    assert_eq!(constants["MAX_ATTEMPTS"], sounding_protocol::MAX_ATTEMPTS);
    assert_eq!(
        constants["ACK_GRACE_SECONDS"],
        sounding_protocol::ACK_GRACE_SECONDS
    );
    assert_eq!(constants["MIN_BOUND"], sounding_protocol::MIN_BOUND);
    assert_eq!(constants["MAX_BOUND"], sounding_protocol::MAX_BOUND);
    assert_eq!(
        constants["PAKE_MAX_FAILURES_PER_SOUNDING"],
        sounding_protocol::PAKE_MAX_FAILURES_PER_SOUNDING
    );
    // The paths no generated client carries, as templates.
    assert_eq!(
        constants["WS_PATH_TEMPLATE"],
        sounding_protocol::ws_path("{sounding_id}")
    );
    assert_eq!(
        constants["JOIN_PATH_TEMPLATE"],
        sounding_protocol::join_path("{sounding_id}")
    );
}
