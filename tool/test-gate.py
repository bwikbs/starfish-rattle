#!/usr/bin/env python3
"""tool/test-gate.py: shows that gate-m2.sh and pngdiff.py fail when they should, and only then.

The program under test is a stand-in that gives the goldens and the vectors back, with one thing changed in them.
Exit code: 0 all as expected, 1 not.
"""
import os
import pathlib
import struct
import subprocess
import sys
import zlib

sys.dont_write_bytecode = True
import pngdiff

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "out/test-gate"
STAND_IN = """#!/bin/bash
# render HTML --width W -o OUT, or dump display HTML --width W
html=$2; [ "$1" = render ] || html=$3
name=$(awk -v html="$html" '$2 == html { print $1 }' tool/m2-pages.txt)
case $1 in
  render) name=$(basename "$6" .png); from=out/test-gate/$name.png
    if [[ $M2B && $html = */m2b/* && $name != cut ]]; then eval "$M2B"; fi
    [ -e "$from" ] || from=tests/golden/m2b/$name.png; [ -e "$from" ] || from=tests/golden/m2/$name.png
    [ -e "$from" ] || from=tests/golden/m3/$name.png; [ -e "$from" ] || from=tests/golden/m4/$name.png; [ -e "$from" ] || from=tests/golden/m5/$name.png; [ -e "$from" ] || from=tests/golden/m6/$name.png
    [ -e "$from" ] || from=tests/golden/$name.png; cp "$from" "$6" ;;
  dump) from=out/test-gate/$name.txt; [ -e "$from" ] || from=tests/vectors/m2/$name-display.txt
    [ -e "$from" ] || from=tests/vectors/$name-display.txt; cat "$from" ;;
esac
"""
failed = False


def expect(what, command, want, **env):
    global failed
    run = subprocess.run(command, cwd=ROOT, env={**os.environ, "STARFISH": str(OUT / "starfish"), **env},
                         stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    ok = run.returncode == want
    failed |= not ok
    print("ok   " if ok else "WRONG", f"exit {run.returncode}", what)
    if not ok:
        print(run.stdout)


def write_png(path, width, pixels):
    rows = [b"\0" + bytes(v for p in pixels[i:i + width] for v in p) for i in range(0, len(pixels), width)]

    def chunk(kind, body):
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))
    path.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, len(rows), 8, 6, 0, 0, 0))
                     + chunk(b"IDAT", zlib.compress(b"".join(rows))) + chunk(b"IEND", b""))


def changed(name, spots, by, to=OUT):
    """The golden with the green of the pixels `spots` changed by `by`."""
    golden = next(ROOT.glob(f"tests/golden/m*/{name}.png"))
    width, _, pixels = pngdiff.read_png(golden)
    for x, y in spots:
        r, g, b, a = pixels[y * width + x]
        pixels[y * width + x] = r, g - by if g >= by else g + by, b, a
    write_png(to / f"{name}.png", width, pixels)


def picture(name, what, spots, by, want):
    changed(name, spots, by)
    expect(f"{name}: {what}", ["tool/gate-m2.sh", name], want)
    (OUT / f"{name}.png").unlink()


subprocess.run(["rm", "-rf", str(OUT)], check=True)
OUT.mkdir(parents=True)
(OUT / "starfish").write_text(STAND_IN)
(OUT / "starfish").chmod(0o755)

listed = [line.split() for table in ("m2-pages.txt", "m2b-pages.txt", "m3-pages.txt", "m4-pages.txt", "m5-pages.txt", "m6-pages.txt")
          for line in (ROOT / "tool" / table).read_text().splitlines() if line and line[0] != "#"]
names = [line[0] for line in listed if "skip" not in line]
expect("every golden and vector passes", ["tool/gate-m2.sh", *names], 0)
# A tree of its own with two pages, one of which waits.
few = OUT / "few"
(few / "tool").mkdir(parents=True)
(few / "tests").symlink_to(ROOT / "tests")
for name in ("gate-m2.sh", "pngdiff.py"):
    (few / "tool" / name).write_bytes((ROOT / "tool" / name).read_bytes())
