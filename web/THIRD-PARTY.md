# Third-party notices for the served bundle

The bundles `nix build .#web-dist-accounting-cut` and `.#web-dist-cut` produce — the five pages, `wasm/join/*`
and `wasm/pages/*` — link the crates in the two workspaces' locks in
addition to this tree's own code, which is MIT (`../LICENSE`). Every crate in
the closure is under a permissive license (MIT, Apache-2.0, BSD-2-Clause,
BSD-3-Clause, Zlib, ISC, Unicode-3.0, CC0-1.0, BSL-1.0, CDLA-Permissive-2.0)
except one under the Mozilla Public License 2.0, whose notice this file
carries:

- **progenitor-client** — MPL-2.0. The runtime the two generated clients
  (`clients/relay-client`, `clients/accounting-client`) are built on, so it is
  compiled into the join bundle (`wasm/join/`) and into the native client
  (`crates/sounding-client`); the pages bundle is engine- and client-free
  and does not link it. MPL-2.0 is file-level: the crate's own source files
  stay under the MPL, nothing in this tree modifies them, and the source is
  available unmodified at <https://crates.io/crates/progenitor-client> and
  <https://github.com/oxidecomputer/progenitor>.

The engine, polytune (MIT, Copyright (c) 2023,2024 SINE Foundation e.V.),
is built unmodified from <https://github.com/sine-fdn/polytune> at the commit
`crates/core/Cargo.toml` pins, and its license file is `LICENSE.md` there;
its oblivious-transfer core, `src/ot_core/`, is also Copyright 2019-2024
Galois, Inc. (MIT, `src/ot_core/LICENSE.md`). Both are compiled into the
join bundle.

The AI:X badge images the footer shows, `web-rs/prefs/0rwx/AI-X-light.svg`
and `AI-X-dark.svg` (shipped under `wasm/join/0rwx/` and `wasm/pages/0rwx/`),
are 0rwx.com's, copied unmodified from
<https://github.com/NamtaoProductions/0rwx.com> (`static/`). Their author
releases them into the public domain on <https://0rwx.com>, whose own
footer says CC0; the repository carries no license file.

The wordmark's typeface, `web-rs/prefs/brand/SpaceGrotesk-thesounding.woff2`
(shipped under each bundle's `brand/`), is Space Grotesk, Copyright 2020 The
Space Grotesk Project Authors (<https://github.com/floriankarsten/space-grotesk>),
under the SIL Open Font License 1.1, whose text ships beside it as
`OFL.txt`. It is a subset of the family: `brand/README.md` says how it was cut.

The closure with licenses, to check this file against (inside `nix develop`;
the served app is built with its `accounting` feature):

    for p in "sounding-web-app --features accounting" sounding-web-pages \
        sounding-web-free-page; do
      cargo tree --locked --manifest-path web-rs/Cargo.toml -p $p \
        --target wasm32-unknown-unknown -e normal --prefix none -f '{p} {l}'
    done | sort -u
