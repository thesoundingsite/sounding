# The Leptos join page, built for serving:
# what `trunk build` produces on :8081 in dev, done in the Nix sandbox —
# trunk wants the network for its tool cache, so this derivation performs
# its steps directly (nix/pages-dist.nix does the same for the static
# pages): the locked wasm32 cargo build, wasm-bindgen, wasm-opt at the
# same release default.
#
# Output: `join.html` and `index.html` (the Initiator entry — one bundle,
# both entries) plus the shared assets under `wasm/join/` — unhashed names,
# deliberately (web/README.md says what that asks of a browser after a
# rebuild). Each page is assembled from its own shell in
# `web-rs/app/` (the shells stay the single source) by replacing its
# data-trunk directives with the packaged stylesheet link and theme script,
# and adding the module-init script `start.js`; a missing directive fails
# the build rather than shipping a stale shell.
{
  lib,
  stdenv,
  rustPlatform,
  cargo,
  rustc,
  lld,
  binaryen,
  wasm-bindgen-cli,
  src,
  # The build-time mode switch, the web-dist pattern: false is the stub
  # checkout, true compiles the accounting flow in and the stub out. Two
  # store paths, like web-dist/web-dist-accounting.
  accounting ? false,
}:

let
  lock = builtins.fromTOML (builtins.readFile "${src}/web-rs/Cargo.lock");
  lockedWasmBindgen =
    (lib.findFirst (p: p.name == "wasm-bindgen") { version = "absent"; } lock.package).version;
in

# Eval-time guard, duplicated in nix/pages-dist.nix: the CLI hard-requires
# the crate version it was built from.
assert lib.assertMsg (lockedWasmBindgen == wasm-bindgen-cli.version) ''
  wasm-bindgen is ${lockedWasmBindgen} in web-rs/Cargo.lock but
  nix/wasm-bindgen-cli.nix pins the CLI at ${wasm-bindgen-cli.version}.
  Bump the version and both hashes in nix/wasm-bindgen-cli.nix to match the lock.
'';

