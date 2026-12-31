"""Trial only: changes a published package file in one way that Cargo never writes. Usage: damage.py FILE KIND"""

import gzip
import sys

path, kind = sys.argv[1:]
packed = open(path, "rb").read()
data = gzip.decompress(packed)
BLOCK = 512


def size_of(header):
    return int(header[124:136].strip(b"\0 "), 8)


def entry(name, mark, content=b"", size=None, link=b""):
    """Return an entry of a tar file, its header and its padded content."""
    header = bytearray(BLOCK)
    header[0:len(name)] = name
    header[100:108] = b"0000644\0"
    header[108:116] = header[116:124] = b"0000000\0"
    header[124:136] = b"%011o\0" % (len(content) if size is None else size)
    header[136:148] = b"%011o\0" % 0
    header[148:156] = b" " * 8
    header[156:157] = mark
    header[157:157 + len(link)] = link
    header[257:265] = b"ustar\x0000"
    header[148:156] = b"%06o\0 " % sum(header)
    return bytes(header) + content + b"\0" * (-len(content) % BLOCK)


# The first entry of the file, and the end of the last one.
first = data[:BLOCK + -(-size_of(data) // BLOCK) * BLOCK]
at = 0
while data[at:at + BLOCK].strip(b"\0"):
    at += BLOCK + -(-size_of(data[at:at + BLOCK]) // BLOCK) * BLOCK
folder = first[:100].split(b"/")[0]
pax = b"13 comment=a\n"
assert len(pax) == 13

added = {
    "folder with data": entry(folder + b"/more/", b"5", b"made-up"),
    "symbolic link": entry(folder + b"/more", b"2", link=b"Cargo.toml"),
    "hard link": entry(folder + b"/more", b"1", link=folder + b"/Cargo.toml"),
    "sparse file": entry(folder + b"/more", b"S", b"made-up"),
    "extended header": entry(folder + b"/more", b"x", pax),
    "global header": entry(folder + b"/more", b"g", pax),
    "two entries with one name": first,
    "name with a slash at its end": entry(folder + b"/more.rs/", b"0", b"made-up"),
    "name with two slashes": entry(folder + b"//more.rs", b"0", b"made-up"),
    "name with a dot in front": entry(b"./" + folder + b"/more.rs", b"0", b"made-up"),
}
if kind in added:
    # A header stands before the entry that it belongs to.
    place = 0 if kind.endswith("header") else at
    result = gzip.compress(data[:place] + added[kind] + data[place:])
elif kind == "checksum with a plus sign":
    assert data[148:149] == b"0"
    result = gzip.compress(data[:148] + b"+" + data[149:])
elif kind == "plain data after the end mark":
    result = gzip.compress(data[:at] + b"\0" * 2 * BLOCK + b"made-up".ljust(BLOCK, b"\0"))
elif kind == "packed data after the end":
    result = packed + gzip.compress(b"made-up")
elif kind == "bytes after the end":
    result = packed + b"made-up"
elif kind == "one byte short":
    result = packed[:-1]
else:
    sys.exit(f"no such kind: {kind}")
open(path, "wb").write(result)