(few / "tool/m2-pages.txt").write_text("page tests/fixtures/page.html 400 ref\n")
(few / "tool/m2b-pages.txt").write_text("sel tests/fixtures/m2b/sel.html 400 chrome wait:SELECT\n")
(few / "tool/m3-pages.txt").write_text("")
(few / "tool/m4-pages.txt").write_text("")
(few / "tool/m5-pages.txt").write_text("")
(few / "tool/m6-pages.txt").write_text("")
gate = ["bash", str(few / "tool/gate-m2.sh")]
expect("a page that waits passes", gate, 1)
expect("a page that waits is wrong", gate, 0, M2B="from=tests/golden/m2/page.png")
expect("a page that waits is wrong, and it is asked for", [*gate, "sel"], 1, M2B="from=tests/golden/m2/page.png")
expect("a page that waits needs a flag that there is not", gate, 0, M2B="echo unknown flag >&2; exit 1")
expect("a page that waits crashes the program", gate, 1, M2B="exit 134")
expect("a page that waits leaves no picture", gate, 1, M2B="exit 0")
sel, wrong = "sel tests/fixtures/m2b/sel.html 400 chrome wait:SELECT", "from=tests/golden/m2/page.png"
for what, line in (("without a golden", sel.replace("sel ", "none ", 1)), ("without its HTML", sel.replace("sel.html", "none.html")),
                   ("from nowhere", sel.replace("chrome", "crome")), ("with an unknown criterion", sel + " --regoin 1,2,3,4"),
                   ("with a region outside of it", sel + " --region 1,2,3,4000")):
    (few / "tool/m2b-pages.txt").write_text(line + "\n")
    expect(f"a page that waits, {what}", gate, 1, M2B=wrong)
(few / "tool/m2b-pages.txt").unlink()
expect("one of the lists is not there", gate, 2)
corner = [(0, 0)]
picture("e2m2", "a pixel is off by 1", corner, 1, 1)
picture("e2m1", "a pixel beside a marker is off by 1", [(38, 134)], 1, 1)
picture("e2m1", "a pixel of a marker is off by 48", [(39, 134)], 48, 0)
picture("e2m1", "a pixel of a marker is off by 49", [(39, 134)], 49, 1)
line = [(x, y) for y in (100, 101) for x in range(240)]
picture("e2m5", "480 pixels are off by 48", line, 48, 0)
picture("e2m5", "481 pixels are off by 3", [*line, (240, 101)], 3, 1)
picture("e2m5", "a thousand pixels are off by 2", [(x, y) for y in range(2) for x in range(500)], 2, 0)
picture("e2m5", "a pixel is off by 49", corner, 49, 1)
picture("shad", "a pixel is off by 2", corner, 2, 0)
picture("shad", "a pixel is off by 3", corner, 3, 1)
picture("images", "a pixel of a PNG file is off by 1", [(5, 5)], 1, 1)
picture("images", "a pixel of a JPEG file is off by 4", [(5, 120)], 4, 0)
picture("images", "a pixel of a JPEG file is off by 5", [(5, 120)], 5, 1)
picture("boximg", "a pixel beside an image is off by 1", [(100, 60)], 1, 1)
picture("boximg", "a pixel of an image is off by 2", [(5, 9)], 2, 0)
picture("boximg", "a pixel of an image is off by 3", [(5, 9)], 3, 1)
picture("bgalpha", "a pixel is off by 3", corner, 3, 0)
picture("bgalpha", "a pixel is off by 4", corner, 4, 1)
picture("olist", "a pixel beside a marker is off by 1", [(22, 150)], 1, 1)
picture("olist", "a pixel of a marker is off by 48", [(23, 150)], 48, 0)
picture("olist", "a pixel of a marker is off by 49", [(23, 150)], 49, 1)
picture("shadedge", "a pixel is off by 8", [(399, 60)], 8, 0)
picture("shadedge", "a pixel is off by 9", [(399, 60)], 9, 1)
picture("fxmisc", "a pixel is off by 1", corner, 1, 1)
picture("boxedimg", "a pixel of an image is off by 1", [(10, 45)], 1, 1)
picture("opinl", "a pixel of the image is off by 1", [(20, 10)], 1, 0)
picture("opinl", "a pixel of the image is off by 2", [(20, 10)], 2, 1)