stdenv.mkDerivation {
  pname = "sounding-join-dist" + (if accounting then "-accounting" else "");
  version = (builtins.fromTOML (builtins.readFile "${src}/web-rs/app/Cargo.toml")).package.version;

  inherit src;

  cargoRoot = "web-rs";
  cargoDeps = rustPlatform.importCargoLock {
    lockFile = "${src}/web-rs/Cargo.lock";
    outputHashes = import ./cargo-git-hashes.nix;
  };

  nativeBuildInputs = [
    rustPlatform.cargoSetupHook
    cargo
    rustc
    # Same note as the engine bundle: nixpkgs' rustc does not bundle
    # rust-lld, and wasm32-unknown-unknown links with `lld` from PATH.
    lld
    wasm-bindgen-cli
    binaryen
  ];

  buildPhase = ''
    runHook preBuild

    cd web-rs
    # The repo-standard getrandom cfg (sounding-protocol carries PAKE
    # entropy on both targets).
    export RUSTFLAGS='--cfg getrandom_backend="wasm_js"'
    # Default features = csr, the trunk build's own configuration; the
    # accounting shape adds its feature on top.
    cargo build --release --locked --offline \
      --target wasm32-unknown-unknown \
      -p sounding-web-app ${lib.optionalString accounting "--features accounting"}

    # The bin target keeps the package name's dashes; --out-name pins the
    # web-facing spelling independently of it — the dist's artifact names
    # under wasm/join/ are a serving contract (the broker's deploy and the
    # composed dist reference them by name), not a reflection of the crate.
    wasm-bindgen --target web --out-name sounding_web_join --out-dir pkg \
      target/wasm32-unknown-unknown/release/sounding-web-app.wasm

    # wasm-pack's release default, matching the engine bundle's step.
    wasm-opt -O pkg/sounding_web_join_bg.wasm -o pkg/sounding_web_join_bg.wasm
    cd ..

    runHook postBuild
  '';

  installPhase = ''
    runHook preInstall
    mkdir -p $out/wasm/join
    cp web-rs/pkg/sounding_web_join.js $out/wasm/join/
    cp web-rs/pkg/sounding_web_join_bg.wasm $out/wasm/join/
    # The stylesheets the dev page links through trunk's css directives —
    # verbatim, the shipped CSS is the spec.
    cp web/src/theme.css $out/wasm/join/theme.css
    cp web/src/styles.css $out/wasm/join/join.css

    # The scripts the pages load, as files: relayd serves the pages under a
    # Content-Security-Policy that refuses inline scripts (relayd is not in
    # this tree; the served header can be read off the live site). theme.js is the shells' own,
    # verbatim; start.js is the module init that used to sit inline.
    cp web-rs/prefs/theme.js $out/wasm/join/theme.js
    # The AI:X badge images the footer mounts over (web-rs/prefs/footer.rs);
    # main.rs hands the footer this directory.
    cp -r web-rs/prefs/0rwx $out/wasm/join/0rwx
    test -f $out/wasm/join/0rwx/AI-X-light.svg -a -f $out/wasm/join/0rwx/AI-X-dark.svg
    # The icons and the wordmark's font (web-rs/prefs/brand/README.md),
    # beside theme.css, which loads the font by a path relative to itself.
    cp -r web-rs/prefs/brand $out/wasm/join/brand
    test -f $out/wasm/join/brand/favicon.svg -a -f $out/wasm/join/brand/SpaceGrotesk-thesounding.woff2
    # A browser asks for /favicon.ico at the root whatever the page links.
    cp web-rs/prefs/brand/favicon.ico $out/favicon.ico
    echo 'import init from "/wasm/join/sounding_web_join.js"; init();' > $out/wasm/join/start.js

    # join.html from the crate's own join.html shell: the data-trunk
    # directives become the packaged links. Fail loudly if a directive
    # moved — the transform must track the source, not guess at it.
    grep -q '<link data-trunk' web-rs/app/join.html
    grep -q '<script data-trunk src="../prefs/theme.js"></script>' web-rs/app/join.html
    sed -e 's|<link data-trunk rel="css" href="[^"]*/theme.css" />|<link rel="stylesheet" href="/wasm/join/theme.css" />|' \
        -e 's|<link data-trunk rel="css" href="[^"]*/styles.css" />|<link rel="stylesheet" href="/wasm/join/join.css" />|' \
        -e 's|<script data-trunk src="../prefs/theme.js"></script>|<script src="/wasm/join/theme.js"></script>|' \
        -e '/rel="copy-dir"[^>]*\/0rwx"/d' \
        -e '/rel="copy-dir"[^>]*\/brand"/d' \
        -e 's|</head>|  <script type="module" src="/wasm/join/start.js"></script>\n  </head>|' \
        web-rs/app/join.html > $out/join.html
    # The transform produced a page that actually points at the bundle.
    grep -q 'wasm/join/start.js' $out/join.html
    grep -q 'wasm/join/join.css' $out/join.html
    grep -q 'wasm/join/theme.css' $out/join.html

    # index.html, the Initiator entry, from its own shell — the same one bundle
    # serves both entries (main.rs path-routes the mount), so the same transform
    # points it at the same assets.
    grep -q '<link data-trunk' web-rs/app/index.html
    grep -q '<script data-trunk src="../prefs/theme.js"></script>' web-rs/app/index.html
    sed -e 's|<link data-trunk rel="css" href="[^"]*/theme.css" />|<link rel="stylesheet" href="/wasm/join/theme.css" />|' \
        -e 's|<link data-trunk rel="css" href="[^"]*/styles.css" />|<link rel="stylesheet" href="/wasm/join/join.css" />|' \
        -e 's|<script data-trunk src="../prefs/theme.js"></script>|<script src="/wasm/join/theme.js"></script>|' \
        -e '/rel="copy-dir"[^>]*\/0rwx"/d' \
        -e '/rel="copy-dir"[^>]*\/brand"/d' \
        -e 's|</head>|  <script type="module" src="/wasm/join/start.js"></script>\n  </head>|' \
        web-rs/app/index.html > $out/index.html
    grep -q 'wasm/join/start.js' $out/index.html
    grep -q 'wasm/join/join.css' $out/index.html
    grep -q 'wasm/join/theme.css' $out/index.html

    # No page may keep a directive or carry an inline script: either is a
    # page that breaks once served (the second under the CSP).
    for page in $out/join.html $out/index.html; do
      inline="$(grep -o '<script[^>]*>' $page | grep -v ' src="' || true)"
      if grep -q 'data-trunk' $page || [ -n "$inline" ]; then
        echo "$page keeps a trunk directive or an inline script" >&2
        exit 1
      fi
    done
    runHook postInstall
  '';
}
