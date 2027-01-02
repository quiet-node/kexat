"""Not for merge. Read the depth of the stack from the machine code of a linked program for the Mac (#744).

Usage: otool -tvV PROGRAM | stack_depth.py
   or: stack_depth.py ASSEMBLY_FILE ...   (what `rustc --emit=asm` writes, for a library on any machine)

The depth of a function is its own part of the stack plus the deepest function that it calls, over every call in the code, whether a run takes it or not. What cannot be followed is printed as HOLE.
"""

import re
import sys

ROOT = re.compile(r"5stack3run|^_probe_")
LINE = re.compile(r"^([0-9a-f]{8,16})\s+([a-z][a-z0-9.]*)\s*(.*)$")
NAME = re.compile(r"^(\S.*):$")
# Calls that never come back: the program ends in them (`panic = "abort"`).
ENDS = re.compile(r"4core.*(?:9panicking|_fail(?:ed)?(?:\.\S+)?$)|handle_alloc_error|raw_vec12handle_error|_rust_alloc_error")
SYSTEM_DEPTH = 1024
NUMBER = r"#(-?0x[0-9a-f]+|-?\d+)"


class Function:
    def __init__(self, name, start):
        self.name, self.start, self.body = name, start, []


def read(lines):
    found, name = [], None
    for line in lines:
        if match := LINE.match(line):
            address = int(match[1], 16)
            if name is not None:
                found.append(Function(name, address))
                name = None
            if found:
                text, _, comment = match[3].partition(";")
                found[-1].body.append((address, match[2], text.strip(), comment.strip()))
        elif match := NAME.match(line.rstrip()):
            name = match[1]
    return found


def read_assembly(files):
    """Read what rustc writes. Its functions get addresses that are made up."""
    found, address = [], 1 << 32
    for path in files:
        with open(path, encoding="utf-8") as text:
            lines = text.read().splitlines()
        here, start = {}, len(found)
        for line in lines:
            if label := re.match(r'^"?([^\s":]+)"?:', line):
                if re.match(r"^(?:L|l_|ltmp)", label[1]):
                    here[label[1]] = address
                else:
                    found.append(Function(label[1], address))
            elif (match := re.match(r"^\s+([a-z][a-z0-9.]*)(?:\s+(.*))?$", line)) and len(found) > start:
                rest = (match[2] or "").partition(";")[0].strip().strip('"')
                found[-1].body.append((address, match[1], rest, ""))
                address += 4
            elif re.match(r"^\s+\.inst\b", line):
                found[-1].body.append((address, "raw", line.strip(), ""))
                address += 4
        for f in found[start:]:
            f.body = [(at, word, hex(here[rest]) if word in ("b", "bl") and rest in here else rest, comment) for at, word, rest, comment in f.body]
    return [f for f in found if f.body]


def number(text, shift):
    return int(text, 0) << (12 if shift else 0)


def own_part(body, holes):
    """Return the bytes that a function takes, and whether it aligns its part."""
    taken, below, last, aligned = 0, {}, 0, 0
    for _, word, rest, _ in body:
        if word == "sub" and (m := re.match(rf"^sp, sp, {NUMBER}(, lsl #12|, lsl #0xc)?$", rest)):
            last = number(m[1], m[2])
            taken += last
        elif word == "sub" and (m := re.match(rf"^(x\d+), (sp|x\d+), {NUMBER}(, lsl #12|, lsl #0xc)?$", rest)):
            if m[2] == "sp":
                below[m[1]] = number(m[3], m[4])
            elif m[2] in below:
                below[m[1]] = below[m[2]] + number(m[3], m[4])
        elif word == "and" and (m := re.match(rf"^(sp|x\d+), (x\d+), #(0x[0-9a-f]+)$", rest)) and m[2] in below:
            align = (1 << 64) - int(m[3], 16)
            if align & (align - 1) or align < 16 or align > 4096:
                if m[1] == "sp":
                    holes.append(f"and {rest}")
                continue
            aligned = align
            if m[1] == "sp":
                taken += below.pop(m[2]) + align - 16
            else:
                below[m[1]] = below[m[2]] + align - 16
        elif word == "cmp" and (m := re.match(r"^sp, (x\d+)$", rest)) and m[1] in below:
            taken += below.pop(m[1]) - last  # A loop that touches each page on the way to this address.
            below[m[1]] = 0
        elif word == "mov" and (m := re.match(r"^sp, (x\d+)$", rest)) and m[1] in below:
            taken += below.pop(m[1])
        elif m := re.search(rf"\[sp, {NUMBER}\]!", rest):
            taken -= int(m[1], 0)
        elif re.match(r"^sp, ", rest) and not (word in ("add", "mov", "sub") and re.match(r"^sp, (sp|x29)\b", rest)):
            holes.append(f"{word} {rest}")
    return taken, aligned


