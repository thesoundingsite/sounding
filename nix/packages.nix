# This tree's build products, as one attribute set over a nixpkgs: the
# two wasm dists (join-dist.nix, pages-dist.nix), the served compositions of
# them, and the catalog round trip. Imported by this tree's flake
# (`../flake.nix`); it takes nothing but a nixpkgs, so any flake that imports
# it builds the same derivations: same source fileset, same toolchain, same
# store paths.
{ pkgs }:
let
  inherit (pkgs) lib;
  fs = lib.fileset;
  # The web-rs workspace and everything its path deps reach: `../crates/*`
  # (which pull the embedded circuit sources; polytune itself is a git
  # dependency, fetched by the hash in cargo-git-hashes.nix), `../clients/relay-client` (the typed relay client), the root
  # manifest those members inherit from — and the one file outside any
  # workspace the join page links, the shipped stylesheet. A fileset rather
  # than the tree whole: a commit that touches only files outside it (the
  # documents, README, this flake) leaves the dists' input hash — and
  # so the build — untouched.
  joinSrc = fs.toSource {
    root = ./..;
    fileset = fs.unions [
      ../web-rs
      ../crates
      ../clients
      ../circuits
      ../Cargo.toml
      ../web/src/theme.css
      ../web/src/styles.css
    ];
  };
  # The "How it works" page and what its shell loads: the page's own
  # files, the shared stylesheet, and the prefs it pastes from. No wasm,
  # and a fileset of its own, so a page edit leaves the wasm dists' input
  # hash alone.
  howSrc = fs.toSource {
    root = ./..;
    fileset = fs.unions [
      (fs.difference ../web/how ../web/how/README.md)
      ../web/src/theme.css
      ../web-rs/prefs/theme.js
      ../web-rs/prefs/0rwx
      ../web-rs/prefs/brand
    ];
  };
  wasm-bindgen-cli = pkgs.callPackage ./wasm-bindgen-cli.nix { };
  # The third-party notices (web/THIRD-PARTY.md), shipped in every bundle
  # as about/third-party.txt: the same path on both sites, and a .txt that
  # relayd and Pages both serve as text/plain.
  thirdParty = ../web/THIRD-PARTY.md;
  # The engine workspace alone, for the native house binary: no web-rs, no
  # stylesheets, so a page-only commit does not rebuild it.
  engineSrc = fs.toSource {
    root = ./..;
    fileset = fs.unions [
      ../crates
      ../clients
      ../circuits
      ../Cargo.toml
      ../Cargo.lock
    ];
  };
in
rec {
  # The Leptos app as a servable artifact: join.html + index.html over one
  # bundle under wasm/join/.
  join-dist = pkgs.callPackage ./join-dist.nix {
    src = joinSrc;
    inherit wasm-bindgen-cli;
  };
  # The same app in accounting mode (a cargo feature, two store paths —
  # web-dist/web-dist-accounting's pattern).
  join-dist-accounting = pkgs.callPackage ./join-dist.nix {
    src = joinSrc;
    inherit wasm-bindgen-cli;
    accounting = true;
  };
  # The house client (`house-demo`), native.
  house-demo = pkgs.callPackage ./house-demo.nix { src = engineSrc; };
  # The free tier's page, a static directory of its own.
  free-dist = pkgs.callPackage ./free-dist.nix {
    src = joinSrc;
    inherit wasm-bindgen-cli;
    how = how-dist-free;
    inherit thirdParty;
  };
  # The same page as the free site serves it, at about/how/ under any
  # prefix: relative paths, opening on the free walk.
  how-dist-free = pkgs.callPackage ./how-dist.nix {
    src = howSrc;
    base = "";
    tier = "free";
  };
  # The "How it works" page as the hosted site serves it, at /about/how/.
  how-dist = pkgs.callPackage ./how-dist.nix {
    src = howSrc;
    base = "/about/how/";
    tier = "hosted";
  };
  # The /about/privacy + /about/security pages, engine-free.
  pages-dist = pkgs.callPackage ./pages-dist.nix {
    src = joinSrc;
    inherit wasm-bindgen-cli;
  };
  # The served dist, whole — every route Leptos: index.html and join.html
  # over the one app bundle, about/privacy/ and about/security/ over the
  # pages bundle, and about/how/, the plain-files How it works page. The
  # names keep the web-dist prefixes the deployment points at; the
  # accounting variant takes the accounting-shape app.
  web-dist-cut = pkgs.runCommand "sounding-web-dist-cut" { } ''
    mkdir -p $out
    cp ${join-dist}/join.html $out/join.html
    cp ${join-dist}/index.html $out/index.html
    cp ${join-dist}/favicon.ico $out/favicon.ico
    mkdir -p $out/wasm
    cp -r ${join-dist}/wasm/join $out/wasm/join
    cp -r ${pages-dist}/about $out/about
    chmod u+w $out/about
    cp -r ${how-dist} $out/about/how
    cp ${thirdParty} $out/about/third-party.txt
    cp -r ${pages-dist}/wasm/pages $out/wasm/pages
  '';
  web-dist-accounting-cut = pkgs.runCommand "sounding-web-dist-accounting-cut" { } ''
    mkdir -p $out
    cp ${join-dist-accounting}/join.html $out/join.html
    cp ${join-dist-accounting}/index.html $out/index.html
    cp ${join-dist-accounting}/favicon.ico $out/favicon.ico
    mkdir -p $out/wasm
    cp -r ${join-dist-accounting}/wasm/join $out/wasm/join
    cp -r ${pages-dist}/about $out/about
    chmod u+w $out/about
    cp -r ${how-dist} $out/about/how
    cp ${thirdParty} $out/about/third-party.txt
    cp -r ${pages-dist}/wasm/pages $out/wasm/pages
  '';
  # What a release carries: the hosted site's whole dist under `paid/`
  # and the free page under `free/`, built once. The hosted site serves
  # `paid/` from a release by its pinned hash, so what it serves is what a
  # public release build produced; `nix hash path` of this directory is
  # that hash, so anyone can rebuild a release and compare.
  release-bundles = pkgs.runCommand "sounding-release-bundles" { } ''
    mkdir -p $out
    cp -r ${web-dist-accounting-cut} $out/paid
    cp -r ${free-dist} $out/free
  '';
  # The same directory as the file a release attaches and attests: a tar
  # with names sorted and owners, times and the gzip header fixed, so the
  # same bundles always give the same bytes.
  release-archive = pkgs.runCommand "sounding-release.tar.gz" { } ''
    tar --sort=name --mtime=@0 --owner=0 --group=0 --numeric-owner \
      --format=gnu -C ${release-bundles} -cf - paid free | gzip -9 -n > $out
  '';
}
// lib.optionalAttrs pkgs.stdenv.hostPlatform.isLinux {
  # The catalog round trip: a dev-shell tool with a heavy closure (Qt, a
  # Bergamot model, Argos), so a package rather than a shell input.
  backtranslate-catalog = pkgs.callPackage ./backtranslate-catalog.nix { };
}
