#!/usr/bin/env python3
"""The hosted cargo jobs for the F2/S-6 and SA/S-12 experiment crates (ADR 0054, amendment of 2026-12-25); the lock-file job also takes the crate list (amendment of 2026-12-27).

Usage, in the root folder of the checkout, on a GitHub-hosted runner only (PRD PD-152):

    python3 -I run_experiment_crates.py build MAIN BASE HEAD
    python3 -I run_experiment_crates.py lock

`build` decides for each of the two folders whether the checked-out commit may be fetched, built and tested for the target in the variable TARGET, and does that for a folder that an entry admits, as the record of the reading in that folder says. MAIN is the commit of `main` that holds the entries, BASE the tip of the base branch, or on a push the commit before it, and HEAD the head commit of the tested change. The job for macOS runs on Linux when no folder is admitted: the output `admitted` of the job for Linux says which runner it needs, and a folder that is admitted on the wrong one fails the job.

`lock` writes a new lock file for the workspace in the variable WORKSPACE to the log and commits nothing. The variable UPDATES holds the versions to set, as `name@current=new` with spaces between them.

Exit codes: 0 when no check failed, 1 when one failed or could not decide. Nothing runs after a failed check.
"""

import hashlib
import json
import os
import secrets
import subprocess
import sys
import tempfile
import traceback
from pathlib import Path

sys.path.append(str(Path(__file__).resolve().parent))  # Last, so that no module beside the script replaces one of the standard library.

import check_static_libraries as static  # noqa: E402
import experiment_crates as crates  # noqa: E402
from experiment_crates import CheckError, need  # noqa: E402

# The value of RUNNER_OS on the runner that builds for each target, and the command that lists the dynamic libraries of programs for it.
TARGETS = {"x86_64-unknown-linux-gnu": ("Linux", ["readelf", "-d", "-W"]), "aarch64-apple-darwin": ("macOS", ["otool", "-L"])}
# A build that compiles one of these packages is a build with TLS (ADR 0044, amendment of 2026-12-25).
TLS = {"rustls", "aws-lc-rs", "aws-lc-sys"}


def git(*arguments):
    """Return the output of a git command in the checkout."""
    return subprocess.run(["git", *arguments], check=True, stdout=subprocess.PIPE).stdout


def entries_at(commit):
    """Return the entries that the commit holds, or None when it holds no file of entries in the one form."""
    found = git("ls-tree", commit, "--", crates.ENTRIES).split()
    return crates.read_entries(git("cat-file", "blob", found[2].decode()) if found and found[0] == b"100644" else None)


def read(root, name):
    """Return the bytes of a file of the tested commit, or None when there is none. A file that Cargo would read with other bytes than the commit holds is refused: one behind a symbolic link, one that git changed when it checked it out, and one that is missing on the disk."""
    path = root / name
    present = os.path.lexists(path)
    if not present and not git("ls-tree", "HEAD", "--", name):
        return None
    need(os.path.realpath(path) == str(path), f"{name} is reached through a symbolic link")
    data = path.read_bytes() if present else None
    need(data == git("cat-file", "blob", f"HEAD:{name}"), f"{name} is not the file of the tested commit")
    return data


def check_place(root):
    """Make the checks that come before any command and return the version number of the toolchain."""
    need(os.environ.get("GITHUB_ACTIONS") == "true" and os.environ.get("RUNNER_ENVIRONMENT") == "github-hosted", "this is not a GitHub-hosted runner")
    crates.delete_cargo_settings(root)
    crates.refuse_cargo_configuration(root)
    return crates.toolchain(read(root, "rust-toolchain.toml") or b"")


def run(command, environment):
    """Print and run a command in the root folder of the checkout with only the given variables."""
    print("+", *command, flush=True)
    subprocess.run(command, env=environment, check=True)


