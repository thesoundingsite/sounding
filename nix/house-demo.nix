# The house client as a binary: `sounding-client`'s `house-demo`, release
# profile, `--locked`, the build `cargo build -p sounding-client --bin
# house-demo` performs, done in the sandbox. A deployment that runs a house
# (pricingd spawns one per run) points at `$out/bin/house-demo`.
#
# The source is this tree's engine workspace and what it reaches: the crates,
# the clients and the embedded circuits (packages.nix passes a fileset
# filtered to that); polytune comes from upstream by the commit
# `crates/core/Cargo.toml` pins, verified by `cargo-git-hashes.nix`.
{
  rustPlatform,
  src,
}:

rustPlatform.buildRustPackage {
  pname = "house-demo";
  version =
    (builtins.fromTOML (builtins.readFile "${src}/crates/sounding-client/Cargo.toml")).package.version;

  inherit src;

  cargoLock = {
    lockFile = "${src}/Cargo.lock";
    outputHashes = import ./cargo-git-hashes.nix;
  };
  cargoBuildFlags = [
    "-p"
    "sounding-client"
    "--bin"
    "house-demo"
  ];

  # The client's own suites run in `nix/ci.sh`; its runs against a real
  # relayd are the operator's, which has the relay to talk to. The sandbox
  # has neither.
  doCheck = false;

  # Keep the Cargo.lock's crypto crates built from source rather than linked
  # against system libraries: nixpkgs' cargo setup hook otherwise exports
  # AWS_LC_SYS_USE_SYSTEM, OPENSSL_NO_VENDOR and friends for every
  # buildRustPackage, which points such crates at system libraries.
  dontCargoUseSystemLibs = true;

  meta.mainProgram = "house-demo";
}
