//! Accounting's currency tests, and the properties its artifacts exist to
//! hold. The relay's `api/relay/tests/contract.rs`, applied to the second
//! service.
//!
//! Regenerating either artifact under `contract/` is a no-op or these fail
//! naming the drift. To adopt a deliberate change, regenerate:
//!
//! ```sh
//! # from the source tree's root (the directory holding `api/`)
//! cargo run --locked --manifest-path api/Cargo.toml --bin emit-accounting-contract
//! ```
//!
//! …and say in the change what moved and why.
//!
//! **These tests read nothing from the environment.** Writing an artifact is
//! the emitter binary's job and only its job.

use std::fs;

use accounting_api::AccountingErrorCode;
use accounting_api::contract::{
    ACCOUNTING_ERROR_CODES_PATH, ACCOUNTING_OPENAPI_PATH, artifacts, error_codes, openapi_document,
    public_root,
};
use serde_json::Value;

/// The committed artifact must be what the emitter would write.
fn assert_current(relative: &str, generated: &str) {
    let path = public_root().join(relative);
    let committed = fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{relative} is missing or unreadable ({e}); regenerate it"));
    if committed == generated {
        return;
    }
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
         `cargo run --locked --manifest-path api/Cargo.toml --bin emit-accounting-contract`, \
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
fn the_contract_is_exactly_two_artifacts() {
    let paths: Vec<&str> = artifacts().into_iter().map(|(path, _)| path).collect();
    assert_eq!(
        paths,
        [ACCOUNTING_OPENAPI_PATH, ACCOUNTING_ERROR_CODES_PATH]
    );
}

fn spec() -> Value {
    serde_json::from_str(&openapi_document()).expect("the document is JSON")
}

/// The operation set is closed and frozen. An operation appearing or
/// disappearing here is a deliberate contract change, made by editing this
/// list. `POST /account/delete` is account deletion, and the three key
/// operations are the API keys (`docs/api-keys.md`); both added 2026-11-25.
#[test]
fn the_endpoint_set_is_the_frozen_eleven() {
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
            "DELETE /account/api-keys/{key_id}",
            "GET /account/api-keys",
            "GET /account/me",
            "POST /account/api-keys",
            "POST /account/delete",
            "POST /account/feedback",
            "POST /account/logout",
            "POST /account/redeem-signup-code",
            "POST /account/request-link",
            "POST /account/soundings/{sounding_id}/authorize",
            "POST /account/verify",
        ]
    );
}

/// One public prefix, which is the whole of what the front proxy has to route:
/// both services are served from one origin.
/// A path that escaped it would be served by relayd instead — silently, and in
/// production only.
#[test]
fn every_path_is_under_the_account_prefix() {
    let spec = spec();
    for path in spec["paths"].as_object().expect("paths").keys() {
        assert!(
            path.starts_with("/account/"),
            "{path} is outside the prefix the front proxy routes to accountingd"
        );
    }
}

/// **The security rule, inherited.** dropshot's request log prints the request
/// URI verbatim, query string included, so a credential in a query parameter
/// would be written to our own logs by the server itself — and every token
/// this service handles is a credential: the magic-link token above all, which
/// arrives in a POST body precisely because of this rule. Nothing here
/// declares a query parameter, and this refuses the first endpoint that would.
#[test]
fn no_credential_can_ride_a_query_string() {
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
                     credentials and everything near them stay out of query strings"
                );
            }
        }
    }
}

/// The magic-link token is spent by a POST body, never by a GET path. Stated
/// over the document so that
/// moving the token into a URL fails here rather than in review.
#[test]
fn the_link_is_spent_by_a_post_body() {
    let spec = spec();
    let verify = &spec["paths"]["/account/verify"]["post"];
    assert!(
        verify.is_object(),
        "verify is a POST, so a followed link cannot leave a live token in a request line"
    );
    assert!(
        verify["requestBody"]["content"]["application/json"]["schema"]["$ref"]
            .as_str()
            .expect("verify takes a JSON body")
            .ends_with("VerifyRequest"),
    );
    assert!(
        spec["paths"]["/account/verify"].get("get").is_none(),
        "a GET verify would put the token in the request line dropshot logs verbatim"
    );
}

/// One error shape for the whole surface, as on relayd: dropshot's native
/// body, so a client needs one error mapping and not two — and the same one it
/// already has for relayd.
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
    assert_eq!(seen, 22, "eleven operations, two error classes each");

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

/// Sessions are bearer tokens, and bearer auth is out of schema — the same
/// position relayd's document takes: dropshot has no mechanism for declaring
/// a security scheme, and the requirement is stated in the trait's doc comments
/// where a third party reads it. This pins the *consequence*: no endpoint grew
/// a header or query parameter for the session instead.
#[test]
fn the_session_is_not_a_declared_parameter() {
    let spec = spec();
    assert!(spec.get("security").is_none());
    assert!(spec["components"].get("securitySchemes").is_none());
    for (path, item) in spec["paths"].as_object().expect("paths") {
        for (method, operation) in item.as_object().expect("path item") {
            for parameter in operation
                .get("parameters")
                .and_then(Value::as_array)
                .unwrap_or(&Vec::new())
            {
                assert_eq!(
                    parameter["in"], "path",
                    "{method} {path} declares a parameter outside its path"
                );
                assert!(
                    ["sounding_id", "key_id"].contains(&parameter["name"].as_str().unwrap_or("")),
                    "{method} {path} declares a parameter that is not a path capture: {parameter}"
                );
            }
        }
    }
}

// ---------------------------------------------------------------------------
// accounting-error-codes.json — the closed vocabulary an OpenAPI document
// cannot carry
// ---------------------------------------------------------------------------

/// The artifact is the Rust vocabulary, in order, with its statuses. The shell
/// branches on `insufficient_credits` and the broker on the
/// `wrong_state`/`settle_unavailable` distinction, so this is the list their
/// code is written against.
#[test]
fn the_error_codes_artifact_is_the_rust_vocabulary() {
    let codes: Value = serde_json::from_str(&error_codes()).expect("JSON");
    let emitted: Vec<&str> = codes["codes"]
        .as_array()
        .expect("an array of codes")
        .iter()
        .map(|entry| entry["code"].as_str().expect("a string"))
        .collect();
    let expected: Vec<&str> = AccountingErrorCode::ALL
        .iter()
        .map(|code| code.as_str())
        .collect();
    assert_eq!(emitted, expected);
    assert_eq!(
        expected,
        [
            "invalid_request",
            "invalid_token",
            "invalid_link",
            "invalid_signup_code",
            "insufficient_credits",
            "wrong_state",
            "settle_unavailable",
            "rate_limited",
            "no_such_key",
            "too_many_keys"
        ]
    );
    // The codes the shell and the broker branch on, pinned with their statuses.
    let status = |wanted: &str| -> u64 {
        codes["codes"]
            .as_array()
            .expect("codes")
            .iter()
            .find(|entry| entry["code"] == wanted)
            .unwrap_or_else(|| panic!("{wanted} is in the vocabulary"))["status"]
            .as_u64()
            .expect("a status")
    };
    assert_eq!(status("insufficient_credits"), 402);
    assert_eq!(status("settle_unavailable"), 503);
    assert_eq!(status("rate_limited"), 429);
    assert_eq!(status("no_such_key"), 404);
    assert_eq!(status("too_many_keys"), 409);
}
