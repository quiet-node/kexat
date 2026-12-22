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

# The crates admitted by ADR 0044 and ADR 0045: exact version, features declared here.
ALLOWED = {
    "age": ("0.13.0", set()),
    "chacha20poly1305": ("0.11.0", {"alloc", "zeroize"}),
    "ed25519-dalek": ("3.0.0", {"fast", "zeroize"}),
    "getrandom": ("0.4.4", set()),
    "hkdf": ("0.13.0", set()),
    "hpke": ("0.15.3", {"chacha", "getrandom", "x25519"}),
    "libc": ("0.2.192", set()),
    "p256": ("0.14.0", {"ecdsa"}),
    "rusqlite": ("0.44.0", {"bundled-sqlcipher", "serialize"}),
    "sha2": ("0.11.3", {"zeroize"}),
    "subtle": ("2.6.1", set()),
    "x25519-dalek": ("3.0.0", {"precomputed-tables", "zeroize"}),
    "zeroize": ("1.9.2", {"alloc"}),
}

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

    direct = {(name, version) for name, (version, _) in ALLOWED.items()}
    resolved = {(p["name"], p["version"]) for p in third}
    missing = direct - resolved
    show("FAIL" if missing else "PASS", "a2", f"listed pins missing from the resolved set: {names(missing)}")
    show("NOTE", "a3", f"resolved crates that are not on the list: {names(resolved - direct)}")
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


def list_build_code(third, nodes, on_mac):
    """Clause (e): find every crate that runs code at build time. The audit is done by people."""
    label = {p["id"]: (p["name"], p["version"]) for p in third}
    kinds = {p["id"]: {kind for target in p["targets"] for kind in target["kind"]} for p in third}
    scripts = {i for i in kinds if "custom-build" in kinds[i]}
    macros = {i for i in kinds if "proc-macro" in kinds[i]}

    # Start at every proc macro and every build dependency, then follow normal and build dependencies.
    uses = {node["id"]: [(dep["pkg"], {k["kind"] for k in dep["dep_kinds"]}) for dep in node["deps"]] for node in nodes}
    queue = list(macros) + [pkg for deps in uses.values() for pkg, how in deps if "build" in how]
    reached = set()
    while queue:
        crate = queue.pop()
        if crate not in reached:
            reached.add(crate)
            queue += [pkg for pkg, how in uses[crate] if how & {None, "build"}]

    sources = {p["id"]: p["manifest_path"] for p in third}
    for what, found in (("build script", scripts), ("proc macro", macros), ("used at build time", reached - macros)):
        for crate in sorted(found & set(label), key=label.get):
            where = "macOS arm64 tree" if label[crate] in on_mac else "other platforms only"
            show("NOTE", "e1", f"{what}: {label[crate][0]} {label[crate][1]} ({where}): {sources[crate]}")
    groups = [{label[i] for i in found if i in label} for found in (scripts, macros, reached - macros)]
    controls = ("libsqlite3-sys", "i18n-embed-fl", "cc")
    seen = all(name in {n for n, _ in group} for name, group in zip(controls, groups))
    text = "listed above; the audit of each is done by people" if seen else "a positive control was not found: the list is not trusted"
    show("INCONCLUSIVE", "e1", text)
    return groups


def count(third, trees, on_mac, build_code):
    """Clause (g). The plan and the ADRs name no limit, so none is applied."""
    resolved = {(p["name"], p["version"]) for p in third}
    for where, crates in (("all platforms", resolved), ("macOS arm64", on_mac)):
        scripts, macros, helpers = (len(group & crates) for group in build_code)
        show("NOTE", "g1", f"third-party crates, {where}: {len(crates)}; build scripts {scripts}, proc macros {macros}, used at build time {helpers}")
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
    build_code = list_build_code(third, metadata["resolve"]["nodes"], on_mac)
    count(third, trees, on_mac, build_code)
    linux_note(read_tree(out / "tree-kexat-crypto-linux.txt"), third)


if __name__ == "__main__":
    main()
