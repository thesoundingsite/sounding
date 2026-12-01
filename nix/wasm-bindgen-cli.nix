# wasm-bindgen-cli at exactly the `wasm-bindgen` version in
# `web-rs/Cargo.lock`. The CLI refuses to process a module built against any other
# crate version, so this pin is load-bearing: nixpkgs' newest packaged CLI
# (0.2.126 at the current flake pin) trails the lock, hence the exact-version
# build here, in the same shape as nixpkgs' own
# pkgs/by-name/wa/wasm-bindgen-cli_0_2_*/package.nix files.
#
# When a `cargo update` moves `wasm-bindgen` in that lock, bump `version`
# and refresh both hashes (build once with `lib.fakeHash` in each spot and
# copy the "got:" value). `nix/join-dist.nix` and `nix/pages-dist.nix` assert
# the versions agree, so a stale pin is an eval-time error, never a silent skew.
{
  buildWasmBindgenCli,
  fetchCrate,
  rustPlatform,
}:

buildWasmBindgenCli rec {
  src = fetchCrate {
    pname = "wasm-bindgen-cli";
    version = "0.2.127";
    hash = "sha256-di+qBAdd7pENLiIB9CoZoab+W5xeDoByMREcCGTSzWo=";
  };

  cargoDeps = rustPlatform.fetchCargoVendor {
    inherit src;
    inherit (src) pname version;
    hash = "sha256-FTv2GZIAQs0ePdIZXIXil7JbZ6kIT05VG6vqC1qNFxQ=";
  };
}
