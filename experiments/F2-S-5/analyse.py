#!/usr/bin/env python3
"""Judge the saved cargo output of spike F2/S-5 (P0 part).

Usage: analyse.py OUT_DIR. Started by run.sh, which writes the files this script reads. It
needs Python 3.9 or later and only the standard library. It prints one line per check, each
starting with PASS, FAIL or INCONCLUSIVE, and evidence lines starting with NOTE.
"""

import json
import re
import sys
from pathlib import Path

CRATES_IO = "registry+https://github.com/rust-lang/crates.io-index"

# The crates named by ADR 0044 and ADR 0045: exact version, features declared here.
ALLOWED = {
    "age": ("0.13.0", set()),
    "chacha20poly1305": ("0.11.0", {"alloc", "zeroize"}),
    "ed25519-dalek": ("3.0.0", {"fast", "zeroize"}),
    "getrandom": ("0.4.4", set()),
    "hkdf": ("0.13.0", set()),
    "hmac": ("0.13.0", {"zeroize"}),
    "hpke": ("0.15.3", {"chacha", "getrandom", "x25519"}),
    "libc": ("0.2.192", set()),
    "p256": ("0.14.0", {"ecdsa"}),
    "rusqlite": ("0.44.0", {"bundled-sqlcipher", "serialize"}),
    "sha1": ("0.11.0", {"zeroize"}),
    "sha2": ("0.11.3", {"zeroize"}),
    "subtle": ("2.6.1", set()),
    "x25519-dalek": ("3.0.0", {"precomputed-tables", "zeroize"}),
    "zeroize": ("1.9.2", {"alloc"}),
}

# Named only by the ADR 0045 amendment of 2026-12-22 (Proposed), or "pending confirmation" in its first text.
PENDING = ("hmac", "sha1")

EXECUTABLES = ("kexatd", "kexat-courier", "kexat-bridge", "kexat-parse", "kexat", "kexat-uninstall")

# IMPLEMENTATION_PLAN 3.3, column "Must never link". SQLCipher is libsqlite3-sys here.
MUST_NOT_LINK = {
    "kexatd": "kexat-mcp kexat-import kexat-parsers kexat-courier kexat-bridge argon2",
    "kexat-courier": "kexat-store libsqlite3-sys kexat-crypto kexat-policy kexat-log kexat-backup "
    "kexat-parsers kexat-import kexat-ipc-server kexat-core kexat-bridge",
    "kexat-bridge": "kexat-store libsqlite3-sys kexat-crypto kexat-policy kexat-log kexat-backup "
    "kexat-parsers kexat-import kexat-ipc-server kexat-core kexat-courier",
    "kexat-parse": "kexat-store libsqlite3-sys kexat-crypto kexat-policy kexat-ipc-server kexat-core",
    "kexat": "kexat-store libsqlite3-sys kexat-crypto kexat-policy kexat-log kexat-backup kexat-parsers",
}

# Crates that only an HTTP or TLS client brings. Shared helpers such as once_cell are left out.
CLIENT = re.compile(
    r"rustls(-.+)?|ring|aws-lc-.+|native-tls|openssl(-.+)?|boring(-.+)?|security-framework(-sys)?"
    r"|webpki(-.+)?|hyper(-.+)?|h2|h3|http|httparse|reqwest|ureq(-.+)?|curl(-sys)?|isahc|attohttpc|minreq|quinn(-.+)?"
)
CLIENT_YES = ("rustls", "rustls-pki-types", "rustls-webpki", "ring", "aws-lc-sys", "openssl-sys", "hyper", "ureq")
CLIENT_NO = ("rustc_version", "subtle", "once_cell", "bitflags", "libsqlite3-sys", "stringprep")


def show(status, check, text):
    print(f"{status:<13}{check:<4}{text}")


def read_tree(path):
    """Return the {(name, version)} set of a `cargo tree --prefix none` listing."""
    found = set()
    for line in path.read_text(encoding="utf-8").splitlines():
        parts = line.split()
        if len(parts) >= 2 and parts[1].startswith("v"):
            found.add((parts[0], parts[1][1:]))
    return found


def names(packages):
    return ", ".join(f"{name} {version}" for name, version in sorted(packages)) or "none"


