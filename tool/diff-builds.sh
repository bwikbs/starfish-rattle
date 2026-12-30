#!/bin/bash
# tool/diff-builds.sh STARFISH_A STARFISH_B
# Checks that two builds of starfish give the same bytes for every page: the four dumps and the PNG.
# The first stage that differs names the crate to look into. Exit code: 0 same, 1 different, empty or a failed run,
# 2 bad arguments, such as the same program twice.
set -euo pipefail
[ $# = 2 ] || { sed -n '2s/^# /usage: /p' "$0" >&2; exit 2; }
a=$(realpath -e "$1") b=$(realpath -e "$2")
! cmp -s "$a" "$b" || { echo "error: $1 and $2 are the same program" >&2; exit 2; }
cd "$(dirname "$(realpath "$0")")/.."

out=out/diff-builds
rm -rf "$out"
failed=0

# compare STAGE PAGE COMMAND..: `@` in the command is the side, a or b.
compare() {
  local stage=$1 page=$2 side binary
  shift 2
  for side in a b; do
    binary=${!side}
    if ! "$binary" "${@//@/$side}" > "$out/$side/stdout" 2> "$out/$side/stderr"; then
      echo "FAIL $stage $page: $binary failed: $(head -n 1 "$out/$side/stderr")"
      failed=1
      return 0
    fi
    [ "$stage" = png ] || mv "$out/$side/stdout" "$out/$side/$page.$stage"
    # A page can have nothing to draw.
    if [ "$stage" != display ] && [ ! -s "$out/$side/$page.$stage" ]; then
      echo "FAIL $stage $page: $binary gave nothing"
      failed=1
      return 0
    fi
  done
  if cmp "$out/a/$page.$stage" "$out/b/$page.$stage"; then
    echo "same $stage $page"
  else
    echo "FAIL $stage $page"
    [ "$stage" = png ] || diff "$out/a/$page.$stage" "$out/b/$page.$stage" | head -n 10 || true
    failed=1
  fi
}

mkdir -p "$out/a" "$out/b"
while read -r html width; do
  page=${html//\//_}-$width
  for stage in dom style layout display; do
    compare "$stage" "$page" dump "$stage" "$html" --width "$width"
  done
  compare png "$page" render "$html" --width "$width" -o "$out/@/$page.png"
done < <(printf '%s 800\n' docs/examples/demo.html tests/fixtures/*.html
  awk '!/^#/ && $1 != "demo" { print $2, $3 }' tool/m2-pages.txt tool/m2b-pages.txt tool/m3-pages.txt tool/m4-pages.txt tool/m5-pages.txt tool/m6-pages.txt)
exit $failed
