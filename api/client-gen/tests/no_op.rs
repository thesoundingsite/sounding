//! Regenerating either committed client is a no-op, or this fails naming the
//! drift. Reads nothing from the environment.

use std::fs;

use client_gen::{ACCOUNTING, RELAY, TARGETS, Target};

/// The document paths are literals in the targets; the API crates that emit
/// the documents carry the same paths as constants. This is where the two are
/// held together, so the generator cannot silently read a stale file.
#[test]
fn the_targets_read_the_documents_the_api_crates_emit() {
    assert_eq!(RELAY.spec_path, sounding_api::contract::OPENAPI_PATH);
    assert_eq!(
        ACCOUNTING.spec_path,
        accounting_api::contract::ACCOUNTING_OPENAPI_PATH
    );
}

fn regenerating_changes_nothing(target: &Target) {
    let root = client_gen::public_root();
    let spec =
        fs::read_to_string(root.join(target.spec_path)).expect("the committed OpenAPI document");
    let generated = target.generate(&spec);
    let committed =
        fs::read_to_string(root.join(target.client_path)).expect("the committed client");

    if committed == generated {
        return;
    }
    let detail = committed
        .lines()
        .zip(generated.lines())
        .enumerate()
        .find(|(_, (was, now))| was != now)
        .map(|(line, (was, now))| {
            format!(
                "\n  first difference at line {}:\n    committed: {was}\n    generated: {now}",
                line + 1
            )
        })
        .unwrap_or_else(|| {
            format!(
                "\n  no line differs; the committed client has {} lines and the generated one {}",
                committed.lines().count(),
                generated.lines().count()
            )
        });
    panic!(
        "{} is out of date — the OpenAPI document and the committed client disagree.{detail}\n  \
         Regenerate, from the source tree's root, with \
         `cargo run --locked --manifest-path api/Cargo.toml -p client-gen`.",
        target.client_path
    );
}

#[test]
fn regenerating_the_relay_client_changes_nothing() {
    regenerating_changes_nothing(&RELAY);
}

#[test]
fn regenerating_the_accounting_client_changes_nothing() {
    regenerating_changes_nothing(&ACCOUNTING);
}

/// The shared enums come back as `sounding-protocol`'s own types, because the
/// house crosses between the relay client and `native_client` with them — and
/// a caller holding both clients holds one `SoundingState` — so a hand-written
/// conversion at either seam would be the mirror this repository deletes.
#[test]
fn the_shared_enums_are_protocols_own() {
    for target in TARGETS {
        let client = fs::read_to_string(client_gen::public_root().join(target.client_path))
            .expect("the committed client");
        for (spec_type, rust_type) in target.replacements {
            assert!(
                client.contains(rust_type),
                "{spec_type} should map onto {rust_type}, but {} never names it",
                target.client_path
            );
            assert!(
                !client.contains(&format!("pub enum {spec_type} ")),
                "{spec_type} was generated afresh in {} instead of being replaced",
                target.client_path
            );
        }
    }
}
