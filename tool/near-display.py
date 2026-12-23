#!/usr/bin/env python3
"""tool/near-display.py REFERENCE OURS PX: whether two display lists are the same but for coordinates that are up to PX
apart, which is what cutting lengths to 1/64 px does. Prints the first lines that are not.

Exit code: 0 they are, 1 they are not.
"""
import itertools
import struct
import sys


# How many fields after the command are coordinates, or a weight between them. All others, such as colors and texts,
# are the same or not.
COORDINATES = {"F": 4, "I": 4, "R": 12, "T": 5}


def near(a, b):
    try:
        a, b = (struct.unpack(">f", bytes.fromhex(field))[0] for field in (a, b))
    except (ValueError, struct.error):
        return False
    return abs(a - b) <= float(sys.argv[3])


def same(a, b):
    a, b = a.split(), b.split()
    end = 1 + COORDINATES.get(a[0] if a else "", 0)
    return a[end:] == b[end:] and a[:1] == b[:1] and len(a) == len(b) and all(
        x == y or near(x, y) for x, y in zip(a[1:end], b[1:end]))


lists = [[line for line in open(path).read().splitlines() if not line.startswith("#")] for path in sys.argv[1:3]]
off = [(a, b) for a, b in itertools.zip_longest(*lists, fillvalue="") if not same(a, b)]
for a, b in off[:2]:
    print("<", a)
    print(">", b)
sys.exit(1 if off else 0)
