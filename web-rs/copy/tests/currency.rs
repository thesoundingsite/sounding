//! The one-source currency test: regenerating `src/generated.rs` from
//! `i18n/en.ftl` is a no-op, or this fails naming the drift. To adopt a
//! deliberate catalog change, regenerate:
//!
//! ```sh
//! cargo run --locked --manifest-path web-rs/Cargo.toml -p sounding-web-copy --bin emit
//! ```

#[test]
fn the_committed_pseudo_locale_is_what_the_catalog_derives() {
    assert_eq!(
        include_str!("../i18n/xa.ftl"),
        sounding_web_copy::xa_catalog(),
        "i18n/xa.ftl is out of date — rerun the emit bin"
    );
}

#[test]
fn the_committed_module_is_what_the_catalog_generates() {
    let committed = include_str!("../src/generated.rs");
    let generated = sounding_web_copy::generate();
    if committed != generated {
        let first = committed
            .lines()
            .zip(generated.lines())
            .position(|(a, b)| a != b)
            .map_or("a trailing difference".to_string(), |i| {
                format!("line {}", i + 1)
            });
        panic!(
            "src/generated.rs is out of date (first difference at {first}) — \
             the catalog and the committed module disagree. Rerun the emit bin."
        );
    }
}
