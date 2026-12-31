#!/usr/bin/env python3
"""The list of components (SBOM) of a release in the format SPDX 2.3, as ADR 0027 asks for.

Usage:
  sbom.py write METADATA LOCK COMPILER ARCHIVE TAG COMMIT TIME  Print the list of the programs kexat and kexatd. METADATA is the output of `cargo metadata` for the Mac of the release, LOCK is
                                                                Cargo.lock, COMPILER is the output of `rustc -vV`, ARCHIVE is the packed file, and TIME is the time of COMMIT in seconds since 1970.
  sbom.py check SCHEMA FILE                                     Compare a list with the published schema of SPDX.

The list names each package that Cargo uses to build the two programs, with its version and licence, and what else is inside them: the standard library of Rust, SQLCipher and its SQLite.
A package of crates.io has the SHA-256 of its published file, and one of Kexat the commit. A package from elsewhere stops the script.
LibTomCrypt lies in the source package of SQLCipher too, but a build for macOS compiles none of it (third_party/sqlcipher/AUDIT.md), so the list does not name it.

Exit codes: 0 when done, 1 when the list differs from the schema, 2 when the script cannot decide (fail closed).
"""

import hashlib
import json
import re
import sys
import tomllib
from datetime import datetime, timezone
from pathlib import Path
from urllib.parse import quote

PROGRAMS = ("kexat", "kexatd")
REPOSITORY = "https://github.com/quiet-node/kexat"
CRATES_IO = "registry+https://github.com/rust-lang/crates.io-index"
TYPES = {"object": dict, "array": list, "string": str, "boolean": bool, "integer": int}
# The keywords of the schema that say nothing about a value.
TEXT = {"$schema", "$id", "title", "description"}


class SbomError(Exception):
    """The input is not what this script knows."""


def used(metadata):
    """Return the packages that the programs are built from, by id, and each pair (package, needed package, kinds)."""
    packages = {package["id"]: package for package in metadata["packages"]}
    nodes = {node["id"]: node for node in metadata["resolve"]["nodes"]}
    waiting = [key for key in metadata["workspace_members"] if packages[key]["name"] in PROGRAMS]
    if sorted(packages[key]["name"] for key in waiting) != sorted(PROGRAMS):
        raise SbomError("the metadata does not hold the two programs")
    found, pairs = set(), []
    while waiting:
        key = waiting.pop()
        if key in found:
            continue
        found.add(key)
        for needed in nodes[key]["deps"]:
            kinds = {kind["kind"] for kind in needed["dep_kinds"]} - {"dev"}
            if kinds:
                pairs.append((key, needed["pkg"], kinds))
                waiting.append(needed["pkg"])
    return {key: packages[key] for key in sorted(found)}, sorted(pairs, key=lambda pair: pair[:2])


def spdx_id(package):
    """Return the name of a package inside the list. SPDX allows letters, digits, dots and hyphens."""
    return "SPDXRef-" + re.sub(r"[^A-Za-z0-9.-]", "-", f"{package['name']}-{package['version']}")


def is_macro(package):
    """Return whether the compiler runs this package while it builds, so that none of it is in the programs."""
    return any("proc-macro" in target["kind"] for target in package["targets"])


def one_match(pattern, text, what):
    """Return the one place where the pattern fits."""
    found = re.findall(pattern, text, re.MULTILINE)
    if len(found) != 1:
        raise SbomError(f"{what} is there {len(found)} times, not once")
    return found[0]


def inside(name, version, licence, origin):
    """Return the entry of something inside the programs that is no package of Cargo."""
    return {
        "SPDXID": spdx_id({"name": name, "version": version}),
        "name": name,
        "versionInfo": version,
        "filesAnalyzed": False,
        "downloadLocation": "NOASSERTION",
        "sourceInfo": origin,
        "licenseConcluded": "NOASSERTION",
        "licenseDeclared": licence,
        "copyrightText": "NOASSERTION",
    }


