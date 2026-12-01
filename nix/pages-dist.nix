# The /about/privacy and /about/security pages as a servable artifact:
# sounding-web-pages built
# the way nix/join-dist.nix builds the app — the locked wasm32 cargo
# build, wasm-bindgen, wasm-opt — with no engine anywhere near it, which
# is the point of the crate's smallness.
#
# Output: `about/privacy/index.html` and `about/security/index.html` plus
# the one bundle both load under `wasm/pages/` (main.rs picks the page off
# the pathname). Every path the pages name is absolute, so a directory URL
# with or without its trailing slash loads the same page.
# Both pages are assembled from the crate's `index.html` shell; the
# security variant swaps the <title> to the shipped page's. A missing
# data-trunk directive fails the build rather than shipping a stale
# shell.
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
}:

let
  lock = builtins.fromTOML (builtins.readFile "${src}/web-rs/Cargo.lock");
  lockedWasmBindgen =
    (lib.findFirst (p: p.name == "wasm-bindgen") { version = "absent"; } lock.package).version;
in

# Same eval-time guard as nix/join-dist.nix: the CLI hard-requires the
# crate version it was built from.
assert lib.assertMsg (lockedWasmBindgen == wasm-bindgen-cli.version) ''
  wasm-bindgen is ${lockedWasmBindgen} in web-rs/Cargo.lock but
  nix/wasm-bindgen-cli.nix pins the CLI at ${wasm-bindgen-cli.version}.
  Bump the version and both hashes in nix/wasm-bindgen-cli.nix to match the lock.
'';

stdenv.mkDerivation {
  pname = "sounding-pages-dist";
  version = (builtins.fromTOML (builtins.readFile "${src}/web-rs/pages/Cargo.toml")).package.version;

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
    # Same note as the app bundle: nixpkgs' rustc does not bundle
    # rust-lld, and wasm32-unknown-unknown links with `lld` from PATH.
    lld
    wasm-bindgen-cli
    binaryen
  ];

  buildPhase = ''
    runHook preBuild

    cd web-rs
    # The repo-standard getrandom cfg, for uniformity with the workspace
    # build (the pages crate itself carries no entropy).
    export RUSTFLAGS='--cfg getrandom_backend="wasm_js"'
    # Default features = csr, the trunk build's own configuration.
    cargo build --release --locked --offline \
      --target wasm32-unknown-unknown \
      -p sounding-web-pages

    wasm-bindgen --target web --out-name sounding_web_pages --out-dir pkg-pages \
      target/wasm32-unknown-unknown/release/sounding-web-pages.wasm

    # wasm-pack's release default, matching the app bundle's step.
    wasm-opt -O pkg-pages/sounding_web_pages_bg.wasm -o pkg-pages/sounding_web_pages_bg.wasm
    cd ..

    runHook postBuild
  '';

  installPhase = ''
    runHook preInstall
    mkdir -p $out/wasm/pages
    cp web-rs/pkg-pages/sounding_web_pages.js $out/wasm/pages/
    cp web-rs/pkg-pages/sounding_web_pages_bg.wasm $out/wasm/pages/
    # The stylesheets the dev page links through trunk's css directives —
    # verbatim, the shipped CSS is the spec.
    cp web/src/theme.css $out/wasm/pages/theme.css
    cp web/src/styles.css $out/wasm/pages/pages.css

    # The scripts the pages load, as files: relayd serves the pages under a
    # Content-Security-Policy that refuses inline scripts (relayd is not in
    # this tree; the served header can be read off the live site). theme.js is the shells' own,
    # verbatim; start.js is the module init that used to sit inline.
    cp web-rs/prefs/theme.js $out/wasm/pages/theme.js
    # The AI:X badge images the footer mounts over (web-rs/prefs/footer.rs);
    # main.rs hands the footer this directory.
    cp -r web-rs/prefs/0rwx $out/wasm/pages/0rwx
    test -f $out/wasm/pages/0rwx/AI-X-light.svg -a -f $out/wasm/pages/0rwx/AI-X-dark.svg
    # The icons and the wordmark's font (web-rs/prefs/brand/README.md),
    # beside theme.css, which loads the font by a path relative to itself.
    cp -r web-rs/prefs/brand $out/wasm/pages/brand
    test -f $out/wasm/pages/brand/favicon.svg -a -f $out/wasm/pages/brand/SpaceGrotesk-thesounding.woff2
    echo 'import init from "/wasm/pages/sounding_web_pages.js"; init();' > $out/wasm/pages/start.js

    grep -q '<link data-trunk' web-rs/pages/index.html
    grep -q '<script data-trunk src="../prefs/theme.js"></script>' web-rs/pages/index.html
    transform() {
      sed -e 's|<link data-trunk rel="css" href="[^"]*/theme.css" />|<link rel="stylesheet" href="/wasm/pages/theme.css" />|' \
          -e 's|<link data-trunk rel="css" href="[^"]*/styles.css" />|<link rel="stylesheet" href="/wasm/pages/pages.css" />|' \
          -e 's|<script data-trunk src="../prefs/theme.js"></script>|<script src="/wasm/pages/theme.js"></script>|' \
          -e '/rel="copy-dir"[^>]*\/0rwx"/d' \
          -e '/rel="copy-dir"[^>]*\/brand"/d' \
          -e 's|</head>|  <script type="module" src="/wasm/pages/start.js"></script>\n  </head>|' \
          web-rs/pages/index.html
    }
    mkdir -p $out/about/privacy $out/about/security
    transform > $out/about/privacy/index.html
    # The security page's shipped title; main.rs mounts SecurityPage off
    # the /about/security pathname, so the html body is otherwise the same
    # shell.
    transform | sed 's|<title>What we store</title>|<title>Security model</title>|' > $out/about/security/index.html
    # The transforms produced pages that point at the bundle, and the
    # security title actually swapped.
    grep -q 'wasm/pages/start.js' $out/about/privacy/index.html
    grep -q 'wasm/pages/pages.css' $out/about/privacy/index.html
    grep -q 'wasm/pages/theme.css' $out/about/privacy/index.html
    grep -q '<title>Security model</title>' $out/about/security/index.html

    # No page may keep a directive or carry an inline script: either is a
    # page that breaks once served (the second under the CSP).
    for page in $out/about/privacy/index.html $out/about/security/index.html; do
      inline="$(grep -o '<script[^>]*>' $page | grep -v ' src="' || true)"
      if grep -q 'data-trunk' $page || [ -n "$inline" ]; then
        echo "$page keeps a trunk directive or an inline script" >&2
        exit 1
      fi
    done
    runHook postInstall
  '';
}
