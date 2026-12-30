#!/bin/bash
# tool/gate-m2.sh [NAME..]
# Draws pages of m2-pages.txt, m2b-pages.txt, m3-pages.txt, m4-pages.txt, m5-pages.txt and m6-pages.txt (default: all) and checks each picture against its golden, by its criterion there,
# and each display list against its vector, and for a page with `cut` also whether it is near starfish-rs's. A page
# passes with all of them, each within $TEST_SECONDS (60).
# It builds with cargo, or takes the program $STARFISH. What failed is left in out/gate-m2: NAME.png, NAME.ppm (the
# differing pixels in red) and NAME-display.txt.
# A page with wait:PACKAGE is told as WAIT, with what is wrong, and not counted. It fails if the page passes, as the word
# has to go then, and with an `error:`, which no package makes right: a crash, or a file or criterion that is wrong. Named
# as an argument, it is judged as any other.
# Exit code: 0 all pass, 1 some fail, 2 bad arguments, or no list or no page in them.
set -euo pipefail
[[ ${1:-} != -* ]] || { sed -n '2s/^# /usage: /p' "$0" >&2; exit 2; }
[ -z "${STARFISH:-}" ] || STARFISH=$(realpath -e "$STARFISH")
cd "$(dirname "$(realpath "$0")")/.."
pages=$(cat tool/m2-pages.txt tool/m2b-pages.txt tool/m3-pages.txt tool/m4-pages.txt tool/m5-pages.txt tool/m6-pages.txt) || exit 2
pages=$(grep -v '^#' <<< "$pages") || true

if [ -z "${STARFISH:-}" ]; then
  cargo build --quiet --release -p starfish_cli
  STARFISH=${CARGO_TARGET_DIR:-target}/release/starfish
fi

out=out/gate-m2
rm -rf "$out"
mkdir -p "$out"

# run ARGUMENT..: the program, with its output in $out/stdout. Prints why it fails: exit code 1 is what it does not know yet.
run() {
  local code=0
  timeout "${TEST_SECONDS:-60}" "$STARFISH" "$@" > "$out/stdout" 2> "$out/log" || code=$?
  case $code in
    0) return 0 ;;
    124) echo "  error: $1: it took more than ${TEST_SECONDS:-60} seconds" ;;
    1) echo "  $1: exit 1: $(head -n 1 "$out/log")" ;;
    *) echo "  error: $1: exit $code: $(head -n 1 "$out/log")" ;;
  esac
  return 1
}

# check NAME HTML WIDTH FROM [CRITERION..]: prints why it fails.
check() {
  local name=$1 html=$2 width=$3 from=$4 golden=tests/golden/m2/$1.png vector=tests/vectors/m2/$1-display.txt code=0 more=()
  shift 4
  [[ ${1:-} != wait:* ]] || shift
  [[ $html != */m2b/* ]] || golden=tests/golden/m2b/$name.png
  [[ $html != */m3/* ]] || golden=tests/golden/m3/$name.png
  [[ $html != */m4/* ]] || golden=tests/golden/m4/$name.png
  [[ $html != */m5/* ]] || golden=tests/golden/m5/$name.png
  [[ $html != */m6/* ]] || golden=tests/golden/m6/$name.png
  # M1's page has its files where M1 put them.
  [ "$name" != demo ] || golden=tests/golden/demo.png vector=tests/vectors/demo-display.txt
  [[ $from != @(chrome|picture) ]] || vector=
  [ -s "$html" ] || { echo "  error: there is no $html"; return 0; }
  [ -s "$golden" ] || { echo "  error: there is no $golden"; return 0; }
  [ -z "$vector" ] || [ -s "$vector" ] || { echo "  error: there is no $vector for a page from $from"; return 0; }

  # Its letters are in no face but the last one, which stands in for a font that not every machine has.
  local dejavu=/usr/share/fonts/truetype/dejavu
  [ "$name" != fallback ] || more=(--font "$dejavu/DejaVuSansMono.ttf" --font-fallback "$dejavu/DejaVuSans.ttf")

  run render "$html" --width "$width" -o "$out/$name.png" "${more[@]}" || return 0
  [ -s "$out/$name.png" ] || { echo "  error: render: it wrote no picture"; return 0; }
  # Another size than the golden's leaves no picture of the difference.
  python3 tool/pngdiff.py "$out/$name.png" "$golden" "$@" --write-diff "$out/$name.ppm" > "$out/log" 2>&1 || code=$?
  [ $code = 0 ] || { echo "  picture, by pngdiff.py:"; sed 's/^/    /' "$out/log"; }
  # Not a wrong picture but one that cannot be read, or a wrong criterion, which another size hides.
  if [ $code = 2 ] && ! { grep -q 'sizes differ' "$out/log" && python3 tool/pngdiff.py "$golden" "$golden" "$@" > "$out/log" 2>&1; }; then
    echo "  error: pngdiff.py: $(tail -n 1 "$out/log")"
  fi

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
[ $# != 0 ] || mapfile -t names < <(awk '$5 != "skip" { print $1 }' <<< "$pages")
[ "$pages" ] || { echo "error: no page in tool/m2-pages.txt, tool/m2b-pages.txt, tool/m3-pages.txt, tool/m4-pages.txt, tool/m5-pages.txt and tool/m6-pages.txt" >&2; exit 2; }
passed=0 waiting=0
for name in "${names[@]}"; do
  line=$(grep "^$name " <<< "$pages") || { echo "error: no page $name in tool/m2-pages.txt, tool/m2b-pages.txt, tool/m3-pages.txt, tool/m4-pages.txt, tool/m5-pages.txt and tool/m6-pages.txt" >&2; exit 2; }
  read -ra page <<< "$line"
  [ "${page[4]:-}" != skip ] || { echo "error: $name has no criterion; it is only for chrome-diff.sh" >&2; exit 2; }
  why=$(check "${page[@]}")
  if [[ $# = 0 && ${page[4]:-} = wait:* ]]; then
    if [ -z "$why" ]; then
      why="  it passes: take ${page[4]} out of its list"
    elif ! grep -q '^  error: ' <<< "$why"; then
      echo "WAIT $name for ${page[4]#wait:}"
      echo "$why"
      waiting=$((waiting + 1))
      continue
    fi
  fi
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
echo "$passed of $((${#names[@]} - waiting)) pages pass, $waiting wait"
[ $((passed + waiting)) = ${#names[@]} ]