def database(package):
    """Return the entries of SQLCipher and of the SQLite that it holds. The versions are those of the C file that the build compiles."""
    source = (Path(package["manifest_path"]).parent / "sqlcipher" / "sqlcipher.c").read_text(errors="replace")
    sqlcipher = one_match(r"^#define CIPHER_VERSION_NUMBER ([0-9.]+)$", source, "the version of SQLCipher")
    sqlite = one_match(r'^#define SQLITE_VERSION +"([0-9.]+)"$', source, "the version of SQLite")
    if f"+sqlcipher-{sqlcipher}-sqlite-{sqlite}-" not in package["version"] + "-":
        raise SbomError(f"the C file holds SQLCipher {sqlcipher} and SQLite {sqlite}, and the package calls itself {package['version']}")
    origin = f"from sqlcipher.c of the package sqlcipher-src {package['version']}"
    return inside("SQLCipher", sqlcipher, "BSD-3-Clause", origin), inside("SQLite", sqlite, "blessing", origin)


def component(package, checksums, commit):
    """Return the entry of one package."""
    name, version = package["name"], package["version"]
    entry = {
        "SPDXID": spdx_id(package),
        "name": name,
        "versionInfo": version,
        "filesAnalyzed": False,
        "licenseConcluded": "NOASSERTION",
        # Older packages write "MIT/Apache-2.0".
        "licenseDeclared": (package["license"] or "NOASSERTION").replace("/", " OR "),
        "copyrightText": "NOASSERTION",
    }
    if package["source"] is None:
        # The manifests of Kexat name no licence; PD-181 sets it.
        return entry | {"licenseDeclared": "AGPL-3.0-only", "downloadLocation": f"git+{REPOSITORY}@{commit}"}
    if package["source"] != CRATES_IO:
        raise SbomError(f"{name} {version} does not come from crates.io, but from {package['source']}")
    if (name, version) not in checksums:
        raise SbomError(f"Cargo.lock holds no checksum of {name} {version}")
    return entry | {
        "downloadLocation": f"https://static.crates.io/crates/{name}/{name}-{version}.crate",
        "checksums": [{"algorithm": "SHA256", "checksumValue": checksums[name, version]}],
        "externalRefs": [{"referenceCategory": "PACKAGE-MANAGER", "referenceType": "purl", "referenceLocator": f"pkg:cargo/{quote(name, safe='')}@{quote(version, safe='')}"}],
    }


