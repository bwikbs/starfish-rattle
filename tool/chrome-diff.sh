#!/bin/bash
# tool/chrome-diff.sh [--write] NAME..
# Takes a screenshot of pages of m2-pages.txt, m2b-pages.txt, m3-pages.txt, m4-pages.txt, m5-pages.txt and m6-pages.txt with Chrome, and says how far the golden and our own picture are from it.
# With --write the screenshot becomes the golden, which is only for the pages where starfish-rs is wrong.
# Chrome is $CHROME (google-chrome), and ours is $STARFISH (the release build of cargo, skipped if there is none).
# The goldens hang on the hinting that fontconfig is set to, as it changes the widths of the texts.
# Text looks different in Chrome, so most pages have it transparent. The pictures stay in out/chrome-diff.
# Exit code: 0 the comparisons ran, whatever they found, 1 one could not, 2 bad arguments.
set -euo pipefail
write=
[ "${1:-}" != --write ] || { write=yes; shift; }
[ $# != 0 ] || { sed -n '2s/^# /usage: /p' "$0" >&2; exit 2; }
starfish=$(realpath -m "${STARFISH:-${CARGO_TARGET_DIR:-$(dirname "$0")/../target}/release/starfish}")
cd "$(dirname "$(realpath "$0")")/.."

chrome=${CHROME:-google-chrome}
command -v "$chrome" > /dev/null || { echo "error: there is no $chrome; set CHROME to the program" >&2; exit 1; }

out=$PWD/out/chrome-diff
mkdir -p "$out"

chrome() {
  "$chrome" --headless=new --disable-gpu --hide-scrollbars --force-device-scale-factor=1 \
    --force-color-profile=srgb --disable-lcd-text --virtual-time-budget=2000 --no-first-run --disable-background-networking --allow-file-access-from-files \
    --user-data-dir="$out/profile" "$@" 2> "$out/chrome.log"
}

# page_height HTML WIDTH: how high the page is in Chrome. A window has a least size, and a frame has none.
page_height() {
  python3 - "$@" "$out/frame.html" << 'EOF'
import pathlib, sys
page, width, frame = pathlib.Path(sys.argv[1]).resolve(), sys.argv[2], sys.argv[3]
pathlib.Path(frame).write_text(f"""<iframe style="width:{width}px;height:1px;border:0" src="{page.as_uri()}"></iframe>
<script>onload = () => frames[0].document.fonts.ready.then(() => document.title = "height " + frames[0].document.documentElement.scrollHeight)</script>""")
EOF
  chrome --dump-dom "file://$out/frame.html" | sed -n 's/.*<title>height \([0-9]*\)<.*/\1/p'
}

# cut_rows PICTURE HEIGHT: leaves the first rows of a PNG of Chrome.
cut_rows() {
  PYTHONPATH=tool python3 -B - "$@" << 'EOF'
import pathlib, struct, sys, zlib
import pngdiff
path, height = pathlib.Path(sys.argv[1]), int(sys.argv[2])
found = list(pngdiff.chunks(path.read_bytes()))
head = found[0][1]
rows = zlib.decompress(b"".join(body for kind, body in found if kind == b"IDAT"))
size = len(rows) // struct.unpack(">I", head[4:8])[0]
parts = [(b"IHDR", head[:4] + struct.pack(">I", height) + head[8:]), (b"IDAT", zlib.compress(rows[:height * size], 9)), (b"IEND", b"")]
path.write_bytes(b"\x89PNG\r\n\x1a\n" + b"".join(
    struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body)) for kind, body in parts))
EOF
}

# compare WHAT PICTURE [OPTION..]
compare() {
  local result code=0
  result=$(python3 tool/pngdiff.py "$2" "$out/$name.png" "${@:3}") || code=$?
  [ $code != 2 ] || { echo "FAIL $name: $1 cannot be compared"; failed=1; return 0; }
  echo "$name: $1 and Chrome: $(sed -n '2,4p' <<< "$result" | paste -sd ' ')"
}

failed=0
for wanted; do
  line=$(grep -h "^$wanted " tool/m2-pages.txt tool/m2b-pages.txt tool/m3-pages.txt tool/m4-pages.txt tool/m5-pages.txt tool/m6-pages.txt) || { echo "error: no page $wanted in the lists" >&2; exit 2; }
  read -r name html width from _ <<< "$line"
  golden=tests/golden/m2/$name.png
  [[ $html != */m2b/* ]] || golden=tests/golden/m2b/$name.png
  [[ $html != */m3/* ]] || golden=tests/golden/m3/$name.png
  [[ $html != */m4/* ]] || golden=tests/golden/m4/$name.png
  [[ $html != */m5/* ]] || golden=tests/golden/m5/$name.png
  [[ $html != */m6/* ]] || golden=tests/golden/m6/$name.png
  [ "$name" != demo ] || golden=tests/golden/demo.png
  options=()
  if [ "$write" ]; then
    [ "$from" = chrome ] || { echo "error: the golden of $name is not from Chrome" >&2; exit 2; }
    height=$(page_height "$html" "$width")
    [ "$height" ] || { echo "FAIL $name: Chrome did not tell its height; see $out/chrome.log"; failed=1; continue; }
  else
    height=$(python3 -c 'import struct, sys; print(struct.unpack(">I", open(sys.argv[1], "rb").read(24)[20:])[0])' "$golden")
  fi
  # In a window of 90 to 140 px, Chrome leaves the lowest 87 white. So it is much higher than the page, and the picture is cut.
  window=$((height + 600))
  # `fixed` boxes, a page in quirks mode, `vh` and queries hang on the window, which is as high as starfish takes it for: 3/4 of its width.
  if [[ $name = @(fixed|quirks|calc|media) ]]; then height=$((width * 3 / 4)) window=$((width * 3 / 4)) options=(--rows $((width * 3 / 4))); fi
  rm -f "$out/$name.png"
  chrome --window-size="$width,$window" --screenshot="$out/$name.png" "file://$PWD/$html" || true
  [ -s "$out/$name.png" ] || { echo "FAIL $name: no screenshot; see $out/chrome.log"; failed=1; continue; }
  [ "$window" = "$height" ] || cut_rows "$out/$name.png" "$height"
  [ ! "$write" ] || cp "$out/$name.png" "$golden"
  compare golden "$golden" "${options[@]}"
  if [ -x "$starfish" ]; then
    if "$starfish" render "$html" --width "$width" -o "$out/$name-ours.png" > /dev/null; then
      compare ours "$out/$name-ours.png" "${options[@]}"
    else
      echo "FAIL $name: $starfish failed"
      failed=1
    fi
  fi
done
exit $failed
