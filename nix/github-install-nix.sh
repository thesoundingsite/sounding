#!/usr/bin/env bash
# Installs Nix on a GitHub-hosted runner for this tree's workflows
# (`.github/workflows/`): the upstream single-user installer at one
# release, checked against the hash recorded here before it runs. The
# installer itself checks the Nix tarball it downloads against the hashes
# inside it, so this one hash pins the whole install. No third-party
# action is involved.
#
# To move to another Nix release: change `version`, download
# `https://releases.nixos.org/nix/nix-$version/install`, and record its
# sha256 below.
set -euo pipefail

version=2.34.8
installer_sha256=96c10e102c88809dd9ec0bee89200c4a51eae4c9f6d8698c26b16788d131e078

installer="$(mktemp)"
curl --fail --silent --show-error --location \
  "https://releases.nixos.org/nix/nix-$version/install" -o "$installer"
echo "$installer_sha256  $installer" | sha256sum --check --strict
sh "$installer" --no-daemon
rm -f "$installer"

# Later steps find nix on PATH, with flakes on and this tree's flake
# config (its binary cache) accepted, as the Forgejo workflow sets them.
echo "$HOME/.nix-profile/bin" >> "$GITHUB_PATH"
{
  echo "NIX_CONFIG<<EOF"
  echo "experimental-features = nix-command flakes"
  echo "accept-flake-config = true"
  echo "EOF"
} >> "$GITHUB_ENV"
