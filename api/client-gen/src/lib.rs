//! Generates the committed progenitor clients: `clients/relay-client` from
//! `contract/openapi.json` and `clients/accounting-client` from
//! `contract/accounting-openapi.json`.
//!
//! The outputs are *committed*, so this crate runs only when a contract
//! changes; `tests/no_op.rs` re-runs it and diffs, which is what keeps the
//! committed clients honest.
//!
//! Called as a library rather than through the published `cargo-progenitor`
//! CLI: that CLI formats its output through rustfmt with `wrap_comments` and
//! `normalize_doc_attributes`, both nightly-only, and panics against the
//! flake's stable toolchain after parsing the document perfectly well. Here
//! the tokens go through `prettyplease` and then through plain `rustfmt` on
//! default options, so the committed file is what `cargo fmt` would leave
//! alone.
//!
//! One generator, two [`Target`]s: the two clients differ only in which
//! document they read, where they are written, which spec enums map back onto
//! `sounding-protocol`'s own, and whether any operation is fenced to native
//! targets. Everything else — the builder interface, the merged tag style, the
//! `prettyplease` + `rustfmt` pipeline — is deliberately identical, so both
//! committed clients are what `cargo fmt` leaves alone and neither can drift
//! from the other's shape.

use std::path::{Path, PathBuf};

/// One committed client: its document, its destination, and the two ways its
/// generation departs from progenitor's defaults.
pub struct Target {
    /// The OpenAPI document, relative to the source tree's root.
    pub spec_path: &'static str,
    /// Where the generated client is committed, relative to the source tree's root.
    pub client_path: &'static str,
    /// Spec types that are mapped back onto `sounding-protocol`'s own.
    ///
    /// The house talks to the relay through the relay client *and* over the
    /// WebSocket through `sounding-client::native_client`, which speaks
    /// protocol's types. If progenitor minted its own copies of the shared
    /// enums, every value crossing between the two halves would need a
    /// hand-written conversion — which is a hand-maintained mirror of a Rust
    /// type, i.e. exactly what generating the clients exists to prevent.
    ///
    /// Only the enums are replaced. They are closed sets with identical serde
    /// renderings, so the substitution is total. The structs keep progenitor's
    /// generated versions, which come with its builders.
    pub replacements: &'static [(&'static str, &'static str)],
    /// Operations fenced to native targets, as `(Client method, builder type)`;
    /// the fence lands on both, plus the builder's `impl` blocks. See
    /// [`RELAY`] for why.
    native_only: &'static [(&'static str, &'static str)],
}

/// The relay's client.
pub const RELAY: Target = Target {
    spec_path: "contract/openapi.json",
    client_path: "clients/relay-client/src/lib.rs",
    replacements: &[
        ("Party", "sounding_protocol::Party"),
        ("Role", "sounding_protocol::Role"),
        ("SettlementOutcome", "sounding_protocol::SettlementOutcome"),
        ("SoundingState", "sounding_protocol::SoundingState"),
    ],
    // The WebSocket-upgrade endpoint. Its generated `send()` hands back
    // `reqwest::Upgraded`, which reqwest's wasm fetch backend does not have
    // — the only wasm32 errors in the whole client. A browser page has no
    // use for it anyway: its WebSockets are the platform's, not an
    // HTTP upgrade it performs itself. Fencing by target rather than by
    // feature means no consumer plumbing and nothing a native build could
    // misconfigure.
    native_only: &[("sounding_ws", "SoundingWs")],
};

/// Accounting's client.
///
/// One replacement, for the relay client's reason: a caller that authorizes a
/// Sounding through accounting and then watches it through the relay client
/// holds both clients' idea of `SoundingState`, and a hand-written conversion
/// between two identical closed enums is exactly the mirror this repository
/// deletes. The relay client replaces the same type.
pub const ACCOUNTING: Target = Target {
    spec_path: "contract/accounting-openapi.json",
    client_path: "clients/accounting-client/src/lib.rs",
    replacements: &[("SoundingState", "sounding_protocol::SoundingState")],
    native_only: &[],
};

/// Every committed client, in the order the binary writes them.
pub const TARGETS: [&Target; 2] = [&RELAY, &ACCOUNTING];