# Names win over `wait:`, so these stay when it goes.
picture("sel", "a pixel is off by 1", corner, 1, 1)
picture("over", "a pixel in a round corner is off by 80", [(9, 55)], 80, 0)
picture("over", "a pixel in a round corner is off by 81", [(9, 55)], 81, 1)
picture("over", "a pixel outside of them is off by 2", [(50, 60)], 2, 0)
picture("over", "a pixel outside of them is off by 3", [(50, 60)], 3, 1)
picture("rimg", "a pixel between the round corners is off by 2", [(120, 45)], 2, 0)
picture("rimg", "a pixel between the round corners is off by 3", [(120, 45)], 3, 1)
picture("glyphs", "ten pixels are off by 48", [(x, 0) for x in range(10)], 48, 0)
picture("glyphs", "6 pixels are off by 49", [(x, 0) for x in range(6)], 49, 0)
picture("glyphs", "7 pixels are off by 49", [(x, 0) for x in range(7)], 49, 1)
picture("form", "a check box looks different", [(18, 436)], 200, 0)
picture("form", "a pixel beside it is off by 1", [(18, 428)], 1, 1)
for name, x0, y0 in ("form", 11, 429), ("form", 42, 429), ("form", 74, 429), ("signup", 193, 450):
    width, _, pixels = pngdiff.read_png(ROOT / f"tests/golden/m2b/{name}.png")
    for y in range(y0, y0 + 15):
        pixels[y * width + x0:y * width + x0 + 15] = [pixels[y0 * width + x0]] * 15
    write_png(OUT / f"{name}.png", width, pixels)
    expect(f"{name}: no control at {x0},{y0}", ["tool/gate-m2.sh", name], 1)
    (OUT / f"{name}.png").unlink()
picture("table2", "a pixel is off by 1", corner, 1, 1)
picture("bside", "40 pixels are off", [(x, 0) for x in range(40)], 200, 0)
picture("bside", "41 pixels are off", [(x, 0) for x in range(41)], 200, 1)
picture("link", "a pixel is off by 1", corner, 1, 1)

(OUT / "e2m3.png").write_bytes((ROOT / "tests/golden/m2/e2m2.png").read_bytes())
expect("e2m3: a picture of another size", ["tool/gate-m2.sh", "e2m3"], 1)
(OUT / "e2m3.png").write_bytes(b"")
expect("e2m3: an empty picture", ["tool/gate-m2.sh", "e2m3"], 1)
(OUT / "e2m3.png").unlink()
lines = (ROOT / "tests/vectors/m2/e2m3-display.txt").read_text().splitlines(keepends=True)
(OUT / "e2m3.txt").write_text("".join(lines[:-1]))
expect("e2m3: the right picture, and a display list without its last line", ["tool/gate-m2.sh", "e2m3"], 1)
(OUT / "e2m3.txt").unlink()
expect("abs1: its own display list, which is near that of starfish-rs", ["tool/gate-m2.sh", "abs1"], 0)
reference = "tests/vectors/m2/abs1-ref.txt"
(OUT / "abs1.txt").write_bytes((ROOT / reference).read_bytes())
expect("abs1: that of starfish-rs, whose lengths are not cut", ["tool/gate-m2.sh", "abs1"], 1)
near = ["python3", "tool/near-display.py", reference, "tests/vectors/m2/abs1-display.txt"]
expect("near-display: 1/16 px", [*near, "0.0625"], 0)
expect("near-display: 1/1000 px", [*near, "0.001"], 1)
command = "F 00000000 00000000 43c80000 42c80000 "
for what, color, want in ("the same color", "404040ff", 0), ("another color, which is near as a number", "4040ffff", 1):
    for name, text in ("a", "404040ff"), ("b", color):
        (OUT / name).write_text(command + text + "\n")
    expect(f"near-display: {what}", ["python3", "tool/near-display.py", str(OUT / "a"), str(OUT / "b"), "0.0625"], want)
