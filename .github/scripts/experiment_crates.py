#!/usr/bin/env python3
"""Pure checks of the hosted cargo jobs for the F2/S-6 and SA/S-12 experiment crates (ADR 0054, amendment of 2026-12-25, "What the jobs check").

Reads the entries, the lock file, the record and the manifest as bytes and decides; it starts no program and opens no connection. run_experiment_crates.py calls it. `read_entries` and `decide` return what they find; every other check raises CheckError with its reason, also when it cannot decide.
"""

import hashlib
import os
import re
import tomllib

FOLDERS = ("experiments/F2-S-6", "experiments/SA-S-12")
ENTRIES = ".github/experiment-crates.toml"
BUILD, PASS, FAIL = "build", "pass", "fail"
SHA256 = re.compile(r"[0-9a-f]{64}")
VERSION = re.compile(r"[0-9]+\.[0-9]+\.[0-9]+")
FULL_VERSION = re.compile(VERSION.pattern + r"(-[0-9A-Za-z.-]+)?(\+[0-9A-Za-z.-]+)?")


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


def read_typed(folder, updates):
    """Return the arguments (name@current, new) for each `cargo update` from the typed text `name@current=new ...`, none of which can be an option of cargo."""
    need(folder in FOLDERS, "the typed workspace is not one of the two")
    result = []
    for item in updates.split():
        name, _, versions = item.partition("@")
        current, _, new = versions.partition("=")
        need(re.fullmatch(r"[A-Za-z][A-Za-z0-9_-]*", name), f"{item!r}: not a package name")
        need(FULL_VERSION.fullmatch(current) and FULL_VERSION.fullmatch(new), f"{item!r}: not two full version numbers")
        result.append((f"{name}@{current}", new))
    return result
