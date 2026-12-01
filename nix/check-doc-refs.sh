#!/usr/bin/env bash
# Every document this tree cites must be in this tree. Fails, listing each
# offending line, on:
#
#   - a `docs/<name>.md` citation with no `docs/<name>.md` here to read;
#   - a `private/...` path (nothing outside this tree is anyone's to read);
#   - a numbered pack document (`01-…md`, `05-…md`, …), which this tree's
#     docs/ does not use;
#   - a path or build step of the operator's servers (`service/…`, `e2e/…`,
#     `cargo-gate`, `vm-test.nix`): they are not in this tree, so a claim
#     resting on one cannot be checked here. Say what the server does and
#     that it is not here to read, or point at this tree's own check
#     (`nix/ci.sh`).
#
# Run from the tree's root, or pass it: `nix/check-doc-refs.sh [root]`.
# `nix flake check` runs it as `checks.<system>.doc-refs`.
set -euo pipefail

root=${1:-.}
cd "$root"

# Text files only (grep -I), skipping build output and lockfiles, none of
# which cite our documents.
files() {
  find . \( -name target -o -name .git -o -name node_modules -o -name dist \) -prune \
    -o -type f ! -name "*.lock" ! -path ./nix/check-doc-refs.sh -print
}

fail=0
report() {
  echo "$1"
  fail=1
}

# 1. docs/<name>.md must resolve here.
while IFS= read -r hit; do
  file=${hit%%:*}
  rest=${hit#*:}
  line=${rest%%:*}
  ref=${rest#*:}
  ref=${ref#"${ref%%docs/*}"}
  [ -f "$ref" ] || report "$file:$line: cites $ref, which is not in this tree"
done < <(files | xargs grep -I -n -o -E '(^|[^A-Za-z0-9_./-])docs/[a-z0-9-]+(/[a-z0-9-]+)*\.md' 2>/dev/null || true)

# 2. No private/ paths.
while IFS= read -r hit; do
  report "$hit"
done < <(files | xargs grep -I -n -E '(^|[^A-Za-z0-9_.-])private/[A-Za-z0-9_.-]' 2>/dev/null | cut -c1-200 || true)

# 3. No numbered pack documents.
while IFS= read -r hit; do
  report "$hit"
done < <(files | xargs grep -I -n -E '(^|[^A-Za-z0-9_./-])0[0-9]-[a-z-]+\.md' 2>/dev/null | cut -c1-200 || true)

# 4. No paths or build steps of the servers, which are not in this tree.
while IFS= read -r hit; do
  report "$hit"
done < <(files | xargs grep -I -n -E '(^|[^A-Za-z0-9_./-])(service|e2e)/[A-Za-z0-9_.-]+|cargo-gate|vm-test\.nix' 2>/dev/null | cut -c1-200 || true)

if [ "$fail" -ne 0 ]; then
  echo
  echo "check-doc-refs: cite only documents in this tree (docs/*.md), or say the reason in place."
  exit 1
fi
echo "check-doc-refs: every cited document is in this tree"
