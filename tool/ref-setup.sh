#!/bin/bash
# tool/ref-setup.sh REPOSITORY COMMIT
# Makes out/ref-src, a copy of starfish-rs at COMMIT that refdump.rs builds in (docs/PLAN.md, 6.1).
# REPOSITORY is only read. A former out/ref-src is deleted.
set -euo pipefail
[ $# = 2 ] || { sed -n '2s/^# /usage: /p' "$0" >&2; exit 2; }
repository=$(realpath -e "$1")
cd "$(dirname "$(realpath "$0")")/.."

copy=out/ref-src
rm -rf "$copy"
mkdir -p out
git clone --quiet --no-checkout --no-hardlinks "$repository" "$copy"
git -C "$copy" checkout --quiet --detach "$2"

# The one change to its source: the display list builder becomes visible to the example.
library=$copy/crates/paint/src/lib.rs
sed -i 's/^mod display;$/pub mod display;/' "$library"
grep -qx 'pub mod display;' "$library" || { echo "error: no \`mod display;\` in $library" >&2; exit 1; }
mkdir -p "$copy/crates/paint/examples"
cp tool/refdump.rs "$copy/crates/paint/examples/"
echo "$copy is at $(git -C "$copy" rev-parse --short HEAD)"
