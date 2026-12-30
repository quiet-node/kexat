#!/usr/bin/env python3
"""Pure checks of the hosted cargo jobs for the F2/S-6 and SA/S-12 experiment crates (ADR 0054, amendment of 2026-12-25, "What the jobs check", and ADR 0044, amendment of 2026-12-25), and of the lock-file job for the crate list (ADR 0054, amendment of 2026-12-27).

Reads the entries, the lock file, the record of the reading and the manifests as bytes and decides; it starts no program and opens no connection. run_experiment_crates.py calls it. `read_entries` and `decide` return what they find; every other check raises CheckError with its reason, also when it cannot decide. A TOML value of another type than Cargo gives it can raise another exception, which stops the job without that reason.
"""

import hashlib
import os
import re
import tomllib

FOLDERS = ("experiments/F2-S-6", "experiments/SA-S-12")
# Folders that only the lock-file job takes (ADR 0054, amendment of 2026-12-27). The build job does not look into them.
LOCK_ONLY = ("third_party/crypto-crates/lock",)
ENTRIES = ".github/experiment-crates.toml"
BUILD, PASS, FAIL = "build", "pass", "fail"
CRATES_IO = "registry+https://github.com/rust-lang/crates.io-index"
# The two targets, and where the image of each runner keeps rustup: on macOS it comes from Homebrew, which leaves ~/.cargo/bin empty.
RUSTUP = {"x86_64-unknown-linux-gnu": "{home}/.cargo/bin", "aarch64-apple-darwin": "/opt/homebrew/opt/rustup/bin"}
# How `install` of run_experiment_crates.py fills the two names in the values of `variables`. The record holds the same text, so another way needs another text here, and with it a new record and a new entry.
PLACEHOLDERS = {"home": "the folder that HOME names on the runner", "temp": "a new and empty folder for each build, in the folder that RUNNER_TEMP names on the runner"}
RUSTLS_FEATURES = {"std", "tls12", "aws_lc_rs"}
SOURCES = ('.c"', '.S"', '.s"', '.asm"')  # The ends of a source file in a command line of the build script.
FEATURES_OPTION = re.compile(r" --features ([A-Za-z][A-Za-z0-9_/,-]*)")
SHA256 = re.compile(r"[0-9a-f]{64}")
VERSION = re.compile(r"[0-9]+\.[0-9]+\.[0-9]+")
FULL_VERSION = re.compile(VERSION.pattern + r"(-[0-9A-Za-z.-]+)?(\+[0-9A-Za-z.-]+)?")
# A record: one block and nothing else. Its lines hold words with one space between them, and at most one empty line stands before a line.
# No line holds a fence or the quotes of a string of several lines, whose text could look like a list.
RECORD = re.compile(r"```toml\n((?:\n?(?!.*([`~'\"])\2\2)(?=.{1,200}\n) {0,4}[!-~]+(?: [!-~]+)*\n)*)```\n")
# The packages of the tables of the ADR 0044 amendment of 2026-12-25, by name and version, with their checksums. A build may compile the first two tables and may only fetch the third.
ADMITTED = {
    "rustls 0.23.49": "4f50569e424c72a5b49c9f321ca3ecde65f8eb362d4e4c97d651575eb6bec11f",
    "rustls-webpki 0.103.17": "e3a0760a887c14823fca5a1c970b01d47c328c696c0c64829d1df50e8f853fd5",
    "rustls-pki-types 1.16.0": "102f35f7de7b06d8c61f1cff6592f5253e0dea431c74867aad5dfd70f44663fb",
    "untrusted 0.9.0": "8ecb6da28b8a351d773b68d5825ac39017e680750f980f3a1a85cd8dd28a47c1",
    "once_cell 1.21.4": "9f7c3e4beb33f85d45ae3e3a1792185706c8e16d043238c593331cc7cd313b50",
    "security-framework 3.7.0": "b7f4bc775c73d9a02cde8bf7b2ec4c9d12743edf609006c7facc23998404cd1d",
    "security-framework-sys 2.17.0": "6ce2691df843ecc5d231c0b14ece2acc3efb62c0a398c7e1d875f3983ce020e3",
    "core-foundation 0.10.1": "b2a6cd9ae233e7f62ba4e9353e81a88df7fc8a5987b8d445b4d90c879bd156f6",
    "core-foundation-sys 0.8.7": "773648b94d0e5d620f64f280777445740e61fe701025087ec8b57f45c791888b",
    "bitflags 2.13.2": "3ded4057c258ba199e2d26386d3af3780957ecaee6c4ef4041c6b4b8b97c0b06",
    "aws-lc-rs 1.20.0": "2dbbdc8722ddc7f6da71858a981715a41419aec33c97fee383567cece1b67ba8",
    "aws-lc-sys 0.48.0": "82ec955e13eec806cd038e664fd67b891ed5df90d973b525ce6b61464f0e2563",
    "cfg-if 1.0.5": "4e7648175b45a9a48536d676f68d918270699102aa8dab5496df06904c914600",
    "cc 1.15.0": "6bcc41d6ea6a5a81790848dd0b869637a838ca83a3947105d9d9e415cb25f915",
    "shlex 2.0.1": "f8fadd59c855ef2080decdef8ff161eb6661b86933c9d82e5ba29dc602a55aba",
    "find-msvc-tools 0.1.18": "4bdf85a5bc8b49a7a104626cda0d7687a65acf630529b5486b88f92a0d1160c1",
    "jobserver 0.1.36": "a1cd2b3c7d559deea925c21c9ec750b70fccb124d77d9d66bdaad54796a61be2",
    "cmake 0.1.58": "c0f78a02292a74a88ac736019ab962ece0bc380e3f977bf72e376c5d78ff0678",
    "dunce 1.0.5": "92773504d58c093f6de2459af4af33faa518c13451eb8f2b5698ed3d36e7c813",
    "pkg-config 0.3.34": "f6b464fbc74e149a392436b17d523f769e057cb6877f6a5c4618bc6f11800548",
    "libc 0.2.192": "8cccbe505377e09edd634cc071be482879f2a2c6e8503a71693da34dba924308",
    "zeroize 1.9.2": "85ccff8a4805aba1eaa4cd4afcd49f7557dd2cf5fd79ffc37f8959466effc5aa",
    "getrandom 0.4.4": "5f75376cdd048a779756122d303fbc591883b726d51683b0d6f681990d188f3f",
    "subtle 2.6.1": "13c2bddecc57b384dee18652358fb23172facb8a2c51ccc10d74c157bdea3292",
}
NEVER_COMPILED = {
    "ring 0.17.14": "a4689e6c2294d81e88dc6261c768b63bc4fcdb852be6d1352498b114f61383b7",
    "getrandom 0.2.17": "ff2abc00be7fca6ebc474524697ae276ad847ad0a6b3faa4bcb027e9a4614ad0",
}