def check_direct(members, third):
    """Clause (a), and the exact pins of clause (c)."""
    declared = {}
    wrong = []
    for package in members:
        for dep in package["dependencies"]:
            if dep.get("path"):
                continue
            declared.setdefault(dep["name"], []).append(package["name"])
            want = ALLOWED.get(dep["name"])
            if want is None:
                wrong.append(f"{package['name']} declares {dep['name']}, which is not on the list")
                continue
            got = (dep["req"], set(dep["features"]), dep["uses_default_features"])
            if got != (f"={want[0]}", want[1], False) or dep["source"] != CRATES_IO:
                wrong.append(f"{package['name']} declares {dep['name']} as {got} from {dep['source']}")
    wrong += [f"{name} is on the list and not declared" for name in sorted(set(ALLOWED) - set(declared))]
    for name in sorted(declared):
        show("NOTE", "a1", f"{name} declared by {', '.join(sorted(declared[name]))}")
    show("FAIL" if wrong else "PASS", "a1", "; ".join(wrong) or "direct crates, pins and features equal the list")
    show("INCONCLUSIVE", "a4", f"admission still Proposed when this was written: {', '.join(PENDING)} (ADR 0045 amendment of 2026-12-22)")

    direct = {(name, version) for name, (version, _) in ALLOWED.items()}
    resolved = {(p["name"], p["version"]) for p in third}
    missing = direct - resolved
    show("FAIL" if missing else "PASS", "a2", f"listed pins missing from the resolved set: {names(missing)}")
    show("NOTE", "a3", f"crates that no record names: {names(resolved - direct)}")
    if resolved - direct:
        show("INCONCLUSIVE", "a3", "maintainers decide whether ADR 0044 admits these with their parent crate")
    else:
        show("PASS", "a3", "no transitive crate")


def check_clients(resolved, trees):
    """Clause (b), and the "Must never link" lists of plan 3.3."""
    control = all(CLIENT.fullmatch(n) for n in CLIENT_YES) and not any(CLIENT.fullmatch(n) for n in CLIENT_NO)
    sees_graph = any(name == "libsqlite3-sys" for name, _ in trees["kexatd"])
    clients = {exe: {p for p in tree if CLIENT.fullmatch(p[0])} for exe, tree in trees.items()}
    anywhere = {p for p in resolved if CLIENT.fullmatch(p[0])}
    outside = {exe: found for exe, found in clients.items() if found and exe != "kexat-courier"}
    for exe, found in clients.items():
        show("NOTE", "b1", f"{exe}: client crates {names(found)}")
    if outside:
        show("FAIL", "b1", f"a client crate resolves outside the courier: {', '.join(sorted(outside))}")
    elif not (control and sees_graph):
        show("INCONCLUSIVE", "b1", "a positive control failed, so an empty result means nothing")
    elif not anywhere:
        show("INCONCLUSIVE", "b1", "no client crate is declared: the choice waits on ADR 0057 (Proposed)")
    elif clients["kexat-courier"] == anywhere:
        show("PASS", "b1", "every client crate resolves into the courier only")
    else:
        show("INCONCLUSIVE", "b1", f"client crates in the lock file but in no executable: {names(anywhere)}")

    broken = []
    for exe, banned in MUST_NOT_LINK.items():
        hit = {name for name, _ in trees[exe]} & set(banned.split())
        broken += [f"{exe} resolves {name}" for name in sorted(hit)]
    extra = {name for name, _ in trees["kexat-uninstall"]} - {"kexat-uninstall", "kexat-types"}
    broken += [f"kexat-uninstall resolves {name}" for name in sorted(extra)]
    for exe in EXECUTABLES[1:]:
        for name, version in trees[exe]:
            if name == "sha1":
                broken.append(f"{exe} resolves sha1 {version}, admitted for the core only (ADR 0045)")
    if broken:
        show("FAIL", "b2", "; ".join(broken))
    elif not sees_graph:
        show("INCONCLUSIVE", "b2", "the kexatd tree does not show libsqlite3-sys, so the trees are not trusted")
    else:
        show("PASS", "b2", "no executable resolves a crate on its must-never-link list (plan 3.3)")


def check_pins(third, lock_text):
    """The part of clause (c) that a program can see."""
    blocks = [b for b in lock_text.split("[[package]]")[1:] if "\nsource = " in b]
    bad = [b.split('"')[1] for b in blocks if CRATES_IO not in b or not re.search(r'\nchecksum = "[0-9a-f]{64}"', b)]
    same = len(blocks) == len(third) > 0
    status = "FAIL" if bad else "PASS" if same else "INCONCLUSIVE"
    show(status, "c1", f"{len(blocks)} locked crates, {len(third)} in the graph; without a crates.io checksum: {', '.join(bad) or 'none'}")
    for package in sorted(third, key=lambda p: p["name"]):
        show("NOTE", "c2", f"{package['name']} {package['version']} licence {package['license'] or 'NOT DECLARED'}")
    show("INCONCLUSIVE", "c2", "reason, second reviewer and licence check are signed by people")


