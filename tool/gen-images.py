#!/usr/bin/env python3
"""tool/gen-images.py: writes the image files that the decoders are tested with, and what they have to give.

tests/fixtures/images/NAME[-VARIANT].png, .jpg   the variants of a NAME all have the same pixels
tests/fixtures/images/NAME.rgba.z                those pixels: straight RGBA8, rows from the top, zlib
tests/vectors/inflate/HOW.deflate                data.bin as raw DEFLATE

It needs PIL (12.1.1 with libjpeg-turbo 2.1.5) for the JPEG files and their pixels, and zlib 1.3.1. With others the
bytes may differ, so look at `git diff` before you commit. The pictures are formulas: nothing in them is anyone's.
"""
import io
import pathlib
import struct
import zlib

from PIL import Image

ROOT = pathlib.Path(__file__).resolve().parent.parent
IMAGES = ROOT / "tests/fixtures/images"
DEFLATE = ROOT / "tests/vectors/inflate"

# Odd sizes, so that rows end inside a byte and every Adam7 pass and JPEG block is cut.
PNG_SIZE = (19, 13)
JPEG_SIZE = (67, 45)
CHANNELS = {0: 1, 2: 3, 3: 1, 4: 2, 6: 4}
ADAM7 = [(0, 0, 8, 8), (4, 0, 8, 8), (0, 4, 4, 8), (2, 0, 4, 4), (0, 2, 2, 4), (1, 0, 2, 2), (0, 1, 1, 2)]


def random_bytes(n):
    """The same on every machine and in every language: the high bytes of a linear congruential generator."""
    state, out = 1, bytearray()
    for _ in range(n):
        state = (state * 1103515245 + 12345) & 0xFFFFFFFF
        out.append(state >> 24)
    return bytes(out)


# --- PNG ---

def chunk(kind, body):
    return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))