def install(variables):
    """Install the pinned toolchain and return the variables for every command, filled in as `crates.PLACEHOLDERS` says."""
    temporary = tempfile.mkdtemp(dir=os.environ["RUNNER_TEMP"])
    environment = {name: value.format(home=os.environ["HOME"], temp=temporary) for name, value in variables.items()}
    print("Variables:", *(f"{name}={value}" for name, value in environment.items()), sep="\n  ")
    run(["rustup", "toolchain", "install", environment["RUSTUP_TOOLCHAIN"], "--profile", "minimal", "--no-self-update"], environment)
    run(["rustc", "-vV"], environment)
    return environment


def output_of(command, environment):
    """Print and run a command like `run` and return the finished process with its output, whatever its exit code."""
    print("+", *command, flush=True)
    return subprocess.run(command, env=environment, stdout=subprocess.PIPE, encoding="utf-8", errors="replace")


def cargo(root, command_line, environment):
    """Run a cargo command line of the record that compiles and return Cargo's messages. Every line that holds the start of a message counts as one, so that no other output can hide one. The features and profiles of the messages read so far are printed however the step ends."""
    process, messages = output_of(command_line.split(), environment), []
    try:
        for line in process.stdout.split("\n"):
            if '{"reason":' not in line:
                print(line)
                continue
            messages.append(json.loads(line))
            if messages[-1]["reason"] == "compiler-message":
                print(messages[-1]["message"]["rendered"])
        process.check_returncode()
    finally:
        show_compiled(root, messages)
    return messages


def check_lists(root, folder, target, version):
    """Make the checks of an admitted workspace that come before any command. Return its record and the builds of the record for the target."""
    crates.check_manifest(read(root, f"{folder}/Cargo.toml") or b"")
    record = crates.read_record(read(root, f"{folder}/READING.md"))
    crates.check_lock_file(read(root, f"{folder}/Cargo.lock"), record["packages"])
    builds, manifests = crates.builds(record, folder, target, version), {}
    # Files on disk, not in the commit: the file system of macOS puts folders whose names differ only in letter case into one, and finds a manifest in small letters.
    for path in sorted(path for name in crates.FOLDERS for path in (root / name).rglob("*")):
        name = path.relative_to(root).as_posix()
        need(not path.is_symlink(), f"{name} is a symbolic link")
        if path.name.lower() == "cargo.toml":
            manifests[name] = read(root, name)
    crates.check_features(manifests, [build[command] for build in builds for command in ("build", "test")])
    return record, builds


def check_downloaded(cargo_home, packages):
    """Stop unless exactly these packages were downloaded and unpacked."""
    for kind in ("cache", "src"):
        found = {path.name.removesuffix(".crate") for path in cargo_home.glob(f"registry/{kind}/*/*")}
        differ = sorted(found ^ {package.replace(" ", "-") for package in packages})
        need(not differ, f"downloaded packages ({kind}) and record differ: {', '.join(differ)}")


def own_packages(root):
    """Return the beginnings of the names that Cargo gives to the packages of the two folders."""
    return tuple(f"path+file://{root}/{folder}{end}" for folder in crates.FOLDERS for end in "/#")


def show_compiled(root, messages):
    """Print the features and the build profile that Cargo's messages report for each package from outside the two folders. No check reads them: a refusal would need a list in ADR 0044, so the review of the entry keeps them. This log exists only in runs after the entry is on main, so they can be judged only after admission or in a later review."""
    own, lines = own_packages(root), {}
    for message in (message for message in messages if isinstance(message, dict)):
        name, target = message.get("package_id"), message.get("target")
        if message.get("reason") == "compiler-artifact" and isinstance(name, str) and not name.startswith(own):
            # A program of the tests can print a line in the form of a message, so no value here has a sure type or holds only characters that can be printed.
            label = json.dumps(name.removeprefix(f"{crates.CRATES_IO}#"))[1:-1]
            kind = target.get("kind") if isinstance(target, dict) else None
            lines[f"  {label}: kind {json.dumps(kind)}, features {json.dumps(message.get('features'))}, profile {json.dumps(message.get('profile'), sort_keys=True)}"] = None
    print("Features and build profile of each outside package that Cargo compiled:", *lines, sep="\n")