class CheckError(Exception):
    """A reason for which the job stops."""


def need(condition, reason):
    """Stop with the reason unless the condition holds."""
    if not condition:
        raise CheckError(reason)


def parse(data, what):
    """Return the TOML document in the bytes."""
    try:
        return tomllib.loads(data.decode("utf-8"))
    except (ValueError, RecursionError) as error:
        raise CheckError(f"{what} is not valid TOML") from error


def entry(folder, lock, record):
    """Return the entry that admits this lock file with this record."""
    return (f"{folder}/Cargo.lock", hashlib.sha256(lock).hexdigest(), f"{folder}/READING.md", hashlib.sha256(record).hexdigest())


def read_entries(data):
    """Return the set of entries in the file, or None when the file is missing (data is None) or not in its one form."""
    try:
        document = parse(b"\xff" if data is None else data, ENTRIES)
    except CheckError:
        return None
    entries = document.pop("admitted", [])
    if document or not isinstance(entries, list):
        return None
    result = set()
    for item in entries:
        if not isinstance(item, dict) or set(item) != {"lock", "lock_sha256", "record", "record_sha256"}:
            return None
        if not all(isinstance(item[key], str) and SHA256.fullmatch(item[key]) for key in ("lock_sha256", "record_sha256")):
            return None
        if (item["lock"], item["record"]) not in [(f"{folder}/Cargo.lock", f"{folder}/READING.md") for folder in FOLDERS]:
            return None
        result.add((item["lock"], item["lock_sha256"], item["record"], item["record_sha256"]))
    return result


