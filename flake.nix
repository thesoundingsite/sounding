{
  description = "Sounding: the 2PC engine, the browser app, and the builders of the served bundle";

  # The same nixpkgs revision the deployed service builds with, so a dist
  # built here from the served commit, on x86_64-linux, is meant to be
  # byte-for-byte the one that is served. Which commit is served is not
  # published yet (README.md).
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs =
    { self, nixpkgs }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
        "aarch64-darwin"
      ];
      forAllSystems = f: nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
    in
    {
      # The build products (nix/packages.nix): `web-dist-accounting-cut` is
      # what the hosted site serves, every route; `web-dist-cut` is the same
      # with a stub checkout instead of accounts, for local development;
      # `free-dist` is the free page; `join-dist`, `join-dist-accounting` and
      # `pages-dist` are the halves they are composed from; `house-demo` is
      # the native house client.
      packages = forAllSystems (pkgs: import ./nix/packages.nix { inherit pkgs; });

      # Every dist building is its own packaging test: the locked wasm32
      # cargo build, the version-matched wasm-bindgen step, the dist
      # transforms' fail-loudly greps. `nix flake check` builds them all.
      checks = forAllSystems (
        pkgs:
        let
          ours = self.packages.${pkgs.stdenv.hostPlatform.system};
        in
        {
          inherit (ours)
            join-dist
            join-dist-accounting
            free-dist
            how-dist
            how-dist-free
            pages-dist
            web-dist-cut
            web-dist-accounting-cut
            house-demo
            ;
          # Every document this tree cites is in this tree.
          doc-refs = pkgs.runCommand "doc-refs" { } ''
            bash ${./nix/check-doc-refs.sh} ${self}
            touch $out
          '';
        }
      );

      # Enough to run the three workspaces' tests and the wasm checks:
      # nixpkgs' rustc (the toolchain the dists build with; it bundles the
      # wasm32-unknown-unknown std beside the host one), lld for the wasm
      # link, wasm-opt, the wasm-bindgen CLI at the lock's version, trunk
      # for the edit loop. No services, no Postgres: the servers are not in
      # this repository.
      devShells = forAllSystems (pkgs: {
        default = pkgs.mkShell {
          packages = with pkgs; [
            cargo
            rustc
            rustfmt
            clippy
            cargo-nextest
            lld
            binaryen
            pkg-config
            trunk
            nixfmt
            (callPackage ./nix/wasm-bindgen-cli.nix { })
          ];
        };
      });

      # `nix fmt`: the RFC 166 formatter, over this tree's own Nix files.
      formatter = forAllSystems (
        pkgs:
        pkgs.writeShellApplication {
          name = "sounding-public-fmt";
          runtimeInputs = [ pkgs.nixfmt ];
          text = ''
            if [ "$#" -eq 0 ] || { [ "$#" -eq 1 ] && [ "$1" = . ]; }; then
              set -- nix/*.nix flake.nix
            fi
            exec nixfmt "$@"
          '';
        }
      );
    };
}