def check_compiled(root, messages, compiled):
    """Stop when Cargo's messages name a package that is neither in one of the two folders nor on the list."""
    own = own_packages(root)
    listed = {f"{crates.CRATES_IO}#{package.replace(' ', '@')}" for package in compiled}
    for name in (message["package_id"] for message in messages if "package_id" in message):
        need(name.startswith(own) or name in listed, f"Cargo compiled {name}, which is not on the list of the record")


def check_tls(messages, brought, target):
    """Make the checks on what the build scripts of a build with TLS wrote (ADR 0044, amendment of 2026-12-25). `brought` holds the SHA-256 of every object file that the packages bring and of every member of their archives."""
    ran = [message for message in messages if message["reason"] == "build-script-executed"]
    provider = [message for message in ran if message["package_id"].startswith(f"{crates.CRATES_IO}#aws-lc-sys@")]
    need(provider, "the build script of aws-lc-sys did not run")
    for message in provider:
        crates.check_provider(Path(message["out_dir"]).with_name("output").read_text(errors="replace"))
    static.check_links(ran, static.check_libraries([Path(message["out_dir"]) for message in ran], brought, target))


def make(root, record, one, target, version):
    """Fetch, build and test as one build of the record says, in new folders. Nothing runs after a failed check."""
    environment = install(crates.variables(target, version))
    cargo_home, programs = Path(environment["CARGO_HOME"]), set()
    run(one["fetch"].split(), environment)
    check_downloaded(cargo_home, one["compiled"] + one["fetched"])
    tls = any(package.split()[0] in TLS for package in one["compiled"])
    if tls:
        sources, = cargo_home.glob("registry/src/*")
        static.check_object_files(sources, record["object_files"])
        brought = {*record["object_files"].values(), *static.archive_members(sources, target)}
    for command in ("build", "test"):
        # cargo test runs the build scripts and the test programs before the checks below read what it did, so a later stop does not undo what they ran; the review of the entry covers that code.
        messages = cargo(root, one[command], environment)
        check_compiled(root, messages, one["compiled"])
        if tls:
            check_tls(messages, brought, target)
        programs |= {message["executable"] for message in messages if message.get("executable")}
    if tls:
        listing = output_of([*TARGETS[target][1], *sorted(programs)], environment)
        print(listing.stdout)
        listing.check_returncode()
        static.check_programs([listing.stdout], record["target"][target]["libraries"])


def build(root, main, base, head):
    """Decide for both folders first, so that nothing is built when one of them fails the job."""
    version, target = check_place(root), os.environ["TARGET"]
    main, fork = (git(*arguments).decode().strip() for arguments in (("rev-parse", "--verify", main), ("merge-base", base, head)))
    print(f"Tested commit: {git('rev-parse', 'HEAD').decode().strip()}\nEntries: {crates.ENTRIES} of main at {main}")
    on_main, at_fork, at_head = map(entries_at, (main, fork, head))
    # A change could hide a file by a rename out of the folder, by the quoting of its name or by the `ignore` setting of a submodule.
    changed = git("diff", "--name-only", "--no-renames", "--ignore-submodules=none", "-z", fork, head).decode("utf-8", "replace").split("\0")
    need(at_head is not None or crates.ENTRIES not in changed, f"the change leaves {crates.ENTRIES} missing or in another form")
    results = {}
    for folder in crates.FOLDERS:
        touched = any(name.startswith(folder + "/") for name in changed)
        lock_file = read(root, f"{folder}/Cargo.lock")
        record = None if lock_file is None else read(root, f"{folder}/READING.md")
        results[folder], reason = crates.decide(folder, lock_file, record, on_main, at_fork, at_head, touched)
        print(f"{folder}: {'to be tested' if results[folder] == crates.BUILD else 'not tested'} for {target}: {reason}")
    for folder, result in results.items():
        need(result != crates.FAIL, f"{folder}: the change touches the folder")
    folders = [folder for folder, result in results.items() if result == crates.BUILD]
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as output:
        output.write(f"admitted={'true' if folders else 'false'}\n")
    need(not folders or os.environ["RUNNER_OS"] == TARGETS[target][0], f"{', '.join(folders)}: admitted, but this runner does not build for {target}; if an entry is new on main, run all jobs again")
    admitted = [check_lists(root, folder, target, version) for folder in folders]
    for folder, (record, builds) in zip(folders, admitted):
        for one in builds:
            make(root, record, one, target, version)
        print(f"{folder}: built and tested for {target}")


