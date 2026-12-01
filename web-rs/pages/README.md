# The /about/privacy and /about/security pages

The two policy pages in Leptos: this crate renders each page's `<main>`
from the approved copy. The trunk entry serves both: a path containing
`security` mounts the security page, anything else the privacy page.

A `web-rs` workspace member like its siblings: leptos and friends resolve
in this workspace's ordinary lock and never enter the engine's.

## Copy

The approved copy is `web-rs/copy/i18n/en.ftl`, the copy crate's
auditable surface; this crate renders
`sounding_web_copy::privacy` and `::security`'s generated consts. A
removed or renamed catalog entry is a compile error here; the claim pins
and catalog-walk vetoes live with the copy crate.

## Build and test

Inside the dev shell (`nix develop --no-pure-eval`):

    cargo test -p sounding-web-pages --no-default-features --features ssr   # render tests
    trunk build --release                                                   # dist/, CSR

The ssr feature exists solely so tests can render to a string; the page
itself is client-side only — no Leptos server anything, Dropshot remains
the API story. `trunk` is in the dev shell (from nixpkgs); it still needs
the wasm-bindgen CLI from `nix/wasm-bindgen-cli.nix` on PATH so it does
not try to download one.
