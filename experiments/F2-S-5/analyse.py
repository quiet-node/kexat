#!/usr/bin/env python3
"""Judge the saved cargo output of spike F2/S-5 (P0 part).

Usage: analyse.py OUT_DIR. Started by run.sh, which writes the files this script reads. It
needs Python 3.9 or later and only the standard library. It prints one line per check, each
starting with PASS, FAIL or INCONCLUSIVE, and evidence lines starting with NOTE.
"""

import json
import re
import sys
from collections import Counter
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

# The packages of IMPLEMENTATION_PLAN 3.2. Any other local package is third-party code copied in.
PLANNED = set(
    "kexatd kexat kexat-parse kexat-uninstall "
    "kexat-backup kexat-bridge kexat-core kexat-courier kexat-crypto kexat-egress kexat-import kexat-ipc "
    "kexat-ipc-client kexat-ipc-server kexat-log kexat-mcp kexat-parsers kexat-policy kexat-ssh-rules "
    "kexat-statement kexat-store kexat-sys kexat-types kexat-wire".split()
)

# The only text that a source file of a local package may hold. Only kexat-sys leaves out the unsafe_code line.
EMPTY = b"//! Empty on purpose: F2/S-5 measures the dependency tree only.\n"
NO_UNSAFE = b"#![forbid(unsafe_code)]\n"
EMPTY_FILES = {"src/lib.rs": EMPTY + NO_UNSAFE, "src/main.rs": EMPTY + NO_UNSAFE + b"\nfn main() {}\n"}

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
    """Print one line. Text can come from a crate, so nothing in it may start a new line."""
    text = "".join(c if " " <= c <= "~" else "?" for c in text)
    print(f"{status:<13}{check:<4}{text}")


def read_tree(path, *packages):
    """Return the {(name, version)} set of a `cargo tree --prefix none` listing.

    The listing must hold each of the given packages and its direct dependencies.
    """
    found = set()
    for line in path.read_text(encoding="utf-8").splitlines():
        if line:
            match = re.fullmatch(r"(\S+) v(\d\S*)( \(.*\))?", line)
            if not match:
                raise SystemExit(f"{path.name} holds a line that is not a crate")
            found.add((match[1], match[2]))
    wanted = {p["name"] for p in packages}
    wanted |= {d["name"] for p in packages for d in p["dependencies"] if d["kind"] != "dev" and not d["target"]}
    if not wanted or wanted - {name for name, _ in found}:
        raise SystemExit(f"{path.name} does not hold every crate it must show")
    return found


def names(packages):
    return ", ".join(f"{name} {version}" for name, version in sorted(packages)) or "none"


def odd_files(package):
    """Return the files of a local package, and the files Cargo builds for it, that are neither its Cargo.toml nor an empty source file."""
    folder = Path(package["manifest_path"]).parent
    texts = {folder / name: text for name, text in EMPTY_FILES.items()}
    if package["name"] == "kexat-sys":
        texts[folder / "src/lib.rs"] = EMPTY
    files = {path for path in folder.rglob("*") if path.is_symlink() or not path.is_dir()} - {folder / "Cargo.toml"}
    files |= {Path(target["src_path"]) for target in package["targets"]}
    return sorted(str(path) for path in files if path not in texts or path.is_symlink() or path.read_bytes() != texts[path])


def check_direct(here, third):
    """Clause (a), and the exact pins of clause (c), for the local and the third-party packages."""
    declared = {}
    wrong = []
    for package in here:
        for dep in package["dependencies"]:
            if dep["kind"] or dep["target"]:
                wrong.append(f"{package['name']} uses {dep['name']} only for {dep['kind'] or dep['target']}")
            if dep.get("path"):
                if dep["name"] not in PLANNED:
                    wrong.append(f"{package['name']} uses the local package {dep['name']}, which is not planned")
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
    for package in here:
        if package["features"]:
            wrong.append(f"{package['name']} has a features table")
        wrong += [f"{path} is not an empty source file" for path in odd_files(package)]
    local = Counter(p["name"] for p in here)
    for name in sorted(PLANNED | set(local)):
        if local[name] != (name in PLANNED):
            wrong.append(f"local package {name}: {local[name]} found, {int(name in PLANNED)} planned")
    for name in sorted(declared):
        show("NOTE", "a1", f"{name} declared by {', '.join(sorted(declared[name]))}")
    show("FAIL" if wrong else "PASS", "a1", "; ".join(wrong) or "direct crates, pins, declared features and local packages equal the list")

    direct = {(name, version) for name, (version, _) in ALLOWED.items()}
    resolved = {(p["name"], p["version"]) for p in third}
    missing = direct - resolved
    show("FAIL" if missing else "PASS", "a2", f"listed pins missing from the resolved set: {names(missing)}")
    show("NOTE", "a3", f"resolved crates that are not on the list: {names(resolved - direct)}")
    if resolved - direct:
        show("INCONCLUSIVE", "a3", "maintainers decide whether ADR 0044 admits these with their parent crate")
    elif missing:
        show("INCONCLUSIVE", "a3", "a listed pin is missing, so the resolved set is not trusted")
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
        show("PASS", "b1", "every crate that the client name filter matches resolves into the courier only")
    else:
        show("INCONCLUSIVE", "b1", f"client crates in the lock file, not all of them in the courier: {names(anywhere)}")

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


