#!/bin/bash
# tool/gate-m2.sh [NAME..]
# Draws pages of m2-pages.txt (default: all) and checks each picture against its golden, by the criterion in that file,
# and each display list against its vector, and for a page with `cut` also whether it is near starfish-rs's. A page
# passes with all of them, each within $TEST_SECONDS (60).
# It builds with cargo, or takes the program $STARFISH. What failed is left in out/gate-m2: NAME.png, NAME.ppm (the
# differing pixels in red) and NAME-display.txt.
# Exit code: 0 all pass, 1 some fail, 2 bad arguments or no page to draw.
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

# run ARGUMENT..: the program, with its output in $out/stdout. Prints why it fails.
run() {
  local code=0
  timeout "${TEST_SECONDS:-60}" "$STARFISH" "$@" > "$out/stdout" 2> "$out/log" || code=$?
  case $code in
    0) return 0 ;;
    124) echo "  $1: it took more than ${TEST_SECONDS:-60} seconds" ;;
    *) echo "  $1: exit $code: $(tail -n 1 "$out/log")" ;;
  esac
  return 1
}

# check NAME HTML WIDTH FROM [CRITERION..]: prints why it fails.
check() {
  local name=$1 html=$2 width=$3 from=$4 golden=tests/golden/m2/$1.png vector=tests/vectors/m2/$1-display.txt code=0
  shift 4
  # M1's page has its files where M1 put them.
  [ "$name" != demo ] || golden=tests/golden/demo.png vector=tests/vectors/demo-display.txt
  [ "$from" != chrome ] || vector=
  [ -s "$golden" ] || { echo "  there is no $golden"; return 0; }
  [ -z "$vector" ] || [ -s "$vector" ] || { echo "  there is no $vector"; return 0; }

  run render "$html" --width "$width" -o "$out/$name.png" || return 0
  # Another size than the golden's leaves no picture of the difference.
  python3 tool/pngdiff.py "$out/$name.png" "$golden" "$@" --write-diff "$out/$name.ppm" > "$out/log" 2>&1 || code=$?
  [ $code = 0 ] || { echo "  picture, by pngdiff.py:"; sed 's/^/    /' "$out/log"; }

  [ "$vector" ] || return 0
  run dump display "$html" --width "$width" || return 0
  mv "$out/stdout" "$out/$name-display.txt"
  if ! diff <(grep -v '^#' "$vector") <(grep -v '^#' "$out/$name-display.txt") > "$out/log"; then
    echo "  display list: $(grep -c '^[<>]' "$out/log") lines differ (< the vector, > ours); the first are"
    grep '^[<>]' "$out/log" | head -n 4 | cut -c 1-160 | sed 's/^/    /'
  fi
  [[ $from = cut* ]] || return 0
  local near=0.0625
  [ "$from" = cut ] || near=${from#cut=}
  if ! python3 tool/near-display.py "${vector%-display.txt}-ref.txt" "$out/$name-display.txt" "$near" > "$out/log" 2>&1; then
    echo "  display list: it is not within $near px of starfish-rs's; the first lines are"
    cut -c 1-160 "$out/log" | sed 's/^/    /'
  fi
}

names=("$@")
[ $# != 0 ] || mapfile -t names < <(awk '!/^#/ && $5 != "skip" { print $1 }' tool/m2-pages.txt)
[ ${#names[@]} != 0 ] || { echo "error: no page in tool/m2-pages.txt" >&2; exit 2; }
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
