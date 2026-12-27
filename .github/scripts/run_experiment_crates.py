#!/usr/bin/env python3
"""The hosted cargo jobs for the F2/S-6 and SA/S-12 experiment crates (ADR 0054, amendment of 2026-12-25).

Usage, in the root folder of the checkout, on a GitHub-hosted runner only (PRD PD-152):

    python3 -I run_experiment_crates.py build BASE HEAD
    python3 -I run_experiment_crates.py lock

`build` decides for each of the two folders whether the checked-out commit may be fetched, built and tested, for both targets at once. BASE is the tip of the base branch, or on a push the commit before it, and HEAD the head commit of the tested change. The entries come from the remote-tracking branch of `main`, which the job fetches right before it calls the script. The part that fetches, builds and tests is not here yet, so a folder that an entry admits fails the job.

`lock` writes a new lock file for the workspace in the variable WORKSPACE to the log and commits nothing. The variable UPDATES holds the versions to set, as `name@current=new` with spaces between them.

Exit codes: 0 when no check failed, 1 when one failed or could not decide. Nothing runs after a failed check.
"""

import contextlib
import hashlib
import os
import secrets
import subprocess
import sys
import tempfile
import traceback
from pathlib import Path

sys.path.append(str(Path(__file__).resolve().parent))  # Last, so that no module beside the script replaces one of the standard library.

import experiment_crates as crates  # noqa: E402
from experiment_crates import CheckError, need  # noqa: E402

NOT_TESTED = "not tested for x86_64-unknown-linux-gnu and aarch64-apple-darwin: "  # The decision does not depend on the system that makes it.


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
    crates.refuse_cargo_configuration(root)
    return crates.toolchain(read(root, "rust-toolchain.toml") or b"")


def run(command, environment):
    """Print and run a command in the root folder of the checkout with only the given variables."""
    print("+", *command, flush=True)
    subprocess.run(command, env=environment, check=True)


def install(version):
    """Install the pinned toolchain and return the variables for every cargo command, with a Cargo home that is new and empty."""
    home, temporary = os.environ["HOME"], tempfile.mkdtemp(dir=os.environ["RUNNER_TEMP"])
    environment = {"PATH": f"{home}/.cargo/bin:/usr/bin:/bin", "HOME": home, "CARGO_HOME": f"{temporary}/cargo-home", "RUSTUP_TOOLCHAIN": version}
    print("Variables:", *(f"{name}={value}" for name, value in environment.items()), sep="\n  ")
    run(["rustup", "toolchain", "install", version, "--profile", "minimal", "--no-self-update"], environment)
    run(["rustc", "-vV"], environment)
    return environment


def build(root, base, head):
    """Decide for both folders first, so that nothing is built when one of them fails the job."""
    check_place(root)
    main, fork = (git(*arguments).decode().strip() for arguments in (("rev-parse", "refs/remotes/origin/main"), ("merge-base", base, head)))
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
        print(f"{folder}: {'' if results[folder] == crates.BUILD else NOT_TESTED}{reason}")
    for folder, result in results.items():
        need(result != crates.FAIL, f"{folder}: the change touches the folder")
    for folder, result in results.items():
        need(result != crates.BUILD, f"{folder}: this script does not build yet")


def lock(root):
    """Write the lock file of the typed workspace, with the typed versions, to the log."""
    version, folder = check_place(root), os.environ["WORKSPACE"]
    updates = crates.read_typed(folder, os.environ["UPDATES"])
    crates.check_manifest(read(root, f"{folder}/Cargo.toml") or b"")
    lock_file = root / folder / "Cargo.lock"
    read(root, f"{folder}/Cargo.lock")  # Cargo would write through a symbolic link.
    lock_file.unlink(missing_ok=True)  # Cargo would keep the comment lines at the top of the old file.
    environment, manifest = install(version), ["--manifest-path", f"{folder}/Cargo.toml"]
    run(["cargo", "generate-lockfile", *manifest], environment)
    for package, new in updates:
        run(["cargo", "update", *manifest, package, "--precise", new], environment)
    written = lock_file.read_bytes()
    print(f"{folder}/Cargo.lock, SHA-256 {hashlib.sha256(written).hexdigest()}:\n{written.decode()}")


@contextlib.contextmanager
def no_runner_commands():
    """Keep the GitHub runner from taking what the job prints as commands, since text of the tested branch can be in it: the runner takes none until a line with a new random token. It reads the two output streams separately, so both become one, and that line comes after all of them. The page that shows the log still folds what follows a `##[group]`, so a group is ended there too."""
    token = secrets.token_hex(16)
    os.dup2(1, 2)
    print(f"::stop-commands::{token}", flush=True)
    try:
        yield
    except (CheckError, OSError, subprocess.CalledProcessError):
        raise
    except Exception as error:  # The text of any other exception can hold text of the branch too, so it is printed here.
        traceback.print_exc()
        raise CheckError("the script failed for a reason it does not know; see the lines above") from error
    finally:
        print(f"\n::{token}::\n::endgroup::", flush=True)


def main(arguments):
    """Run the job that the arguments name and return the exit code."""
    root = Path.cwd()
    try:
        with no_runner_commands():
            if len(arguments) == 3 and arguments[0] == "build":
                build(root, *arguments[1:])
            elif arguments == ["lock"]:
                lock(root)
            else:
                raise CheckError("usage: run_experiment_crates.py build BASE HEAD, or run_experiment_crates.py lock")
    except (CheckError, OSError, subprocess.CalledProcessError) as error:
        print(f"::error::{error}", flush=True)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
