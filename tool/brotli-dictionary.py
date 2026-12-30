#!/usr/bin/env python3
"""tool/brotli-dictionary.py: writes crates/brotli/src/dictionary.rs, the large fixed tables of RFC 7932.

They come out of the installed libbrotlicommon.so.1 (1.2.0; MIT, see NOTICE), not out of its source. The tables are the
same in every version, as the format fixes them.
"""
import ctypes
import pathlib

OUT = pathlib.Path(__file__).resolve().parent.parent / "crates/brotli/src/dictionary.rs"
WIDTH = 120


class Dictionary(ctypes.Structure):
    _fields_ = [("bits", ctypes.c_uint8 * 32), ("offsets", ctypes.c_uint32 * 32), ("size", ctypes.c_size_t),
                ("data", ctypes.POINTER(ctypes.c_uint8))]


class Transforms(ctypes.Structure):
    _fields_ = [("affixes_size", ctypes.c_uint16), ("affixes", ctypes.POINTER(ctypes.c_uint8)),
                ("affix_starts", ctypes.POINTER(ctypes.c_uint16)), ("count", ctypes.c_uint32),
                ("triplets", ctypes.POINTER(ctypes.c_uint8))]


def escaped(byte):
    named = {9: "\\t", 10: "\\n", 13: "\\r", 34: '\\"', 92: "\\\\"}
    return named.get(byte) or (chr(byte) if 32 <= byte < 127 else f"\\x{byte:02X}")


def rows(data):
    """The bytes as the lines of one byte string. A `\\` at the end of a line skips the white space after it."""
    line = '    b"'
    for byte in data:
        text = escaped(byte)
        if len(line) + len(text) >= WIDTH:
            yield line + "\\"
            line = "     "
            text = "\\x20" if byte == 32 else text
        line += text
    yield line + '",'


def main():
    common = ctypes.CDLL("libbrotlicommon.so.1")
    common.BrotliGetDictionary.restype = ctypes.POINTER(Dictionary)
    common.BrotliGetTransforms.restype = ctypes.POINTER(Transforms)
    dictionary, transforms = common.BrotliGetDictionary().contents, common.BrotliGetTransforms().contents
    contexts = (ctypes.c_uint8 * 2048).in_dll(common, "_kBrotliContextLookupTable")

    out = ["// The dictionary of RFC 7932, appendix A, its transforms (appendix B) and a context table (7.1), out of "
           "libbrotlicommon", "// by tool/brotli-dictionary.py. MIT, Copyright (c) 2009, 2010, 2013-2015 by the "
           "Brotli Authors (see NOTICE).", ""]

    out += ["/// The words of 4 to 24 bytes, one string for each length.", "pub(crate) const WORDS: [&[u8]; 21] = ["]
    for length in range(4, 25):
        start = dictionary.offsets[length]
        out += rows(dictionary.data[start:start + (length << dictionary.bits[length])])
    out += ["];", ""]

    def affix(number):
        start = transforms.affix_starts[number]
        size = transforms.affixes[start]
        return 'b"' + "".join(map(escaped, transforms.affixes[start + 1:start + 1 + size])) + '"'

    out += ["/// What is before the word, what happens to it, and what is after it. 0: nothing, 1 to 9: that many "
            "bytes less at its","/// end, 10: its first letter in upper case, 11: all letters, 12 to 20: 1 to 9 bytes "
            "less at its start.",
            f"pub(crate) const TRANSFORMS: [(&[u8], u8, &[u8]); {transforms.count}] = ["]
    for i in range(transforms.count):
        before, change, after = transforms.triplets[3 * i:3 * i + 3]
        out.append(f"    ({affix(before)}, {change}, {affix(after)}),")
    out += ["];", ""]

    out += ["/// The upper four bits of the context of the UTF-8 mode, by the last byte if it is ASCII.",
            "pub(crate) const ASCII_CONTEXTS: [u8; 128] = ["]
    for i in range(0, 128, 16):
        out.append("    " + " ".join(f"{c}," for c in contexts[1024 + i:1024 + i + 16]))
    out += ["];"]
    OUT.write_text("\n".join(out) + "\n")


if __name__ == "__main__":
    main()