def decide(folder, lock, record, on_main, at_fork, at_head, touched):
    """Return the result of the table (BUILD, PASS or FAIL) and its reason. The three sets of entries are what read_entries returned."""
    if lock is None:
        return PASS, "there is no lock file"
    wanted = None if record is None else entry(folder, lock, record)
    if wanted not in (on_main or ()):
        reason = "no entry on main admits this lock file with this record"
    elif wanted in (at_fork or ()) and wanted not in (at_head or ()):
        reason = "the tested change removes the entry"
    else:
        return BUILD, "an entry on main admits the lock file"
    return FAIL if touched else PASS, reason


def toolchain(data):
    """Return the version number that the root file rust-toolchain.toml names."""
    table = parse(data, "rust-toolchain.toml").get("toolchain")
    channel = table.get("channel") if isinstance(table, dict) else None
    need(isinstance(channel, str) and VERSION.fullmatch(channel) and "path" not in table, "rust-toolchain.toml names no version number")
    return channel


def delete_cargo_settings(root):
    """Delete the one Cargo configuration file that the repository may hold, so that no setting in it has an effect in these jobs (ADR 0054, amendment of 2026-12-30, item 12). One reached through a link stays and is refused."""
    path = root / ".cargo" / "config.toml"
    if path.is_file() and os.path.realpath(path) == str(path):
        path.unlink()


def refuse_cargo_configuration(root):
    """Stop when Cargo, started in the root folder, would read a configuration file there or in a folder above it."""
    for folder in (root, *root.parents):
        for name in ("config.toml", "config"):
            path = folder / ".cargo" / name
            try:
                os.lstat(path)
            except FileNotFoundError:
                continue
            except OSError as error:
                raise CheckError(f"could not look for a Cargo configuration file: {path}") from error
            raise CheckError(f"Cargo configuration file: {path}")


def check_manifest(data):
    """Stop when Cargo would look for the workspace of this manifest in a parent folder."""
    need(isinstance(parse(data, "the manifest").get("workspace"), dict), "the manifest has no [workspace] table of its own")


def check_list_manifest(data):
    """Stop unless the manifest of the crate list takes each dependency from crates.io, at one version, and holds nothing that names another source."""
    document = parse(data, "the manifest")
    need(set(document) <= {"package", "workspace", "dependencies"} and isinstance(document.get("package"), dict) and document.get("workspace") == {}, "the manifest of the crate list holds more than a package, an empty workspace and dependencies")
    dependencies = document.get("dependencies", {})
    need(isinstance(dependencies, dict) and all(
        isinstance(value, dict) and set(value) <= {"version", "default-features", "features"} and str(value.get("version", ""))[:1] == "=" and FULL_VERSION.fullmatch(value["version"][1:])
        for value in dependencies.values()), "a dependency of the crate list is not one version from crates.io")


def read_typed(folder, updates):
    """Return the arguments (name@current, new) for each `cargo update` from the typed text `name@current=new ...`, none of which can be an option of cargo."""
    need(folder in FOLDERS + LOCK_ONLY, "the typed workspace is not one of the three")
    result = []
    for item in updates.split():
        name, _, versions = item.partition("@")
        current, _, new = versions.partition("=")
        need(re.fullmatch(r"[A-Za-z][A-Za-z0-9_-]*", name), f"{item!r}: not a package name")
        need(FULL_VERSION.fullmatch(current) and FULL_VERSION.fullmatch(new), f"{item!r}: not two full version numbers")
        result.append((f"{name}@{current}", new))
    return result


