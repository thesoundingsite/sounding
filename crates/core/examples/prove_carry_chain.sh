#!/usr/bin/env bash
# Proves every comparison circuit compiled into the client computes
# `deal_possible = ceiling >= floor`, against the obvious one-liners that stay
# the spec (circuits/compare.garble.rs and circuits/compare_u32.garble.rs),
# for every input, with Berkeley ABC's combinational equivalence checker.
#
#   1. circuit_blif exports every circuit (both variants of each, exactly as
#      the engine compiles them) to BLIF, after checking each BLIF against
#      garble_lang's own evaluator on random inputs.
#   2. ABC `cec` must find: each carry chain equal to its obvious twin, both
#      variants; the 32-bit spec equal to the 64-bit spec on Bounds below
#      2^32 and NOT beyond; each spec's two variants equal by role; every
#      panic flag constant 0; every opened output wire but the result
#      constant (the values the exporter reads off one evaluation; the
#      panic record carries constant ones), since polytune opens all of
#      them to both parties (with a
#      control that feeds the result into one of them, which must fail);
#      and the negative control (the chain computing `>`) NOT equivalent.
#
# Run inside the dev shell, from the source tree's root:
#   nix develop -c crates/core/examples/prove_carry_chain.sh
set -euo pipefail

# The source tree's root, three levels above this script.
root=$(cd "$(dirname "$0")/../../.." && pwd)
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT

(cd "$root" && cargo run -q --release -p sounding-core --example circuit_blif --locked -- "$out")

# ABC's default matches inputs and outputs by name; circuit_blif.rs writes the
# same names (and, for good measure, the same order) in every model.
cec() {
  # ABC from the flake's own pinned nixpkgs, not the registry's.
  (cd "$out" && nix shell --inputs-from "$root" nixpkgs#abc-verifier -c abc -c "cec $1 $2" 2>&1)
}

fail=0
expect() { # expect <equivalent|different> <a.blif> <b.blif>
  local verdict
  verdict=$(cec "$2" "$3")
  # Each verdict needs ABC's own words for it: an unreadable file, a parse
  # error or a crash prints neither, and must not pass as "different".
  if grep -q "Networks are equivalent" <<<"$verdict"; then
    got=equivalent
  elif grep -q "NOT EQUIVALENT" <<<"$verdict"; then
    got=different
  else
    got="no verdict"
  fi
  if [[ $got == "$1" ]]; then
    echo "ok   $2 vs $3: $got"
  else
    echo "FAIL $2 vs $3: expected $1, got $got"
    echo "$verdict" | tail -3
    fail=1
  fi
}

for v in ceiling_first floor_first; do
  # Each chain is its obvious twin, for every input.
  expect equivalent "Compare64_$v.blif" "CarryChain64_$v.blif"
  expect equivalent "Compare32_$v.blif" "CarryChain32_$v.blif"
  # The 32-bit spec is the 64-bit spec on its own domain, and only there.
  expect equivalent "Compare64_${v}_below_2_32.blif" "Compare32_$v.blif"
  expect different "Compare64_$v.blif" "Compare32_$v.blif"
  for c in Compare64 CarryChain64 Compare32 CarryChain32; do
    expect equivalent "${c}_$v.panic.blif" zero.blif
    expect equivalent "${c}_$v.rest.blif" "${c}_$v.rest_constants.blif"
    expect different "${c}_$v.rest_control.blif" "${c}_$v.rest_constants.blif"
  done
done
# Each spec's two variants compute the same function by role.
expect equivalent Compare64_ceiling_first.blif Compare64_floor_first.blif
expect equivalent Compare32_ceiling_first.blif Compare32_floor_first.blif
expect different Compare64_ceiling_first.blif strict_negative_control.blif

exit $fail
