#!/usr/bin/env python3
"""tool/brotli-vectors.py: writes tests/vectors/brotli.txt, the streams that crates/brotli is tested with.

Each line has a name, the stream in hexadecimal, and the length and CRC-32 of what it gives, or `refused`:
  node-*    files of the repository by node's encoder, at each quality
  made-*    valid streams with what that encoder never writes, by the encoder below, which makes each choice at random
  bad-*     one break of RFC 7932 each
The installed libbrotlidec.so.1 (1.2.0) has to agree with every line. The words come out of libbrotlicommon.so.1.
"""
import ctypes
import pathlib
import random
import subprocess
import zlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
NODE = """
const { brotliCompressSync, constants: c } = require("zlib");
const [file, quality, window, mode] = process.argv.slice(1);
const params = { [c.BROTLI_PARAM_QUALITY]: +quality, [c.BROTLI_PARAM_LGWIN]: +window, [c.BROTLI_PARAM_MODE]: +mode };
process.stdout.write(brotliCompressSync(require("fs").readFileSync(file), { params }));
"""

common = ctypes.CDLL("libbrotlicommon.so.1")
library = ctypes.CDLL("libbrotlidec.so.1")
library.BrotliDecoderCreateInstance.restype = ctypes.c_void_p


class Dictionary(ctypes.Structure):
    _fields_ = [("bits", ctypes.c_uint8 * 32), ("offsets", ctypes.c_uint32 * 32), ("size", ctypes.c_size_t),
                ("data", ctypes.c_void_p)]


common.BrotliGetDictionary.restype = ctypes.POINTER(Dictionary)
common.BrotliGetTransforms.restype = ctypes.c_void_p
dictionary = common.BrotliGetDictionary().contents
contexts = bytes((ctypes.c_uint8 * 2048).in_dll(common, "_kBrotliContextLookupTable"))


def decompress(stream, limit=1 << 24):
    """What libbrotlidec gives, or why not: its error, `more` if the stream is cut, `rest` if it goes on."""
    state = ctypes.c_void_p(library.BrotliDecoderCreateInstance(None, None, None))
    out = ctypes.create_string_buffer(limit)
    left, room, total = ctypes.c_size_t(len(stream)), ctypes.c_size_t(limit), ctypes.c_size_t()
    next_in, next_out = ctypes.c_char_p(stream), ctypes.c_void_p(ctypes.addressof(out))
    result = library.BrotliDecoderDecompressStream(state, ctypes.byref(left), ctypes.byref(next_in),
                                                   ctypes.byref(room), ctypes.byref(next_out), ctypes.byref(total))
    error = library.BrotliDecoderGetErrorCode(state)
    library.BrotliDecoderDestroyInstance(state)
    if result != 1 or left.value > 0:
        return error if result == 0 else "rest" if result == 1 else "more"
    return out.raw[:total.value]