def lock(root):
    """Write the lock file of the typed workspace, with the typed versions, to the log."""
    version, folder = check_place(root), os.environ["WORKSPACE"]
    updates = crates.read_typed(folder, os.environ["UPDATES"])
    manifest_data = read(root, f"{folder}/Cargo.toml") or b""
    crates.check_manifest(manifest_data)
    if folder in crates.LOCK_ONLY:
        crates.check_list_manifest(manifest_data)
    lock_file = root / folder / "Cargo.lock"
    read(root, f"{folder}/Cargo.lock")  # A symbolic link in its place stops the job.
    lock_file.unlink(missing_ok=True)  # Cargo would keep the comment lines at the top of the old file.
    variables = {name: value for name, value in crates.variables("x86_64-unknown-linux-gnu", version).items() if name in ("PATH", "HOME", "CARGO_HOME", "RUSTUP_TOOLCHAIN")}
    variables["CARGO_REGISTRY_GLOBAL_MIN_PUBLISH_AGE"] = "21 days"  # The waiting time of the settings file that is deleted (ADR 0054, amendment of 2026-12-30, items 8 and 12).
    environment, manifest = install(variables), ["--manifest-path", f"{folder}/Cargo.toml"]
    run(["cargo", "generate-lockfile", *manifest], environment)
    for package, new in updates:
        run(["cargo", "update", *manifest, package, "--precise", new], environment)
    written = lock_file.read_bytes()
    print(f"{folder}/Cargo.lock, SHA-256 {hashlib.sha256(written).hexdigest()}:\n{written.decode()}")


def main(arguments):
    """Run the job that the arguments name and return the exit code.

    Text of the tested branch can be in the log, and a process that a build or a test leaves behind can still write to it when this script has ended. So the GitHub runner takes no commands from the output, from the first line to the end of the step: it would take them again only after a line with the new random token, and no such line is printed. The last lines are therefore no commands either, but have the form in which the runner writes the end of a group and an error to the log.

    Nothing else is prevented here. Such a process has the rights of the job's user, who can become root on a hosted runner. It can read the token in the memory of this script, use and change the files of the runner, the output `admitted` among them, and change what a later program of the job reads. So this script is the last step of its job, the job for macOS decides again for itself, and a green run is no proof that the conditions of ADR 0054 held.
    """
    root, failure = Path.cwd(), None
    os.dup2(1, 2)  # The runner reads the two output streams separately.
    print(f"::stop-commands::{secrets.token_hex(16)}", flush=True)
    try:
        if len(arguments) == 4 and arguments[0] == "build":
            build(root, *arguments[1:])
        elif arguments == ["lock"]:
            lock(root)
        else:
            raise CheckError("usage: run_experiment_crates.py build MAIN BASE HEAD, or run_experiment_crates.py lock")
    except (CheckError, OSError, subprocess.CalledProcessError) as error:
        failure = str(error).encode("unicode_escape").decode()  # One line that can always be printed.
    except Exception:
        traceback.print_exc()
        failure = "the script failed for a reason it does not know; see the lines above"
    print("\n##[endgroup]", flush=True)
    if failure is not None:
        print(f"##[error]{failure}", flush=True)
    return int(failure is not None)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