def read_lock(text):
    """Return the [[package]] blocks of a Cargo.lock as dictionaries of its one-line values."""
    blocks = []
    block = None
    for line in text.splitlines():
        if line.startswith("["):
            block = {} if line == "[[package]]" else None
            if block is not None:
                blocks.append(block)
        elif block is not None and " = " in line:
            key, value = line.split(" = ", 1)
            block[key] = value.strip('"')
    return blocks


def check_pins(third, lock_text):
    """The part of clause (c) that a program can see."""
    blocks = read_lock(lock_text)
    local = [b for b in blocks if "source" not in b]
    remote = [b for b in blocks if "source" in b]
    bad = [b for b in local if b.get("name") not in PLANNED]
    bad += [b for b in remote if b["source"] != CRATES_IO or not re.fullmatch("[0-9a-f]{64}", b.get("checksum", ""))]
    locked = sorted((b.get("name", ""), b.get("version", "")) for b in remote)
    same = locked and locked == sorted((p["name"], p["version"]) for p in third)
    status = "FAIL" if bad else "PASS" if same else "INCONCLUSIVE"
    listed = ", ".join(b.get("name", "a block with no name") for b in bad) or "none"
    match = "the same crates" if same else "NOT the same crates"
    show(status, "c1", f"{len(remote)} locked crates, {len(third)} in the graph, {match}; not from crates.io with a checksum: {listed}")
    for package in sorted(third, key=lambda p: p["name"]):
        show("NOTE", "c2", f"{package['name']} {package['version']} licence {package['license'] or 'NOT DECLARED'}")
    show("INCONCLUSIVE", "c2", "reason, second reviewer and licence check are signed by people")


def read_store(store):
    """Return every cargo-vet store line that is more than an audit entry.

    Such a line can exempt a crate, lower or remove the default requirement (safe-to-deploy), or
    trust audits or publishers from elsewhere.
    """
    header = re.compile(r"\[audits\]|\[\[audits\.[A-Za-z0-9_-]+\]\]")
    odd = []
    for name in ("config.toml", "audits.toml", "imports.lock"):
        try:
            lines = (store / name).read_text(encoding="utf-8").splitlines()
        except (OSError, ValueError):
            odd.append(f"{name}: not readable")
            continue
        in_audits = False
        for number, line in enumerate(map(str.strip, lines), 1):
            if name == "config.toml":
                plain = line in ("[cargo-vet]", 'version = "0.10"')
            elif name == "audits.toml":
                in_audits = in_audits or bool(header.fullmatch(line))
                plain = bool(header.fullmatch(line)) or (in_audits and not line.startswith("["))
            else:
                plain = False
            if line and not line.startswith("#") and not plain:
                odd.append(f"{name} line {number}: {line}")
    return odd


def judge_vet(report, odd, third):
    """Return the status and the text of check d6."""
    conclusion = report["conclusion"]
    if conclusion == "fail (violation)":
        return "FAIL", f"cargo vet: a crate breaks a recorded violation: {', '.join(sorted(report['violations'])) or 'none named'}"
    if conclusion == "fail (vetting)":
        failures = {(f["name"], f["version"]) for f in report["failures"]}
        show("NOTE", "d6", f"unaudited: {names(failures)}")
        return "FAIL", f"cargo vet: {len(failures)} of {len(third)} crates unaudited"
    if conclusion != "success":
        return "INCONCLUSIVE", f"cargo vet gave an unknown conclusion: {conclusion}"
    keys = ("vetted_fully", "vetted_partially", "vetted_with_exemptions")
    full, partial, exempt = ({(p["name"], p["version"]) for p in report[key]} for key in keys)
    doubts = [f"{len(odd)} store lines above are more than audit entries"] if odd else []
    if partial or exempt:
        doubts.append(f"rests on exemptions: {names(exempt)}; partly: {names(partial)}")
    if not third or {(p["name"], p["version"]) for p in third} - full - partial - exempt:
        doubts.append("cargo vet did not cover every crate of the graph")
    if doubts:
        return "INCONCLUSIVE", f"cargo vet: success, but {'; '.join(doubts)}"
    return "PASS", f"cargo vet: all {len(third)} crates audited as safe-to-deploy; the store holds only audit entries"


