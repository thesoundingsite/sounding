# Contributing

How to build, test and change this tree. What the tree holds, and the one
command that builds the served bundle, are in `README.md`; how the parts fit
together is `docs/architecture.md`. Translators need neither: their guide is
`web-rs/copy/CONTRIBUTING.md`.

## The shell

    nix develop

opens a shell with everything below: nixpkgs' Rust (the same `rustc` the
dists are built with, carrying the `wasm32-unknown-unknown` std),
rustfmt, clippy, cargo-nextest, `lld` for the wasm link, `wasm-opt`,
trunk, the wasm-bindgen CLI at the version the frontend lock pins
(`nix/wasm-bindgen-cli.nix`), and nixfmt. It starts no services.

## Three cargo workspaces

Each has its own `Cargo.lock`, and a cargo command has to say which one it
means (run it from the directory, or pass `--manifest-path`):

| Workspace | Path | Holds |
|---|---|---|
| engine | `Cargo.toml` | `crates/*` and the generated `clients/*` |
| frontend | `web-rs/Cargo.toml` | the Leptos app and pages, the driver, the run and session layers, the free tier, copy, preferences |
| api | `api/Cargo.toml` | the two API traits, their contract emitters, `client-gen` |

**Never run a wholesale `cargo update`, and build with `--locked`.** The
locks are part of what a skeptic rebuilds, so every version in them moves
only as a deliberate, named change; the engine and e2e locks' movements are
even enumerated, with what forced each, in the operator's lock tests.
`--locked` makes cargo fail instead of quietly resolving something else.
polytune itself comes from upstream by git commit (`crates/core/Cargo.toml`
names it; `nix/cargo-git-hashes.nix` holds its content hash for the Nix
builds), and moving it means changing the commit, the locks and the hash
together. A
change that needs a new dependency version is a deliberate, named change to
one lock, never the side effect of another command. If it moves
`wasm-bindgen`, the pin in `nix/wasm-bindgen-cli.nix` (version and two
hashes) has to follow; an evaluation-time assertion names the fix.

## Tests

Every workspace runs under nextest:

    cargo nextest run --locked --workspace --all-features
    cargo nextest run --locked --workspace --all-features --manifest-path api/Cargo.toml
    cargo nextest run --locked --manifest-path web-rs/Cargo.toml

The frontend has feature shapes the default run does not compile. Leptos's
`ssr` and `csr` features exclude each other, so the server-side render
tests need their own invocations:

    cargo nextest run --locked --manifest-path web-rs/Cargo.toml -p sounding-web-copy --features preview-locales
    cargo nextest run --locked --manifest-path web-rs/Cargo.toml -p sounding-web-prefs --features ssr,preview-locales
    cargo nextest run --locked --manifest-path web-rs/Cargo.toml -p sounding-web-prefs --features ssr
    cargo nextest run --locked --manifest-path web-rs/Cargo.toml -p sounding-web-app --no-default-features --features ssr
    cargo nextest run --locked --manifest-path web-rs/Cargo.toml -p sounding-web-pages --no-default-features --features ssr
    cargo nextest run --locked --manifest-path web-rs/Cargo.toml -p sounding-web-free-page --no-default-features --features ssr
    cargo nextest run --locked --manifest-path web-rs/Cargo.toml -p sounding-web-app --features accounting
    cargo nextest run --locked --manifest-path web-rs/Cargo.toml -p sounding-web-app --no-default-features --features ssr,accounting

The browser crates' tests run natively over the driver's fakes. The render
tests cannot see Leptos owner or disposal mistakes, so a change under
`web-rs/` also needs a walk in a real browser (below), console open.

`nix flake check` builds every dist; each build is its own packaging test.

## The wasm checks

Every wasm32 build needs the getrandom backend chosen by cfg, because
`sounding-protocol-core` draws PAKE entropy on both targets. The nix
builders set it; a hand-run wasm build must too:

    RUSTFLAGS='--cfg getrandom_backend="wasm_js"' cargo check --locked -p sounding-client --no-default-features --target wasm32-unknown-unknown
    RUSTFLAGS='--cfg getrandom_backend="wasm_js"' cargo check --locked --manifest-path web-rs/Cargo.toml --target wasm32-unknown-unknown
    RUSTFLAGS='--cfg getrandom_backend="wasm_js"' cargo check --locked --manifest-path web-rs/Cargo.toml -p sounding-web-app --features accounting --target wasm32-unknown-unknown

The first is the canary: `sounding-client` with its native transports
fenced off must still compile for the browser, which keeps the shared
no-I/O layer (`crates/peer`) honest.

## Format and lints

Formatting is rustfmt's defaults (no `rustfmt.toml`) and RFC 166 for Nix:

    cargo fmt --all --check                       # in each workspace
    nix fmt                                       # this tree's .nix files

Lints run at zero warnings, per workspace and per feature shape the tests
use, for example:

    cargo clippy --locked --all-targets --workspace --all-features -- -D warnings
    cargo clippy --locked --all-targets --manifest-path web-rs/Cargo.toml -- -D warnings
    RUSTDOCFLAGS='-D warnings' cargo doc --locked --no-deps --workspace --all-features

Fix a warning at its site. A lint that is wrong for one site gets an
`#[allow(…)]` there with a comment saying why, never a crate-level allow.
The one exception is generated: the two progenitor clients carry a
`#![allow(rustdoc::…)]` header that `client-gen` writes.

## The edit loop

The served bundle is a nix build (`README.md`). For iterating on a page,
trunk serves it with rebuild on save; the dev shell already has the
wasm-bindgen CLI on `PATH`:

    cd web-rs/pages        # /about/privacy and /about/security
    RUSTFLAGS='--cfg getrandom_backend="wasm_js"' trunk serve --features preview-locales

    cd web-rs/free-page    # the free tier's page
    RUSTFLAGS='--cfg getrandom_backend="wasm_js"' trunk serve

    cd web-rs/app          # the Initiator and join app, on :8081
    RUSTFLAGS='--cfg getrandom_backend="wasm_js"' trunk serve

The app's pages render on their own, but creating or joining a Sounding
needs a relay: `web-rs/app/Trunk.toml` proxies `/api/` to
`127.0.0.1:8080` and the app opens its WebSocket there directly. This tree
does not include a relay server; `api/relay` is its contract.

A `Cargo.toml` or `Trunk.toml` edit needs a restart. A wasm panic prints its
message and location to the console (every entry installs
`console_error_panic_hook`). Browsers cache the un-hashed `/wasm/…` names of
the nix dist, so bypass the cache after each rebuild.

## The contract and the clients

`contract/` and `clients/` are generated and never edited by hand. Change
the API trait in `api/relay` or `api/accounting` (or a message type in
`crates/protocol`), then regenerate with the commands in `README.md`. The
api workspace's tests (`tests/contract.rs`, `client-gen`'s `tests/no_op.rs`)
regenerate and diff, and fail naming the drift.

## Copy

Every user-facing string is in a Fluent catalog under `web-rs/copy/i18n/`;
`en.ftl` is the reference. `web-rs/copy/CONTRIBUTING.md` covers editing,
regenerating, reviewing and adding a language.
