#!/usr/bin/env python3
"""tool/make-fonts.py [FOLDER]: writes the fonts of the pages of M5 (default: tests/fixtures/m5/fonts).

Each letter is a box, from nothing: no other font is in them. In a font a letter is as many thousandths of an em wide as
the name of the file says, so that the width of a text tells which one drew it. The boxes end on whole pixels at 20 px.
The bytes hang on zlib (1.3.1) and on the Brotli of node (24), which packs the WOFF2 files.
"""
import pathlib
import struct
import subprocess
import sys
import zlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
LICENCE = "Made by tool/make-fonts.py of starfish-rattle. MIT."
ASCII = range(0x20, 0x7F)
# The tables that a WOFF2 file has numbers for.
KNOWN = """cmap head hhea hmtx maxp name OS/2 post cvt fpgm glyf loca prep CFF VORG EBDT EBLC gasp hdmx kern LTSH PCLT VDMX vhea vmtx BASE GDEF
GPOS GSUB EBSC JSTF MATH CBDT CBLC COLR CPAL SVG sbix acnt avar bdat bloc bsln cvar fdsc feat fmtx fvar gvar hsty just lcar mort morx opbd prop
trak Zapf Silf Glat Gloc Feat Sill""".split()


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


def small(n):
    """A 255UInt16 of a WOFF2 file."""
    return bytes([n]) if n < 253 else bytes([255, n - 253]) if n < 506 else bytes([254, n - 506]) if n < 762 else b"\xfd" + be(n)


def large(n):
    """A UIntBase128."""
    out = bytes([n & 127])
    while n := n >> 7:
        out = bytes([n & 127 | 128]) + out
    return out


def point(x, y, is_on):
    """The flag of a point that is so far from the last one, and its bytes (WOFF 2.0, 5.2)."""
    a, b, signs = abs(x), abs(y), (x > 0) + 2 * (y > 0)
    if a == 0 and b < 1280:
        flag, out = 2 * (b >> 8) + (y > 0), [b & 255]
    elif b == 0 and a < 1280:
        flag, out = 10 + 2 * (a >> 8) + (x > 0), [a & 255]
    elif 0 < a <= 64 and 0 < b <= 64:
        flag, out = 20 + (a - 1 >> 4) * 16 + (b - 1 >> 4) * 4 + signs, [(a - 1 & 15) << 4 | b - 1 & 15]
    elif 0 < a <= 768 and 0 < b <= 768:
        flag, out = 84 + (a - 1 >> 8) * 12 + (b - 1 >> 8) * 4 + signs, [a - 1 & 255, b - 1 & 255]
    elif a < 4096 and b < 4096:
        flag, out = 120 + signs, [a >> 4, (a & 15) << 4 | b >> 8, b & 255]
    else:
        flag, out = 124 + signs, be(a, b)
    return flag | (not is_on) << 7, bytes(out)


def simple(data, count):
    """What a WOFF2 file has of a glyph of so many contours: points of each, flags, coordinates, if the box is another one, instructions, overlap."""
    ends = struct.unpack(f">{count}H", data[10:10 + 2 * count])
    at = 12 + 2 * count
    code = data[at:at + struct.unpack(">H", data[at - 2:at])[0]]
    at += len(code)
    flags = []
    while len(flags) <= ends[-1]:
        again = data[at + 1] + 1 if data[at] & 8 else 1
        flags += [data[at]] * again
        at += 1 + (again > 1 or data[at] & 8 != 0)
    steps = []
    for short, same in (2, 16), (4, 32):
        steps.append([])
        for flag in flags:
            size = 1 if flag & short else 0 if flag & same else 2
            step = int.from_bytes(data[at:at + size], "big", signed=size == 2)
            steps[-1].append(-step if flag & short and not flag & same else step)
            at += size
    places = [[sum(line[:i + 1]) for i in range(len(line))] for line in steps]
    box = be(*map(min, places), *map(max, places))
    points = [point(x, y, flag & 1) for x, y, flag in zip(*steps, flags)]
    return (b"".join(small(end - last) for last, end in zip((-1, *ends), ends)), bytes(flag for flag, _ in points),
            b"".join(out for _, out in points) + small(len(code)), b"" if box == data[2:10] else data[2:10], code, flags[0] >> 6 & 1)


