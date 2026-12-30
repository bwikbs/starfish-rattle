#!/usr/bin/env python3
"""tool/make-fonts.py [FOLDER]: writes the fonts of the pages of M5 (default: tests/fixtures/m5/fonts).

Each letter is a box, from nothing: no other font is in them. In a font a letter is as many thousandths of an em wide as
the name of the file says, so that the width of a text tells which one drew it. The boxes end on whole pixels at 20 px.
The bytes hang on zlib (1.3.1).
"""
import pathlib
import struct
import sys
import zlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
LICENCE = "Made by tool/make-fonts.py of starfish-rattle. MIT."
ASCII = range(0x20, 0x7F)


def be(*numbers):
    return struct.pack(f">{len(numbers)}H", *(n & 0xFFFF for n in numbers))


def padded(data):
    return data + bytes(-len(data) % 4)


def cmap(codes):
    """Format 4. The first code is glyph 1, and so on."""
    runs = []
    for glyph, code in enumerate(codes, 1):
        if runs and code == runs[-1][1] + 1:
            runs[-1][1] = code
        else:
            runs.append([code, code, glyph - code])
    runs.append([0xFFFF, 0xFFFF, 1])
    first, last, delta = zip(*runs)
    n = 2 * len(runs)
    search = 1 << (n.bit_length() - 1)
    body = be(n, search, search.bit_length() - 2, n - search, *last, 0, *first, *delta, *[0] * len(runs))
    return be(0, 1, 3, 1, 0, 12, 4, 6 + len(body), 0) + body


def font(width, codes=ASCII, ascent=800, descent=-200, gap=0, typo=None, flags=0, height=700, more={}):
    """A TrueType file of boxes, with nothing in the space. `typo` is what `OS/2` says if it is not as `hhea`. `more` are other tables."""
    codes, right = sorted(codes), width - 50
    box = be(1, 50, 0, right, height, 3, 0) + bytes([1] * 4) + be(50, 0, right - 50, 0) + be(0, height, 0, -height)
    glyphs = [b"" if code == 0x20 else padded(box) for code in [None, *codes]]
    places = [sum(map(len, glyphs[:i])) // 2 for i in range(len(glyphs) + 1)]
    text = LICENCE.encode("utf-16-be")
    tables = {
        b"OS/2": be(4, width, 400, 5, *[0] * 12) + bytes(26) + b"NONE" + be(0x40 | flags, codes[0], codes[-1], *(typo or (ascent, descent, gap)),
                                                                              ascent, -descent, 0, 1, 0, 0, height, height, 0, 0x20, 1),
        b"cmap": cmap(codes),
        b"glyf": b"".join(glyphs),
        b"head": struct.pack(">IIIIHH", 0x10000, 0x10000, 0, 0x5F0F3CF5, 3, 1000) + bytes(16) + be(50, 0, right, height, 0, 8, 2, 0, 0),
        b"hhea": be(1, 0, ascent, descent, gap, width, 50, 50, right, 1, *[0] * 7, 1),
        b"hmtx": be(width, 50) + be(*[50] * len(codes)),
        b"loca": be(*places),
        b"maxp": be(1, 0, len(glyphs), 4, 1, 0, 0, 1, *[0] * 8),
        b"name": be(0, 7, 90, *[n for i in (0, 1, 2, 3, 4, 5, 6) for n in (3, 1, 0x409, i, len(text), 0)]) + text,
        b"post": struct.pack(">IIhhIIIII", 0x30000, 0, -100, 50, 0, 0, 0, 0, 0),
        **more,
    }
    return sfnt(tables)


def ligature(others):
    """A `GSUB` that makes glyph 1 of two of glyph 2, after so many ligatures with a glyph that is not there."""
    tries = [be(1, 2, 999)] * others + [be(1, 2, 2)]
    names = be(1) + b"latn" + be(8, 4, 0, 0, 0xFFFF, 1, 0) + be(1) + b"liga" + be(8, 0, 1, 0)
    first = 2 + 2 * len(tries)
    found = be(1, 8, 1, 14, 1, 1, 2, len(tries), *[first + 6 * i for i in range(len(tries))]) + b"".join(tries)
    return be(1, 0, 10, 30, 44) + names + be(1, 4, 4, 0, 1, 8) + found


def many_points():
    """An `x` of 16,129 points in one place, for `more`. All but the first are flags that say so 256 times."""
    glyph = padded(be(1, 50, 700, 50, 700, 63 * 256, 0) + bytes([1] + [0x39, 255] * 63) + be(50, 700))
    return {b"glyf": glyph, b"loca": be(0, 0, len(glyph) // 2)}


def checksum(data):
    data = padded(data)
    return sum(struct.unpack(f">{len(data) // 4}I", data)) & 0xFFFFFFFF


def sfnt(tables):
    n = len(tables)
    search = 1 << (n.bit_length() - 1)
    head, body = be(1, 0, n, search * 16, search.bit_length() - 1, (n - search) * 16), b""
    for tag, data in sorted(tables.items()):
        head += tag + struct.pack(">III", checksum(data), 12 + 16 * n + len(body), len(data))
        body += padded(data)
    return head + body


def woff(data):
    """A WOFF file of a TrueType one. A table that does not become smaller stays as it is."""
    n = struct.unpack(">H", data[4:6])[0]
    head, body = b"", b""
    for at in range(12, 12 + 16 * n, 16):
        tag, check, start, length = struct.unpack(">4sIII", data[at:at + 16])
        table = data[start:start + length]
        packed = min(table, zlib.compress(table, 9), key=len)
        head += tag + struct.pack(">IIII", 44 + 20 * n + len(body), len(packed), length, check)
        body += padded(packed)
    size = 44 + len(head) + len(body)
    return struct.pack(">4sIIHHIHHIIIII", b"wOFF", 0x10000, size, n, 0, len(data), 1, 0, 0, 0, 0, 0, 0) + head + body


FONTS = {
    **{f"{width}.ttf": font(width) for width in (300, 400, 500, 600, 700, 900)},
    "400.woff": woff(font(400)),
    # Only an `a`, in high lines.
    "a.ttf": font(800, b"a", ascent=1600, descent=-600),
    # Its lines are as high as `OS/2` says, by the flag and as `hhea` has nothing.
    "typo.ttf": font(500, typo=(1000, -400, 100), flags=0x80),
    "zero.ttf": font(500, ascent=0, descent=0, typo=(1000, -400, 100)),
    # Slow to shape, so that a long text does without its ligature.
    "many.ttf": font(500, b"wx", more={b"GSUB": ligature(400)}),
    # An `x` that takes long to read.
    "points.ttf": font(500, b"x", more=many_points()),
    # For icons.
    "icon.woff": woff(font(1000, [0xE001, 0xF015])),
}
if __name__ == "__main__":
    folder = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "tests/fixtures/m5/fonts"
    folder.mkdir(parents=True, exist_ok=True)
    for name, data in FONTS.items():
        (folder / name).write_bytes(data)
    # No font, and one that ends too early.
    (folder / "bad.ttf").write_bytes(b"This is no font.\n")
    (folder / "cut.woff").write_bytes(FONTS["400.woff"][:-9])
