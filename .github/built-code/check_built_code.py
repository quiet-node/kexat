"""Check the machine code that rustc writes for two conditions of ADR 0045: how deep a computation on secrets uses the stack, and that no such computation divides.

Usage: check_built_code.py STACK_FILE ASSEMBLY_FILE ...

The assembly files are what `rustc --emit=asm` writes for the Mac (aarch64-apple-darwin), for `kexat-crypto` and each package that it is built with. STACK_FILE is the source file that holds the constant WIPED_BYTES.

The depth is read from the instructions, not from a run, so it holds for every path through the code: the depth of a function is its own part of the stack plus the deepest function that it calls. What the check cannot follow, it refuses. Whether a branch or an address depends on a secret stays with a reader: the check prints each function that is reached, and marks each conditional branch and each address made from two registers.
"""

import re
import sys

# The function of `kexat-crypto` in which each computation on secrets runs, in the names of the compiler.
ROOT = "kexat_crypto5stack3run"
LABEL = re.compile(r'^"?([^\s":]+)"?:')
LOCAL = re.compile(r"^(?:L|l_|ltmp)")
LINE = re.compile(r"^\s+([a-z][a-z0-9.]*)(?:\s+(.*?))?\s*(?:;.*)?$")
RAW = re.compile(r"^\s+\.inst\b")
SMALLER = re.compile(r"^sp, sp, #(0x[0-9a-f]+|\d+)(, lsl #12)?")
PUSHED = re.compile(r"\[sp, #-(0x[0-9a-f]+|\d+)\]!")
SP_WRITTEN = re.compile(r"^sp, ")
# Functions of the system that the compiler calls by itself. They call nothing else; their part of the stack is assumed, not measured.
SYSTEM = {"memcpy", "memmove", "memset", "bzero", "memcmp"}
SYSTEM_DEPTH = 1024
# Calls that never come back: the program ends in them (ADR 0055), so no wipe follows.
ENDS = re.compile(r"4core.*(?:9panicking|_fail(?:ed)?(?:17h[0-9a-f]{16}E)?$)")
DIVISION = re.compile(r"^(?:[us]div)$")
DIVISION_HELPER = re.compile(r"^_{2,3}(?:u|s)?(?:div|mod|divmod)[sdt]i[34]$|specialized_div_rem")
CONDITIONAL = re.compile(r"^(?:b\.[a-z]+|cbn?z|tbn?z|br)$")
TWO_REGISTERS = re.compile(r"\[[a-z0-9]+, [wx]\d+")


class Refused(Exception):
    """The program breaks a condition, or the check cannot follow it."""


def functions(files):
    """Return the instructions of each function, by its name. Each file is a list of lines."""
    found = {}
    for lines in files:
        here, body = {}, None
        for line in lines:
            if label := LABEL.match(line):
                if not LOCAL.match(label[1]):
                    body = here.setdefault(label[1], [])
            elif body is not None and RAW.match(line):
                body.append(("raw", line.strip()))
            elif body is not None and (instruction := LINE.match(line)):
                body.append((instruction[1], instruction[2] or ""))
        for name, body in here.items():
            if body and found.setdefault(name, body) != body:
                found[name] = [("raw", "two functions with this name")]
    return found


def own_part(name, body):
    """Return how many bytes of the stack a function takes for itself."""
    taken = 0
    for word, rest in body:
        if word == "raw":
            raise Refused(f"{name}: {rest}")
        if word == "cmp" and SP_WRITTEN.match(rest):
            raise Refused(f"{name}: it takes its part of the stack in a loop")
        if word == "sub" and (size := SMALLER.match(rest)):
            taken += int(size[1], 0) * (4096 if size[2] else 1)
        elif pushed := PUSHED.search(rest):
            taken += int(pushed[1], 0)
        elif SP_WRITTEN.match(rest) and word not in ("add", "mov"):
            raise Refused(f"{name}: the size of its part of the stack is not a number: {word} {rest}")
    return taken


def calls(name, body):
    """Yield the name of each function that a function calls or ends in."""
    for word, rest in body:
        if word in ("blr", "br"):
            raise Refused(f"{name}: it calls or jumps to an address that is known only at run time")
        if word not in ("bl", "b"):
            continue
        called = rest.strip('"')
        if word == "b" and LOCAL.match(called):
            continue
        if called != name or word == "bl":
            yield called


def reached(program, name, known, path=()):
    """Return the depth of a function and the calls that reach it. `known` keeps each answer."""
    if name in known:
        return known[name]
    if name.lstrip("_") in SYSTEM:
        return SYSTEM_DEPTH, (name,)
    if ENDS.search(name):
        return 0, (name,)
    if name in path:
        raise Refused(f"{name}: it calls itself")
    if name not in program or "OUTLINED_FUNCTION" in name:
        raise Refused(f"{name}: its part of the stack is not known")
    deepest = max((reached(program, called, known, (*path, name)) for called in set(calls(name, program[name]))), default=(0, ()))
    known[name] = own_part(name, program[name]) + deepest[0], (name, *deepest[1])
    return known[name]


def all_called(program, name):
    """Return every function that a function can reach, itself included."""
    seen, left = set(), [name]
    while left:
        current = left.pop()
        if current not in seen and current in program and not ENDS.search(current):
            seen.add(current)
            left += calls(current, program[current])
    return seen


def check(files, wiped):
    """Return the report on a program and the reasons to refuse it."""
    program = functions(files)
    roots = sorted(name for name in program if ROOT in name)
    refused = [] if roots else [f"no function {ROOT}"]
    report, known, seen = [], {}, set()
    for root in roots:
        try:
            depth, path = reached(program, root, known)
            report.append(f"{depth} of {wiped} bytes: {' > '.join(path)}")
            if depth >= wiped:
                refused.append(f"{root}: it uses {depth} bytes of the stack, and only {wiped} are wiped")
            seen |= all_called(program, root)
        except Refused as error:
            refused.append(str(error))
    for name in sorted(seen):
        report.append(f"\n{name}:")
        for word, rest in program[name]:
            if DIVISION.match(word) or DIVISION_HELPER.search(rest):
                refused.append(f"{name}: a division: {word} {rest}")
            mark = "READ" if CONDITIONAL.match(word) or TWO_REGISTERS.search(rest) else ""
            report.append(f"{mark}\t{word}\t{rest}")
    return report, refused


def main():
    with open(sys.argv[1], encoding="utf-8") as source:
        wiped = re.findall(r"^const WIPED_BYTES: usize = (\d+) \* 1024;$", source.read(), re.M)
    if len(wiped) != 1:
        sys.exit(f"::error::{sys.argv[1]}: no single constant WIPED_BYTES")
    files = []
    for path in sys.argv[2:]:
        with open(path, encoding="utf-8") as assembly:
            files.append(assembly.read().splitlines())
    report, refused = check(files, int(wiped[0]) * 1024)
    print("\n".join(report))
    for reason in refused:
        print(f"::error::{reason}")
    sys.exit(1 if refused else 0)


if __name__ == "__main__":
    main()