def filtered(rows, bpp):
    """Each row with the next one of the five filters."""
    above, out = bytes(len(rows[0])), bytearray()
    for y, row in enumerate(rows):
        kind = y % 5
        out.append(kind)
        for i, value in enumerate(row):
            left = row[i - bpp] if i >= bpp else 0
            up, corner = above[i], above[i - bpp] if i >= bpp else 0
            p = left + up - corner
            paeth = min((left, up, corner), key=lambda v: abs(p - v))
            out.append((value - (0, left, up, (left + up) // 2, paeth)[kind]) & 255)
        above = row
    return bytes(out)


def packed(samples, depth):
    if depth == 16:
        return struct.pack(f">{len(samples)}H", *samples)
    bits = "".join(f"{v:0{depth}b}" for v in samples)
    bits += "0" * (-len(bits) % 8)
    return bytes(int(bits[i:i + 8], 2) for i in range(0, len(bits), 8))


def png(pixels, size, color, depth, extra=b"", interlaced=False, parts=1):
    """`pixels[y][x]` are the samples of a pixel."""
    width, height = size
    bpp = max(1, CHANNELS[color] * depth // 8)
    raw = b""
    for x0, y0, dx, dy in ADAM7 if interlaced else [(0, 0, 1, 1)]:
        rows = [[v for x in range(x0, width, dx) for v in pixels[y][x]] for y in range(y0, height, dy)]
        if rows and rows[0]:
            raw += filtered([packed(row, depth) for row in rows], bpp)
    data = zlib.compress(raw, 9)
    cut = -(-len(data) // parts)
    header = struct.pack(">IIBBBBB", width, height, depth, color, 0, 0, int(interlaced))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + extra
            + b"".join(chunk(b"IDAT", data[i:i + cut]) for i in range(0, len(data), cut)) + chunk(b"IEND", b""))


def to8(value, depth):
    # 16 bits: PNG specification 13.12, the nearest of the 8-bit values.
    return (value * 255 + 32895) >> 16 if depth == 16 else value * 255 // ((1 << depth) - 1)


def write_png(name, color, depth, sample, palette=None, key=None, variants=()):
    """`sample(x, y)` gives the samples of a pixel. `palette` is a list of RGBA, `key` the transparent samples."""
    width, height = PNG_SIZE
    pixels = [[sample(x, y) for x in range(width)] for y in range(height)]
    extra = b""
    if palette:
        extra = chunk(b"PLTE", bytes(v for entry in palette for v in entry[:3]))
        # Those after the last transparent one need no entry.
        alphas = bytes(entry[3] for entry in palette).rstrip(b"\xff")
        extra += chunk(b"tRNS", alphas) if alphas else b""
    if key:
        extra = chunk(b"tRNS", struct.pack(f">{len(key)}H", *key))

    def rgba(p):
        if palette:
            return palette[p[0]]
        v = [to8(s, depth) for s in p]
        alpha = v.pop() if color in (4, 6) else 0 if p == key else 255
        return (*(v * 3 if len(v) == 1 else v), alpha)

    want = bytes(v for row in pixels for p in row for v in rgba(p))
    for suffix, options in {"": {}, "-interlaced": {"interlaced": True}, **dict(variants)}.items():
        path = IMAGES / f"{name}{suffix}.png"
        path.write_bytes(png(pixels, PNG_SIZE, color, depth, extra, **options))
        if depth < 16:  # PIL cuts 16 bits off instead of rounding, or keeps them.
            assert Image.open(path).convert("RGBA").tobytes() == want, path
    write_pixels(name, want)


def write_pixels(name, rgba):
    (IMAGES / f"{name}.rgba.z").write_bytes(zlib.compress(rgba, 9))


def make_png():
    width, height = PNG_SIZE

    def ramp(depth, channels):
        """Channels that go their own ways, so that a mixed up one shows."""
        top = (1 << depth) - 1

        def sample(x, y):
            across, down = round(x * top / (width - 1)), round(y * top / (height - 1))
            # Alpha is last and comes from 0 to all.
            ways = [across, down, top - across] if channels > 2 else [across ^ down]
            return (*ways[:channels - (channels in (2, 4))], *([(across + down) // 2] if channels in (2, 4) else []))
        return sample

    def index(depth):
        return lambda x, y: ((x + 3 * y) % (1 << depth),)

    for depth in (1, 2, 4, 8, 16):
        write_png(f"gray{depth}", 0, depth, ramp(depth, 1))
    for depth in (8, 16):
        write_png(f"rgb{depth}", 2, depth, ramp(depth, 3))
        write_png(f"graya{depth}", 4, depth, ramp(depth, 2))
    write_png("rgba8", 6, 8, ramp(8, 4), variants={"-idat": {"parts": 7}})
    write_png("rgba16", 6, 16, ramp(16, 4))
    colors = [(i * 37 % 256, i * 101 % 256, 255 - i, 255) for i in range(256)]
    for depth in (1, 2, 4, 8):
        write_png(f"palette{depth}", 3, depth, index(depth), palette=colors[:1 << depth])
    # The three kinds of tRNS. The key only fits samples of all 16 bits.
    write_png("gray8trns", 0, 8, index(4), key=(5,))
    write_png("gray16trns", 0, 16, lambda x, y: (0x8000 + (x + y) % 3,), key=(0x8001,))
    write_png("rgb8trns", 2, 8, lambda x, y: (200, x % 3, 40), key=(200, 1, 40))
    write_png("palette4trns", 3, 4, index(4), palette=[(*c[:3], min(255, i * 30)) for i, c in enumerate(colors[:16])])
    # The picture of docs/examples/e2m4, which starfish-rs made with the same formula.
    ramp16 = [[(x * 16, y * 16, 200, 255) for x in range(16)] for y in range(16)]
    (IMAGES / "d16.png").write_bytes(png(ramp16, (16, 16), 6, 8))


# --- JPEG ---

def make_jpeg():
    width, height = JPEG_SIZE
    noise = random_bytes(width * height)

    def picture(x, y):
        if (x - 45) ** 2 + (y - 20) ** 2 < 150:
            return 230, 40, 30
        if 5 <= x < 25 and 28 <= y < 40:
            return 20, 60 + noise[y * width + x] // 2, 200
        return x * 255 // (width - 1), y * 255 // (height - 1), (x * 5 + y * 3) % 256

    color = Image.new("RGB", JPEG_SIZE)
    color.putdata([picture(x, y) for y in range(height) for x in range(width)])
    small = color.crop((30, 10, 47, 19))  # A file of less than 1 KB, to flip each of its bits.
    progressive = {"-progressive": {"progressive": True}}
    for name, image, options, variants in [
        ("ycc444", color, {"subsampling": "4:4:4"}, progressive),
        ("ycc422", color, {"subsampling": "4:2:2"}, progressive),
        # Three blocks are no row of them.
        ("ycc420", color, {"subsampling": "4:2:0"},
         {**progressive, "-restart": {"restart_marker_blocks": 3},
          "-progressive-restart": {"progressive": True, "restart_marker_blocks": 3}}),
        ("gray", color.convert("L"), {}, progressive),
        ("cmyk", color.convert("CMYK"), {}, progressive),
        ("small", small, {"subsampling": "4:2:0", "quality": 40, "optimize": True}, progressive),
    ]:
        want = None
        for suffix, more in {"": {}, **variants}.items():
            data = io.BytesIO()
            image.save(data, "JPEG", **{"quality": 85, **options, **more})
            (IMAGES / f"{name}{suffix}.jpg").write_bytes(data.getvalue())
            pixels = Image.open(data).convert("RGB").convert("RGBA").tobytes()
            # The coefficients are the same, so the pixels are.
            assert want in (None, pixels), (name, suffix)
            want = pixels
        write_pixels(name, want)


# --- DEFLATE ---

def make_deflate():
    text = b"".join(b"line %d of a text that repeats itself, " % (i % 40) for i in range(120))
    # Counts like Fibonacci's, with the 1 of the block's end, make the longest codes there are, 15 bits.
    counts = [1, 2]
    while len(counts) < 16:
        counts.append(sum(counts[-2:]))
    rare = b"".join(bytes([65 + i]) * n for i, n in enumerate(counts))
    rare = bytes(rare[i * 1009 % len(rare)] for i in range(len(rare)))
    # Noise that comes again 32,506 bytes later, the farthest that zlib copies from. Between them is one long run.
    noise = random_bytes(600)
    parts = [rare, noise + text, bytes(32506 - len(noise + text)) + noise + b"end"]
    DEFLATE.joinpath("data.bin").write_bytes(b"".join(parts))
    ways = {f"level{n}": (n, zlib.Z_DEFAULT_STRATEGY) for n in (0, 1, 6, 9)}
    ways |= {"fixed": (9, zlib.Z_FIXED), "huffman": (9, zlib.Z_HUFFMAN_ONLY), "runs": (9, zlib.Z_RLE)}
    for name, (level, strategy) in ways.items():
        stream = zlib.compressobj(level, zlib.DEFLATED, -15, 9, strategy)
        # A flush ends the block and adds an empty stored one.
        packed_data = b"".join(stream.compress(p) + stream.flush(zlib.Z_SYNC_FLUSH) for p in parts) + stream.flush()
        assert zlib.decompress(packed_data, -15) == b"".join(parts)
        DEFLATE.joinpath(f"{name}.deflate").write_bytes(packed_data)


for folder in (IMAGES, DEFLATE):
    folder.mkdir(parents=True, exist_ok=True)
make_png()
make_jpeg()
make_deflate()