class Program:
    def __init__(self, functions):
        self.functions = functions
        self.by_start = {f.start: f for f in functions}
        self.by_name = {}
        for f in functions:
            self.by_name.setdefault(f.name, []).append(f)
        self.known, self.holes, self.system, self.ends, self.own = {}, {}, {}, {}, {}

    def calls(self, f):
        """Yield ("code", function), ("system", name) or ("end", name)."""
        end = f.body[-1][0] + 4
        for at, (_, word, rest, comment) in enumerate(f.body):
            if word == "raw":
                self.holes.setdefault(f.name, []).append(rest)
            elif word.startswith("blr") or word.startswith("bra"):
                self.holes.setdefault(f.name, []).append(f"{word} {rest}")
            elif word == "br":
                near = [w for _, w, _, _ in f.body[max(0, at - 8):at]]
                table = any(w in ("ldrb", "ldrh", "ldrsw", "ldrsh", "ldrsb") for w in near) and "adr" in near
                self.holes.setdefault(f.name, []).append("a jump table inside the function" if table else f"br {rest}")
            elif word in ("bl", "b"):
                if "symbol stub for:" in comment:
                    yield "system", comment.split("symbol stub for:")[1].strip()
                elif rest.startswith("0x"):
                    target = int(rest, 16)
                    if word == "b" and f.start <= target < end:
                        continue
                    if target in self.by_start:
                        yield self.kind(self.by_start[target])
                    else:
                        self.holes.setdefault(f.name, []).append(f"{word} {rest}")
                elif rest in self.by_name:
                    for called in self.by_name[rest]:
                        if called is not f or word == "bl":
                            yield self.kind(called)
                elif rest.lstrip("_") in ("memcpy", "memmove", "memset", "bzero", "memcmp"):
                    yield "system", rest
                elif ENDS.search(rest):
                    yield "end", rest
                else:
                    self.holes.setdefault(f.name, []).append(f"{word} {rest}")

    @staticmethod
    def kind(f):
        return ("end", f.name) if ENDS.search(f.name) else ("code", f)

    def depth(self, f, path=()):
        """Return the depth, the path, and every function that is reached."""
        if f.start in self.known:
            return self.known[f.start]
        if f.start in path:
            self.holes.setdefault(f.name, []).append("it calls itself")
            return 0, (), frozenset()
        mine = []
        taken, aligned = own_part(f.body, mine)
        if mine:
            self.holes.setdefault(f.name, []).extend(mine)
        self.own[f.name] = (taken, aligned)
        best, seen = (0, ()), {("code", f.name)}
        for kind, called in list(self.calls(f)):
            if kind == "code":
                depth, way, below = self.depth(called, (*path, f.start))
                seen |= below
            else:
                depth, way = (SYSTEM_DEPTH if kind == "system" else 0), (f"{called} [{kind}]",)
                seen.add((kind, called))
            best = max(best, (depth, way))
        self.known[f.start] = taken + best[0], (f"{f.name} {taken}", *best[1]), frozenset(seen)
        return self.known[f.start]


def main():
    sys.setrecursionlimit(10000)
    program = Program(read_assembly(sys.argv[1:]) if sys.argv[1:] else read(sys.stdin))
    print(f"{len(program.functions)} functions")
    for root in [f for f in program.functions if ROOT.search(f.name)]:
        depth, path, seen = program.depth(root)
        print(f"\n== {depth} bytes: {root.name}")
        for step in path:
            print(f"   {step}")
        for name in sorted(name for kind, name in seen if kind == "code"):
            taken, aligned = program.own[name]
            print(f"   reached {taken:6}{f' (aligned to {aligned})' if aligned else ''} {name}")
            for hole in sorted(set(program.holes.get(name, []))):
                print(f"   HOLE in {name}: {hole}")
        print("   system:", ", ".join(sorted(name for kind, name in seen if kind == "system")))
        print("   ends:", ", ".join(sorted(name for kind, name in seen if kind == "end")))


if __name__ == "__main__":
    main()
