//! Writes both committed clients from their OpenAPI documents:
//! `clients/relay-client/src/lib.rs` from `contract/openapi.json` and
//! `clients/accounting-client/src/lib.rs` from
//! `contract/accounting-openapi.json`.
//!
//! ```sh
//! # from the source tree's root (the directory holding `api/`)
//! cargo run --locked --manifest-path api/Cargo.toml -p client-gen
//! ```
//!
//! Reads nothing from the environment: every path is fixed relative to the
//! repository root, so the output cannot depend on the shell it ran in. Both
//! clients are always written together, so neither can be regenerated and the
//! other forgotten.

use std::fs;

fn main() {
    let root = client_gen::public_root();
    for target in client_gen::TARGETS {
        let spec = fs::read_to_string(root.join(target.spec_path)).unwrap_or_else(|e| {
            panic!(
                "{}: {e} — run the contract emitter (`emit-contract` / \
                 `emit-accounting-contract`) first",
                target.spec_path
            )
        });
        let client = target.generate(&spec);

        let out = root.join(target.client_path);
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent).expect("the client's src directory");
        }
        let unchanged = fs::read_to_string(&out).is_ok_and(|old| old == client);
        fs::write(&out, client).expect("writing the client");
        println!(
            "{}{}",
            target.client_path,
            if unchanged { "" } else { "   (changed)" }
        );
    }
}