def read_record(data):
    """Return the TOML of the record, which has one fixed form.

    The person who accepts the record reads it as a page. So the record is one block and nothing else: a page shows it whole, and nothing beside it can look like it. What only the reader needs stands in it as a comment. Its lines hold no invisible character, no wide gap and at most 200 characters; a long one can still end past the edge of the page, where the reader has to scroll.
    """
    record = RECORD.fullmatch(data.decode("utf-8", "replace"))
    need(record, "the record is not one ```toml block in its fixed form")
    record = parse(record[1].encode(), "the record")

    def table(value, keys):
        return isinstance(value, dict) and set(value) == keys

    def strings(value):
        return isinstance(value, list) and all(isinstance(item, str) for item in value)

    lists = {"compiled", "fetched", "not_fetched"}
    lines = {"target", "fetch", "build", "test"}
    need(
        table(record, {"packages", "object_files", "placeholders", "target", "build"})
        and all(isinstance(record[key], dict) and all(isinstance(value, str) and SHA256.fullmatch(value) for value in record[key].values()) for key in ("packages", "object_files"))
        and isinstance(record["target"], dict)
        and all(table(value, {"configuration", "environment", "libraries"}) and isinstance(value["environment"], dict) and strings(list(value["environment"].values()))
                and strings(value["libraries"]) for value in record["target"].values())
        and isinstance(record["build"], list)
        and all(table(value, lists | lines) and all(strings(value[key]) for key in lists) and strings([value[key] for key in lines]) for value in record["build"]),
        "the record is not in the fixed form",
    )
    for build in record["build"]:
        need(build["target"] in RUSTUP, f"the record has a build for {build['target']}, which is not one of the two targets")
        groups = build["compiled"] + build["fetched"] + build["not_fetched"]
        need(sorted(groups) == sorted(record["packages"]), "a build of the record does not put each package in exactly one group")
        for label in build["compiled"]:
            need(ADMITTED.get(label) == record["packages"][label], f"{label}: a build compiles it, and the first two tables of ADR 0044 do not hold it at this version and checksum")
        for label in build["fetched"]:
            need((ADMITTED | NEVER_COMPILED).get(label) == record["packages"][label], f"{label}: a build fetches it, and no table of ADR 0044 holds it at this version and checksum")
    return record


def comparable(name):
    """Return the package name in the form in which names that a reader can take for one another are equal."""
    return name.lower().replace("_", "-")


def check_lock_file(data, packages):
    """Stop unless the lock file holds only the keys, tables and fields that this function reads or knows, each value of its type and each package once, so that Cargo cannot take a package from another place in it, and unless every outside package of the lock file comes from crates.io with a checksum and the record names the same ones, and no other package carries a checksum or a name that ADR 0044 lists, in any letter case and with "-" and "_" read as one. Whether a copy of such a package stands in the repository under another name stays with the review of the entry."""
    outside, seen, listed = {}, set(), {comparable(label.split()[0]) for label in ADMITTED | NEVER_COMPILED}
    document, texts = parse(data, "the lock file"), {"name", "version", "source", "checksum"}
    found = document.get("package", [])
    need(
        set(document) <= {"version", "package"} and type(document.get("version", 0)) is int and isinstance(found, list)
        and all(isinstance(package, dict) and {"name", "version"} <= set(package) <= texts | {"dependencies"} and all(isinstance(package[key], str) for key in texts & set(package))
                and isinstance(package.get("dependencies", []), list) and all(isinstance(item, str) for item in package.get("dependencies", [])) for package in found),
        "the lock file holds a key, a table or a value that the script does not know",
    )
    for package in found:
        label = f"{package['name']} {package['version']}"
        if "source" not in package:
            need(comparable(package["name"]) not in listed, f"{label}: a package without a source carries the name of a package that ADR 0044 lists")
            need("checksum" not in package, f"{label}: a package without a source has a checksum")
        else:
            need(package["source"] == CRATES_IO, f"{label}: the source in the lock file is not crates.io")
            need("checksum" in package, f"{label}: no checksum in the lock file")
        need(label not in seen, f"{label}: the lock file lists this package more than once")
        seen.add(label)
        if "source" in package:
            outside[label] = package["checksum"]
    differ = sorted({label for label, _ in outside.items() ^ packages.items()})
    need(not differ, f"lock file and record differ: {', '.join(differ)}")


def variables(target, version):
    """Return the only variables that a build may have, with the values that the record must hold. No variable of the C compiler is set."""
    return {
        "PATH": RUSTUP[target] + ":/usr/bin:/bin",
        "HOME": "{home}",
        "CARGO_HOME": "{temp}/cargo-home",
        "CARGO_TARGET_DIR": "{temp}/target",
        "RUSTUP_TOOLCHAIN": version,
        "AWS_LC_SYS_USE_SYSTEM_" + target.replace("-", "_"): "0",
        "CC_ENABLE_DEBUG_OUTPUT": "1",  # Only prints: the output of a build script then shows each command of the C compiler.
    }


