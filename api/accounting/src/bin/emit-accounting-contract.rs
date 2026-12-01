//! Writes accounting's two contract artifacts under `contract/`.
//!
//! This is the only thing that may change them. `tests/contract.rs` asserts
//! that running it would be a no-op — unconditionally, reading nothing from
//! the environment, so no shell export can turn a currency check into a silent
//! rewrite.
//!
//! ```sh
//! # from the source tree's root (the directory holding `api/`)
//! cargo run --locked --manifest-path api/Cargo.toml --bin emit-accounting-contract
//! ```
//!
//! `client-gen` consumes what this writes; run it after any
//! change here.

use std::fs;

fn main() {
    let root = accounting_api::contract::public_root();
    for (relative, contents) in accounting_api::contract::artifacts() {
        let path = root.join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("the contract directory");
        }
        let unchanged = fs::read_to_string(&path).is_ok_and(|old| old == contents);
        fs::write(&path, contents).expect("writing the artifact");
        println!("{relative}{}", if unchanged { "" } else { "   (changed)" });
    }
}