def composite(data):
    """The parts of a glyph, how long its instructions are, and these."""
    at, more, has_code = 10, True, False
    while more:
        flags = struct.unpack(">H", data[at:at + 2])[0]
        at += 4 + (4 if flags & 1 else 2) + (2 if flags & 8 else 4 if flags & 0x40 else 8 if flags & 0x80 else 0)
        more, has_code = flags & 0x20, has_code or flags & 0x100
    count = int.from_bytes(data[at:at + 2], "big")
    return (data[10:at], small(count), data[at + 2:at + 2 + count]) if has_code else (data[10:at], b"", b"")


def transformed(tables):
    """The `glyf` of a WOFF2 file, which has `loca` in it (5.1)."""
    is_long, count = tables[b"head"][51], struct.unpack(">H", tables[b"maxp"][4:6])[0]
    size = 4 if is_long else 2
    places = [int.from_bytes(tables[b"loca"][i * size:i * size + size], "big") * (4 // size) for i in range(count + 1)]
    streams = [[] for _ in range(7)]
    boxes, overlaps = bytearray((count + 31) // 32 * 4), bytearray((count + 7) // 8)
    for i in range(count):
        data = tables[b"glyf"][places[i]:places[i + 1]]
        contours = int.from_bytes(data[:2], "big", signed=True)
        new = [be(contours)] + [b""] * 6
        if contours > 0:
            *new[1:4], new[5], new[6], overlap = simple(data, contours)
            overlaps[i // 8] |= overlap << 7 - i % 8
        elif contours:
            new[4], new[3], new[6] = composite(data)
            new[5] = data[2:10]
        boxes[i // 8] |= bool(new[5]) << 7 - i % 8
        for stream, more in zip(streams, new):
            stream.append(more)
    streams[5].insert(0, bytes(boxes))
    streams = [b"".join(stream) for stream in streams]
    return be(0, any(overlaps), count, is_long) + struct.pack(">7I", *map(len, streams)) + b"".join(streams) + bytes(overlaps) * any(overlaps)


def packed(data):
    return subprocess.run(["node", "-e", "process.stdout.write(zlib.brotliCompressSync(fs.readFileSync(0)))"],
                          input=data, check=True, capture_output=True).stdout


def bound(entries, total):
    """The WOFF2 file of tables: the tag, the version of the transform, the length in the TrueType file, what is packed, and if its length is there."""
    head, body = b"", packed(b"".join(entry[3] for entry in entries))
    for tag, version, length, data, is_new in entries:
        name = tag.decode().strip()
        is_known = name in KNOWN
        head += bytes([version << 6 | (KNOWN.index(name) if is_known else 63)]) + tag * (not is_known) + large(length)
        head += large(len(data)) if is_new else b""
    size = 48 + len(head) + len(body)
    return struct.pack(">4sIIHHIIHHIIIII", b"wOF2", 0x10000, size + -size % 4, len(entries), 0, total, len(body), 1, 0, 0, 0, 0, 0, 0) + padded(head + body)


def entries(data, plain=()):
    """The tables of a TrueType file for `bound`. Those of `glyf` and `hmtx` that `plain` has not are transformed."""
    n = struct.unpack(">H", data[4:6])[0]
    tables = {tag: data[start:start + length] for tag, _, start, length in struct.iter_unpack(">4sIII", data[12:12 + 16 * n])}
    tables.pop(b"DSIG", None)
    # It says that the file was changed.
    tables[b"head"] = tables[b"head"][:16] + bytes([tables[b"head"][16] | 8]) + tables[b"head"][17:]
    out = {tag: (tag, 0, len(table), table, False) for tag, table in tables.items()}
    if b"glyf" in plain:
        out |= {tag: (tag, 3, *out[tag][2:]) for tag in (b"glyf", b"loca")}
    else:
        out |= {b"glyf": (b"glyf", 0, len(tables[b"glyf"]), transformed(tables), True), b"loca": (b"loca", 0, len(tables[b"loca"]), b"", True)}
    if b"hmtx" not in plain:
        wide = struct.unpack(">H", tables[b"hhea"][34:36])[0]
        steps = b"".join(tables[b"hmtx"][4 * i:4 * i + 2] for i in range(wide))
        out[b"hmtx"] = (b"hmtx", 1, len(tables[b"hmtx"]), b"\3" + steps, True)
    return list(out.values())


def woff2(data, plain=(b"hmtx",)):
    """A WOFF2 file of a TrueType one. The transform of `hmtx` is only for a font whose side bearings are where its glyphs begin."""
    return bound(entries(data, plain), len(data))


def parts():
    """`a` to `e` for `more`: a box, three glyphs of it (moved and half as large, stretched with instructions, turned), and many boxes, of which
    each starts another way from the last one. The box of `e` is larger than it. Side bearings are where the glyphs begin."""
    code = be(3) + b"\xb0\0\x21"
    box = be(1, 100, 0, 400, 400, 3) + code + bytes([1] * 4) + be(100, 0, 300, 0) + be(0, 400, 0, -400)
    many = [(i * 370 % 870, i * 530 % 870) for i in range(40)]
    points = [p for x, y in many for p in ((x, y), (x, y + 40), (x + 40, y + 40), (x + 40, y))]
    lines = [be(*[b - a for a, b in zip((0, *line), line)]) for line in zip(*points)]
    glyphs = [
        box, b"", box,
        be(-1, 150, 100, 700, 600, 0x23, 2, 300, 200, 0xA, 2) + bytes([100, 100]) + be(0x2000),
        be(-1, 150, -100, 600, 400, 0x143, 2, 0, -100, 0x6000, 0x5000) + code,
        be(-1, 100, 100, 500, 400, 0x83, 2, 500, 0, 0, 0x4000, -0x4000, 0),
        be(len(many), 0, -10, 910, 910, *range(3, 4 * len(many), 4), 0) + bytes([1] * len(points)) + b"".join(lines),
    ]
    glyphs = [padded(glyph) for glyph in glyphs]
    places = [sum(map(len, glyphs[:i])) // 2 for i in range(len(glyphs) + 1)]
    bearings = b"".join(glyph[2:4] or be(0) for glyph in glyphs)
    return {b"glyf": b"".join(glyphs), b"loca": be(*places), b"hmtx": be(900) + bearings,
            b"maxp": be(1, 0, len(glyphs), len(points), len(many), 8, 2, 1, 0, 0, 0, 0, 8, 3, 2, 1)}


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
    "icon.woff2": woff2(font(1000, [0xE001, 0xF015])),
    "300.woff2": woff2(font(300)),
    "700.woff2": woff2(font(700)),
    "typo.woff2": woff2(font(500, typo=(1000, -400, 100), flags=0x80)),
    # Without a transform.
    "plain.woff2": woff2(font(400), (b"glyf", b"hmtx")),
    "parts.ttf": font(900, b" abcde", more=parts()),
    "parts.woff2": woff2(font(900, b" abcde", more=parts()), ()),
}
if __name__ == "__main__":
    folder = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "tests/fixtures/m5/fonts"
    folder.mkdir(parents=True, exist_ok=True)
    for name, data in FONTS.items():
        (folder / name).write_bytes(data)
    # No font, and one that ends too early.
    (folder / "bad.ttf").write_bytes(b"This is no font.\n")
    (folder / "cut.woff").write_bytes(FONTS["400.woff"][:-9])
    (folder / "cut.woff2").write_bytes(FONTS["700.woff2"][:-9])