def builds(record, folder, target, version):
    """Return the builds of the record for the target, once their configuration, command lines and variables are those that the script allows."""
    found = [build for build in record["build"] if build["target"] == target]
    need(found and target in record["target"], f"the record has no build for {target}")
    need(record["target"][target]["configuration"] == {}, f"{target}: the record holds a Cargo configuration key")
    need(record["placeholders"] == PLACEHOLDERS, "the record does not define {home} and {temp} as the script fills them")
    allowed, named = variables(target, version), record["target"][target]["environment"]
    differ = sorted({name for name, _ in allowed.items() ^ named.items()})
    need(not differ, f"{target}: the variables of the record are not those that the script allows (to move the toolchain: remove the entries on main, change rust-toolchain.toml, add a new record and a new entry): {', '.join(differ)}")
    for build in found:
        for command in ("fetch", "build", "test"):
            fixed = f"cargo {command} --manifest-path {folder}/Cargo.toml"
            if command == "fetch":
                fixed += f" --locked --target {target}"
            else:
                fixed += f" --workspace --locked --offline --target {target} --message-format=json"
            option = build[command].removeprefix(fixed)
            need(build[command].startswith(fixed) and (not option or command != "fetch" and FEATURES_OPTION.fullmatch(option)),
                 f"{target}: the script does not allow this command line for cargo {command}")
    return found


def check_provider(output):
    """Stop unless the output of the build script of aws-lc-sys shows its warnings and its compiler commands, and neither says that the jitter entropy source is left out."""
    need("cargo:warning=Building with:" in output, "the output of the build script of aws-lc-sys does not show its warnings")
    # Several compilers can run at once and mix their lines, so the define is looked for in the whole output.
    need("jitter entropy" not in output and "DISABLE_CPU_JITTER_ENTROPY" not in output, "aws-lc-sys leaves out its jitter entropy source")
    lines = output.splitlines()
    compiled = [line for line in lines if line.startswith('running: "') and '"-c"' in line]
    need(any('bcm.c"' in line for line in compiled), "the output of the build script of aws-lc-sys does not show how it compiles bcm.c")
    print("Output of the build script of aws-lc-sys:", *(line for line in lines if line.startswith("cargo:warning=")), sep="\n  ")
    show_arguments(lines)


def show_arguments(lines):
    """Print each distinct list of compiler arguments once, complete and in the order given, with the files that got it. The object file and a source file at the end are replaced by a name, so that files with equal lists share one."""
    lists = {}
    for line in lines:
        if line.startswith("running: ") and '"-c"' in line:
            words, files = re.findall(r'(?:"(?:[^"\\]|\\.?)*(?:"|$)|[^\s"])+', line.removeprefix("running: ")), []
            for index, word in enumerate(words[:-1]):
                if word == '"-o"':
                    words[index + 1] = "{object}"
            if words[-1].endswith(SOURCES):
                files, words[-1] = [words[-1]], "{file}"
            lists.setdefault(" ".join(words), []).extend(files)
    for arguments, files in lists.items():
        print(f"  compiler arguments: {arguments}", *(f"    {file}" for file in files), sep="\n")


def check_features(manifests, command_lines):
    """Stop when a manifest (path to bytes) or a command line gives rustls other features than ADR 0044, "Every build", fixes. The features and the build profile of the packages of the provider stay with the review of the entry. The log of the job shows them only in runs after the entry is on main, so they can be judged only after admission or in a later review."""
    documents = {path: parse(data, path) for path, data in manifests.items()}

    def dependencies(document):
        for table in (document, document.get("workspace", {}), *document.get("target", {}).values()):
            for kind, listed in table.items():
                if kind.replace("_", "-") in ("dependencies", "dev-dependencies", "build-dependencies"):
                    yield from listed.items()

    names = {"rustls"} | {name for document in documents.values() for name, value in dependencies(document) if isinstance(value, dict) and value.get("package") == "rustls"}

    def allowed(name, value):
        value = value if isinstance(value, dict) else {}
        features = set(value.get("features", []))
        if value.get("default-features") or value.get("default_features"):
            return False
        return features <= RUSTLS_FEATURES if value.get("workspace") else value.get("default-features") is False and features == RUSTLS_FEATURES

    def named(feature):
        name, slash, wanted = feature.partition("/")
        return not slash or name.removesuffix("?") not in names or wanted in RUSTLS_FEATURES

    for path, document in documents.items():
        listed = [feature for features in document.get("features", {}).values() for feature in features]
        need(all(allowed(name, value) for name, value in dependencies(document) if name in names) and all(map(named, listed)),
             f"{path}: the features of rustls are not those of ADR 0044")
    options = [feature for line in command_lines for option in FEATURES_OPTION.findall(line) for feature in option.split(",")]
    need(all(map(named, options)), "command line: the features of rustls are not those of ADR 0044")
