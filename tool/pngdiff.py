#!/usr/bin/env python3
"""Compare PNG A with the reference PNG B, using nothing but Python's standard library.

Exit code: 0 pass, 1 fail, 2 unreadable file, different sizes or bad arguments.
Without a criterion (--max-*, --far, --probe, --region) every pixel has to be equal, but for those of a --control.
"""
import argparse
import re
import struct
import sys
import zlib
from collections import Counter


def chunks(data):
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError("not a PNG file")
    at = 8
    while True:
        if at + 12 > len(data):
            raise ValueError("truncated file")
        length = struct.unpack_from(">I", data, at)[0]
        end = at + 12 + length
        if end > len(data):
            raise ValueError("truncated chunk")
        kind, body = data[at + 4:at + 8], data[at + 8:end - 4]
        if zlib.crc32(kind + body) != struct.unpack_from(">I", data, end - 4)[0]:
            raise ValueError(f"wrong CRC in chunk {kind!r}")
        yield kind, body
        at = end
        if kind == b"IEND":
            if at != len(data):
                raise ValueError("data after IEND")
            return


def unfilter(raw, stride, bpp):
    """Undo the scanline filters (PNG specification, section 9)."""
    out = bytearray()
    above = bytes(stride)
    for at in range(0, len(raw), stride + 1):
        kind, line = raw[at], bytearray(raw[at + 1:at + 1 + stride])
        if kind > 4:
            raise ValueError(f"unknown filter {kind}")
        for i in range(stride if kind else 0):
            left = line[i - bpp] if i >= bpp else 0
            up = above[i]
            if kind == 1:
                guess = left
            elif kind == 2:
                guess = up
            elif kind == 3:
                guess = (left + up) // 2
            else:
                corner = above[i - bpp] if i >= bpp else 0
                p = left + up - corner
                guess = min((left, up, corner), key=lambda v: abs(p - v))
            line[i] = (line[i] + guess) & 255
        out += line
        above = line
    return out


def read_png(path):
    """The (width, height, list of RGBA tuples) of a file."""
    with open(path, "rb") as f:
        data = f.read()
    found = list(chunks(data))
    if found[0][0] != b"IHDR" or len(found[0][1]) != 13:
        raise ValueError("the first chunk is no IHDR")
    width, height, depth, color, compression, filtering, interlace = struct.unpack(">IIBBBBB", found[0][1])
    kinds = {kind for kind, _ in found}
    if (depth, compression, filtering, interlace) != (8, 0, 0, 0) or color not in (2, 6) or b"tRNS" in kinds:
        raise ValueError("only 8-bit RGB and RGBA without interlace are supported")
    if width == 0 or height == 0:
        raise ValueError("empty image")
    bpp = 3 if color == 2 else 4
    stream = zlib.decompressobj()
    raw = stream.decompress(b"".join(body for kind, body in found if kind == b"IDAT"))
    if not stream.eof or stream.unused_data or len(raw) != height * (width * bpp + 1):
        raise ValueError("the image data does not match the size")
    flat = unfilter(raw, width * bpp, bpp)
    alpha = bytes([255]) * (width * height) if color == 2 else flat[3::4]
    return width, height, list(zip(flat[0::bpp], flat[1::bpp], flat[2::bpp], alpha))


def self_check(path, image):
    try:
        from PIL import Image
    except ImportError:
        print("self-check skipped: no PIL")
        return
    with Image.open(path) as other:
        if (*other.size, other.convert("RGBA").tobytes()) != (*image[:2], bytes(v for p in image[2] for v in p)):
            raise ValueError("PIL decodes it differently")
    print(f"self-check {path} ok")


def probe(text):
    m = re.fullmatch(r"(\d+),(\d+)=([0-9a-fA-F]{6})", text)
    if not m:
        raise argparse.ArgumentTypeError("expected X,Y=rrggbb")
    return int(m[1]), int(m[2]), (*bytes.fromhex(m[3]), 255)


def region(text):
    m = re.fullmatch(r"(\d+),(\d+),(\d+),(\d+)", text)
    x0, y0, x1, y1 = map(int, m.groups()) if m else (1, 1, 0, 0)
    if x0 > x1 or y0 > y1:
        raise argparse.ArgumentTypeError("expected X0,Y0,X1,Y1, both corners inside")
    return x0, y0, x1, y1


def natural(text):
    if not re.fullmatch(r"\d+", text):
        raise argparse.ArgumentTypeError("expected a whole number from 0")
    return int(text)