def word(length, number):
    """The word that a distance of `number` + 1 beyond what there is stands for, or None."""
    count = 1 << dictionary.bits[length]
    if not 4 <= length <= 24 or number // count >= 121:
        return None
    out = ctypes.create_string_buffer(64)
    at = dictionary.data + dictionary.offsets[length] + number % count * length
    size = common.BrotliTransformDictionaryWord(out, ctypes.c_void_p(at), length,
                                                ctypes.c_void_p(common.BrotliGetTransforms()), number // count)
    return out.raw[:size]


# --- Bits: strings of 0 and 1 in the order of the stream ---

def b(value, n):
    return "".join(str(value >> i & 1) for i in range(n))


def packed(bits):
    bits += "0" * (-len(bits) % 8)
    return bytes(int(bits[i:i + 8][::-1], 2) for i in range(0, len(bits), 8))


def count(n):
    """A number of block types or trees."""
    if n == 1:
        return "0"
    k = (n - 1).bit_length() - 1
    return "1" + b(k, 3) + b(n - 1 - (1 << k), k)


def split(value, extras, base):
    """The symbol and the extra bits of a value in a table that is given by the numbers of extra bits."""
    for symbol, n in enumerate(extras):
        if value < base + (1 << n):
            return symbol, b(value - base, n)
        base += 1 << n


COUNT_EXTRAS = [2] * 4 + [3] * 4 + [4] * 4 + [5] * 4 + [6] * 2 + [7, 8, 9, 10, 11, 12, 13, 24]
INSERT_EXTRAS = [0] * 6 + [1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 7, 8, 9, 10, 12, 14, 24]
COPY_EXTRAS = [0] * 8 + [1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 7, 8, 9, 10, 24]
CELLS = {(0, 0): 2, (0, 1): 3, (1, 0): 4, (1, 1): 5, (0, 2): 6, (2, 0): 7, (1, 2): 8, (2, 1): 9, (2, 2): 10}
LENGTH_CODES = ["00", "1110", "110", "01", "10", "1111"]
LENGTH_ORDER = [1, 2, 3, 4, 0, 5, 17, 6, 16, 7, 8, 9, 10, 11, 12, 13, 14, 15]


# --- Prefix codes ---

def full_lengths(rng, n, most):
    """The lengths of a random full code for n symbols."""
    lengths = [0]
    deep = rng.random() < 0.3
    while len(lengths) < n:
        at = len(lengths) - 1 if deep else rng.randrange(len(lengths))
        if lengths[at] == most:
            at = min(range(len(lengths)), key=lengths.__getitem__)
        lengths[at] += 1
        lengths.append(lengths[at])
    rng.shuffle(lengths)
    return lengths


def canonical(lengths):
    """The bits of each symbol, by the lengths of those that have some."""
    code, last, out = 0, 0, {}
    for length, symbol in sorted((length, symbol) for symbol, length in lengths.items()):
        code <<= length - last
        out[symbol] = b(code, length)[::-1]
        code, last = code + 1, length
    return out


def repeats(symbol, n):
    """The tokens for n >= 3 times the same length, by 16 or 17."""
    size, bits = (4, 2) if symbol == 16 else (8, 3)
    out = []
    while True:
        out.append((symbol, b((n - 3) % size, bits)))
        n = (n - 3) // size
        if n == 0:
            return out[::-1]
        n += 2


def prefix_code(rng, alphabet, used):
    """Random lengths for the used symbols and some others. Gives how the code is written and each symbol's bits."""
    symbols = set(used)
    more = rng.choice([0, 0, 1, 2, 4, 30, alphabet])
    symbols |= {rng.randrange(alphabet) for _ in range(max(more, 1 - len(symbols)))}
    symbols = sorted(symbols)
    lengths = dict(zip(symbols, full_lengths(rng, len(symbols), 15)))
    if len(symbols) <= 4 and (len(symbols) == 1 or rng.random() < 0.7):
        order = sorted(symbols, key=lambda s: (lengths[s], rng.random()))
        bits = "10" + b(len(symbols) - 1, 2) + "".join(b(s, (alphabet - 1).bit_length()) for s in order)
        if len(symbols) == 4:
            bits += str(int(lengths[order[0]] == 1))
        return bits, canonical(lengths)

    tokens, at, previous = [], 0, 8
    row = [lengths.get(i, 0) for i in range(symbols[-1] + 1)]
    while at < len(row):
        same = next((i for i in range(at, len(row)) if row[i] != row[at]), len(row)) - at
        if same >= 3 and row[at] in (0, previous) and rng.random() < 0.9:
            n = rng.choice([same, rng.randint(3, same)])
            tokens += repeats(17 if row[at] == 0 else 16, n)
            at += n
            # Two repetitions of the same length must not follow each other, as they would be one.
            if n == same:
                continue
        previous = row[at] or previous
        tokens.append((row[at], ""))
        at += 1
    kinds = sorted({symbol for symbol, _ in tokens})
    depths = dict(zip(kinds, full_lengths(rng, len(kinds), 5)))
    if len(kinds) == 1:
        depths[kinds[0]] = rng.randint(1, 5)
    skip = next(n for n in (3, 2, 0) if not set(LENGTH_ORDER[:n]) & set(kinds))
    codes = canonical(depths) if len(kinds) > 1 else {kinds[0]: ""}
    bits = length_code(depths, skip) + "".join(codes[symbol] + extra for symbol, extra in tokens)
    return bits, canonical(lengths)


def length_code(lengths, skip=0):
    """How the lengths of the code length code are written. They end where there is no space left."""
    bits, space = b(skip, 2), 32
    for symbol in LENGTH_ORDER[skip:]:
        if space > 0:
            bits += LENGTH_CODES[lengths.get(symbol, 0)]
            space -= 32 >> lengths[symbol] if symbol in lengths else 0
    return bits


# --- Meta-blocks ---

class Blocks:
    """Splits the symbols of a category into blocks of random types, and holds which symbols each tree needs."""

    def __init__(self, rng, types, counts=()):
        self.rng, self.types, self.kind, self.previous = rng, types, 0, 1
        self.counts, self.left, self.used, self.used_counts = list(counts), 1 << 30, set(), set()
        self.first = self.next_count() if types > 1 else ""

    def next_count(self):
        self.left = self.counts.pop() if self.counts else self.rng.choice([1, 2, 5, 30, self.rng.randint(1, 900)])
        symbol, extra = split(self.left, COUNT_EXTRAS, 1)
        self.used_counts.add(symbol)
        return symbol, extra

    def step(self, body):
        if self.left == 0:
            kind = self.rng.choice([self.previous, (self.kind + 1) % self.types, self.rng.randrange(self.types)])
            ways = [kind + 2] + [0] * (kind == self.previous) + [1] * (kind == (self.kind + 1) % self.types)
            symbol = self.rng.choice(ways)
            self.used.add(symbol)
            self.previous, self.kind = self.kind, kind
            count_symbol, extra = self.next_count()
            body += [(self, "kinds", symbol), (self, "sizes", count_symbol), extra]
        self.left -= 1

    def header(self):
        if self.types == 1:
            return "0"
        kinds, self.kinds = prefix_code(self.rng, self.types + 2, self.used)
        sizes, self.sizes = prefix_code(self.rng, 26, self.used_counts)
        return count(self.types) + kinds + sizes + self.sizes[self.first[0]] + self.first[1]


def context_map(rng, size, trees):
    if trees == 1:
        return "0", [0] * size
    if trees == size:
        entries = list(range(size))
    else:
        entries = [rng.choice([0, 0, trees - 1, rng.randrange(trees)]) for _ in range(size)]
    if trees < size and rng.random() < 0.7:
        # A long run.
        at = rng.randrange(size)
        entries[at:] = [entries[at]] * (size - at)
    move, written = rng.random() < 0.5, entries
    if move:
        order, written = list(range(256)), []
        for entry in entries:
            written.append(order.index(entry))
            order.remove(entry)
            order.insert(0, entry)
    runs = rng.choice([0, rng.randint(1, 16)])
    tokens, at = [], 0
    while at < size:
        zeros = next((i for i in range(at, size) if written[i]), size) - at
        if zeros:
            n = rng.randint(0, min(runs, zeros.bit_length() - 1))
            extra = rng.randrange(min(1 << n, zeros - (1 << n) + 1))
            tokens.append((n, b(extra, n)))
            at += (1 << n) + extra
        else:
            tokens.append((written[at] + runs, ""))
            at += 1
    bits, codes = prefix_code(rng, trees + runs, {symbol for symbol, _ in tokens})
    bits = count(trees) + ("1" + b(runs - 1, 4) if runs else "0") + bits
    return bits + "".join(codes[symbol] + extra for symbol, extra in tokens) + str(int(move)), entries


class Encoder:
    """Writes a stream of what it is told, and makes all other choices at random."""

    def __init__(self, seed, window):
        self.rng, self.out, self.ring = random.Random(seed), bytearray(), [4, 11, 15, 16]
        self.bits = {16: "0", 17: "1000000"}.get(window) or (
            "1" + b(window - 17, 3) if window > 17 else "1000" + b(window - 8, 3))
        self.window = (1 << window) - 16
        self.commands = []
        # Whether a block can end here. After a word of which nothing is left, it would have ended before that.
        self.complete = False

    def reach(self, more=0):
        return min(self.window, len(self.out) + more)

    def ring_distance(self, code):
        if code < 4:
            return self.ring[code]
        return self.ring[(code - 4) // 6] + ((code - 4) % 6 // 2 + 1) * (1 if code % 2 else -1)

    def command(self, literals, length=2, distance=None, code=None):
        """`code` is one for a distance by the last ones. Without a distance, it is the last command of a block."""
        before = bytes(self.out[-2:]).rjust(2, b"\0")
        if code is not None:
            distance = self.ring_distance(code)
        self.commands.append((before, literals, length, distance, code))
        self.out += literals
        if distance is None:
            return
        reach, end = self.reach(), len(self.out)
        if distance > reach:
            self.out += word(length, distance - reach - 1)
        else:
            for _ in range(length):
                self.out.append(self.out[-distance])
            if code != 0:
                self.ring = [distance] + self.ring[:3]
        self.complete = len(self.out) > end

    def end_block(self, start, last=False, types=None, trees=None, counts=(), modes=None):
        """Writes the commands since the last block, which gave the bytes from `start` on."""
        rng = self.rng
        some = lambda: rng.choice([1, 1, 2, 3, 7, rng.randint(1, 256)])
        types = types or [some(), some(), some()]
        literals, commands, distances = (Blocks(rng, n, c) for n, c in zip(types, (counts, (), ())))
        postfix, direct = rng.randrange(4), rng.randrange(16)
        modes = modes or [rng.randrange(4) for _ in range(types[0])]
        tree_counts = trees or [min(some(), 64 * types[0]), min(some(), 4 * types[2])]
        literal_map_bits, literal_map = context_map(rng, 64 * types[0], tree_counts[0])
        distance_map_bits, distance_map = context_map(rng, 4 * types[2], tree_counts[1])
        direct_count = direct << postfix
        alphabets = {"L": 256, "I": 704, "D": 16 + direct_count + (48 << postfix)}
        used = {("L", i): set() for i in range(tree_counts[0])}
        used |= {("I", i): set() for i in range(types[1])} | {("D", i): set() for i in range(tree_counts[1])}
        body = []

        def put(kind, tree, symbol, extra=""):
            used[kind, tree].add(symbol)
            body.extend([((kind, tree), symbol), extra])

        for before, text, length, distance, code in self.commands:
            commands.step(body)
            insert, insert_extra = split(len(text), INSERT_EXTRAS, 0)
            copy, copy_extra = split(length, COPY_EXTRAS, 2)
            cell = CELLS[insert // 8, copy // 8]
            implicit = code == 0 and insert < 8 and copy < 16 and rng.random() < 0.5
            put("I", commands.kind, 64 * (copy // 8 if implicit else cell) + insert % 8 * 8 + copy % 8,
                insert_extra + copy_extra)
            before, last_byte = before
            for byte in text:
                literals.step(body)
                table = 512 * modes[literals.kind]
                context = contexts[table + last_byte] | contexts[table + 256 + before]
                put("L", literal_map[64 * literals.kind + context], byte)
                before, last_byte = last_byte, byte
            if distance is None or implicit:
                continue
            distances.step(body)
            extra = ""
            if code is None:
                if distance <= direct_count:
                    code = 15 + distance
                else:
                    rest = distance - direct_count - 1
                    high = (rest >> postfix) + 4
                    n = high.bit_length() - 2
                    code = 16 + direct_count + ((2 * n - 2 + (high >> n & 1)) << postfix) + rest % (1 << postfix)
                    extra = b(high % (1 << n), n)
            put("D", distance_map[4 * distances.kind + min(length - 2, 3)], code, extra)

        size = len(self.out) - start - 1
        nibbles = max(4, (size.bit_length() + 3) // 4)
        self.bits += ("10" if last else "0") + b(nibbles - 4, 2) + b(size, 4 * nibbles) + ("" if last else "0")
        self.bits += literals.header() + commands.header() + distances.header() + b(postfix, 2) + b(direct, 4)
        self.bits += "".join(b(mode, 2) for mode in modes) + literal_map_bits + distance_map_bits
        codes = {}
        for tree, symbols in used.items():
            bits, codes[tree] = prefix_code(rng, alphabets[tree[0]], symbols)
            self.bits += bits
        self.bits += "".join(part if isinstance(part, str) else codes[part[0]][part[1]] if len(part) == 2 else
                             getattr(part[0], part[1])[part[2]] for part in body)
        self.commands = []

    def random_block(self, last):
        rng, start = self.rng, len(self.out)
        letters = rng.choice([b"ab", b"The end, 12 of A.\n", "Größe е 中".encode(), bytes(range(256))])
        for _ in range(rng.choice([1, 5, 40, 150])):
            text = bytes(rng.choices(letters, k=rng.choice([0, 0, 1, 2, 5, 12, rng.randrange(300)])))
            reach = self.reach(len(text))
            length = rng.choice([2, 3, 4, 5, 8, 11, 18, rng.randint(2, 300)])
            way = rng.random()
            if way < 0.4:
                code = rng.randrange(16)
                if 0 < self.ring_distance(code) <= reach:
                    self.command(text, length, code=code)
            elif way < 0.7 and reach:
                self.command(text, length, rng.randint(1, min(reach, rng.choice([16, 200, 1 << 24]))))
            elif way >= 0.7:
                length = rng.randint(4, 24)
                transform = rng.choice([0, rng.randrange(121)])
                number = rng.randrange(1 << dictionary.bits[length]) + (transform << dictionary.bits[length])
                self.command(text, length, reach + 1 + number)
        if len(self.out) == start or not self.complete or rng.random() < 0.5:
            self.command(bytes(rng.choices(letters, k=rng.randint(1, 9))), rng.randint(2, 99))
        self.end_block(start, last)

    def raw(self, data):
        """Bytes that are not compressed."""
        self.bits += "000" + b(len(data) - 1, 16) + "1"
        self.whole_bytes(data)
        self.out += data

    def metadata(self, data):
        size = len(data) - 1
        n = (size.bit_length() + 7) // 8 if data else 0
        # One byte is stored with its length of 1 less, 0, in one byte.
        n = max(n, 1) if data else 0
        self.bits += "0110" + b(n, 2) + (b(size, 8 * n) if data else "")
        self.whole_bytes(data)

    def whole_bytes(self, data):
        self.bits += "0" * (-len(self.bits) % 8) + "".join(b(byte, 8) for byte in data)

    def finish(self):
        """An empty last block."""
        self.bits += "11"


def random_stream(seed):
    """A stream of a few blocks and what it gives."""
    e = Encoder(seed, random.Random(seed).randint(10, 24))
    for _ in range(e.rng.choice([1, 2, 3])):
        way = e.rng.random()
        if way < 0.15:
            e.raw(e.rng.randbytes(e.rng.randint(1, 99)))
        elif way < 0.3:
            e.metadata(e.rng.randbytes(e.rng.choice([0, 1, 9, 256, 257])))
        else:
            e.random_block(False)
    if e.rng.random() < 0.5:
        e.random_block(True)
    else:
        e.finish()
    return packed(e.bits), bytes(e.out)


def all_transforms():
    """Each transform with a word that starts with a letter of one, two and three bytes, and with any."""
    e = Encoder(1, 10)
    starts = [range(ord("a"), ord("z")), range(0xC0, 0xE0), range(0xE0, 0x100), range(256)]
    e.command(b"x" * 40, 2, 1)
    for transform in range(121):
        for first in starts:
            while True:
                length = e.rng.randint(4, 24)
                number = e.rng.randrange(1 << dictionary.bits[length])
                if word(length, number)[0] in first:
                    break
            e.command(b"", length, e.reach() + 1 + number + (transform << dictionary.bits[length]))
    e.end_block(0, True, [1, 1, 1], [1, 1])
    return packed(e.bits), bytes(e.out)


def all_contexts():
    """A code of its own for each context of a mode, after each byte before a 0 and each byte after one."""
    e = Encoder(3, 16)
    for mode in range(4):
        start = len(e.out)
        e.command(b"".join(bytes([byte, 0]) for byte in range(256)))
        e.end_block(start, mode == 3, [1, 1, 1], [64, 1], modes=[mode])
    return packed(e.bits), bytes(e.out)


def all_lengths(seed):
    """The shortest and the longest of each block count, insert and copy symbol, but those with 24 extra bits."""
    e = Encoder(seed, 22)
    ends = []
    for extras, base in ((COUNT_EXTRAS, 1), (INSERT_EXTRAS, 0), (COPY_EXTRAS, 2)):
        starts = [base + sum(1 << n for n in extras[:i]) for i in range(len(extras))]
        ends.append(sorted({v for i in range(1, len(starts)) for v in (starts[i - 1], starts[i] - 1)} | {starts[-1]}))
    counts, inserts, copies = ends
    e.command(b"x", 2, 1)
    for i in range(max(len(inserts), len(copies))):
        e.command(b"x" * (inserts[i] if i < len(inserts) else 1), copies[i] if i < len(copies) else 2, 1)
    e.command(b"x" * sum(counts))
    # The counts are taken from the end.
    e.end_block(0, True, [2, 1, 1], [1, 1], counts[::-1])
    return packed(e.bits), bytes(e.out)


# --- Broken streams ---

def symbols(width, *some):
    return "10" + b(len(some) - 1, 2) + "".join(b(symbol, width) for symbol in some)


def block(size, body, literal=symbols(8, 120), command=symbols(10, 128 + 8), distance=symbols(6, 0), maps="00",
          types="000" + "000000" + "00"):
    """A last block. If not said otherwise, its commands are each a literal, x, and a copy of 2 bytes."""
    return "0" + "10" + "00" + b(size - 1, 16) + types + maps + literal + command + distance + body


def odd_streams():
    """What is allowed, and close to what is not."""
    yield "nothing", "0" + "11"
    yield "last-metadata", "0" + "10" + "11" + "0" + b(1, 2) + b(0, 8) + b(65, 8)
    # Its command also has a copy, which has no meaning.
    yield "literal", block(1, "")
    yield "map-run", block(1, "", maps=count(2) + "1" + b(5, 4) + symbols(3, 6) + b(0, 6) + "0" + "0",
                           literal=symbols(8, 120) * 2)
    # Three blocks of one literal, each of the next type, of which there are two with a letter each.
    yield "next-type", block(3, "0000", command=symbols(10, 128 + 24), literal=symbols(8, 120) + symbols(8, 121),
                             types=count(2) + symbols(2, 1) + symbols(5, 0) + "00" + "00" + "000000" + "0000",
                             maps=count(2) + "1" + b(5, 4) + symbols(3, 6, 7) + "0" + b(0, 6) + "1" * 64 + "0" + "0")
    yield "last-word", block(8, b(121 * 1024 + 4 - (3 << 15), 15), command=symbols(10, 128 + 10),
                             distance=symbols(6, 45))


def bad_streams():
    """Each with the reason that libbrotlidec has to give. Most would be sound without the check for that."""
    yield "empty", "more", ""
    yield "large-window", -13, "1000100" + "11"
    yield "metadata-reserved", -2, "0" + "0111" + "00" + "0" + "11"
    yield "metadata-length", -3, "0" + "0110" + b(2, 2) + b(5, 16) + "0" + b(0, 48) + "11"
    yield "metadata-padding", -14, "0" + "0110" + b(0, 2) + "1" + "11"
    yield "metadata-too-long", "more", "0" + "0110" + b(1, 2) + b(9, 8) + "0" + b(0, 72)
    yield "block-length", -1, "0" + "0" + b(1, 2) + b(5, 20) + "1" + "0" * 7 + b(0, 48) + "11"
    yield "raw-padding", -14, "0" + "000" + b(0, 16) + "1" + "001" + b(65, 8) + "11"
    yield "raw-too-long", "more", "0" + "000" + b(3, 16) + "1" + "000" + b(65, 24)
    yield "last-padding", -15, "0" + "11" + "00001"
    yield "byte-after-end", "rest", "0" + "11" + "00000" + b(0, 8)

    yield "code-same-symbols", -5, block(1, "0", literal=symbols(8, 120, 120))
    yield "code-symbol-too-large", -4, block(3, "", command=symbols(10, 704))
    yield "code-lengths-none", -6, block(1, "0" * 400, literal=length_code({}))
    yield "code-lengths-too-many", -6, block(1, "0", literal=length_code({1: 1, 2: 2, 3: 1}) + "01111")
    yield "code-lengths-too-few", -6, block(1, "0", literal=length_code({1: 1, 2: 2}) + "01010")
    # The first length has the code 0, and the second one 1.
    yield "code-too-many", -7, block(1, "1", literal=length_code({1: 1, 2: 1}) + "100")
    yield "code-too-few", -7, block(1, "", literal=length_code({0: 1, 1: 1}) + "1" + "0" * 255)
    # 128 zeros, by 17 with the code 1, and 256 times the length 8, by 16 with the code 0.
    tokens = "".join(str(symbol - 16) + extra for symbol, extra in repeats(17, 128) + repeats(16, 256))
    yield "code-repeat-too-long", -7, block(1, "0" * 8, literal=length_code({16: 1, 17: 1}) + tokens)
    yield "map-run-too-long", -8, block(1, "", maps=count(2) + "1" + b(5, 4) + symbols(3, 6) + b(1, 6) + "0" + "0",
                                        literal=symbols(8, 120) * 2)

    # Four literals, a copy from the last distance less 1, which is 3, and then from that less 3.
    yield "distance-0", -16, block(12, "01", command=symbols(10, 128 + 32), distance=symbols(6, 4, 8))
    yield "insert-too-long", -10, block(3, "0", command=symbols(10, 128 + 48))
    yield "copy-too-long", -10, block(5, "", command=symbols(10, 128 + 32 + 2))
    yield "word-of-3", -12, block(4, "", command=symbols(10, 128 + 9))
    yield "word-of-25", -12, block(26, b(3, 3), command=symbols(10, 192 + 12))
    yield "word-too-long", -10, block(3, "", command=symbols(10, 128 + 10))
    yield "word-after-last", -11, block(8, b(121 * 1024 + 5 - (3 << 15), 15), command=symbols(10, 128 + 10),
                                        distance=symbols(6, 45))


def main():
    lines = []

    def add(name, stream, want):
        got = decompress(stream)
        result = f"{len(want)} {zlib.crc32(want):08x}" if isinstance(want, bytes) else "refused"
        if isinstance(want, int):
            # It wants more of a short stream before it says what is wrong.
            assert not isinstance(got, bytes), f"{name}: libbrotlidec takes it"
            got = decompress(stream + bytes(50))
        assert got == want, f"{name}: libbrotlidec says otherwise: {got}"
        lines.append(f"{name} {stream.hex() or '-'} {result}\n")

    for quality in range(12):
        for name, file in (("binary", "tests/vectors/inflate/data.bin"), ("page", "docs/examples/demo.html")):
            window, mode = 10 + (quality * 5 + len(name)) % 15, quality % 3
            stream = subprocess.run(["node", "-e", NODE, ROOT / file, str(quality), str(window), str(mode)],
                                    check=True, capture_output=True).stdout
            add(f"node-{name}-q{quality}-w{window}-m{mode}", stream, (ROOT / file).read_bytes())
    add("made-transforms", *all_transforms())
    add("made-contexts", *all_contexts())
    add("made-lengths", *min(map(all_lengths, range(20)), key=lambda made: len(made[0])))
    small = [made for made in map(random_stream, range(200)) if 100 < len(made[0]) < 1200]
    for i, made in enumerate(small[:30]):
        add(f"made-{i}", *made)
    for name, bits in odd_streams():
        data = decompress(packed(bits))
        assert isinstance(data, bytes), f"{name}: {data}"
        add(f"made-{name}", packed(bits), data)
    for name, reason, bits in bad_streams():
        add(f"bad-{name}", packed(bits), reason)
    (ROOT / "tests/vectors/brotli.txt").write_text("".join(lines))


if __name__ == "__main__":
    main()
