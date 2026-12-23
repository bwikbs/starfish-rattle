#!/usr/bin/env python3
"""tool/near-display.py REFERENCE OURS PX: whether two display lists are the same but for coordinates that are up to PX
apart, which is what cutting lengths to 1/64 px does. Prints the first lines that are not.

Exit code: 0 they are, 1 they are not.
"""
import itertools
import struct
import sys


def number(field):
    """A field as a coordinate. As floats, colors are far smaller or larger than those, or they are the same in both."""
    try:
        value = struct.unpack(">f", bytes.fromhex(field))[0]
    except (ValueError, struct.error):
        return None
    return value if value == 0 or 1 / 1024 <= abs(value) <= 1e5 else None


def near(a, b):
    if a == b:
        return True
    a, b = number(a), number(b)
    return a is not None and b is not None and abs(a - b) <= float(sys.argv[3])


def same(a, b):
    a, b = a.split(), b.split()
    return len(a) == len(b) and all(map(near, a, b))


lists = [[line for line in open(path).read().splitlines() if not line.startswith("#")] for path in sys.argv[1:3]]
off = [(a, b) for a, b in itertools.zip_longest(*lists, fillvalue="") if not same(a, b)]
for a, b in off[:2]:
    print("<", a)
    print(">", b)
sys.exit(1 if off else 0)
