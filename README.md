# Sounding

Everything a skeptic needs to rebuild the browser bundle and audit the claim
"we cannot see your number": the two-party-computation engine (`crates/`,
over upstream polytune, pinned by git commit), the wire vocabulary and the
two generated clients (`clients/`, from the contract under `contract/`), the
browser app and the policy pages (`web-rs/`, with the stylesheet in `web/`),
the circuits the engine garbles (`circuits/`), and the documents that
describe the whole system, under `docs/` (start with `docs/README.md`).

The paid service's servers, relayd and accountingd, are not in this
repository. What is here is everything your browser runs and the contract
those servers speak, so what runs on your device can be rebuilt and
checked from this repository alone.

Build what is served, with Nix and nothing else installed:

    nix build .#web-dist-accounting-cut  # the hosted site: index.html,
                                         # join.html, the about pages
                                         # (about/privacy, about/security,
                                         # about/how) and the two wasm
                                         # bundles, accounts compiled in
    nix build .#free-dist                # the free page
    nix build .#web-dist-cut             # the same pages as the first with
                                         # a stub checkout instead of
                                         # accounts: for local development,
                                         # never served

**What you can check today, and what you cannot.** You can rebuild any
commit and read every file it would serve. You cannot yet tie a served file
to a commit: the site does not publish which commit it runs, its pages load
the bundles without Subresource Integrity, and the files are named without
a content hash. The deployed builds run on x86_64-linux; whether the other
systems the flake offers produce identical bytes has not been measured.
Closing that gap is planned: the served files built by this repository's
public CI and published beside the commit they came from
(`docs/protocol.md` §6).

`nix develop` opens a shell with the toolchain the bundle is built with
(nixpkgs' Rust, the wasm-bindgen CLI at the lock's version, trunk); the
tests are `cargo nextest run --locked` here (the engine workspace), in
`web-rs/`, and in `api/`. Never run a wholesale `cargo update` here: every
lock movement is a deliberate change (CONTRIBUTING.md says why), and every
build is `--locked`.

`contract/` and `clients/` are generated, never edited: `api/` holds what
generates them (the two API traits and `client-gen`), and its tests fail
naming the drift if regenerating would change a committed file. To adopt a
deliberate change to a trait:

    cargo run --locked --manifest-path api/Cargo.toml --bin emit-contract
    cargo run --locked --manifest-path api/Cargo.toml --bin emit-accounting-contract
    cargo run --locked --manifest-path api/Cargo.toml -p client-gen

Translations are contributable without reading any of the above:
`web-rs/copy/CONTRIBUTING.md` is the guide — the catalogs, the checks, the
review sheet, adding a language.

A security problem: write to security@thesounding.site, not a public issue
(`SECURITY.md`).

License: MIT (`LICENSE`). Third-party notices for the bundle's closure:
`web/THIRD-PARTY.md`.
