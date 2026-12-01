#!/usr/bin/env bash
# This tree's whole check, run by CI on every push and runnable by hand:
#
#   nix develop -c nix/ci.sh
#
# The flake's checks (every dist, the doc-refs guard), then the three
# cargo workspaces at zero warnings: formatting, clippy on every feature
# shape the tests run, rustdoc, the tests, and the wasm canaries. Every
# feature shape here is tested because the dists build some of them and
# the rest must not rot unbuilt.
set -euo pipefail
cd "$(dirname "$0")/.."
# Incremental caches help an edit loop, not a full check.
export CARGO_INCREMENTAL=0

nix flake check --print-build-logs

cargo fmt --all --check
cargo fmt --all --check --manifest-path web-rs/Cargo.toml
cargo fmt --all --check --manifest-path api/Cargo.toml
nixfmt --check nix/*.nix flake.nix

cargo clippy --locked --all-targets --workspace --all-features --manifest-path api/Cargo.toml -- -D warnings
cargo clippy --locked --all-targets --workspace --all-features -- -D warnings
cargo clippy --locked --all-targets --manifest-path web-rs/Cargo.toml -- -D warnings
cargo clippy --locked --all-targets --manifest-path web-rs/Cargo.toml -p sounding-web-copy --features preview-locales -- -D warnings
cargo clippy --locked --all-targets --manifest-path web-rs/Cargo.toml -p sounding-web-prefs --features ssr,preview-locales -- -D warnings
cargo clippy --locked --all-targets --manifest-path web-rs/Cargo.toml -p sounding-web-prefs --features ssr -- -D warnings
cargo clippy --locked --all-targets --manifest-path web-rs/Cargo.toml -p sounding-web-app --no-default-features --features ssr -- -D warnings
cargo clippy --locked --all-targets --manifest-path web-rs/Cargo.toml -p sounding-web-pages --no-default-features --features ssr -- -D warnings
cargo clippy --locked --all-targets --manifest-path web-rs/Cargo.toml -p sounding-web-free-page --no-default-features --features ssr -- -D warnings
cargo clippy --locked --all-targets --manifest-path web-rs/Cargo.toml -p sounding-web-app --features accounting -- -D warnings
cargo clippy --locked --all-targets --manifest-path web-rs/Cargo.toml -p sounding-web-app --no-default-features --features ssr,accounting -- -D warnings

RUSTDOCFLAGS='-D warnings' cargo doc --locked --no-deps --workspace --all-features --manifest-path api/Cargo.toml
RUSTDOCFLAGS='-D warnings' cargo doc --locked --no-deps --workspace --all-features
RUSTDOCFLAGS='-D warnings' cargo doc --locked --no-deps --workspace --manifest-path web-rs/Cargo.toml

cargo nextest run --locked --workspace --all-features --manifest-path api/Cargo.toml
cargo nextest run --locked --workspace --all-features
cargo nextest run --locked --manifest-path web-rs/Cargo.toml
# ssr and csr are mutually exclusive leptos features, and the copy and
# preferences crates have shapes the dists never build: each gets its own
# invocation.
cargo nextest run --locked --manifest-path web-rs/Cargo.toml -p sounding-web-copy --features preview-locales
cargo nextest run --locked --manifest-path web-rs/Cargo.toml -p sounding-web-prefs --features ssr,preview-locales
cargo nextest run --locked --manifest-path web-rs/Cargo.toml -p sounding-web-prefs --features ssr
cargo nextest run --locked --manifest-path web-rs/Cargo.toml -p sounding-web-app --no-default-features --features ssr
cargo nextest run --locked --manifest-path web-rs/Cargo.toml -p sounding-web-pages --no-default-features --features ssr
cargo nextest run --locked --manifest-path web-rs/Cargo.toml -p sounding-web-free-page --no-default-features --features ssr
cargo nextest run --locked --manifest-path web-rs/Cargo.toml -p sounding-web-app --features accounting
cargo nextest run --locked --manifest-path web-rs/Cargo.toml -p sounding-web-app --no-default-features --features ssr,accounting

# The wasm canaries, with the getrandom backend the dists build with.
RUSTFLAGS='--cfg getrandom_backend="wasm_js"' cargo check -p sounding-client --no-default-features --locked --target wasm32-unknown-unknown
RUSTFLAGS='--cfg getrandom_backend="wasm_js"' cargo check --locked --manifest-path web-rs/Cargo.toml --target wasm32-unknown-unknown
RUSTFLAGS='--cfg getrandom_backend="wasm_js"' cargo check --locked --manifest-path web-rs/Cargo.toml -p sounding-web-app --features accounting --target wasm32-unknown-unknown

echo "ci: every check passed"