def tolerance(text):
    value = float(text)
    if not 0 <= value < 1:
        raise argparse.ArgumentTypeError("expected 0 <= T < 1")
    return value


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("a", metavar="A.png")
    parser.add_argument("b", metavar="B.png")
    parser.add_argument("--max-diff-pixels", type=natural, metavar="N", help="at most N pixels differ in RGBA")
    parser.add_argument("--max-channel-delta", type=natural, metavar="D", help="no channel differs by more than D")
    parser.add_argument("--far", type=natural, metavar="D",
                        help="with --max-far-pixels: a pixel is far if one of its channels differs by more than D")
    parser.add_argument("--max-far-pixels", type=natural, metavar="N", help="at most N pixels are far")
    parser.add_argument("--rows", type=natural, metavar="N", help="look only at the first N rows of both")
    parser.add_argument("--probe", type=probe, action="append", default=[], metavar="X,Y=rrggbb",
                        help="A has this opaque color there")
    parser.add_argument("--region", type=region, action="append", default=[], metavar="X0,Y0,X1,Y1",
                        help="pixels differ only inside the regions (corners included)")
    parser.add_argument("--control", type=region, action="append", default=[], metavar="X0,Y0,X1,Y1",
                        help="there A may look different, but its ink is half to twice that of B, whose corner is paper;"
                             " no other criterion looks at it")
    parser.add_argument("--outside-delta", type=natural, default=0, metavar="D",
                        help="with --region: outside of them, a channel may still differ by D")
    parser.add_argument("--ink-tolerance", type=tolerance, metavar="T",
                        help="in each region, the ink of A / that of B is in 1-T ..= 1/(1-T)")
    parser.add_argument("--write-diff", metavar="OUT.ppm", help="write a picture with the differing pixels in red")
    parser.add_argument("--self-check", action="store_true", help="compare the decoding with PIL's, if installed")
    args = parser.parse_args()
    if args.ink_tolerance is not None and not args.region:
        parser.error("--ink-tolerance needs a --region")
    if args.outside_delta and not args.region:
        parser.error("--outside-delta needs a --region")
    if (args.far is None) != (args.max_far_pixels is None):
        parser.error("--far and --max-far-pixels need each other")

    images = []
    for path in (args.a, args.b):
        try:
            images.append(read_png(path))
            if args.self_check:
                self_check(path, images[-1])
        except (OSError, ValueError, zlib.error) as e:
            print(f"pngdiff: {path}: {e}", file=sys.stderr)
            return 2
    if args.rows is not None:
        if not 0 < args.rows <= min(images[0][1], images[1][1]):
            print(f"pngdiff: there are no {args.rows} rows to look at", file=sys.stderr)
            return 2
        images = [(width, args.rows, pixels[:width * args.rows]) for width, _, pixels in images]
    (width, height, a), (*size_b, b) = images
    if [width, height] != size_b:
        print(f"pngdiff: sizes differ: {width}x{height} and {size_b[0]}x{size_b[1]}", file=sys.stderr)
        return 2
    corners = [(x, y) for x, y, _ in args.probe] + [(x1, y1) for _, _, x1, y1 in args.region + args.control]
    if any(x >= width or y >= height for x, y in corners):
        print("pngdiff: a probe, region or control is outside the image", file=sys.stderr)
        return 2

    failures = []

    def expect(ok, what):
        if not ok:
            failures.append(what)

    for x0, y0, x1, y1 in args.control:
        cells = [y * width + x for y in range(y0, y1 + 1) for x in range(x0, x1 + 1)]
        ink_a, ink_b = (sum(image[i] != b[cells[0]] for i in cells) for image in (a, b))
        print(f"control {x0},{y0},{x1},{y1} {ink_a} {ink_b}")
        expect(ink_b <= 2 * ink_a and ink_a <= 2 * ink_b, f"ink of control {x0},{y0},{x1},{y1}")
        for i in cells:
            a[i] = b[i]

    differing = [i for i in range(width * height) if a[i] != b[i]]
    delta = max((abs(p - q) for i in differing for p, q in zip(a[i], b[i])), default=0)
    print(f"size {width}x{height}")
    print(f"differing_pixels {len(differing)} ({100 * len(differing) / (width * height):.3f}%)")
    print(f"max_channel_delta {delta}")
    if differing:
        xs, ys = [i % width for i in differing], [i // width for i in differing]
        print(f"diff_bbox {min(xs)},{min(ys)},{max(xs)},{max(ys)}")
    else:
        print("diff_bbox -")

    limit = args.max_diff_pixels
    if (limit, args.max_channel_delta, args.far) == (None, None, None) and not args.probe and not args.region:
        limit = 0
    if limit is not None:
        expect(len(differing) <= limit, f"more than {limit} pixels differ")
    if args.max_channel_delta is not None:
        expect(delta <= args.max_channel_delta, f"a channel differs by more than {args.max_channel_delta}")
    if args.far is not None:
        far = sum(any(abs(p - q) > args.far for p, q in zip(a[i], b[i])) for i in differing)
        print(f"far_pixels {far}")
        expect(far <= args.max_far_pixels, f"more than {args.max_far_pixels} pixels are off by more than {args.far}")
    for x, y, color in args.probe:
        found = a[y * width + x]
        expect(found == color, f"probe {x},{y} is {bytes(found).hex()}, not {bytes(color).hex()}")
    if args.region:
        outside = sum(not any(x0 <= i % width <= x1 and y0 <= i // width <= y1 for x0, y0, x1, y1 in args.region)
                      for i in differing if any(abs(p - q) > args.outside_delta for p, q in zip(a[i], b[i])))
        print(f"outside_regions {outside}")
        expect(outside == 0, "pixels differ outside the regions")
    for x0, y0, x1, y1 in args.region:
        cells = [y * width + x for y in range(y0, y1 + 1) for x in range(x0, x1 + 1)]
        # The reference's background for both, so that a wrong one in A counts as ink.
        paper = Counter(b[i] for i in cells).most_common(1)[0][0]
        ink_a, ink_b = (sum(image[i] != paper for i in cells) for image in (a, b))
        print(f"ink {x0},{y0},{x1},{y1} {ink_a} {ink_b}")
        if args.ink_tolerance is not None:
            low = 1 - args.ink_tolerance
            expect(ink_b * low <= ink_a and ink_a * low <= ink_b, f"ink in region {x0},{y0},{x1},{y1}")

    if args.write_diff:
        marked = set(differing)
        faded = (((255, 0, 0) if i in marked else [191 + v // 4 for v in b[i][:3]]) for i in range(width * height))
        with open(args.write_diff, "wb") as f:
            f.write(b"P6 %d %d 255\n" % (width, height) + bytes(v for p in faded for v in p))
    for what in failures:
        print(f"FAIL {what}")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