def check_vet(path, third):
    """The cargo-vet half of clause (d). An exemption is never a pass."""
    try:
        report = json.loads(path.read_text(encoding="utf-8"))
        conclusion = report["conclusion"]
    except (OSError, ValueError, KeyError, TypeError):
        show("INCONCLUSIVE", "d6", "cargo vet gave no readable report: see vet.err")
        return
    if conclusion != "success":
        failures = {(f["name"], f["version"]) for f in report.get("failures", []) if isinstance(f, dict)}
        show("NOTE", "d6", f"unaudited: {names(failures)}")
        show("FAIL", "d6", f"cargo vet: {conclusion}, {len(failures)} of {len(third)} crates unaudited")
        return
    groups = [report[key] for key in ("vetted_fully", "vetted_partially", "vetted_with_exemptions")]
    exempt = {(p["name"], p["version"]) for p in groups[2]}
    if sum(map(len, groups)) != len(third) or not third:
        show("INCONCLUSIVE", "d6", "cargo vet did not cover the same number of crates as the graph")
    elif exempt or groups[1]:
        partial = {(p["name"], p["version"]) for p in groups[1]}
        show("INCONCLUSIVE", "d6", f"rests on exemptions: {names(exempt)}; partly: {names(partial)}")
    else:
        show("PASS", "d6", f"cargo vet: all {len(third)} crates audited, no exemption")


def list_build_code(third, on_mac):
    """Clause (e): find every crate that runs code at build time. The audit is done by people."""
    scripts, macros = set(), set()
    for package in sorted(third, key=lambda p: (p["name"], p["version"])):
        key = (package["name"], package["version"])
        where = "macOS arm64 tree" if key in on_mac else "other platforms only"
        for target in package["targets"]:
            if "custom-build" in target["kind"]:
                scripts.add(key)
                show("NOTE", "e1", f"build script {key[0]} {key[1]} ({where}): {target['src_path']}")
            if "proc-macro" in target["kind"]:
                macros.add(key)
                show("NOTE", "e1", f"proc macro {key[0]} {key[1]} ({where}): {target['src_path']}")
    seen = "libsqlite3-sys" in {n for n, _ in scripts} and "i18n-embed-fl" in {n for n, _ in macros}
    text = "listed above; the audit of each is done by people" if seen else "a positive control was not found: the list is not trusted"
    show("INCONCLUSIVE", "e1", text)
    return scripts, macros


def count(third, trees, on_mac, scripts, macros):
    """Clause (g). The plan and the ADRs name no limit, so none is applied."""
    show("NOTE", "g1", f"third-party crates, all platforms: {len(third)}; build scripts {len(scripts)}, proc macros {len(macros)}")
    show("NOTE", "g1", f"third-party crates, macOS arm64: {len(on_mac)}; build scripts {len(scripts & on_mac)}, proc macros {len(macros & on_mac)}")
    resolved = {(p["name"], p["version"]) for p in third}
    for exe in EXECUTABLES:
        show("NOTE", "g1", f"third-party crates, macOS arm64, {exe}: {len(trees[exe] & resolved)}")
    sane = on_mac and on_mac <= resolved and len(trees["kexatd"] & resolved) >= len(ALLOWED)
    show("PASS" if sane else "INCONCLUSIVE", "g1", "counts recorded" if sane else "the counts do not fit together")


def linux_note(tree, third):
    """Plan 3.2, "Linux note": evidence only, not a pass criterion of the row."""
    info = {(p["name"], p["version"]): p for p in third}
    for key in sorted(tree & set(info)):
        package = info[key]
        marks = [f"links {package['links']}"] if package["links"] else []
        marks += ["build script" for t in package["targets"] if "custom-build" in t["kind"]]
        if marks:
            show("NOTE", "x1", f"kexat-crypto on Linux: {key[0]} {key[1]} has {', '.join(marks)}")
    show("NOTE", "x1", f"kexat-crypto on Linux resolves: {names(tree & set(info))}")


def main():
    out = Path(sys.argv[1])
    metadata = json.loads((out / "metadata.json").read_text(encoding="utf-8"))
    member_ids = set(metadata["workspace_members"])
    members = [p for p in metadata["packages"] if p["id"] in member_ids]
    third = [p for p in metadata["packages"] if p["id"] not in member_ids]
    resolved = {(p["name"], p["version"]) for p in third}
    trees = {exe: read_tree(out / f"tree-{exe}.txt") for exe in EXECUTABLES}
    for exe, tree in trees.items():
        if exe not in {name for name, _ in tree}:
            raise SystemExit(f"tree-{exe}.txt does not hold {exe}")
    on_mac = read_tree(out / "tree-workspace.txt") - {(p["name"], p["version"]) for p in members}

    check_direct(members, third)
    check_clients(resolved, trees)
    check_pins(third, (out / "Cargo.lock").read_text(encoding="utf-8"))
    check_vet(out / "vet.json", third)
    scripts, macros = list_build_code(third, on_mac)
    count(third, trees, on_mac, scripts, macros)
    linux_note(read_tree(out / "tree-kexat-crypto-linux.txt"), third)


if __name__ == "__main__":
    main()
