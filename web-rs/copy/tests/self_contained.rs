//! The copy crate reads nothing outside itself: a translator working on a checkout of this crate alone must see
//! every test pass or fail on the catalogs, never on a file the checkout
//! does not carry. Every file read here goes through one of two shapes —
//! `include_str!`, resolved from the reading file's own directory as the
//! macro does, or a literal beginning with `../` joined onto
//! `env!("CARGO_MANIFEST_DIR")` — and this walks `src/` and `tests/` for
//! both, refusing any that resolves outside the crate. (The shells' title
//! pins read the app's and pages' HTML, so they live in the app crate,
//! `web-rs/app/tests/shells.rs`.)

use std::path::{Component, Path, PathBuf};

const INCLUDES: [&str; 2] = ["include_str!(", "include_bytes!("];
/// The manifest-relative reads' leading segment, spelled so this file's own
/// text does not carry the shape it scans for.
const PARENT: &str = concat!("..", "/");

/// Every `.rs` under `dir`, recursively.
fn rust_sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
        let path = entry.expect("a directory entry").path();
        if path.is_dir() {
            rust_sources(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

/// Each string literal in `source` whose text begins with `prefix`, as
/// (the text before its opening quote, the literal).
fn literals_starting<'a>(source: &'a str, prefix: &str) -> Vec<(&'a str, &'a str)> {
    let opening = format!("{q}{prefix}", q = '"');
    source
        .match_indices(&opening)
        .filter_map(|(at, _)| {
            let literal = &source[at + 1..];
            literal
                .find('"')
                .map(|end| (&source[..at], &literal[..end]))
        })
        .collect()
}

/// `base/relative` with the `..` and `.` segments resolved lexically, so a
/// path that does not exist still says where it would have pointed.
fn resolved(base: &Path, relative: &str) -> PathBuf {
    let mut out = PathBuf::new();
    for component in base.join(relative).components() {
        match component {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

#[test]
fn no_source_or_test_reads_a_file_outside_the_crate() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut sources = Vec::new();
    rust_sources(&root.join("src"), &mut sources);
    rust_sources(&root.join("tests"), &mut sources);
    assert!(
        sources.len() >= 2,
        "src/ and tests/ were walked: {sources:?}"
    );
    let mut outside = Vec::new();
    for file in &sources {
        let source = std::fs::read_to_string(file).expect("a readable source");
        let dir = file.parent().expect("a file has a directory");
        for (before, literal) in literals_starting(&source, "") {
            let is_include = INCLUDES.iter().any(|lead| before.ends_with(lead));
            let target = if is_include {
                resolved(dir, literal)
            } else if literal.starts_with(PARENT) {
                resolved(&root, literal)
            } else {
                continue;
            };
            if !target.starts_with(&root) {
                outside.push(format!(
                    "{}: {literal:?} → {}",
                    file.strip_prefix(&root).expect("under the crate").display(),
                    target.display()
                ));
            }
        }
    }
    assert!(
        outside.is_empty(),
        "these reads leave web-rs/copy — a checkout of the crate alone cannot satisfy them:\n{}",
        outside.join("\n")
    );
}