def write(metadata, lock, compiler, archive, tag, commit, time):
    """Return the list of a release. `archive` is the path of the packed file."""
    checksums = {(package["name"], package["version"]): package["checksum"] for package in lock["package"] if "checksum" in package}
    packages, pairs = used(metadata)
    for key, package in packages.items():
        if package["source"] is None and key not in metadata["workspace_members"]:
            raise SbomError(f"{package['name']} {package['version']} comes from a folder that is no part of the workspace")
    release = {
        "SPDXID": "SPDXRef-release",
        "name": "kexat-release",
        "versionInfo": tag,
        "packageFileName": archive.name,
        "downloadLocation": f"{REPOSITORY}/releases/download/{tag}/{archive.name}",
        "filesAnalyzed": False,
        "checksums": [{"algorithm": "SHA256", "checksumValue": hashlib.sha256(archive.read_bytes()).hexdigest()}],
        "licenseConcluded": "NOASSERTION",
        "licenseDeclared": "NOASSERTION",
        "copyrightText": "NOASSERTION",
    }
    library = inside("Rust-standard-library", one_match(r"^release: ([0-9.]+)$", compiler, "the version of the compiler"), "MIT OR Apache-2.0", "from the toolchain that built the programs")
    sources = [package for package in packages.values() if package["name"] == "sqlcipher-src"]
    if len(sources) != 1:
        raise SbomError(f"the programs use {len(sources)} packages named sqlcipher-src, not one")
    sqlcipher, sqlite = database(sources[0])
    entries = [release] + [component(package, checksums, commit) for package in packages.values()] + [library, sqlcipher, sqlite]
    if len({entry["SPDXID"] for entry in entries}) != len(entries):
        raise SbomError("two packages would have the same name in the list")

    def relation(one, kind, other):
        return {"spdxElementId": one, "relationshipType": kind, "relatedSpdxElement": other}

    relations = [relation("SPDXRef-DOCUMENT", "DESCRIBES", "SPDXRef-release")]
    for package in packages.values():
        if package["name"] in PROGRAMS:
            relations.append(relation("SPDXRef-release", "CONTAINS", spdx_id(package)))
            relations.append(relation(spdx_id(package), "CONTAINS", library["SPDXID"]))
        if package["name"] == "libsqlite3-sys":
            relations.append(relation(spdx_id(package), "CONTAINS", sqlcipher["SPDXID"]))
    relations.append(relation(sqlcipher["SPDXID"], "CONTAINS", sqlite["SPDXID"]))
    for one, other, kinds in pairs:
        if None in kinds and not is_macro(packages[other]):
            relations.append(relation(spdx_id(packages[one]), "DEPENDS_ON", spdx_id(packages[other])))
        if "build" in kinds or is_macro(packages[other]):
            relations.append(relation(spdx_id(packages[other]), "BUILD_DEPENDENCY_OF", spdx_id(packages[one])))
    return {
        "spdxVersion": "SPDX-2.3",
        "dataLicense": "CC0-1.0",
        "SPDXID": "SPDXRef-DOCUMENT",
        "name": f"kexat-{tag}",
        "documentNamespace": f"{REPOSITORY}/releases/download/{tag}/kexat-{tag}.spdx.json",
        "creationInfo": {"created": datetime.fromtimestamp(time, timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"), "creators": ["Tool: sbom.py of Kexat"]},
        "packages": entries,
        "relationships": relations,
    }


def differences(schema, value, place="the list"):
    """Return where `value` differs from `schema`. A keyword that this function does not know stops the check, so none is passed over."""
    known = TEXT | {"type", "enum", "required", "properties", "additionalProperties", "items", "minItems"}
    if not schema.keys() <= known or schema.get("additionalProperties", False) is not False:
        raise SbomError(f"the schema holds something that this script does not know, at {place}")
    kind = schema.get("type")
    if kind is not None and (not isinstance(value, TYPES[kind]) or (kind == "integer" and isinstance(value, bool))):
        return [f"{place} is no {kind}"]
    found = []
    if "enum" in schema and value not in schema["enum"]:
        found.append(f"{place} has a value that is not allowed")
    if isinstance(value, dict):
        fields = schema.get("properties", {})
        found += [f"{place} lacks {name}" for name in schema.get("required", []) if name not in value]
        for name, part in value.items():
            if name in fields:
                found += differences(fields[name], part, f"{place}, {name}")
            elif "additionalProperties" in schema:
                found.append(f"{place} holds the unknown field {name}")
    if isinstance(value, list):
        if len(value) < schema.get("minItems", 0):
            found.append(f"{place} has too few entries")
        for number, part in enumerate(value):
            found += differences(schema.get("items", {}), part, f"{place}, entry {number}")
    return found


def main(arguments):
    """Run one of the two uses and return the exit code."""
    try:
        if len(arguments) == 8 and arguments[0] == "write":
            metadata, lock, compiler, archive = map(Path, arguments[1:5])
            sbom = write(json.loads(metadata.read_text()), tomllib.loads(lock.read_text()), compiler.read_text(), archive, *arguments[5:7], int(arguments[7]))
            print(json.dumps(sbom, indent=2))
            return 0
        if len(arguments) == 3 and arguments[0] == "check":
            schema, sbom = (json.loads(Path(name).read_text()) for name in arguments[1:])
            found = differences(schema, sbom)
            print("\n".join(found) or f"The list of {len(sbom['packages'])} packages fits the schema.")
            return 1 if found else 0
        print(__doc__, file=sys.stderr)
    except Exception as error:  # Whatever goes wrong here, the list was not compared, and 1 would say that it was.
        print(f"{type(error).__name__}: {error}", file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
