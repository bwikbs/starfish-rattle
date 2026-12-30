#!/usr/bin/env python3
"""tool/check-letters.py [HTML..]: whether DejaVu Sans has every letter of the pages (default: those of the gate).

Another font would draw the missing ones, and which one depends on the machine, so no golden can have them.
Exit code: 0 it has all, 1 not. Letters that only a script of the page makes are not seen.
"""
import html
import pathlib
import re
import struct
import sys

FONT = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"
ROOT = pathlib.Path(__file__).resolve().parent.parent


def letters(font):
    """The code points of the font's `cmap` table, from its subtable of format 12."""
    data = pathlib.Path(font).read_bytes()
    tables = {data[at:at + 4]: struct.unpack_from(">I", data, at + 8)[0]
              for at in range(12, 12 + 16 * struct.unpack_from(">H", data, 4)[0], 16)}
    cmap = tables[b"cmap"]
    for i in range(struct.unpack_from(">H", data, cmap + 2)[0]):
        at = cmap + struct.unpack_from(">I", data, cmap + 8 + 8 * i)[0]
        if struct.unpack_from(">H", data, at)[0] == 12:
            groups = struct.unpack_from(">I", data, at + 12)[0]
            ranges = [struct.unpack_from(">II", data, at + 16 + 12 * g) for g in range(groups)]
            return {c for first, last in ranges for c in range(first, last + 1)}
    sys.exit(f"error: no cmap of format 12 in {font}")


pages = sys.argv[1:]
if not pages:
    lines = [line.split() for name in ("m2-pages.txt", "m2b-pages.txt", "m3-pages.txt", "m4-pages.txt", "m5-pages.txt", "m6-pages.txt")
             for line in (ROOT / "tool" / name).read_text().splitlines() if line and line[0] != "#"]
    pages = [ROOT / line[1] for line in lines]
known, failed = letters(FONT), False
for page in pages:
    # Those that are not UTF-8 have such letters only in attributes and selectors.
    text = html.unescape(pathlib.Path(page).read_text(encoding="utf-8", errors="replace"))
    text = re.sub(r"\\([0-9a-fA-F]{1,6})", lambda m: chr(int(m[1], 16)), text)
    # Line breaks and tabs are no letters, and those for private use are in a font of the page.
    missing = {c for c in text if ord(c) >= 32 and ord(c) not in known and not 0xE000 <= ord(c) <= 0xF8FF}
    if missing:
        print(f"FAIL {page}: DejaVu Sans has no {' '.join(f'U+{ord(c):04X}' for c in sorted(missing))}")
        failed = True
sys.exit(failed)
