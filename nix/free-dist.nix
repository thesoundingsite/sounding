# The free tier's page as a static directory (docs/free-tier.md):
# index.html, the about pages (about/privacy/ and about/security/ over the
# same bundle; about/how/, the plain-files walk) and one bundle under wasm/,
# every path relative, so it serves from any prefix on any static host. Built like
# join-dist.nix: the locked wasm32 cargo build, wasm-bindgen, wasm-opt.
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
  # The How it works page, built for this site (how-dist.nix, tier free).
  how,
  # The third-party notices, shipped as about/third-party.txt.
  thirdParty,
}:

let
  lock = builtins.fromTOML (builtins.readFile "${src}/web-rs/Cargo.lock");
  lockedWasmBindgen =
    (lib.findFirst (p: p.name == "wasm-bindgen") { version = "absent"; } lock.package).version;
in

assert lib.assertMsg (lockedWasmBindgen == wasm-bindgen-cli.version) ''
  wasm-bindgen is ${lockedWasmBindgen} in web-rs/Cargo.lock but
  nix/wasm-bindgen-cli.nix pins the CLI at ${wasm-bindgen-cli.version}.
'';

stdenv.mkDerivation {
  pname = "sounding-free-dist";
  version =
    (builtins.fromTOML (builtins.readFile "${src}/web-rs/free-page/Cargo.toml")).package.version;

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
    lld
    wasm-bindgen-cli
    binaryen
  ];

  buildPhase = ''
    runHook preBuild
    cd web-rs
    export RUSTFLAGS='--cfg getrandom_backend="wasm_js"'
    cargo build --release --locked --offline \
      --target wasm32-unknown-unknown \
      -p sounding-web-free-page
    wasm-bindgen --target web --out-name sounding_web_free --out-dir pkg-free \
      target/wasm32-unknown-unknown/release/sounding-web-free-page.wasm
    wasm-opt -O pkg-free/sounding_web_free_bg.wasm -o pkg-free/sounding_web_free_bg.wasm
    cd ..
    runHook postBuild
  '';

  installPhase = ''
    runHook preInstall
    mkdir -p $out/wasm
    # The bundle's two files are named by their content, so a release never
    # reuses a URL: GitHub Pages lets a browser keep any file for ten
    # minutes, and a cached JS glue with a newer wasm (or the reverse)
    # fails at start. The wasm first, then the glue, which names it.
    wasm_hash=$(sha256sum web-rs/pkg-free/sounding_web_free_bg.wasm | cut -c1-16)
    wasm_name=sounding_web_free_bg-$wasm_hash.wasm
    cp web-rs/pkg-free/sounding_web_free_bg.wasm $out/wasm/$wasm_name
    grep -q "'sounding_web_free_bg.wasm'" web-rs/pkg-free/sounding_web_free.js
    sed "s|'sounding_web_free_bg.wasm'|'$wasm_name'|" web-rs/pkg-free/sounding_web_free.js > glue.js
    grep -q "'$wasm_name'" glue.js
    js_name=sounding_web_free-$(sha256sum glue.js | cut -c1-16).js
    cp glue.js $out/wasm/$js_name
    cp web/src/theme.css $out/wasm/theme.css
    cp web/src/styles.css $out/wasm/free.css
    # The AI:X badge images the footer mounts over (web-rs/prefs/footer.rs);
    # main.rs hands the footer this directory.
    cp -r web-rs/prefs/0rwx $out/wasm/0rwx
    test -f $out/wasm/0rwx/AI-X-light.svg -a -f $out/wasm/0rwx/AI-X-dark.svg
    # The icons and the wordmark's font (web-rs/prefs/brand/README.md),
    # beside theme.css, which loads the font by a path relative to itself.
    cp -r web-rs/prefs/brand $out/wasm/brand
    test -f $out/wasm/brand/favicon.svg -a -f $out/wasm/brand/SpaceGrotesk-thesounding.woff2
    # A browser asks for /favicon.ico at the root whatever the page links.
    cp web-rs/prefs/brand/favicon.ico $out/favicon.ico

    # The shell's data-trunk directives become the packaged links; a
    # directive that moved fails the build rather than shipping a stale
    # shell.
    grep -q 'data-trunk' web-rs/free-page/index.html
    sed -e 's|<link data-trunk rel="css" href="[^"]*/theme.css" />|<link rel="stylesheet" href="./wasm/theme.css" />|' \
        -e 's|<link data-trunk rel="css" href="[^"]*/styles.css" />|<link rel="stylesheet" href="./wasm/free.css" />|' \
        -e '/rel="copy-dir"[^>]*\/0rwx"/d' \
        -e '/rel="copy-dir"[^>]*\/brand"/d' \
        -e "s|</head>|  <script type=\"module\">import init from \"./wasm/$js_name\"; init();</script>\\n  </head>|" \
        web-rs/free-page/index.html > $out/index.html
    grep -q "wasm/$js_name" $out/index.html
    grep -q 'wasm/theme.css' $out/index.html
    grep -q 'wasm/free.css' $out/index.html
    if grep -q 'data-trunk' $out/index.html; then
      echo "the free page keeps a trunk directive" >&2
      exit 1
    fi
    # One shell, three pages: main.rs picks by the pathname. The about
    # pages sit two directories down, so their paths climb out; a static
    # host redirects about/privacy to about/privacy/, which is what these
    # relative paths need.
    mkdir -p $out/about/privacy $out/about/security
    cp ${thirdParty} $out/about/third-party.txt
    for page in privacy security; do
      sed -e 's|"\./wasm/|"\.\./\.\./wasm/|g' $out/index.html > $out/about/$page/index.html
      if grep -q '"\./wasm/' $out/about/$page/index.html; then
        echo "about/$page keeps a path relative to the root" >&2
        exit 1
      fi
    done
    cp -r ${how} $out/about/how
    grep -q 'data-default-tier="free"' $out/about/how/index.html
    runHook postInstall
  '';
}
