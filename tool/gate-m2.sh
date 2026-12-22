#!/bin/bash
# tool/gate-m2.sh [NAME..]
# Draws pages of m2-pages.txt (default: all) and checks each picture against its golden, by the criterion in that file,
# and each display list against starfish-rs's. A page passes with both.
# It builds with cargo, or takes the program $STARFISH. What failed is left in out/gate-m2: NAME.png, NAME.ppm (the
# differing pixels in red) and NAME-display.txt.
# Exit code: 0 all pass, 1 some fail, 2 bad arguments.
set -euo pipefail
[[ ${1:-} != -* ]] || { sed -n '2s/^# /usage: /p' "$0" >&2; exit 2; }
[ -z "${STARFISH:-}" ] || STARFISH=$(realpath -e "$STARFISH")
cd "$(dirname "$(realpath "$0")")/.."

if [ -z "${STARFISH:-}" ]; then
  cargo build --quiet --release -p starfish_cli
  STARFISH=${CARGO_TARGET_DIR:-target}/release/starfish
fi

out=out/gate-m2
rm -rf "$out"
mkdir -p "$out"

# check NAME HTML WIDTH FROM [CRITERION..]: prints why it fails.
check() {
  local name=$1 html=$2 width=$3 from=$4 golden=tests/golden/m2/$1.png vector=tests/vectors/m2/$1-display.txt code=0
  shift 4
  # M1's page has its files where M1 put them.
  [ "$name" != demo ] || golden=tests/golden/demo.png vector=tests/vectors/demo-display.txt
  [ "$from" = ref ] || vector=
  [ -s "$golden" ] || { echo "  there is no $golden"; return 0; }
  [ -z "$vector" ] || [ -s "$vector" ] || { echo "  there is no $vector"; return 0; }

  if ! "$STARFISH" render "$html" --width "$width" -o "$out/$name.png" > "$out/log" 2>&1; then
    echo "  render: $(tail -n 1 "$out/log")"
    return 0
  fi
  # Another size than the golden's leaves no picture of the difference.
  python3 tool/pngdiff.py "$out/$name.png" "$golden" "$@" --write-diff "$out/$name.ppm" > "$out/log" 2>&1 || code=$?
  [ $code = 0 ] || { echo "  picture, by pngdiff.py:"; sed 's/^/    /' "$out/log"; }

  [ "$vector" ] || return 0
  if ! "$STARFISH" dump display "$html" --width "$width" > "$out/$name-display.txt" 2> "$out/log"; then
    echo "  display list: $(tail -n 1 "$out/log")"
  elif ! diff <(grep -v '^#' "$vector") <(grep -v '^#' "$out/$name-display.txt") > "$out/log"; then
    echo "  display list: $(grep -c '^[<>]' "$out/log") lines differ (< starfish-rs, > ours); the first are"
    grep '^[<>]' "$out/log" | head -n 4 | cut -c 1-160 | sed 's/^/    /'
  fi
}

names=("$@")
[ $# != 0 ] || mapfile -t names < <(awk '!/^#/ && $5 != "skip" { print $1 }' tool/m2-pages.txt)
passed=0
for name in "${names[@]}"; do
  line=$(grep "^$name " tool/m2-pages.txt) || { echo "error: no page $name in tool/m2-pages.txt" >&2; exit 2; }
  read -ra page <<< "$line"
  [ "${page[4]:-}" != skip ] || { echo "error: $name has no criterion; it is only for chrome-diff.sh" >&2; exit 2; }
  why=$(check "${page[@]}")
  if [ -z "$why" ]; then
    echo "PASS $name"
    passed=$((passed + 1))
    rm "$out/$name".*
    rm -f "$out/$name-display.txt"
  else
    echo "FAIL $name"
    echo "$why"
  fi
done
echo "$passed of ${#names[@]} pages pass"
[ $passed = ${#names[@]} ]
