#!/bin/bash
# tool/ref-golden.sh REPOSITORY [--write]
# Draws the pages of m2-pages.txt with starfish-rs and compares them, and its display lists, with the files in tests/.
# With --write it puts them there instead, and the md5 of every golden, also those from Chrome, into MD5SUMS.
# The display list of a page with `cut` is in NAME-ref.txt: NAME-display.txt is that of this port.
# It also draws the pages of m2b-pages.txt with `picture`, which have no display list to compare.
# REPOSITORY is a clone of starfish-rs. The builds go into out/, or into $REF_TARGET, and take some minutes the first time.
# Exit code: 0 all the same (or written), 1 not. The goldens from Chrome are the business of chrome-diff.sh.
set -euo pipefail
write=
case $#/${2:-} in 1/) ;; 2/--write) write=yes ;; *) sed -n '2s/^# /usage: /p' "$0" >&2; exit 2 ;; esac
repository=$(realpath -e "$1")
cd "$(dirname "$(realpath "$0")")/.."

commit=8866dd1  # What the pictures are to look like: docs/PLAN-M2.md, 2.1.
target=$(realpath -m "${REF_TARGET:-out/ref-target}")
tool/ref-setup.sh "$repository" "$commit"
(
  cd out/ref-src
  export RUSTFLAGS=-Awarnings
  # Two builds, as the features of one would leak into the other.
  cargo build --quiet --locked -p starfish-cli --target-dir "$target"
  cargo build --quiet --locked -p starfish-paint --no-default-features --example refdump --target-dir "$target/dump"
)
starfish=$target/debug/starfish refdump=$target/dump/debug/examples/refdump

golden=tests/golden/m2 vectors=tests/vectors/m2 new=out/ref-golden
rm -rf "$new"
mkdir -p "$new" "$golden" "$vectors"

# A font of this machine that stands in for one of starfish-rs would change all of them.
"$starfish" render docs/examples/demo.html --width 800 -o "$new/demo.png" > /dev/null
cmp "$new/demo.png" tests/golden/demo.png || { echo "error: this build does not draw the demo as it should" >&2; exit 1; }
rm "$new/demo.png"

failed=0
while read -r name html width from _; do
  [ "$from" != chrome ] && [ "$name" != demo ] || continue
  vector=$vectors/$name-display.txt
  [ "$from" = ref ] || vector=$vectors/$name-ref.txt
  "$starfish" render "$html" --width "$width" -o "$new/$name.png" > /dev/null
  "$refdump" "$html" "$width" > "$new/$name-display.txt"
  if grep '^X' "$new/$name-display.txt"; then
    echo "FAIL $name: a command that this port does not have"
    failed=1
  fi
  if [ "$write" ]; then
    cp "$new/$name.png" "$golden/"
    cp "$new/$name-display.txt" "$vector"
  elif cmp "$new/$name.png" "$golden/$name.png" && cmp "$new/$name-display.txt" "$vector"; then
    echo "same $name"
  else
    echo "FAIL $name"
    failed=1
  fi
done < <(grep -v '^#' tool/m2-pages.txt)

while read -r name html width from _; do
  [ "$from" = picture ] || continue
  "$starfish" render "$html" --width "$width" -o "$new/$name.png" > /dev/null
  if [ "$write" ]; then
    cp "$new/$name.png" tests/golden/m2b/
  elif cmp "$new/$name.png" "tests/golden/m2b/$name.png"; then
    echo "same $name"
  else
    echo "FAIL $name"
    failed=1
  fi
done < <(grep -v '^#' tool/m2b-pages.txt)

cd tests/golden/m2b
if [ "$write" ]; then md5sum -- *.png > MD5SUMS; else md5sum --check --quiet MD5SUMS || failed=1; fi
cd ../m2
if [ "$write" ]; then md5sum -- *.png > MD5SUMS; else md5sum --check --quiet MD5SUMS || failed=1; fi
cd ../m3
if [ "$write" ]; then md5sum -- *.png > MD5SUMS; else md5sum --check --quiet MD5SUMS || failed=1; fi
cd ../m4
if [ "$write" ]; then md5sum -- *.png > MD5SUMS; else md5sum --check --quiet MD5SUMS || failed=1; fi
exit $failed
