//! The copy crate's tool: regenerates the derived files, or prints what a
//! translator needs.
//!
//! ```sh
//! # Regenerate i18n/xa.ftl and src/generated.rs from the catalogs.
//! cargo run --locked --manifest-path web-rs/Cargo.toml -p sounding-web-copy --bin emit
//! # Every English message id with its source hash — what a translated
//! # catalog's `# source-hash:` lines must say.
//! cargo run --locked --manifest-path web-rs/Cargo.toml -p sounding-web-copy --bin emit -- hashes
//! # The English entries awaiting translation into every other catalog.
//! cargo run --locked --manifest-path web-rs/Cargo.toml -p sounding-web-copy --bin emit -- pending
//! # The "How it works" page's copy module (its how-* entries), which lives
//! # outside this crate, so the shell writes it (from web-rs/):
//! cargo run --locked -p sounding-web-copy --bin emit -- how > ../web/how/copy.en.js
//! # A reviewer's sheet for one translated catalog: every entry, English
//! # beside the translation, with its staleness — markdown on stdout.
//! cargo run --locked --manifest-path web-rs/Cargo.toml -p sounding-web-copy --bin emit -- review es
//! ```
//!
//! Reads nothing from the environment but the mode argument: every path is
//! fixed relative to the crate, so the output cannot depend on the shell it
//! ran in.

fn write(relative: &str, content: String) {
    let target = format!("{}/{relative}", env!("CARGO_MANIFEST_DIR"));
    let changed = std::fs::read_to_string(&target).ok().as_deref() != Some(content.as_str());
    std::fs::write(&target, content).unwrap_or_else(|e| panic!("{relative} is writable: {e}"));
    println!(
        "{relative}   ({})",
        if changed { "changed" } else { "unchanged" }
    );
}

fn main() {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        None => {
            // The pseudo-locale first (it feeds the round trip):
            // derived from en.ftl, then generated into the module beside
            // English. Order matters — generate() reads the catalog this
            // just wrote.
            write("i18n/xa.ftl", sounding_web_copy::xa_catalog());
            write("src/generated.rs", sounding_web_copy::generate());
        }
        Some("hashes") => {
            for (id, hash) in sounding_web_copy::english_hashes() {
                println!("{id}\t{hash}");
            }
        }
        Some("how") => print!("{}", sounding_web_copy::how_module()),
        Some("pending") => {
            for id in sounding_web_copy::pending_fanout() {
                println!("{id}");
            }
        }
        Some("plain") => {
            let tag = args
                .next()
                .expect("plain takes the catalog's tag: `plain es`");
            print!("{}", sounding_web_copy::plain(&tag));
        }
        Some("review") => {
            let tag = args
                .next()
                .expect("review takes the catalog's tag: `review es [round-trip.tsv]`");
            let roundtrip = args.next().map(|path| {
                std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path} is readable: {e}"))
            });
            print!(
                "{}",
                sounding_web_copy::review_sheet(&tag, roundtrip.as_deref())
            );
        }
        Some(other) => panic!(
            "unknown mode {other:?}: none, `hashes`, `how`, `pending`, `plain <tag>`, or `review <tag> [round-trip.tsv]`"
        ),
    }
}