(OUT / "starfish").write_text("#!/bin/bash\nexit 1\n")
expect("e2m3: the program fails", ["tool/gate-m2.sh", "e2m3"], 1)
(OUT / "starfish").write_text("#!/bin/bash\nsleep 9\n")
expect("e2m3: the program takes too long", ["tool/gate-m2.sh", "e2m3"], 1, TEST_SECONDS="1")
expect("a page that there is not", ["tool/gate-m2.sh", "e2m9"], 2)

# The gate finds its table beside itself, so an empty one needs a tree of its own.
empty = OUT / "empty"
(empty / "tool").mkdir(parents=True)
(empty / "tool/gate-m2.sh").write_bytes((ROOT / "tool/gate-m2.sh").read_bytes())
(empty / "tool/m2-pages.txt").write_text("# no page\n")
(empty / "tool/m2b-pages.txt").write_text("")
(empty / "tool/m3-pages.txt").write_text("")
(empty / "tool/m4-pages.txt").write_text("")
(empty / "tool/m5-pages.txt").write_text("")
(empty / "tool/m6-pages.txt").write_text("")
expect("a table without a page", ["bash", str(empty / "tool/gate-m2.sh")], 2)
(empty / "tool/m2-pages.txt").unlink()
expect("no table", ["bash", str(empty / "tool/gate-m2.sh")], 2)
expect("chrome-diff: there is no Chrome", ["tool/chrome-diff.sh", "--write", "neg"], 1, CHROME="no-such-chrome")
# A window that is little higher than the page gives a wrong picture, so this one gives none for that, and below the page it is red.
(OUT / "chrome").write_text("""#!/bin/bash
for a; do case $a in --window-size=400,[6-9]??) tall=yes ;; --screenshot=*) to=${a#*=} ;; esac; done
[ ! "$tall" ] || cp out/test-gate/tall.png "$to"
""")
(OUT / "chrome").chmod(0o755)
width, _, pixels = pngdiff.read_png(ROOT / "tests/golden/m2/emptyinl.png")
write_png(OUT / "tall.png", width, pixels + [(255, 0, 0, 255)] * (600 * width))
expect("chrome-diff: a tall window, cut to the page", ["tool/chrome-diff.sh", "emptyinl"], 0, CHROME=str(OUT / "chrome"),
       STARFISH="/no-such-program")

golden, low = "tests/golden/m2/fixed.png", OUT / "low"
low.mkdir()
changed("fixed", [(0, 300)], 9, low)
diff = ["python3", "tool/pngdiff.py", str(low / "fixed.png"), golden]
expect("pngdiff: row 300 differs", diff, 1)
expect("pngdiff: it is outside --rows 300", [*diff, "--rows", "300"], 0)
expect("pngdiff: it is in --rows 301", [*diff, "--rows", "301"], 1)
expect("pngdiff: more rows than there are", [*diff, "--rows", "901"], 2)
expect("pngdiff: --far alone", [*diff, "--far", "2"], 2)
expect("pngdiff: --outside-delta alone", [*diff, "--outside-delta", "9"], 2)

expect("check-letters: the pages", ["tool/check-letters.py"], 0)
(OUT / "letters.html").write_text("<p>a &#xd55c;", encoding="utf-8")
expect("check-letters: a letter that DejaVu Sans has not", ["tool/check-letters.py", str(OUT / "letters.html")], 1)
sys.exit(failed)
