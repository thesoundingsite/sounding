# Third-party notices for the served bundles

This covers what the two sites serve:

- the hosted site, thesounding.site: the bundles `nix build
  .#web-dist-accounting-cut` and `.#web-dist-cut` produce (the five pages,
  `wasm/join/*`, `wasm/pages/*` and `about/how/*`), released as `paid/` in
  each release archive (`.#release-archive`);
- the free page, free.thesounding.site: the bundle `nix build .#free-dist`
  produces (`index.html`, `wasm/*` and the `about/` pages), released as
  `free/` in the same archive.

They link the crates in the engine and frontend workspaces' locks in
addition to this tree's own code, which is MIT (`../LICENSE`). Every crate in
either closure is under a permissive license (MIT, MIT-0, Apache-2.0,
BSD-2-Clause, BSD-3-Clause, Zlib, ISC, Unicode-3.0, CC0-1.0, Unlicense,
BSL-1.0, CDLA-Permissive-2.0), except one under the Mozilla Public License
2.0 in the hosted site's bundle, whose notice this file carries. The free
page's bundle links no MPL code.

- **progenitor-client** — MPL-2.0. The runtime the two generated clients
  (`clients/relay-client`, `clients/accounting-client`) are built on, so it is
  compiled into the join bundle (`wasm/join/`) and into the native client
  (`crates/sounding-client`); the pages bundle is engine- and client-free
  and the free page talks to no API of ours, so neither links it. MPL-2.0
  is file-level: the crate's own source files stay under the MPL, nothing
  in this tree modifies them, and the source is available unmodified at
  <https://crates.io/crates/progenitor-client> and
  <https://github.com/oxidecomputer/progenitor>.

The engine, polytune (MIT, Copyright (c) 2023,2024 SINE Foundation e.V.),
is built unmodified from <https://github.com/sine-fdn/polytune> at the commit
`crates/core/Cargo.toml` pins, and its license file is `LICENSE.md` there;
its oblivious-transfer core, `src/ot_core/`, is also Copyright 2019-2024
Galois, Inc. (MIT, `src/ot_core/LICENSE.md`). Both are compiled into the
join bundle and the free page's bundle (`wasm/sounding_web_free_bg.wasm`).

The AI:X badge images the footer shows, `web-rs/prefs/0rwx/AI-X-light.svg`
and `AI-X-dark.svg` (shipped under every bundle's `0rwx/`: `wasm/join/`,
`wasm/pages/`, the free page's `wasm/` and each `about/how/`),
are 0rwx.com's, copied unmodified from
<https://github.com/NamtaoProductions/0rwx.com> (`static/`). Their author
releases them into the public domain on <https://0rwx.com>, whose own
footer says CC0; the repository carries no license file.

The wordmark's typeface, `web-rs/prefs/brand/SpaceGrotesk-thesounding.woff2`
(shipped under each bundle's `brand/`, the free page's included), is Space
Grotesk, Copyright 2020 The Space Grotesk Project Authors
(<https://github.com/floriankarsten/space-grotesk>), under the SIL Open Font
License 1.1, whose text ships beside it as `OFL.txt`. It is a subset of the
family: `brand/README.md` says how it was cut.

The closures with licenses, to check this file against (inside `nix develop`;
the served app is built with its `accounting` feature, and the last crate is
the free page's):

    for p in "sounding-web-app --features accounting" sounding-web-pages \
        sounding-web-free-page; do
      cargo tree --locked --manifest-path web-rs/Cargo.toml -p $p \
        --target wasm32-unknown-unknown -e normal --prefix none -f '{p} {l}'
    done | sort -u