impl Target {
    /// Generate the client's `lib.rs` from its OpenAPI document.
    pub fn generate(&self, spec_json: &str) -> String {
        let spec: openapiv3::OpenAPI = serde_json::from_str(spec_json)
            .unwrap_or_else(|e| panic!("{} parses as OpenAPI: {e}", self.spec_path));

        let mut settings = progenitor::GenerationSettings::default();
        settings
            .with_interface(progenitor::InterfaceStyle::Builder)
            .with_tag(progenitor::TagStyle::Merged);
        for (from, to) in self.replacements {
            settings.with_replacement(*from, *to, [].into_iter());
        }

        let mut generator = progenitor::Generator::new(&settings);
        let tokens = generator
            .generate_tokens(&spec)
            .expect("the document generates a client");
        let mut file = syn::parse2::<syn::File>(tokens).expect("the generated tokens parse");
        self.fence_native_only(&mut file);
        let client = format!(
            "// @generated by `client-gen` from `{}`.\n\
             // Do not edit: run\n\
             // `cargo run --locked --manifest-path api/Cargo.toml -p client-gen` from the source tree's root.\n\
             \n\
             // progenitor quotes the OpenAPI document's descriptions verbatim as doc\n\
             // comments, so rustdoc can neither resolve their links nor parse their fences.\n\
             #![allow(rustdoc::broken_intra_doc_links, rustdoc::invalid_rust_codeblocks)]\n\
             \n{}",
            self.spec_path,
            prettyplease::unparse(&file)
        );
        rustfmt(&client)
    }

    /// Attach `#[cfg(not(target_arch = "wasm32"))]` to every `native_only`
    /// item: the `Client` methods by name, and the builder structs and their
    /// impls inside `mod builder`. Everything else in the document compiles
    /// for wasm as generated.
    fn fence_native_only(&self, file: &mut syn::File) {
        let cfg: syn::Attribute = syn::parse_quote!(#[cfg(not(target_arch = "wasm32"))]);
        let fenced_method = |ident: &syn::Ident| self.native_only.iter().any(|(m, _)| ident == m);
        let fenced_builder = |ident: &syn::Ident| self.native_only.iter().any(|(_, b)| ident == b);
        let impl_ident = |imp: &syn::ItemImpl| match imp.self_ty.as_ref() {
            syn::Type::Path(path) => path.path.segments.last().map(|s| s.ident.clone()),
            _ => None,
        };
        for item in &mut file.items {
            match item {
                // `impl Client { … }`: the entry methods.
                syn::Item::Impl(imp)
                    if imp.trait_.is_none()
                        && impl_ident(imp).is_some_and(|ident| ident == "Client") =>
                {
                    for method in &mut imp.items {
                        if let syn::ImplItem::Fn(method) = method
                            && fenced_method(&method.sig.ident)
                        {
                            method.attrs.push(cfg.clone());
                        }
                    }
                }
                // `pub mod builder { … }`: the builders, struct and impls.
                syn::Item::Mod(module) if module.ident == "builder" => {
                    let Some((_, items)) = &mut module.content else {
                        continue;
                    };
                    for item in items {
                        let (ident, attrs) = match item {
                            syn::Item::Struct(s) => (Some(s.ident.clone()), &mut s.attrs),
                            syn::Item::Impl(imp) => (impl_ident(imp), &mut imp.attrs),
                            _ => continue,
                        };
                        if ident.is_some_and(|ident| fenced_builder(&ident)) {
                            attrs.push(cfg.clone());
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

/// Run the toolchain's own `rustfmt` over the generated source.
///
/// `prettyplease` and `rustfmt` do not agree, and this file is a workspace
/// member that `cargo fmt --check` visits like any other — rustfmt's `ignore`
/// option, the alternative, is nightly-only. So the generator emits what
/// `cargo fmt` would leave alone, and the no-op check then compares like with
/// like. Only default options are used: the `cargo-progenitor` CLI's failure
/// was its nightly-only `wrap_comments` and `normalize_doc_attributes`, not
/// rustfmt itself.
///
/// One invocation for both targets, on purpose: two copies of this would be
/// two ways for a committed client to stop being what `cargo fmt` leaves
/// alone.
fn rustfmt(source: &str) -> String {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let mut child = Command::new("rustfmt")
        .arg("--edition")
        .arg("2024")
        .arg("--emit")
        .arg("stdout")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("rustfmt is on PATH (it is in the dev shell)");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(source.as_bytes())
        .expect("feeding rustfmt");
    let output = child.wait_with_output().expect("rustfmt runs");
    assert!(
        output.status.success(),
        "rustfmt refused the generated code"
    );
    String::from_utf8(output.stdout).expect("rustfmt emits UTF-8")
}

/// The source tree's root (the directory holding `api/`), where `contract/` and
/// the generated clients live — worked out from this crate's manifest.
pub fn public_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("api/client-gen sits two levels under the source tree's root")
        .to_path_buf()
}