def check_vet(path, third):
    """The cargo-vet half of clause (d). The store that cargo vet used is beside its report."""
    odd = read_store(path.parent / "supply-chain")
    for line in odd:
        show("NOTE", "d6", f"store {line}")
    try:
        status, text = judge_vet(json.loads(path.read_text(encoding="utf-8")), odd, third)
    except (OSError, ValueError, LookupError, TypeError, AttributeError):
        status, text = "INCONCLUSIVE", "cargo vet gave no readable report: see vet.err"
    show(status, "d6", text)


def find_build_code(packages, nodes):
    """Return {(what, name, version)} for every crate that runs at build time in one graph."""
    label = {p["id"]: (p["name"], p["version"]) for p in packages}
    kinds = {p["id"]: {kind for target in p["targets"] for kind in target["kind"]} for p in packages}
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
    groups = (("build script", scripts), ("proc macro", macros), ("used at build time", reached - macros))
    return {(what, *label[i]) for what, found in groups for i in found}


def list_build_code(packages, nodes, mac_code):
    """Clause (e): list every crate, local ones included, that runs code at build time. People audit it."""
    found = find_build_code(packages, nodes)
    sources = {(p["name"], p["version"]): p["manifest_path"] for p in packages}
    for entry in sorted(found):
        what, name, version = entry
        where = "macOS arm64" if entry in mac_code else "other platforms only"
        show("NOTE", "e1", f"{what}: {name} {version} ({where}): {sources[name, version]}")
    seen = {entry[:2] for entry in found} & {entry[:2] for entry in mac_code}
    controls = {("build script", "libsqlite3-sys"), ("proc macro", "i18n-embed-fl"), ("used at build time", "cc")}
    text = "listed above; the audit of each is done by people" if controls <= seen else "a positive control was not found: the list is not trusted"
    show("INCONCLUSIVE", "e1", text)
    return found


def count(third, trees, on_mac, code, mac_code):
    """Clause (g). The plan and the ADRs name no limit, so none is applied."""
    resolved = {(p["name"], p["version"]) for p in third}
    for where, crates, build_code in (("all platforms", resolved, code), ("macOS arm64", on_mac, mac_code)):
        kinds = Counter(what for what, *crate in build_code if tuple(crate) in resolved)
        show("NOTE", "g1", f"third-party crates, {where}: {len(crates)}; build scripts {kinds['build script']}, proc macros {kinds['proc macro']}, used at build time {kinds['used at build time']}")
    for exe in EXECUTABLES:
        show("NOTE", "g1", f"third-party crates, macOS arm64, {exe}: {len(trees[exe] & resolved)}")
    in_trees = set().union(*trees.values())
    direct = {(name, version) for name, (version, _) in ALLOWED.items()}
    sane = direct <= in_trees & resolved <= on_mac <= resolved and mac_code and mac_code <= code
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
    metadata, mac_metadata = (json.loads((out / name).read_text(encoding="utf-8")) for name in ("metadata.json", "metadata-macos.json"))
    member_ids = set(metadata["workspace_members"])
    members = [p for p in metadata["packages"] if p["id"] in member_ids]
    # A local package can be outside the workspace. It is still not third-party.
    here = [p for p in metadata["packages"] if p["source"] is None]
    third = [p for p in metadata["packages"] if p["source"] is not None]
    package = {p["name"]: p for p in members}
    trees = {exe: read_tree(out / f"tree-{exe}.txt", package[exe]) for exe in EXECUTABLES}
    local = {(p["name"], p["version"]) for p in here}
    workspace = read_tree(out / "tree-workspace.txt", *members)
    linux = read_tree(out / "tree-kexat-crypto-linux.txt", package["kexat-crypto"])
    # Metadata resolves features for every platform at once, so it can hold crates that the macOS tree does not.
    mac_code = {e for e in find_build_code(mac_metadata["packages"], mac_metadata["resolve"]["nodes"]) if e[1:] in workspace}

    check_direct(here, third)
    check_clients({(p["name"], p["version"]) for p in third}, trees)
    check_pins(third, (out / "Cargo.lock").read_text(encoding="utf-8"))
    check_vet(out / "vet.json", third)
    code = list_build_code(metadata["packages"], metadata["resolve"]["nodes"], mac_code)
    count(third, trees, workspace - local, code, mac_code)
    linux_note(linux, third)


if __name__ == "__main__":
    main()
