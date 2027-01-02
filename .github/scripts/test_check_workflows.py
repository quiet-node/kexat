"""Tests for check_workflows.py, each case built as a commit in a temporary git repository, and tests of harness.yml itself.

Commit hashes in the fixtures are built at run time, so this file holds no fixed hash.
"""

import ast
import io
import json
import os
import re
import subprocess
import sys
import tempfile
import textwrap
import tokenize
import tomllib
import unittest
import unittest.mock
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import test_check_allowlist as lists  # noqa: E402
import test_check_fetched as fetched  # noqa: E402

CHECK = Path(__file__).resolve().with_name("check_workflows.py")
HARNESS = Path(__file__).resolve().parents[1] / "workflows" / "harness.yml"
START_CARGO = Path(__file__).resolve().parent / "start_cargo.sh"
LOCK_FILE = HARNESS.with_name("experiment-lockfile.yml")
REF = "".join("0123456789abcdef"[i % 16] for i in range(7, 47))
OTHER_REF = "".join("0123456789abcdef"[i % 16] for i in range(3, 43))
CALLER_PATH = ".github/workflows/keel-pr-check.yml"
SETTINGS_PATH = ".claude/settings.json"
EXPERIMENT_HEAD = """\
name: Harness
on:
  pull_request:
    types: [opened, synchronize, reopened, edited]
  push:
    branches: [main]
permissions:
  contents: read
cache-mode: none
concurrency:
  group: ${{ github.workflow }}-${{ github.event.pull_request.number || github.run_id }}
  cancel-in-progress: ${{ github.event_name == 'pull_request' }}
env:
  PYTHONDONTWRITEBYTECODE: "1"
  PYTHON_MIN: "3.11"
defaults:
  run:
    shell: bash"""
EXPERIMENT_JOB = """\
    name: experiment-tests
    needs: range
    runs-on: ubuntu-24.04
    timeout-minutes: 15
    env:
      BASE: ${{ needs.range.outputs.base }}
    steps:
      - uses: actions/checkout@PIN
        with:
          persist-credentials: false
          fetch-depth: 0
      - name: Assert the python3 version
        run: |
          python3 -I -c 'import os, re, sys
          expected = re.fullmatch(r"([0-9]+)[.]([0-9]+)", os.environ.get("PYTHON_MIN", ""))
          if expected is None:
              print("::error::PYTHON_MIN is not a MAJOR.MINOR version.")
              sys.exit(1)
          major, minor = int(expected[1]), int(expected[2])
          print("python3", sys.version.split()[0], "minimum", f"{major}.{minor}")
          if sys.version_info[:2] < (major, minor):
              print("::error::python3 is older than the minimum the harness scripts need.")
              sys.exit(1)'
      - name: Test the experiment scripts
        run: python3 -I .github/scripts/run_experiment_tests.py "$BASE\""""
LOCK_FILE_WORKFLOW = """\
name: Experiment lock file

on:
  workflow_dispatch:
    inputs:
      workspace:
        description: Folder of the workspace
        required: true
        type: choice
        options:
          - experiments/F2-S-6
          - experiments/SA-S-12
      updates:
        description: Versions to set after the lock file is made, from the tables of ADR 0044, as name@current=new with spaces between them
        required: false
        type: string

permissions:
  contents: read

defaults:
  run:
    shell: bash

jobs:
  lock-file:
    name: lock-file
    runs-on: ubuntu-24.04
    timeout-minutes: 15
    steps:
      - uses: actions/checkout@PIN
        with:
          persist-credentials: false
          ref: refs/heads/main
      - name: Copy the script as main has it
        run: |
          echo "Running the script as main has it: $(git rev-parse --verify HEAD)"
          git worktree add --quiet --detach "$RUNNER_TEMP/source" HEAD
      - uses: actions/checkout@PIN
        with:
          persist-credentials: false
      - name: Assert the python3 version
        run: python3 -I -c 'import sys; print("python3", sys.version); sys.exit(sys.version_info < (3, 11))'
      - name: Write the lock file to the log
        env:
          WORKSPACE: ${{ inputs.workspace }}
          UPDATES: ${{ inputs.updates }}
        run: python3 -I "$RUNNER_TEMP/source/.github/scripts/run_experiment_crates.py" lock
"""
FIRST_STEPS = EXPERIMENT_JOB.partition("    steps:\n")[2].partition("      - name: Test the experiment scripts\n")[0]
CRATES_RUN = """\
        run: |
          git cat-file -e "$BASE^{commit}"
          from="$BASE"
          git cat-file -e "$BASE:$SCRIPT" 2>/dev/null || from="$HEAD"
          echo "Running $SCRIPT as the commit $from has it. The base commit is $BASE; the head commit's copy runs only when the base has none (first introduction)."
          git worktree add --quiet --detach "$RUNNER_TEMP/source" "$from"
          python3 -I "$RUNNER_TEMP/source/$SCRIPT" build "$MAIN" "$BASE" "$HEAD\""""
MAIN_STEPS = f"""\
{FIRST_STEPS.partition("          fetch-depth: 0")[0]}\
          ref: refs/heads/main
      - name: Note the commit of main
        id: main
        run: |
          commit="$(git rev-parse --verify HEAD)"
          echo "commit=$commit" >> "$GITHUB_OUTPUT"
"""
CRATES_JOB = f"""\
    name: experiment-crates
    needs: range
    runs-on: ubuntu-24.04
    timeout-minutes: 30
    outputs:
      admitted: ${{{{ steps.check.outputs.admitted }}}}
    steps:
{MAIN_STEPS}{FIRST_STEPS}\
      - name: Check the experiment crates
        id: check
        env:
          MAIN: ${{{{ steps.main.outputs.commit }}}}
          BASE: ${{{{ needs.range.outputs.base }}}}
          HEAD: ${{{{ needs.range.outputs.head }}}}
          SCRIPT: .github/scripts/run_experiment_crates.py
          TARGET: x86_64-unknown-linux-gnu
{CRATES_RUN}"""
MACOS_JOB = f"""\
    name: experiment-crates-macos
    if: ${{{{ !cancelled() }}}}
    needs: [range, experiment-crates]
    runs-on: ${{{{ needs.experiment-crates.outputs.admitted == 'true' && 'macos-26' || 'ubuntu-24.04' }}}}
    timeout-minutes: 30
    steps:
{MAIN_STEPS}{FIRST_STEPS}\
      - name: Check the experiment crates
        env:
          MAIN: ${{{{ steps.main.outputs.commit }}}}
          BASE: ${{{{ needs.range.outputs.base }}}}
          HEAD: ${{{{ needs.range.outputs.head }}}}
          SCRIPT: .github/scripts/run_experiment_crates.py
          TARGET: aarch64-apple-darwin
{CRATES_RUN}"""

DOCUMENTS_STEP = """\
        id: docs
        env:
          EVENT: ${{ github.event_name }}
          BASE: ${{ steps.range.outputs.base }}
          HEAD: ${{ steps.range.outputs.head }}
        run: |
          script=.github/scripts/docs_only.py
          if [ "$EVENT" = pull_request ] && git cat-file -e "$BASE:$script" 2>/dev/null; then
            git cat-file blob "$BASE:$script" > "$RUNNER_TEMP/docs_only.py"
            python3 -I "$RUNNER_TEMP/docs_only.py" "$BASE" "$HEAD" >> "$GITHUB_OUTPUT"
          else
            echo "docs_only=false" >> "$GITHUB_OUTPUT"
          fi"""

PACKAGES_JOB = """\
    needs: range
    runs-on: ubuntu-24.04
    timeout-minutes: 10
    steps:
      - uses: actions/checkout@PIN
        with:
          persist-credentials: false
          fetch-depth: 0
      - name: Assert the python3 version
        run: |
          python3 -I -c 'import os, re, sys
          expected = re.fullmatch(r"([0-9]+)[.]([0-9]+)", os.environ.get("PYTHON_MIN", ""))
          if expected is None:
              print("::error::PYTHON_MIN is not a MAJOR.MINOR version.")
              sys.exit(1)
          major, minor = int(expected[1]), int(expected[2])
          print("python3", sys.version.split()[0], "minimum", f"{major}.{minor}")
          if sys.version_info[:2] < (major, minor):
              print("::error::python3 is older than the minimum the harness scripts need.")
              sys.exit(1)'
      - name: Take the scripts of this job as the base commit has them
        env:
          BASE: ${{ needs.range.outputs.base }}
          HEAD: ${{ needs.range.outputs.head }}
        run: |
          if ! git cat-file -e "$BASE^{commit}" || ! git cat-file -e "$HEAD^{commit}"; then echo "::error::A compared commit is not in the checkout."; exit 2; fi
          mkdir "$RUNNER_TEMP/scripts"
          for name in check_allowlist.py check_fetched.py log_text.py start_cargo.sh; do
            from=$BASE
            git cat-file -e "$BASE:.github/scripts/$name" 2>/dev/null || from=$HEAD # First introduction.
            echo "Taking $name as the commit $from has it."
            git cat-file blob "$from:.github/scripts/$name" > "$RUNNER_TEMP/scripts/$name"
          done
      - name: Refuse paths that macOS reads as another file, and licence exceptions outside deny.toml
        run: |
          none() { status=0; grep "$@" || status=$?; test "$status" -eq 1; } # An error of grep is no pass.
          git ls-files > "$RUNNER_TEMP/paths"
          none -iE '(^"?|/)\\.?deny\\.exceptions\\.toml"?$' "$RUNNER_TEMP/paths"
          none '^"' "$RUNNER_TEMP/paths"
          awk -F/ '{ path = ""; for (i = 1; i <= NF; i++) { path = path "/" $i; print path } }' "$RUNNER_TEMP/paths" | sort -u | tr '[:upper:]' '[:lower:]' | sort | uniq -d > "$RUNNER_TEMP/twice"
          cat "$RUNNER_TEMP/twice"
          test ! -s "$RUNNER_TEMP/twice"
      - name: Check the lists of packages, the manifests and the settings files
        run: python3 -I "$RUNNER_TEMP/scripts/check_allowlist.py"
      # cargo-vet reads a second spelling of this address as another registry and asks for no review of its packages. Cargo also reads packages from the table `root` of older lock files and writes `patch.unused`; no check looks at the sources there, so a lock file passes only with `version` and `package`.
      - name: Refuse a package that is not from crates.io
        run: |
          for lock in Cargo.lock fuzz/Cargo.lock .github/item-check/proof/lock.toml; do
            if [ ! -e "$lock" ]; then continue; fi
            python3 -I -c 'import sys, tomllib; lock = tomllib.load(sys.stdin.buffer); other = (lock.keys() - {"version", "package"}) | ({package.get("source") for package in lock.get("package", [])} - {None, "registry+https://github.com/rust-lang/crates.io-index"}); sys.exit(str(other) if other else 0)' < "$lock"
          done
      - name: Install the pinned toolchain
        run: rustup toolchain install --profile minimal --no-self-update
      - name: Install cargo-deny and cargo-vet
        run: |
          cd "$RUNNER_TEMP"
          curl -sSfL --proto '=https' -o deny.tar.gz https://github.com/EmbarkStudios/cargo-deny/releases/download/0.22.3/cargo-deny-0.22.3-x86_64-unknown-linux-musl.tar.gz
          curl -sSfL --proto '=https' -o vet.tar.xz https://github.com/mozilla/cargo-vet/releases/download/v0.10.5/cargo-vet-x86_64-unknown-linux-gnu.tar.xz
          sha256sum -c - <<< 'f035cdae94653ba549241b4ef9e442b35649e9f7f5c1ee462381571763a9ff8c  deny.tar.gz
          b4f365ae6acf5f4600e3d4f39102e1ea01228e8b91690ca928324a0aadc267ae  vet.tar.xz'
          mkdir tools
          tar -xzf deny.tar.gz -C tools --strip-components=1
          tar -xJf vet.tar.xz -C tools --strip-components=1
      - name: Check every package
        run: |
          root=$PWD
          start() { bash "$RUNNER_TEMP/scripts/start_cargo.sh" "$@"; }
          mkdir "$RUNNER_TEMP/empty"
          cd "$RUNNER_TEMP/empty"
          for manifest in "$root/Cargo.toml" "$root/fuzz/Cargo.toml"; do
            if [ ! -e "$manifest" ]; then continue; fi
            start "$RUNNER_TEMP/tools/cargo-deny" --workspace --manifest-path "$manifest" --config "$root/deny.toml" --locked check -D index-failure
            start "$RUNNER_TEMP/tools/cargo-vet" vet --manifest-path "$manifest" --locked --store-path "$root/supply-chain"
          done
      # The job `programs` builds them, and it waits for this one. The same two tools read their lock file, and the list of packages is compared with what a Mac builds from it. Nothing is compiled here.
      - name: Check every package of the test programs of the item check
        env:
          BASE: ${{ needs.range.outputs.base }}
          HEAD: ${{ needs.range.outputs.head }}
        run: |
          from=$BASE
          git cat-file -e "$BASE:.github/item-check/run.sh" 2>/dev/null || from=$HEAD # First introduction.
          git cat-file blob "$from:.github/item-check/run.sh" > "$RUNNER_TEMP/scripts/run.sh"
          root=$PWD
          start() { bash "$RUNNER_TEMP/scripts/start_cargo.sh" "$@"; }
          bash "$RUNNER_TEMP/scripts/run.sh" unpack "$RUNNER_TEMP/proof"
          cd "$RUNNER_TEMP/proof"
          start "$RUNNER_TEMP/tools/cargo-deny" --workspace --manifest-path Cargo.toml --config "$root/deny.toml" --locked check -D index-failure
          start "$RUNNER_TEMP/tools/cargo-vet" vet --manifest-path Cargo.toml --locked --store-path "$root/supply-chain"
          start cargo tree --workspace --locked --prefix none --target aarch64-apple-darwin --format "{p} [{f}]" | python3 -I "$RUNNER_TEMP/scripts/check_allowlist.py" build"""
RUST_JOB = """\
    needs: [range, packages]
    strategy:
      fail-fast: false
      matrix:
        # Only an answer that reads true, in any letter case, leaves the macOS legs out.
        include: ${{ fromJSON(needs.range.outputs.docs_only == 'true' && '[{"os":"ubuntu-24.04"}]' || '[{"os":"ubuntu-24.04"},{"os":"macos-15","macos":15},{"os":"macos-26","macos":26},{"os":"xcode-27","macos":27}]') }}
    runs-on: ${{ matrix.os }}
    timeout-minutes: 20
    env:
      CARGO_NET_OFFLINE: true
    steps:
      # Fail closed: a private repository, a start other than a pull request against main or a push to main, or a leg on another macOS major version, or on another Linux distribution or version, ends the job here.
      - name: Check the machine and the start of the run
        env:
          PRIVATE: ${{ github.event.repository.private }}
          EVENT: ${{ github.event_name }}
          BASE: ${{ github.base_ref }}
          REF: ${{ github.ref }}
          MACOS: ${{ matrix.macos }}
          LABEL: ${{ matrix.os }}
        run: |
          [ "$PRIVATE" = false ] || { echo "::error::The repository is not public."; exit 1; }
          if ! { [ "$EVENT" = pull_request ] && [ "$BASE" = main ]; } && ! { [ "$EVENT" = push ] && [ "$REF" = refs/heads/main ]; }; then
            echo "::error::The run starts neither from a pull request against main nor from main."
            exit 1
          fi
          if [ "$RUNNER_OS" = macOS ]; then
            version=$(sed -n '/<key>ProductVersion<\\/key>/{n;s/.*<string>\\(.*\\)<\\/string>.*/\\1/p;}' /System/Library/CoreServices/SystemVersion.plist)
            build=$(sed -n '/<key>ProductBuildVersion<\\/key>/{n;s/.*<string>\\(.*\\)<\\/string>.*/\\1/p;}' /System/Library/CoreServices/SystemVersion.plist)
            echo "macOS $version build $build"
            [ -n "$MACOS" ] && [ "${version%%.*}" = "$MACOS" ] || { echo "::error::The macOS major version is not the one this leg names."; exit 1; }
          else
            found=$(sed -n 's/^ID=//p' /etc/os-release)-$(sed -n 's/^VERSION_ID="\\(.*\\)"$/\\1/p' /etc/os-release)
            echo "Linux $found"
            [ "$found" = "$LABEL" ] || { echo "::error::The distribution and version are not the ones this leg names."; exit 1; }
          fi
      - uses: actions/checkout@PIN
        with:
          persist-credentials: false
          fetch-depth: 0
      - name: Assert the python3 version
        run: |
          python3 -I -c 'import os, re, sys
          expected = re.fullmatch(r"([0-9]+)[.]([0-9]+)", os.environ.get("PYTHON_MIN", ""))
          if expected is None:
              print("::error::PYTHON_MIN is not a MAJOR.MINOR version.")
              sys.exit(1)
          major, minor = int(expected[1]), int(expected[2])
          print("python3", sys.version.split()[0], "minimum", f"{major}.{minor}")
          if sys.version_info[:2] < (major, minor):
              print("::error::python3 is older than the minimum the harness scripts need.")
              sys.exit(1)'
      - name: Take the scripts of this job as the base commit has them
        env:
          BASE: ${{ needs.range.outputs.base }}
          HEAD: ${{ needs.range.outputs.head }}
        run: |
          if ! git cat-file -e "$BASE^{commit}" || ! git cat-file -e "$HEAD^{commit}"; then echo "::error::A compared commit is not in the checkout."; exit 2; fi
          mkdir "$RUNNER_TEMP/scripts"
          for name in check_allowlist.py check_fetched.py log_text.py start_cargo.sh; do
            from=$BASE
            git cat-file -e "$BASE:.github/scripts/$name" 2>/dev/null || from=$HEAD # First introduction.
            echo "Taking $name as the commit $from has it."
            git cat-file blob "$from:.github/scripts/$name" > "$RUNNER_TEMP/scripts/$name"
          done
      - name: Install the pinned toolchain
        run: rustup toolchain install --profile minimal --no-self-update
      - name: Fetch the packages, before anything compiles
        run: |
          mkdir "$RUNNER_TEMP/cargo-home" # Cargo does not check again what is already there.
          for manifest in Cargo.toml fuzz/Cargo.toml; do
            if [ ! -e "$manifest" ]; then continue; fi
            CARGO_NET_OFFLINE=false bash "$RUNNER_TEMP/scripts/start_cargo.sh" cargo fetch --locked --manifest-path "$manifest"
          done
      - name: Check the fetched packages
        run: |
          python3 -I "$RUNNER_TEMP/scripts/check_fetched.py" "$RUNNER_TEMP"/cargo-home/registry/src/*
          for manifest in Cargo.toml fuzz/Cargo.toml; do
            if [ ! -e "$manifest" ]; then continue; fi
            bash "$RUNNER_TEMP/scripts/start_cargo.sh" cargo metadata --locked --all-features --format-version 1 --manifest-path "$manifest" | python3 -I "$RUNNER_TEMP/scripts/check_fetched.py" graph "$RUNNER_TEMP"/cargo-home/registry/src/*
          done
      # Cargo merges the features of all that it builds together. So each package of Kexat is also checked alone: without its development dependencies, as a program is built (ADR 0013, amendment "a failed first start of SQLCipher is final"), and with them, for a package that holds tests only.
      - name: Refuse a package or a feature that is not admitted
        run: |
          tree() { bash "$RUNNER_TEMP/scripts/start_cargo.sh" cargo tree --locked --prefix none "$@"; }
          compare() { tree --format "{p} [{f}]" "$@" | python3 -I "$RUNNER_TEMP/scripts/check_allowlist.py" build; }
          compare --workspace
          members=$(tree --workspace --depth 0 --format "{p}" | cut -d " " -f 1)
          test -n "$members"
          for member in $members; do
            echo "$member alone, without and with its tests:"
            compare --package "$member" --edges no-dev
            compare --package "$member"
          done
      # A settings file of rustfmt, or one of clippy other than the root clippy.toml, could switch a check off.
      - name: Check the format
        run: |
          found=$(git ls-files -- ':(icase)*rustfmt.toml' ':(icase)*clippy.toml')
          if [ -n "$found" ] && [ "$found" != clippy.toml ]; then
            echo "::error::The repository holds a settings file that could switch the format check or a clippy lint off."
            exit 1
          fi
          bash "$RUNNER_TEMP/scripts/start_cargo.sh" cargo fmt --all --check
      - name: Run clippy
        run: bash "$RUNNER_TEMP/scripts/start_cargo.sh" cargo clippy --workspace --all-targets --locked -- -D warnings
      # It also puts both programs side by side into target/debug, where the tests of `kexat` start the `kexatd` beside it: Cargo builds the program of a package for the integration tests of that package only.
      - name: Build
        run: bash "$RUNNER_TEMP/scripts/start_cargo.sh" cargo build --workspace --locked
      - name: Test
        run: bash "$RUNNER_TEMP/scripts/start_cargo.sh" cargo test --workspace --locked"""
# Up to its first build the job of the programs is the job `rust`, but for its machine and for the step that takes the scripts.
PROGRAMS_JOB = (
    re.sub(r"(?m)^        # Only an answer .*\n        include: .*$", lambda _: """\
        # As in the job `rust`; on Linux the last steps are left out.
        include: ${{ fromJSON(needs.range.outputs.docs_only == 'true' && '[{"os":"ubuntu-24.04"}]' || '[{"os":"macos-26","macos":26}]') }}""", RUST_JOB)
    .split("      # Cargo merges the features")[0]
    .replace("Take the scripts of this job as the base commit has them", "Take the scripts of this job, from the base commit where it has them")
    .replace("check_allowlist.py check_fetched.py log_text.py", "check_allowlist.py check_compiler_commands.py check_deps.py check_fetched.py check_programs.py check_sqlcipher_build.py log_text.py package_copies.py setup_vault.py")
    .replace("        run: |\n          if ! git cat-file -e \"$BASE^{commit}\"", "          EVENT: ${{ github.event_name }}\n        run: |\n          if ! git cat-file -e \"$BASE^{commit}\"")
    .replace("          done\n      - name: Install the pinned toolchain", """\
          done
          # The item check is a folder. What a push brings to main is read with the check and the list of that same commit, which a release is built from (ADR 0054).
          from=$BASE
          if [ "$EVENT" = push ] || ! git cat-file -e "$BASE:.github/item-check" 2>/dev/null; then from=$HEAD; fi # Or first introduction.
          echo "Taking the item check as the commit $from has it."
          git archive "$from" .github/item-check | tar -x -C "$RUNNER_TEMP/scripts" --strip-components 1
      - name: Install the pinned toolchain""")
    + """\
      # For the release, which attaches them (ADR 0044, amendment of 2026-12-31, item 6). Nothing has been compiled yet, so nothing could change them.
      - name: Copy the fetched packages and compare the copies with their list
        if: runner.os == 'macOS'
        id: copies
        run: |
          code=0
          python3 -I "$RUNNER_TEMP/scripts/package_copies.py" "$RUNNER_TEMP"/cargo-home/registry/src/* "$RUNNER_TEMP/packages" || code=$?
          case $code in
            0) echo "equal=true" >> "$GITHUB_OUTPUT" ;;
            3) ;;
            *) exit "$code" ;;
          esac
      - name: Hand on the package files
        if: runner.os == 'macOS' && steps.copies.outputs.equal == 'true'
        uses: actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9 # v7.0.2
        with:
          name: packages
          path: ${{ runner.temp }}/packages
          if-no-files-found: error
          overwrite: true
          retention-days: ${{ github.event_name == 'push' && 7 || 1 }}
      # They have a lock file of their own, and a last step reads them. To copy, to fetch and to compare runs nothing of them.
      - name: Fetch and check the packages of the test programs of the item check
        if: runner.os == 'macOS'
        run: |
          bash "$RUNNER_TEMP/scripts/item-check/run.sh" unpack "$RUNNER_TEMP/proof"
          CARGO_NET_OFFLINE=false bash "$RUNNER_TEMP/scripts/start_cargo.sh" cargo fetch --locked --manifest-path "$RUNNER_TEMP/proof/Cargo.toml"
          (cd "$RUNNER_TEMP/proof" && python3 -I "$RUNNER_TEMP/scripts/check_fetched.py" "$RUNNER_TEMP"/cargo-home/registry/src/*)
          bash "$RUNNER_TEMP/scripts/start_cargo.sh" cargo metadata --locked --all-features --format-version 1 --manifest-path "$RUNNER_TEMP/proof/Cargo.toml" | python3 -I "$RUNNER_TEMP/scripts/check_fetched.py" graph "$RUNNER_TEMP"/cargo-home/registry/src/*
      # The graph of each program alone and without its tests, as the next step builds it.
      - name: Compare what each program is built from with the list of packages
        run: |
          for program in kexat kexatd; do
            bash "$RUNNER_TEMP/scripts/start_cargo.sh" cargo tree --package "$program" --locked --prefix none --edges no-dev --format "{p} [{f}]" | python3 -I "$RUNNER_TEMP/scripts/check_allowlist.py" build
          done
      - name: Refuse a program with a crate or a use of SQLite that is not recorded
        run: python3 -I "$RUNNER_TEMP/scripts/check_deps.py" bash "$RUNNER_TEMP/scripts/start_cargo.sh" cargo
      # A build runs the build scripts and the procedural macros of our own packages, and so code of the pull request in front of the checks that follow it. The lists of packages are about packages from outside and do not refuse these. Cargo names a build script here even if the manifest does not. This step does not stop source that makes the compiler or the linker start a program, for example through the name of a library in an attribute: such source is left to review.
      - name: Refuse a build script or a procedural macro in a package of Kexat
        run: bash "$RUNNER_TEMP/scripts/start_cargo.sh" cargo metadata --no-deps --locked --format-version 1 | python3 -I -c 'import json, sys; found = {package["name"] for package in json.load(sys.stdin)["packages"] for target in package["targets"] if {"custom-build", "proc-macro"} & set(target["kind"])}; sys.exit(" ".join(["::error::A build would run code of these packages:", *sorted(found)]) if found else 0)'
      # The option names one more folder in which the compiler looks for its default file, `clang.cfg`. The planted file defines a macro, and the compiler prints every macro that it knows. Without the variable the macro has to be there: a compiler that never reads the file proves nothing.
      - name: Show that the compiler of macOS follows CLANG_NO_DEFAULT_CONFIG
        if: runner.os == 'macOS'
        run: |
          mkdir "$RUNNER_TEMP/clang"
          echo "-DPLANTED_BY_A_FILE" > "$RUNNER_TEMP/clang/clang.cfg"
          macros() { env -i PATH=/usr/bin:/bin "$@" /usr/bin/cc --config-user-dir="$RUNNER_TEMP/clang" -x c -dM -E /dev/null; }
          without=$(macros)
          with=$(macros CLANG_NO_DEFAULT_CONFIG=1)
          grep PLANTED_BY_A_FILE <<< "$without" || { echo "::error::The compiler does not read the planted file even without the variable, so this step cannot show what the variable does."; exit 1; }
          grep __clang__ <<< "$with" || { echo "::error::With the variable the compiler does not print its macros."; exit 1; }
          if grep PLANTED_BY_A_FILE <<< "$with"; then echo "::error::The compiler reads the planted file in spite of the variable."; exit 1; fi
      # `-vv` shows the variables of each command and what the build scripts print, the commands of the C compiler among it, and `link-args` the command of the linker.
      - name: Build each program by a command of its own, in a new folder
        if: runner.os == 'macOS'
        run: |
          mkdir target "$RUNNER_TEMP/kexat"
          /usr/bin/cc --version
          bash "$RUNNER_TEMP/scripts/start_cargo.sh" cargo rustc --package kexatd --bin kexatd --release --locked -vv -- --print link-args 2>&1 | tee "$RUNNER_TEMP/build.txt"
          bash "$RUNNER_TEMP/scripts/start_cargo.sh" cargo build --package kexat --bin kexat --release --locked -vv --target-dir "$RUNNER_TEMP/kexat" 2>&1 | tee "$RUNNER_TEMP/build-kexat.txt"
      # The four packages are those with a test that reads a file with known answers. Nothing of them runs yet.
      - name: Build the tests with the known answers in the release profile
        if: runner.os == 'macOS'
        run: bash "$RUNNER_TEMP/scripts/start_cargo.sh" cargo test --package kexat-crypto --package kexat-files --package kexat-store --package kexat-wire --lib --test known_answers --release --locked --no-run -vv --target-dir "$RUNNER_TEMP/vectors" 2>&1 | tee "$RUNNER_TEMP/build-vectors.txt"
      # A command that holds what ADR 0045 does not name fails the job. A difference from the record does not: a pull request that changes a manifest or the lock file may not change the record with it. The step behind this one is then left out, and the release workflow looks for it.
      - name: Check the compiler commands
        if: runner.os == 'macOS'
        id: commands
        run: |
          { bash "$RUNNER_TEMP/scripts/start_cargo.sh" cargo -vV; rustc -vV; } > "$RUNNER_TEMP/versions.txt"
          code=0
          python3 -I "$RUNNER_TEMP/scripts/check_compiler_commands.py" "$RUNNER_TEMP/versions.txt" "$RUNNER_TEMP/cargo-home" kexat "$RUNNER_TEMP/build-kexat.txt" "$RUNNER_TEMP/kexat" kexatd "$RUNNER_TEMP/build.txt" "$PWD/target" vectors "$RUNNER_TEMP/build-vectors.txt" "$RUNNER_TEMP/vectors" || code=$?
          case $code in
            0) echo "equal=true" >> "$GITHUB_OUTPUT" ;;
            3) ;;
            *) exit "$code" ;;
          esac
      - name: Say that the compiler commands equal their record
        if: runner.os == 'macOS' && steps.commands.outputs.equal == 'true'
        run: echo "The compiler commands of both programs equal their record."
      # It compiles for reading only, and no code of the pull request runs: the packages of Kexat have no build script and no procedural macro, as a step above shows.
      - name: Refuse a use of an outside package that is not recorded
        if: runner.os == 'macOS'
        run: CARGO_HOME="$RUNNER_TEMP/cargo-home" bash "$RUNNER_TEMP/scripts/item-check/run.sh" workspace "$RUNNER_TEMP/item-check"
      - name: Compare the build of SQLCipher with its record
        if: runner.os == 'macOS'
        run: python3 -I "$RUNNER_TEMP/scripts/check_sqlcipher_build.py" "$RUNNER_TEMP/build.txt" "$RUNNER_TEMP/cargo-home" "$(rustc --print sysroot)"
      # These are the files that Kexat gives out: this `kexatd` is the one whose build the step above compared, and the check behind this step builds another. Nothing here runs code of the pull request.
      - name: Sign and pack the two programs
        if: runner.os == 'macOS'
        run: |
          cp target/release/kexatd "$RUNNER_TEMP/kexat/release/"
          codesign --force --sign - --options runtime "$RUNNER_TEMP/kexat/release/kexat" "$RUNNER_TEMP/kexat/release/kexatd"
          archive=kexat-$(sed -n 's/^VERSION=//p' install.sh)-aarch64-apple-darwin.tar.gz
          mkdir "$RUNNER_TEMP/archive"
          cd "$RUNNER_TEMP/archive"
          tar -czf "$archive" -C "$RUNNER_TEMP/kexat/release" kexat kexatd
          shasum -a 256 "$archive" | tee "$archive.sha256"
      # It builds both programs again, in the folder `target`, which holds SQLCipher already. It is the last check. The next step hands on the archive, and every step behind that one runs code of the pull request as a matter of course, which could change the archive, the scripts or the variables of the steps after it.
      - name: Refuse a program that holds SQLCipher or test code it may not hold
        if: runner.os == 'macOS'
        run: |
          python3 -I "$RUNNER_TEMP/scripts/check_programs.py" bash "$RUNNER_TEMP/scripts/start_cargo.sh" cargo
          # The same rules for the two files in the archive, which come from other builds.
          mkdir "$RUNNER_TEMP/packed"
          tar -xzf "$RUNNER_TEMP/archive/"*.tar.gz -C "$RUNNER_TEMP/packed"
          python3 -I - "$RUNNER_TEMP" <<'END'
          import sys
          sys.path.append(sys.argv[1] + "/scripts")
          from check_programs import check_program
          sys.exit("\\n".join(line for name in ("kexat", "kexatd") for line in check_program(name, f"{sys.argv[1]}/packed/{name}")) or None)
          END
      # For the job `install` and, from a run on main, for the release workflow, which takes it only when the whole run has succeeded. A job that is repeated replaces the archive of the attempt before.
      - name: Hand on the archive
        if: runner.os == 'macOS'
        uses: actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9 # v7.0.2
        with:
          name: programs
          path: ${{ runner.temp }}/archive
          if-no-files-found: error
          overwrite: true
          retention-days: ${{ github.event_name == 'push' && 7 || 1 }}
      # The check as the pull request has it has to refuse each forbidden test program and to allow the others. They have a procedural macro of their own, so this stands behind the archive.
      - name: Show that the item check refuses what it has to refuse
        if: runner.os == 'macOS'
        run: CARGO_HOME="$RUNNER_TEMP/cargo-home" bash .github/item-check/run.sh proof "$RUNNER_TEMP/proof-records" "$RUNNER_TEMP/proof"
      - name: Pass the known answers in the release profile
        if: runner.os == 'macOS'
        run: |
          # A build that lost its tests would pass too, so the number of those with known answers has a floor. They stand in the program `known_answers`, without a module, and in the modules named here.
          bash "$RUNNER_TEMP/scripts/start_cargo.sh" cargo test --package kexat-crypto --package kexat-files --package kexat-store --package kexat-wire --lib --test known_answers --release --locked --target-dir "$RUNNER_TEMP/vectors" | tee "$RUNNER_TEMP/answers.txt"
          awk '/^test [^ ]+ \.\.\. ok$/ && ($2 !~ /::/ || $2 ~ /(^|::)(vectors|known_answer)::/) { passed++ } END { print passed + 0, "tests with known answers passed."; exit passed < 39 }' "$RUNNER_TEMP/answers.txt"
      # `kexatd` reads the compile options of its SQLCipher whenever it opens the vault, and refuses one that is missing or forbidden (ADR 0013, amendment of 2026-12-24, item 5). The vault is empty, and the last line fails when no `kexatd` runs. Every Mac has the folder `Application Support`, so Kexat does not make it.
      - name: Make a vault with the two release programs
        if: runner.os == 'macOS'
        run: |
          mkdir -p "$RUNNER_TEMP/home/Library/Application Support"
          # The script answers the prompts for a master password. It accepts a setup without a prompt only until the code that asks for one is on main.
          python3 -I -B "$RUNNER_TEMP/scripts/setup_vault.py" env -i HOME="$RUNNER_TEMP/home" "$RUNNER_TEMP/kexat/release/kexat" setup
          pkill -x kexatd
      # The tests read programs with the tools of macOS here; the job script-tests runs them on Linux.
      - name: Test the check of the built programs on macOS
        if: runner.os == 'macOS'
        run: python3 -I -B -m unittest discover -s .github/scripts -p test_check_programs.py
      - name: Show that wrong programs are refused
        if: runner.os == 'macOS'
        run: python3 -I .github/scripts/try_wrong_programs.py bash "$RUNNER_TEMP/scripts/start_cargo.sh" cargo"""
)


def hermetic_env():
    """Return an environment that ignores the user's git configuration and hooks."""
    env = {key: value for key, value in os.environ.items() if not key.startswith("GIT_")}
    env.update(
        {
            "GIT_CONFIG_GLOBAL": os.devnull,
            "GIT_CONFIG_NOSYSTEM": "1",
            "GIT_AUTHOR_NAME": "Test Author",
            "GIT_AUTHOR_EMAIL": "author@example.invalid",
            "GIT_COMMITTER_NAME": "Test Author",
            "GIT_COMMITTER_EMAIL": "author@example.invalid",
            "LC_ALL": "C",
        }
    )
    return env


# The checks are one template: one condition and time limit, the two commits, the script as the base commit has it and its call.
CHECK_STEP = """\
      - name: {name}
        if: ${{{{ !cancelled() && steps.python.outcome == 'success' }}}}
        timeout-minutes: 5
        env:
{event}          BASE: ${{{{ needs.range.outputs.base }}}}
          HEAD: ${{{{ needs.range.outputs.head }}}}
          SCRIPT: .github/scripts/{script}
        run: |
{guard}          if ! git cat-file -e "$BASE^{{commit}}" || ! git cat-file -e "$HEAD^{{commit}}"; then echo "::error::A compared commit is not in the checkout."; exit 2; fi
          if git cat-file -e "$BASE:$SCRIPT" 2>/dev/null; then
            echo "Running $SCRIPT as the base commit $BASE has it."
            git cat-file blob "$BASE:$SCRIPT" > "$RUNNER_TEMP/check.py"
          else
            echo "Running $SCRIPT as the head commit $HEAD has it: the file is absent at the base commit (first introduction)."
            git cat-file blob "$HEAD:$SCRIPT" > "$RUNNER_TEMP/check.py"
          fi
          module=.github/scripts/log_text.py
          from="$BASE"
          git cat-file -e "$BASE:$module" 2>/dev/null || from="$HEAD"
          if [ "$from" = "$BASE" ] && ! git cat-file -e "$BASE:$SCRIPT" 2>/dev/null && [ "$(git rev-parse --verify -q "$BASE:$module")" != "$(git rev-parse --verify -q "$HEAD:$module")" ]; then
            echo "::error::$SCRIPT is not in the base commit, and $module differs between the base and the head commit: merge the change of the module first, or take the base branch in."
            exit 1
          fi
          echo "Taking $module as the commit $from has it."
          git cat-file blob "$from:$module" > "$RUNNER_TEMP/log_text.py"
          python3 -I "$RUNNER_TEMP/check.py" {call}
"""
BOTH = '"$BASE" "$HEAD"'
PR_GUARD = """\
          if [ "$EVENT" != pull_request ]; then
            echo "A push to main has no pull request description to check."
            exit 0
          fi
"""
CHECKS = (
    ("Check commit messages and sign-offs", "check_commits.py", BOTH),
    ("Scan the added lines and messages for secrets", "check_secrets.py", BOTH),
    ("Lint the added lines", "lint_text.py", BOTH),
    ("Check the pull request description and class", "check_pr_body.py", '"$GITHUB_EVENT_PATH" ' + BOTH),
    ("Check that no gate evidence is removed or weakened", "check_gate_evidence.py", BOTH),
    ("Check the workflows and the Keel pin", "check_workflows.py", '"$HEAD"'),
    ("Check that every entry is a regular file", "check_file_modes.py", '"$HEAD"'),
)
# The checkout and the Python assert have no condition: every check reads the checkout, and its condition reads the assert's outcome.
INSTALL_JOB = """\
    needs: [range, programs]
    strategy:
      fail-fast: false
      matrix:
        os: ${{ fromJSON(needs.range.outputs.docs_only == 'true' && '["ubuntu-24.04"]' || '["macos-15","xcode-27"]') }}
    runs-on: ${{ matrix.os }}
    timeout-minutes: 10
    steps:
      - uses: actions/checkout@PIN
        with:
          persist-credentials: false
          fetch-depth: 0
      - name: Take the scripts of this job, from the base commit where it has them
        if: runner.os == 'macOS'
        env:
          BASE: ${{ needs.range.outputs.base }}
          HEAD: ${{ needs.range.outputs.head }}
        run: |
          if ! git cat-file -e "$BASE^{commit}" || ! git cat-file -e "$HEAD^{commit}"; then echo "::error::A compared commit is not in the checkout."; exit 2; fi
          mkdir "$RUNNER_TEMP/scripts"
          for name in setup_vault.py use_vault.py; do
            from=$BASE
            git cat-file -e "$BASE:.github/scripts/$name" 2>/dev/null || from=$HEAD # First introduction.
            echo "Taking $name as the commit $from has it."
            git cat-file blob "$from:.github/scripts/$name" > "$RUNNER_TEMP/scripts/$name"
          done
      - name: Take the archive of the job programs
        if: runner.os == 'macOS'
        uses: actions/download-artifact@9000827ccba6bdab643e8b6fd33ac0654aef8333 # v8.0.2
        with:
          name: programs
          path: ${{ runner.temp }}/archive
      - name: Install with install.sh, set up a vault and use each command
        if: runner.os == 'macOS'
        run: |
          cd "$RUNNER_TEMP"
          release=www/quiet-node/kexat/releases/download/$(sed -n 's/^VERSION=//p' "$GITHUB_WORKSPACE/install.sh")
          mkdir -p curl "$release"
          mv archive/* "$release"
          openssl req -x509 -newkey rsa:2048 -nodes -days 1 -subj /CN=github.com -addext subjectAltName=DNS:github.com -keyout key.pem -out cert.pem
          python3 -I -m http.server 8443 --bind 127.0.0.1 --directory www --tls-cert cert.pem --tls-key key.pem &
          trap 'kill %1' EXIT
          printf 'connect-to = "github.com:443:127.0.0.1:8443"\\ncacert = "%s"\\nretry = 5\\nretry-connrefused\\n' "$RUNNER_TEMP/cert.pem" > curl/.curlrc
          python=$(command -v python3) # The shortened PATH below may not hold it.
          export PATH=/usr/bin:/bin:/usr/sbin:/sbin
          SHELL=/bin/zsh CURL_HOME=$RUNNER_TEMP/curl sh < "$GITHUB_WORKSPACE/install.sh" # The machine names bash as its shell.
          # The script answers the prompts for a master password. It accepts a setup without a prompt only until the code that asks for one is on main.
          "$python" -I -B "$RUNNER_TEMP/scripts/setup_vault.py" zsh -ic 'kexat setup' # A new shell that reads ~/.zshrc, as a new Terminal window does.
          pgrep -x kexatd # Fails when none runs.
          "$python" -I -B "$RUNNER_TEMP/scripts/use_vault.py" # It ends kexatd."""

# The whole release workflow.
RELEASE = """\
# Publishes Kexat 0.0.2 as a pre-release when its tag is pushed. The tag goes on the commit on `main` that brings the version number, never on an earlier one (ADR 0045, amendment of 2027-01-02 on the compiler commands, item 7). A later version needs its own tag here first (ADR 0059, amendments of 2027-01-01 and 2027-01-02; ADR 0054, amendment of 2027-01-01, the programs for the release).
name: Release

on:
  push:
    tags: ['v0.0.2']

permissions: {}

cache-mode: none

defaults:
  run:
    shell: bash

jobs:
  publish:
    runs-on: ubuntu-24.04
    timeout-minutes: 5
    permissions:
      actions: read # Reads the run and its archive.
      contents: write # Creates the release.
    env:
      GH_TOKEN: ${{ github.token }}
      GH_REPO: ${{ github.repository }}
    steps:
      - name: Take the archive that the run on main has checked
        run: |
          # A signed tag is an object of its own, so the tag is resolved to its commit here.
          commit=$(gh api "repos/$GITHUB_REPOSITORY/commits/$GITHUB_REF" --jq .sha)
          run=$(gh run list --workflow harness.yml --branch main --event push --commit "$commit" --status success --limit 1 --json databaseId --jq '.[].databaseId')
          [ -n "$run" ] || { echo "::error::The Harness workflow has no successful run on main for the commit $commit."; exit 1; }
          # Success of the run alone does not show that an archive was made, or that the compiler commands and the package files equal their records, so the three steps that do are looked up.
          handed_on=$(gh run view "$run" --json jobs --jq '[.jobs[] | select(.name | startswith("programs")) | .steps[] | select((.name == "Hand on the archive" or .name == "Hand on the package files" or .name == "Say that the compiler commands equal their record") and .conclusion == "success")] | length')
          [ "$handed_on" = 3 ] || { echo "::error::The run $run has built no programs, or their compiler commands or the package files are not those of the record."; exit 1; }
          echo "Taking the archive of run $run."
          gh run download "$run" --name programs --dir archive
          cd archive
          archive=kexat-$GITHUB_REF_NAME-aarch64-apple-darwin.tar.gz
          sha256sum "$archive" | tee "$RUNNER_TEMP/sum"
          cmp "$RUNNER_TEMP/sum" "$archive.sha256"
          # The list is that of the tagged commit, so the signature of the tag covers it (ADR 0044, amendment of 2026-12-31, item 6).
          packages=kexat-$GITHUB_REF_NAME-packages
          gh api "repos/$GITHUB_REPOSITORY/contents/.github/package-copies.sha256?ref=$commit" --header "Accept: application/vnd.github.raw" > "$packages.sha256"
          gh run download "$run" --name packages --dir "$RUNNER_TEMP/$packages"
          (cd "$RUNNER_TEMP/$packages" && find . -type f -printf '%P\\n' | LC_ALL=C sort | xargs sha256sum) | cmp - "$packages.sha256"
          tar -cf "$packages.tar" -C "$RUNNER_TEMP" "$packages"
      - name: Publish the pre-release
        run: |
          cat > "$RUNNER_TEMP/notes.md" <<'END'
          This is a trial version of Kexat. It saves logins on your Mac, and you use it in Terminal. **Made-up secrets only: do not save a real one.** These protections are missing.

          ### Other programs and other people

          - A program that runs in your macOS account, an AI agent too, can catch your master password while you type it. With the password it can read, add, change and delete every login.
          - Without the password, such a program can still copy or delete your vault.
          - It can set up a vault where none exists.
          - It can stop Kexat and replace it.
          - Kexat has no macOS account of its own. It runs in yours.
          - Kexat never asks for an administrator password, not even for an install or an update.
          - Kexat shows passwords over Remote Login too, to whoever knows the master password.
          - A password that Kexat has shown stays in the Terminal window and its scrollback.
          - Nothing limits how much a program saves, changes or deletes.

          ### Your files on a stolen Mac or in a backup

          - Whoever has both files of your vault, the key file and the database, can try master passwords without any limit. Choose a long one that is not in common use.
          - Kexat does not compare your master password with lists of common passwords.
          - Kexat does not check whether FileVault is on. Without FileVault, whoever gets your switched-off Mac gets both files.
          - Kexat does not leave your vault out of Time Machine. A backup holds both files, and that copy opens on any Mac with the master password that the vault had.
          - Kexat does not check whether automatic login is off. With automatic login, whoever starts your Mac can run programs in your account.

          ### Losing what you saved

          - There is no recovery key, and Kexat makes no backup.
          - If you forget the master password, everything saved is lost.
          - If the key file is lost or damaged, everything saved is lost.
          - You cannot change the master password.
          - Kexat cannot undo a change or a delete. It keeps no earlier versions.
          - After a change or a delete, the old password can still be in the database file, in snapshots and in backups, still encrypted.
          - Version 0.1 and later do not open this vault.

          ### Changes that go unnoticed

          - There is no log.
          - Kexat does not notice when somebody puts back an older copy of your vault, or one older page of it.
          - It does not tell you when a saved value has changed.

          ### Installing and updating

          - Nothing checks the install script before it runs.
          - The checksum finds a damaged download, not a replaced one.
          - No signature shows who made these programs.
          - The programs are not notarized by Apple, and macOS does not ask before their first start.
          - Kexat does not look for updates.

          ### Not there or not finished

          - There is no Touch ID.
          - There is nothing for AI agents.
          - There is no import, and there are no API keys.
          - The review of how Kexat encrypts is not finished.

          It needs a Mac with Apple silicon and macOS 15 or later. Install it with this line in Terminal:

              curl -fsSL https://raw.githubusercontent.com/quiet-node/kexat/main/install.sh | sh

          Kexat is free software under the GNU Affero General Public License, version 3 only. It is not independently audited, comes with no warranty (AGPL-3.0, sections 15 and 16) and is used at your own risk.
          END
          echo "The outside packages of this build, for a build without crates.io: \\`kexat-$GITHUB_REF_NAME-packages.tar\\`, with their checksums beside it." >> "$RUNNER_TEMP/notes.md"
          echo "The source of this build: https://github.com/$GITHUB_REPOSITORY/tree/$GITHUB_REF_NAME" >> "$RUNNER_TEMP/notes.md"
          gh release create "$GITHUB_REF_NAME" archive/* --verify-tag --prerelease --title "Kexat $GITHUB_REF_NAME (trial, made-up secrets only)" --notes-file "$RUNNER_TEMP/notes.md"
"""

CHECKS_JOB = (
    "    name: checks\n    needs: range\n    runs-on: ubuntu-24.04\n    timeout-minutes: 45\n    steps:\n"
    + FIRST_STEPS.replace("      - name: Assert the python3 version\n", "      - name: Assert the python3 version\n        id: python\n")
    + "".join(
        CHECK_STEP.format(
            name=name,
            script=script,
            call=call,
            event="          EVENT: ${{ github.event_name }}\n" if script == "check_pr_body.py" else "",
            guard=PR_GUARD if script == "check_pr_body.py" else "",
        )
        for name, script, call in CHECKS
    )
).rstrip("\n")


# Each step before the last one counts for the last: the package is checked before anything of it is unpacked, and nothing of it runs but the one library file.
SEAL_JOB = (
    """\
    name: seal-check
    needs: range
    runs-on: ubuntu-24.04
    timeout-minutes: 10
    env:
      PACKAGE: pool/main/libs/libsodium/libsodium23_1.0.18-1ubuntu0.24.04.1_amd64.deb
      PACKAGE_SIZE: 161290
      PACKAGE_SHA256: 74d6f8fbd65f7f71b6f4f4223bef5fb57c1c14cd4e9ce788ead2b88e8c3ee236
      LIBRARY: usr/lib/x86_64-linux-gnu/libsodium.so.23.3.0
    steps:
"""
    + FIRST_STEPS
    + """\
      - name: Download the package and check it
        run: |
          deb="$RUNNER_TEMP/libsodium.deb"
          get() { curl --fail --silent --show-error --location --proto '=https' --proto-redir '=https' --retry 2 --max-time 60 --max-filesize "$PACKAGE_SIZE" --output "$deb" "$1/$PACKAGE"; }
          get https://archive.ubuntu.com/ubuntu || get https://snapshot.ubuntu.com/ubuntu/20261230T000000Z
          test "$(stat -c %s "$deb")" = "$PACKAGE_SIZE" || { echo "::error::The package does not have its pinned size."; exit 1; }
          printf '%s  %s\\n' "$PACKAGE_SHA256" "$deb" | sha256sum --check --strict -
      - name: Unpack the package
        run: dpkg-deb --extract "$RUNNER_TEMP/libsodium.deb" "$RUNNER_TEMP/libsodium"
"""
    + re.sub(
        r"(?m)^        (?:if|timeout-minutes): .*\n", "",
        CHECK_STEP.format(
            name="Check the two seals", script="seal_known_answers.py", event="", guard="",
            call='"$RUNNER_TEMP/libsodium/$LIBRARY" .',
        ),
    )
).rstrip("\n")


# The one required check of the branch rules. Without "if: always()" GitHub would skip it when a needed job fails, and a skipped check counts as passed.
REQUIRED_JOB = """\
    name: required
    if: always()
    needs: [range, checks, script-tests, experiment-tests, experiment-crates, experiment-crates-macos, packages, rust, programs, install, seal-check]
    runs-on: ubuntu-24.04
    timeout-minutes: 5
    steps:
      - name: Fail unless every needed job succeeded
        env:
          RESULTS: ${{ toJSON(needs.*.result) }}
        run: |
          echo "$RESULTS"
          jq -e 'length == 11 and all(. == "success")' <<< "$RESULTS\""""

ENV = hermetic_env()


def members_of_workspace(root):
    """Return what Cargo says of each member of the workspace at root.

    Cargo names the members, so a package that joins as a path dependency counts, in any folder.
    start_cargo.sh starts it with a new Cargo home, a fixed list of variables and the pinned toolchain (ADR 0054, amendment of 2026-12-30, item 9).
    """
    with tempfile.TemporaryDirectory() as folder:
        env = ENV | {"RUNNER_TEMP": folder, "GITHUB_WORKSPACE": str(HARNESS.parents[2]), "CARGO_NET_OFFLINE": "true"}
        command = ["bash", str(START_CARGO), "cargo", "metadata", "--no-deps", "--format-version", "1", "--manifest-path", str(root.resolve() / "Cargo.toml")]
        listed = subprocess.run(command, cwd=folder, env=env, capture_output=True, check=True, timeout=60).stdout
    return json.loads(listed)["packages"]


def lints_of_packages(root):
    """Map the manifest of each member of the workspace at root to its [lints] table, or None without one."""
    manifests = sorted(Path(package["manifest_path"]) for package in members_of_workspace(root))
    return {
        manifest.relative_to(root.resolve()).as_posix(): tomllib.loads(manifest.read_text(encoding="utf-8")).get("lints")
        for manifest in manifests
    }


DENIED = (
    "unwrap_used", "expect_used", "panic", "unreachable", "indexing_slicing", "string_slice",
    "arithmetic_side_effects", "as_conversions", "print_stdout", "print_stderr",
)
FORBIDDEN = ("todo", "unimplemented", "dbg_macro", "allow_attributes", "allow_attributes_without_reason")
LINTS = {"rust": {"unsafe_code": "forbid"}, "clippy": {**dict.fromkeys(DENIED, "deny"), **dict.fromkeys(FORBIDDEN, "forbid")}}
# The settings that the root manifest may have. A change lists the new entry here first, then changes Cargo.toml, then takes the old
# entry out, each in its own pull request, since Keel refuses the two files together (AGENTS.md section 12).
ROOT_SETTINGS = (
    {"lints": LINTS, "profile": None},
    # The settings of the release build (ADR 0044, the amendment of 2026-12-31 with that name).
    {"lints": LINTS, "profile": {"release": {"opt-level": 3, "debug-assertions": False, "overflow-checks": False, "panic": "abort", "codegen-units": 1}}},
    # The same, with Argon2id optimised in development builds, because the tests start those (ADR 0044, the amendment of 2027-01-02 with that name).
    {"lints": LINTS, "profile": {"release": {"opt-level": 3, "debug-assertions": False, "overflow-checks": False, "panic": "abort", "codegen-units": 1}, "dev": {"package": {"argon2": {"opt-level": 3}, "blake2": {"opt-level": 3}}}}},
)
# The one crate that may hold `unsafe` code (AGENTS.md section 7.1).
UNSAFE_CRATE = "crates/kexat-sys/Cargo.toml"


def wrong_lints(tables, root):
    """Return each manifest whose [lints] table is not the one it must have; root holds the levels of the workspace.

    Cargo lets a member take the levels of the workspace only as they are, so the crate with `unsafe` code states them all, with its
    three differences. The levels refuse an `unsafe` block without a comment that says why it is sound, or with more than one operation.
    They do not refuse one attribute that allows `unsafe` code in the whole crate or in a module: that is left to review.
    """
    unsafe_lints = root | {
        "rust": root["rust"] | {"unsafe_code": "deny"},
        "clippy": root["clippy"] | {"undocumented_unsafe_blocks": "forbid", "multiple_unsafe_ops_per_block": "forbid"},
    }
    return [manifest for manifest, lints in tables.items() if lints != (unsafe_lints if manifest == UNSAFE_CRATE else {"workspace": True})]


def root_settings(text):
    """Return the lint levels and the build profiles of the text of a root manifest, as JSON, which tells true from 1.

    Cargo ignores a profile in the manifest of a member.
    """
    manifest = tomllib.loads(text)
    return json.dumps({"lints": manifest["workspace"]["lints"], "profile": manifest.get("profile")}, sort_keys=True)


# The harness paths of AGENTS.md section 12, as .claude/keel.toml lists them. ADR 0047 stands for the whole folder of the records.
HARNESS_RULES = {
    "AGENTS.md", ".claude/**", ".github/**", ".cargo/**", "scripts/**", "deny.toml", "supply-chain/**",
    "third_party/ALLOWLIST.md", "rust-toolchain.toml", "clippy.toml", "docs/adr/**",
}
# Other names that the same programs, or GitHub, read in place of these files.
ALTERNATE_RULES = {"CLAUDE.md", ".deny.toml", "rust-toolchain", ".clippy.toml", "CODEOWNERS", "docs/CODEOWNERS"}


# The one source of outside crates: the lock entry of any other package names code that the workspace would have to hold.
CRATES_IO = "registry+https://github.com/rust-lang/crates.io-index"


def packages_outside_workspace(root):
    """List each tracked manifest of a package and each local package of Cargo.lock that is no member of the workspace at root.

    Cargo.lock gives no source for a package that it takes from a path, whatever table names the path, and no registry crate is needed to read it.
    The rust job builds with --locked, which refuses a lock file that does not match the manifests. It still takes an entry written by hand
    as [root], or with the path as its source, so only an entry of crates.io is taken as an outside one, and another table is listed.
    A manifest in other letter case is listed too: on the disk of a Mac it can take the place of the real one.
    """
    members = members_of_workspace(root)
    manifests = {Path(package["manifest_path"]) for package in members}
    # The root manifest excludes fuzz/ on purpose, and no code of experiments/ is part of the product.
    command = ["git", "ls-files", "-z", "--", ":(glob,icase)**/Cargo.toml", ":(exclude)experiments/", ":(exclude)fuzz/"]
    tracked = subprocess.run(command, cwd=root, env=ENV, capture_output=True, check=True, timeout=60).stdout.decode("utf-8").split("\0")[:-1]
    others = [name for name in tracked if root.resolve() / name not in manifests]
    # Cargo still reads [project], the old name of [package].
    outside = [name for name in others if Path(name).name != "Cargo.toml" or {"package", "project"} & tomllib.loads(root.joinpath(name).read_text(encoding="utf-8")).keys()]
    lock = tomllib.loads(root.joinpath("Cargo.lock").read_text(encoding="utf-8"))
    outside += [f"Cargo.lock [{table}]" for table in sorted(lock.keys() - {"version", "package", "patch"})]
    known = {(member["name"], member["version"]) for member in members}
    # Name and version speak for a member only where the entry has no source: a foreign package chooses its own.
    local = [(package["name"], package["version"]) for package in lock["package"] if package.get("source") != CRATES_IO and ("source" in package or (package["name"], package["version"]) not in known)]
    return outside + sorted(" ".join(package) for package in local)


def write_packages(root, files):
    """Write the manifests in files below root, each with an empty library beside it."""
    for name, text in files.items():
        source = Path(root, name).parent / "src"
        source.mkdir(parents=True, exist_ok=True)
        source.joinpath("lib.rs").touch()
        Path(root, name).write_text(text, encoding="utf-8")


class Repo:
    """A temporary repository whose commits are built from the index alone."""

    def __init__(self, root):
        self.root = root
        self.git("init", "-q", "-b", "main")

    def git(self, *args, stdin=None):
        return subprocess.run(
            ["git", "-c", "core.hooksPath=" + os.devnull, "-c", "commit.gpgsign=false",
             "-c", "core.ignorecase=false", "--literal-pathspecs", *args],
            cwd=self.root, env=ENV, input=stdin, capture_output=True, check=True,
        ).stdout

    def stage(self, path, data, mode="100644"):
        if isinstance(data, str):
            data = data.encode("utf-8")
        sha = self.git("hash-object", "-w", "--stdin", stdin=data).decode().strip()
        self.git("update-index", "--add", "--cacheinfo", f"{mode},{sha},{path}")

    def build(self, files):
        """Commit a tree that holds exactly FILES and return the new commit."""
        self.git("read-tree", "--empty")
        for path, data in files.items():
            if isinstance(data, tuple) and data[0] == "symlink":
                self.stage(path, data[1], mode="120000")
            elif isinstance(data, tuple) and data[0] == "submodule":
                self.git("update-index", "--add", "--cacheinfo", f"160000,{data[1]},{path}")
            else:
                self.stage(path, data)
        tree = self.git("write-tree").decode().strip()
        return self.git("commit-tree", tree, "-m", "fixture").decode().strip()


def job_text(harness, job):
    """Return the lines of one job of the harness workflow without the comments between its steps, and with PIN for the commit of the checkout action, which other tests compare."""
    lines = re.sub(r"(?m)^(?: {0,4}#[ -~]*| *)\n", "", harness)
    return re.sub(r"(?<=actions/checkout@)[0-9a-f]{40} # v[\d.]+", "PIN", re.split(r"\n  (?=[^\s#])", lines.split(f"\n  {job}:\n")[1])[0])


# The steps of the two jobs that build, up to the last check of each, and none of them runs code of the pull request. For a build this rests on the step that refuses build scripts and procedural macros, which the job `rust` does not have.
SHARED_STEPS = ["name: Check the machine and the start of the run", "uses: actions/checkout@PIN", "name: Assert the python3 version"]
FETCHED_STEPS = ["name: Install the pinned toolchain", "name: Fetch the packages, before anything compiles", "name: Check the fetched packages"]
BEFORE_THE_LAST_CHECK = {
    "rust": [*SHARED_STEPS, "name: Take the scripts of this job as the base commit has them", *FETCHED_STEPS, "name: Refuse a package or a feature that is not admitted", "name: Check the format", "name: Run clippy"],
    "programs": [
        *SHARED_STEPS,
        "name: Take the scripts of this job, from the base commit where it has them",
        *FETCHED_STEPS,
        "name: Copy the fetched packages and compare the copies with their list",
        "name: Hand on the package files",
        "name: Fetch and check the packages of the test programs of the item check",
        "name: Compare what each program is built from with the list of packages",
        "name: Refuse a program with a crate or a use of SQLite that is not recorded",
        "name: Refuse a build script or a procedural macro in a package of Kexat",
        "name: Show that the compiler of macOS follows CLANG_NO_DEFAULT_CONFIG",
        "name: Build each program by a command of its own, in a new folder",
        "name: Build the tests with the known answers in the release profile",
        "name: Check the compiler commands",
        "name: Say that the compiler commands equal their record",
        "name: Refuse a use of an outside package that is not recorded",
        "name: Compare the build of SQLCipher with its record",
        "name: Sign and pack the two programs",
        "name: Refuse a program that holds SQLCipher or test code it may not hold",
    ],
}


def steps_up_to_the_last_check(harness, job):
    """Return the first line of each step of a job up to the last one that checks. A step checks when it uses the folder with the scripts of the base commit for more than the start of Cargo or of a setup, or when it runs clippy or the format check. The script of the setup starts the built program itself, so it can only come after these checks."""
    steps = job_text(harness, job).split("\n      - ")[1:]
    checks = [place for place, step in enumerate(steps) if re.search(r"RUNNER_TEMP\W*scripts(?!/(?:start_cargo\.sh|setup_vault\.py)\b)|cargo (?:clippy|fmt)", step)]
    return [step.split("\n")[0] for step in steps[: checks[-1] + 1]]


def run_check(cwd, *args):
    result = subprocess.run(
        [sys.executable, "-I", str(CHECK), *args], cwd=cwd, env=ENV, capture_output=True, timeout=120,
    )
    return result.returncode, (result.stdout + result.stderr).decode("utf-8", "replace")


def settings(ref=REF):
    return json.dumps(
        {"extraKnownMarketplaces": {"keel": {"source": {"source": "github", "repo": "quiet-node/keel", "ref": ref}}}}
    )


def caller(ref=REF, on="\n  pull_request_target:\n    types: [opened, edited, synchronize, reopened]", uses=None):
    """The caller of PR #49; ON is the text after "on:", and None leaves the key out."""
    if uses is None:
        uses = f"    uses: quiet-node/keel/.github/workflows/pr-check.yml@{ref}\n"
    return (
        "name: Keel pull request check\n"
        + ("" if on is None else f"on:{on}\n")
        + "permissions: {}\n"
        "jobs:\n"
        "  pr-check:\n"
        "    permissions:\n"
        "      contents: read\n"
        "      issues: read\n"
        f"{uses}"
    )


def other(jobs):
    """A plain workflow on pull_request with the given jobs block."""
    return "name: Other\non:\n  pull_request:\npermissions:\n  contents: read\njobs:\n" + jobs


PLAIN_JOB = "  build:\n    runs-on: ubuntu-24.04\n    steps:\n      - name: Test ${{ matrix.os }}\n        run: echo ok\n"
EXTRA_JOB = "  extra:\n    runs-on: ubuntu-24.04\n    steps:\n"

BASE = {"README.md": "# Kexat\n", SETTINGS_PATH: settings(), ".github/workflows/harness.yml": HARNESS.read_bytes()}
WITH_CALLER = {**BASE, CALLER_PATH: caller()}

CASES = [
    # The caller is not on main yet: the check passes without it.
    ("no caller, harness only", {}, 0),
    ("no caller, no settings", {SETTINGS_PATH: None}, 0),
    ("no workflows at all", {".github/workflows/harness.yml": None}, 0),
    ("other workflow with an ordinary job", {".github/workflows/o.yml": other(PLAIN_JOB)}, 0),
    ("other workflow mentions pr-check in a comment only", {".github/workflows/o.yml": "# pr-check is Keel's.\n" + other(PLAIN_JOB)}, 0),
    # Job ids and names that report pr-check / check.
    ("job id pr-check in another workflow", {".github/workflows/o.yml": other("  pr-check:\n    runs-on: ubuntu-24.04\n")}, 1),
    ("job id pr-check in a .yaml file", {".github/workflows/o.yaml": other("  pr-check:\n    runs-on: ubuntu-24.04\n")}, 1),
    ("job id pr-check in a nested folder", {".github/workflows/sub/o.yml": other("  pr-check:\n    runs-on: ubuntu-24.04\n")}, 1),
    ("job named pr-check", {".github/workflows/o.yml": other("  x:\n    name: pr-check\n    uses: ./.github/workflows/y.yml\n")}, 1),
    ("job named pr-check / check", {".github/workflows/o.yml": other("  x:\n    name: 'pr-check / check'\n    runs-on: ubuntu-24.04\n")}, 1),
    ("job named in other case", {".github/workflows/o.yml": other("  x:\n    name: \"PR-Check / check\"\n    runs-on: ubuntu-24.04\n")}, 1),
    ("caller name with .yaml is not exempt", {CALLER_PATH: None, ".github/workflows/keel-pr-check.yaml": caller()}, 1),
    # Names that cannot be read as literal text fail closed.
    ("job name with an expression", {".github/workflows/o.yml": other("  x:\n    name: ${{ format('pr-{0}', 'check') }}\n    runs-on: ubuntu-24.04\n")}, 2),
    ("job name with an escape", {".github/workflows/o.yml": other("  x:\n    name: \"pr\\x2dcheck\"\n    runs-on: ubuntu-24.04\n")}, 2),
    ("job name as a block scalar", {".github/workflows/o.yml": other("  x:\n    name: >\n      pr-check\n    runs-on: ubuntu-24.04\n")}, 2),
    ("job name over two lines", {".github/workflows/o.yml": other("  x:\n    name: pr-\n      check\n    runs-on: ubuntu-24.04\n")}, 2),
    ("job name as an alias", {".github/workflows/o.yml": other("  x:\n    name: *n\n    runs-on: ubuntu-24.04\n")}, 2),
    ("merge key in a job", {".github/workflows/o.yml": other("  x:\n    <<: *j\n    runs-on: ubuntu-24.04\n")}, 2),
    ("quoted job id", {".github/workflows/o.yml": other("  \"pr\\u002dcheck\":\n    runs-on: ubuntu-24.04\n")}, 2),
    ("job written in flow style", {".github/workflows/o.yml": other("  x: {name: y}\n")}, 2),
    ("jobs written in flow style", {".github/workflows/o.yml": "on: push\njobs: {x: {runs-on: a}}\n"}, 2),
    ("tab in indentation", {".github/workflows/o.yml": other("  x:\n\tname: y\n")}, 2),
    ("document marker", {".github/workflows/o.yml": "---\n" + other(PLAIN_JOB)}, 2),
    ("carriage return", {".github/workflows/o.yml": other(PLAIN_JOB).replace("\n", "\r\n")}, 2),
    ("line separator hides a job in a comment", {".github/workflows/o.yml": other(PLAIN_JOB + "# note\u2028  pr-check:\u2028    runs-on: ubuntu-24.04\n")}, 2),
    ("paragraph separator hides a job in a comment", {".github/workflows/o.yml": other(PLAIN_JOB + "# note\u2029  pr-check:\u2029    runs-on: ubuntu-24.04\n")}, 2),
    ("next line hides a job in a comment", {".github/workflows/o.yml": other(PLAIN_JOB + "# note\x85  pr-check:\x85    runs-on: ubuntu-24.04\n")}, 2),
    ("vertical tab in a comment", {".github/workflows/o.yml": other(PLAIN_JOB + "# note\x0b  pr-check:\x0b    runs-on: ubuntu-24.04\n")}, 2),
    ("form feed in a comment", {".github/workflows/o.yml": other(PLAIN_JOB + "# note\x0c  pr-check:\x0c    runs-on: ubuntu-24.04\n")}, 2),
    ("file separator in a comment", {".github/workflows/o.yml": other(PLAIN_JOB + "# note\x1c  pr-check:\x1c    runs-on: ubuntu-24.04\n")}, 2),
    ("group separator in a comment", {".github/workflows/o.yml": other(PLAIN_JOB + "# note\x1d  pr-check:\x1d    runs-on: ubuntu-24.04\n")}, 2),
    ("record separator in a comment", {".github/workflows/o.yml": other(PLAIN_JOB + "# note\x1e  pr-check:\x1e    runs-on: ubuntu-24.04\n")}, 2),
    ("NUL byte in a comment", {".github/workflows/o.yml": other(PLAIN_JOB + "# note\0\n")}, 2),
    ("byte order mark at the start", {".github/workflows/o.yml": "\ufeff" + other(PLAIN_JOB)}, 2),
    ("byte order mark in a comment", {".github/workflows/o.yml": "# note\ufeff\n" + other(PLAIN_JOB)}, 2),
    ("quoted top-level key", {".github/workflows/o.yml": "\"on\": push\njobs:\n" + PLAIN_JOB}, 2),
    ("duplicate job id", {".github/workflows/o.yml": other(PLAIN_JOB + PLAIN_JOB)}, 2),
    ("no jobs key", {".github/workflows/o.yml": "name: x\non: push\n"}, 2),
    ("invalid UTF-8", {".github/workflows/o.yml": b"name: \xff\non: push\njobs:\n" + PLAIN_JOB.encode()}, 2),
    ("symlinked workflow", {".github/workflows/o.yml": ("symlink", "harness.yml")}, 2),
    ("submodule in the workflows folder", {".github/workflows/vendored": ("submodule", REF)}, 2),
    ("workflow file over 1 MiB", {".github/workflows/o.yml": other(PLAIN_JOB) + "# " + "x" * (1 << 20) + "\n"}, 2),
]

CALLER_CASES = [
    ("caller as PR 49 has it", {}, 0),
    ("caller with the comment header and blank lines of Keel's template", {CALLER_PATH: (
        "# Copy to .github/workflows/keel-pr-check.yml in the project.\n"
        "# pull_request_target runs this file from the default branch.\n"
        "name: Keel pull request check\n\n"
        "on:\n  pull_request_target:\n    types: [opened, edited, synchronize, reopened]\n\n"
        "permissions: {}\n\n"
        "jobs:\n  pr-check:\n    permissions:\n      contents: read\n      issues: read\n"
        f"    uses: quiet-node/keel/.github/workflows/pr-check.yml@{REF}\n"
    )}, 0),
    ("caller uses line with a comment", {CALLER_PATH: caller(uses=f"    uses: quiet-node/keel/.github/workflows/pr-check.yml@{REF} # v0.1.0\n")}, 0),
    ("caller with a one-word trigger", {CALLER_PATH: caller(on=" pull_request_target")}, 0),
    ("caller with a one-item trigger list", {CALLER_PATH: caller(on=" [pull_request_target]")}, 0),
    ("caller SHA differs from the settings ref", {CALLER_PATH: caller(ref=OTHER_REF)}, 1),
    ("settings ref differs from the caller SHA", {SETTINGS_PATH: settings(OTHER_REF)}, 1),
    ("caller SHA in upper case", {CALLER_PATH: caller(ref=REF.upper())}, 1),
    ("caller pinned to a tag", {CALLER_PATH: caller(uses="    uses: quiet-node/keel/.github/workflows/pr-check.yml@v0.1.0\n")}, 1),
    ("caller calls another repository", {CALLER_PATH: caller(uses=f"    uses: someone/keel/.github/workflows/pr-check.yml@{REF}\n")}, 1),
    ("caller with no uses line", {CALLER_PATH: caller(uses="    runs-on: ubuntu-24.04\n")}, 1),
    ("caller with two uses lines", {CALLER_PATH: caller() + f"  second:\n    uses: quiet-node/keel/.github/workflows/pr-check.yml@{REF}\n"}, 2),
    # Only a direct uses key of the pr-check job is the call; any other uses line fails closed.
    ("caller job runs steps and hides the call in a block scalar", {CALLER_PATH: caller(uses="    runs-on: ubuntu-24.04\n    steps:\n      - run: |\n          uses: quiet-node/keel/.github/workflows/pr-check.yml@" + REF + "\n      - run: echo pass\n")}, 2),
    ("caller job runs steps and hides the call under env", {CALLER_PATH: caller(uses="    runs-on: ubuntu-24.04\n    steps:\n      - run: echo pass\n        env:\n          uses: quiet-node/keel/.github/workflows/pr-check.yml@" + REF + "\n")}, 2),
    # The caller holds one job, pr-check, whose body is only its read permissions and the call.
    ("caller job switched off with if", {CALLER_PATH: caller(uses=f"    if: false\n    uses: quiet-node/keel/.github/workflows/pr-check.yml@{REF}\n")}, 1),
    ("caller job passes secrets", {CALLER_PATH: caller() + "    secrets: inherit\n"}, 1),
    ("caller job passes inputs", {CALLER_PATH: caller() + "    with:\n      x: y\n"}, 1),
    ("caller with a second job named check", {CALLER_PATH: caller() + "  fake:\n    name: check\n    runs-on: ubuntu-24.04\n    steps:\n      - run: echo pass\n"}, 1),
    ("caller job with write permission", {CALLER_PATH: caller().replace("      issues: read\n", "      issues: write\n")}, 1),
    ("caller job with an extra permission", {CALLER_PATH: caller().replace("      issues: read\n", "      issues: read\n      pull-requests: write\n")}, 1),
    ("caller job permissions as one value", {CALLER_PATH: caller().replace("    permissions:\n      contents: read\n      issues: read\n", "    permissions: read-all\n")}, 1),
    ("caller job permissions with a value and the read grants under it", {CALLER_PATH: caller().replace("    permissions:\n", "    permissions: write-all\n")}, 1),
    ("caller job with no permissions", {CALLER_PATH: caller().replace("    permissions:\n      contents: read\n      issues: read\n", "")}, 1),
    ("caller call in a job other than pr-check", {CALLER_PATH: caller(uses="    runs-on: ubuntu-24.04\n    steps:\n      - run: echo pass\n") + f"  other:\n    uses: quiet-node/keel/.github/workflows/pr-check.yml@{REF}\n"}, 2),
    ("caller also on pull_request", {CALLER_PATH: caller(on="\n  pull_request_target:\n  pull_request:")}, 1),
    ("caller trigger list with pull_request", {CALLER_PATH: caller(on=" [pull_request_target, pull_request]")}, 1),
    ("caller on pull_request only", {CALLER_PATH: caller(on=" pull_request")}, 1),
    ("caller on push", {CALLER_PATH: caller(on="\n  push:")}, 1),
    ("caller with no trigger", {CALLER_PATH: caller(on=None)}, 1),
    ("caller with two on keys", {CALLER_PATH: caller() + "on: push\n"}, 2),
    ("caller with a true key", {CALLER_PATH: caller() + "true: push\n"}, 1),
    ("caller with no settings file", {SETTINGS_PATH: None}, 2),
    ("settings that are not JSON", {SETTINGS_PATH: "{"}, 2),
    ("settings with a duplicate key", {SETTINGS_PATH: settings()[:-1] + ', "extraKnownMarketplaces": {}}'}, 2),
    ("settings ref that is not a full hash", {SETTINGS_PATH: settings("main")}, 2),
    ("caller and another pr-check job", {".github/workflows/o.yml": other("  pr-check:\n    runs-on: ubuntu-24.04\n")}, 1),
    # Quoted values, quoted keys, escapes and flow-style uses keys in the caller fail closed.
    ("caller uses value in single quotes", {CALLER_PATH: caller(uses=f"    uses: 'quiet-node/keel/.github/workflows/pr-check.yml@{REF}'\n")}, 2),
    ("caller uses value in double quotes", {CALLER_PATH: caller(uses=f'    uses: "quiet-node/keel/.github/workflows/pr-check.yml@{REF}"\n')}, 2),
    ("caller uses value with an escape", {CALLER_PATH: caller(uses=f'    uses: "quiet-node/keel/.github/workflows/pr-check.yml\\x40{REF}"\n')}, 2),
    ("caller step uses key in flow style", {CALLER_PATH: caller() + EXTRA_JOB + "      - {uses: attacker/action@main}\n"}, 2),
    ("caller steps as a flow sequence", {CALLER_PATH: caller() + "  extra:\n    runs-on: ubuntu-24.04\n    steps: [{uses: attacker/action@main}]\n"}, 2),
    ("caller step with a double-quoted uses key", {CALLER_PATH: caller() + EXTRA_JOB + '      - "uses": attacker/other@main\n'}, 2),
    ("caller step with a single-quoted uses key", {CALLER_PATH: caller() + EXTRA_JOB + "      - 'uses': attacker/other@main\n"}, 2),
    ("caller step with an escaped uses key", {CALLER_PATH: caller() + EXTRA_JOB + '      - "u\\x73es": attacker/other@main\n'}, 2),
    ("caller step with an escaped uses key in flow style", {CALLER_PATH: caller() + EXTRA_JOB + '      - {"u\\u0073es": attacker/other@main}\n'}, 2),
    ("caller step with a uses key in another case", {CALLER_PATH: caller() + EXTRA_JOB + "      - Uses: attacker/other@main\n"}, 2),
]


class CheckWorkflowsTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        cls.repo = Repo(Path(cls.tmp.name))

    @classmethod
    def tearDownClass(cls):
        cls.tmp.cleanup()

    def check_cases(self, base, cases):
        for name, changes, expected in cases:
            with self.subTest(name):
                files = {**base, **changes}
                commit = self.repo.build({path: data for path, data in files.items() if data is not None})
                code, output = run_check(self.repo.root, commit)
                self.assertEqual(code, expected, output)

    def test_git_error_is_not_printed_as_a_runner_command(self):
        # git quotes a bad config value, line break included, in its error text.
        config = Path(self.repo.root, ".git", "config")
        original = config.read_bytes()
        self.addCleanup(config.write_bytes, original)
        config.write_bytes(original + b'[core]\n\tcompression = "bad\\n##[add-mask]x"\n')
        code, output = run_check(self.repo.root, "HEAD")
        self.assertEqual((code, "##[" in output, len(output.splitlines())), (2, False, 1), output)
        self.assertIn("git rev-parse failed: ", output)
        self.assertIn("add-mask]x", output)

    def test_without_caller(self):
        self.check_cases(BASE, CASES)

    def test_with_caller(self):
        self.check_cases(WITH_CALLER, CALLER_CASES)

    def test_caller_at_the_repository_pin(self):
        real = (Path(__file__).resolve().parents[2] / SETTINGS_PATH).read_bytes()
        ref = json.loads(real)["extraKnownMarketplaces"]["keel"]["source"]["ref"]
        commit = self.repo.build({**BASE, SETTINGS_PATH: real, CALLER_PATH: caller(ref=ref)})
        code, output = run_check(self.repo.root, commit)
        self.assertEqual(code, 0, output)

    def test_reports_the_two_hashes(self):
        commit = self.repo.build({**WITH_CALLER, SETTINGS_PATH: settings(OTHER_REF)})
        code, output = run_check(self.repo.root, commit)
        self.assertEqual(code, 1, output)
        self.assertIn(REF, output)
        self.assertIn(OTHER_REF, output)

    def test_quoted_uses_value_names_the_quote(self):
        uses = f"    uses: 'quiet-node/keel/.github/workflows/pr-check.yml@{REF}'\n"
        commit = self.repo.build({**WITH_CALLER, CALLER_PATH: caller(uses=uses)})
        code, output = run_check(self.repo.root, commit)
        self.assertEqual(code, 2, output)
        self.assertIn("quote", output)
        self.assertNotIn("full commit hash", output)

    def test_unknown_commit_exits_2(self):
        code, output = run_check(self.repo.root, "0" * 40)
        self.assertEqual(code, 2, output)

    def test_leading_dash_argument_exits_2(self):
        code, output = run_check(self.repo.root, "-p")
        self.assertEqual(code, 2, output)

    def test_wrong_argument_count_exits_2(self):
        commit = self.repo.build(BASE)
        code, output = run_check(self.repo.root, commit, commit)
        self.assertEqual(code, 2, output)


class HarnessTest(unittest.TestCase):
    """What the harness workflow of this checkout must hold."""

    def test_the_required_job_needs_every_other_job(self):
        jobs = HARNESS.read_text(encoding="utf-8").split("\njobs:\n")[1]
        names = re.findall(r"^  ([^\s#][^:]*):", jobs, re.MULTILINE)
        required = jobs.split("\n  required:\n")[1]
        needs = re.search(r"^    needs: \[(.*)\]$", required, re.MULTILINE)[1].split(", ")
        self.assertIn("experiment-tests", needs)
        self.assertEqual(sorted([*needs, "required"]), sorted(names))
        self.assertIn(f"jq -e 'length == {len(needs)} and all(. == \"success\")'", required)
        self.assertEqual(re.sub(r"(?m)^(?: {0,6}#[ -~]*| *)\n", "", required).rstrip("\n"), REQUIRED_JOB)

    def test_the_checks_job_holds_these_lines_alone(self):
        """Anything more or less could hide a check or take away its weight: a condition, continue-on-error, a shell, a right of the job or another script."""
        lines = re.sub(r"(?m)^(?: {0,6}#[ -~]*| *)\n", "", HARNESS.read_text(encoding="utf-8"))
        job = re.split(r"\n  (?=[^\s#])", lines.split("\n  checks:\n")[1])[0]
        self.assertEqual(re.sub(r"(?<=actions/checkout@)[0-9a-f]{40} # v[\d.]+", "PIN", job), CHECKS_JOB)

    def test_the_jobs_of_the_experiment_code_hold_these_lines_alone(self):
        # A comment or a blank line does not end a YAML mapping. Inside a script "#" may be no comment, so only a line above that depth goes.
        lines = re.sub(r"(?m)^(?: {0,4}#[ -~]*| *)\n", "", HARNESS.read_text(encoding="utf-8"))
        head, jobs = lines.split("\njobs:\n")
        self.assertEqual(head, EXPERIMENT_HEAD)
        for name, expected in (("experiment-tests", EXPERIMENT_JOB), ("experiment-crates", CRATES_JOB), ("experiment-crates-macos", MACOS_JOB)):
            job = re.split(r"\n  (?=[^\s#])", jobs.split(f"\n  {name}:\n")[1])[0]
            job = re.sub(r"(?<=actions/checkout@)[0-9a-f]{40} # v[\d.]+", "PIN", job)
            with self.subTest(name):
                self.assertEqual(job, expected)

    def test_the_job_of_the_rust_checks_holds_these_lines_alone(self):
        self.assertEqual(job_text(HARNESS.read_text(encoding="utf-8"), "rust"), RUST_JOB)

    def test_the_job_of_the_programs_holds_these_lines_alone(self):
        """A step less could leave a proof out, and a changed one could build from a folder that is not new or with features that the other program switches on."""
        self.assertEqual(job_text(HARNESS.read_text(encoding="utf-8"), "programs"), PROGRAMS_JOB)

    def test_the_job_that_installs_holds_these_lines_alone(self):
        self.assertEqual(job_text(HARNESS.read_text(encoding="utf-8"), "install"), INSTALL_JOB)

    def test_the_release_workflow_holds_these_lines_alone(self):
        """Its first real run is a release, and its token can write, so a change of its start, its rights, the run it takes or the comparison is noticed here."""
        text = HARNESS.with_name("release.yml").read_text(encoding="utf-8")
        self.assertEqual(text, RELEASE)

    def test_the_job_of_the_programs_takes_its_scripts_from_the_base_commit(self):
        """A script comes from the head commit only when the base commit does not have it."""
        step = HARNESS.read_text(encoding="utf-8").split("      - name: Take the scripts of this job, from the base commit where it has them\n")[1]
        run = textwrap.dedent(step.split("        run: |\n")[1].split("      - name:")[0])
        names = re.search(r"for name in (.*); do", run)[1].split()
        for missing in (None, "start_cargo.sh", "check_fetched.py"):
            with self.subTest(missing=missing), tempfile.TemporaryDirectory() as root, tempfile.TemporaryDirectory() as temp:
                repo = Repo(Path(root))
                base = repo.build({"README.md": "x\n"} | {f".github/scripts/{name}": "base\n" for name in names if name != missing})
                head = repo.build({f".github/scripts/{name}": "head\n" for name in names} | {".github/item-check/list.toml": "head\n"})
                subprocess.run(["bash", "-eo", "pipefail", "-c", run], cwd=root, env=ENV | {"BASE": base, "HEAD": head, "EVENT": "pull_request", "RUNNER_TEMP": temp}, capture_output=True, check=True, timeout=60)
                taken = {name: Path(temp, "scripts", name).read_text() for name in names}
                self.assertEqual(taken, {name: "head\n" if name == missing else "base\n" for name in names})
        # The item check is taken as a folder. A release is built from a commit on main, so a push is read with the list of that commit.
        for event, in_base, taken in (("pull_request", True, "base\n"), ("pull_request", False, "head\n"), ("push", True, "head\n")):
            with self.subTest(event=event, in_base=in_base), tempfile.TemporaryDirectory() as root, tempfile.TemporaryDirectory() as temp:
                repo = Repo(Path(root))
                scripts, place = {f".github/scripts/{name}": "x\n" for name in names}, ".github/item-check/proof/list.toml"
                base = repo.build(scripts | ({place: "base\n"} if in_base else {}))
                head = repo.build({place: "head\n"})
                subprocess.run(["bash", "-eo", "pipefail", "-c", run], cwd=root, env=ENV | {"BASE": base, "HEAD": head, "EVENT": event, "RUNNER_TEMP": temp}, capture_output=True, check=True, timeout=60)
                self.assertEqual(Path(temp, "scripts/item-check/proof/list.toml").read_text(), taken)

    def test_another_cargo_command_in_a_job_that_builds_is_noticed(self):
        """The two texts are the recorded command lines of the two kinds of build that CI has (ADR 0013, amendment of 2026-12-24, item 3, closed inputs). Each row changes one line that starts Cargo as somebody could do it to change what is built, and the comparison with the text has to fail for all of them."""
        harness = HARNESS.read_text(encoding="utf-8")
        script = 'bash "$RUNNER_TEMP/scripts/start_cargo.sh" cargo '
        for job, recorded, command in (("rust", RUST_JOB, script + "build --workspace --locked"), ("programs", PROGRAMS_JOB, script + "rustc --package kexatd --bin kexatd --release --locked -vv")):
            before, marker, after = harness.partition(f"\n  {job}:\n")
            self.assertEqual(after.count(command + "\n") + after.count(command + " -- "), 1)
            for other in (
                command + " --config paths=[\"x\"]",
                command + " --config source.crates-io.replace-with=\"x\"",
                command + " --config target.aarch64-apple-darwin.sqlite3.rustc-link-lib=[\"x\"]",
                command + " --target-dir /x",
                command.replace(" --locked", ""),
                command.replace(script, "cargo "),
                "CFLAGS=-DX " + command,
            ):
                with self.subTest(job=job, other=other):
                    self.assertNotEqual(job_text(before + marker + after.replace(command, other, 1), job), recorded)
        # What stands after `--` goes to rustc. Only the request to print the command of the linker may stand there.
        allowed = " -- --print link-args 2>&1"
        self.assertEqual(harness.count(allowed), 1)
        for other in (" -- --print link-args -L/x 2>&1", " -- -Clinker=/x --print link-args 2>&1", " -- -L/x 2>&1"):
            with self.subTest(other=other):
                self.assertNotEqual(job_text(harness.replace(allowed, other), "programs"), PROGRAMS_JOB)

    def test_the_step_about_the_settings_file_of_the_compiler_passes_for_one_reason_only(self):
        """The step passes only for a compiler that reads the planted file without the variable and leaves it out with the variable. Each other compiler here stops it."""
        step = HARNESS.read_text(encoding="utf-8").split("      - name: Show that the compiler of macOS follows CLANG_NO_DEFAULT_CONFIG\n")[1]
        run = textwrap.dedent(step.split("        run: |\n")[1].split("      #")[0])
        reads = 'for word; do case $word in --config-user-dir=*) sed "s/^-D/#define /" "${word#*=}/clang.cfg" ;; esac; done\n'
        follows = f'echo "#define __clang__ 1"\n[ -n "$CLANG_NO_DEFAULT_CONFIG" ] && exit 0\n{reads}'
        for compiler, message in (
            (follows, ""),
            ('echo "#define __clang__ 1"\n', "does not read the planted file even without the variable"),
            (f'echo "#define __clang__ 1"\n{reads}', "reads the planted file in spite of the variable"),
            (f'[ -n "$CLANG_NO_DEFAULT_CONFIG" ] && exit 0\n{follows}', "With the variable the compiler does not print its macros"),
            (f'[ -n "$CLANG_NO_DEFAULT_CONFIG" ] && exit 1\n{follows}', None),
        ):
            with self.subTest(compiler=compiler), tempfile.TemporaryDirectory() as temp:
                program = Path(temp, "cc")
                program.write_text("#!/bin/sh\n" + compiler, encoding="utf-8")
                program.chmod(0o755)
                result = subprocess.run(["bash", "-eo", "pipefail", "-c", run.replace("/usr/bin/cc", str(program))], cwd=temp, env=ENV | {"RUNNER_TEMP": temp}, capture_output=True, text=True, timeout=60)
                self.assertEqual(result.returncode, 0 if message == "" else 1, result.stdout + result.stderr)
                self.assertEqual("::error::" in result.stdout, bool(message))
                self.assertIn(message or "", result.stdout)

    def test_only_these_steps_stand_before_the_last_check(self):
        """Code of the pull request can replace the scripts of its job, or change the variables and the path of the steps after it. So every step up to the last check is named in this list, and any other step there counts as one that runs such code, in whatever way it is written. The exact texts of the jobs already show each change. This adds the reason: whoever changes a step together with its text still has to say here that it runs no code of the pull request."""
        harness = HARNESS.read_text(encoding="utf-8")
        for job, steps in BEFORE_THE_LAST_CHECK.items():
            with self.subTest(job):
                self.assertEqual(steps_up_to_the_last_check(harness, job), steps)
        last, vault = "      - name: Refuse a program that holds SQLCipher", "          pkill -x kexatd\n"
        for old, new in (
            (last, "      - run: bash .github/scripts/x.sh\n" + last),
            (last, "      - name: Refuse a program that holds SQLCipher or test code it may not hold\n        run: target/release/kexatd\n" + last),
            (vault, vault + '          python3 -I "$RUNNER_TEMP/scripts/check_deps.py"\n'),
            (vault, vault + '          cd "${RUNNER_TEMP}"/scripts && python3 -I check_deps.py\n'),
        ):
            with self.subTest(new=new):
                self.assertEqual(harness.count(old), 1)
                self.assertNotEqual(steps_up_to_the_last_check(harness.replace(old, new), "programs"), BEFORE_THE_LAST_CHECK["programs"])

    def test_a_build_script_or_a_procedural_macro_of_kexat_stops_the_programs(self):
        """Cargo itself says what the package holds, a build script that no manifest names included. An answer that is missing stops the job too."""
        job = HARNESS.read_text(encoding="utf-8")
        step = "      - name: Refuse a build script or a procedural macro in a package of Kexat\n"
        self.assertLess(job.index(step), job.index("      - name: Build each program by a command of its own"))
        run = job.split(step)[1].split("        run: ")[1].split("\n")[0]
        manifest = '[package]\nname = "x"\nversion = "0.0.0"\nedition = "2024"\n'
        for more, files, code in (("", [], 0), ("", ["build.rs"], 1), ('build = "other.rs"\n', ["other.rs"], 1), ("[lib]\nproc-macro = true\n", [], 1), (None, [], 1)):
            with self.subTest(more=more, files=files), tempfile.TemporaryDirectory() as root, tempfile.TemporaryDirectory() as temp:
                for name, text in {"Cargo.toml": manifest + (more or ""), "src/lib.rs": "", **dict.fromkeys(files, "fn main() {}\n")}.items():
                    Path(root, name).parent.mkdir(exist_ok=True)
                    Path(root, name).write_text(text, encoding="utf-8")
                Path(temp, "scripts").mkdir()
                Path(temp, "answer").write_text("" if more is None else json.dumps({"packages": members_of_workspace(Path(root))}), encoding="utf-8")
                Path(temp, "scripts/start_cargo.sh").write_text('cat "$RUNNER_TEMP/answer"\n', encoding="utf-8")
                result = subprocess.run(["bash", "-eo", "pipefail", "-c", run], cwd=root, env=ENV | {"RUNNER_TEMP": temp}, capture_output=True, text=True, timeout=60)
                self.assertEqual(result.returncode, code, result.stderr)
                self.assertEqual(result.stderr == "::error::A build would run code of these packages: x\n", code == 1 and more is not None)

    def test_a_program_that_does_not_build_stops_the_job(self):
        """The output of one build goes through `tee`, whose success must not hide the failure of Cargo, and a folder that is there already ends the step before any build."""
        step = HARNESS.read_text(encoding="utf-8").split("      - name: Build each program by a command of its own, in a new folder\n")[1]
        run = textwrap.dedent(step.split("        run: |\n")[1].split("      - name:")[0])
        for fails, there, code, built in (("", "", 0, ["kexatd", "kexat"]), ("kexatd", "", 7, ["kexatd"]), ("kexat", "", 7, ["kexatd", "kexat"]), ("", "target", 1, []), ("", "kexat", 1, [])):
            with self.subTest(fails=fails, there=there), tempfile.TemporaryDirectory() as temp:
                Path(temp, "scripts").mkdir()
                Path(temp, "scripts/start_cargo.sh").write_text('echo "built $4"\n[ "$4" != "$FAILS" ] || exit 7\n', encoding="utf-8")
                if there:
                    Path(temp, there).mkdir()
                result = subprocess.run(["bash", "-eo", "pipefail", "-c", run], cwd=temp, env=ENV | {"RUNNER_TEMP": temp, "FAILS": fails}, capture_output=True, text=True, timeout=60)
                self.assertEqual(result.returncode, code, result.stdout + result.stderr)
                self.assertEqual(re.findall(r"(?m)^built (.*)$", result.stdout), built)

    def test_the_job_of_the_package_check_holds_these_lines_alone(self):
        lines = re.sub(r"(?m)^(?: {0,4}#[ -~]*| *)\n", "", HARNESS.read_text(encoding="utf-8"))
        job = re.split(r"\n  (?=[^\s#])", lines.split("\n  packages:\n")[1])[0]
        self.assertEqual(re.sub(r"(?<=actions/checkout@)[0-9a-f]{40} # v[\d.]+", "PIN", job), PACKAGES_JOB)

    def test_the_job_of_the_seal_check_holds_these_lines_alone(self):
        """A step more could change the library after its check, and a step less could unpack a package that nobody compared."""
        lines = re.sub(r"(?m)^(?: {0,6}#[ -~]*| *)\n", "", HARNESS.read_text(encoding="utf-8"))
        job = re.split(r"\n  (?=[^\s#])", lines.split("\n  seal-check:\n")[1])[0]
        self.assertEqual(re.sub(r"(?<=actions/checkout@)[0-9a-f]{40} # v[\d.]+", "PIN", job), SEAL_JOB)

    def test_the_settings_of_the_package_check_let_nothing_pass(self):
        """The settings files hold what ADR 0054 asks for (amendment of 2026-12-30, the package check, items 6 to 8), and no key that lets a package pass unseen."""
        root = HARNESS.parents[2]
        deny, vet, audits, cargo = (tomllib.loads((root / name).read_text(encoding="utf-8")) for name in ("deny.toml", "supply-chain/config.toml", "supply-chain/audits.toml", ".cargo/config.toml"))
        self.assertEqual(deny, {
            "graph": {"all-features": True},
            "advisories": {"yanked": "deny", "unsound": "all", "unmaintained": "all", "ignore": []},
            "licenses": {"private": {"ignore": True}, "include-dev": True, "unused-allowed-license": "allow", "allow": ["Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "CC0-1.0", "ISC", "MIT", "MPL-2.0", "Unicode-3.0", "Zlib"], "exceptions": [{"crate": "sqlcipher-src@421.0.0+sqlcipher-4.21.0-sqlite-3.54.1-libtomcrypt-1.18.2", "allow": ["blessing", "WTFPL"]}]},
            "bans": {"multiple-versions": "deny", "multiple-versions-include-dev": True, "skip": []},
            "sources": {"unknown-registry": "deny", "unknown-git": "deny", "allow-registry": ["https://github.com/rust-lang/crates.io-index"], "allow-git": []},
        })
        self.assertEqual(vet["cargo-vet"], {"version": "0.10"})
        self.assertLessEqual(vet.keys(), {"cargo-vet", "exemptions"})
        self.assertEqual(audits.keys(), {"audits"})
        self.assertEqual(tomllib.loads((root / "supply-chain/imports.lock").read_text(encoding="utf-8")), {})
        self.assertEqual(cargo, {"registry": {"global-min-publish-age": "21 days"}})
        # macOS reads `.Cargo/Config` as `.cargo/config`, a second settings file of Cargo.
        self.assertEqual([str(path.relative_to(root)) for folder in root.iterdir() if folder.name.lower() == ".cargo" for path in folder.iterdir()], [".cargo/config.toml"])

    def test_each_package_alone_gets_the_features_of_its_rows(self):
        """The step runs with the pinned Cargo on two packages of Kexat, `a` and `b`, and two from outside. Only `z` has a row, with the feature `wipe`."""
        step = HARNESS.read_text(encoding="utf-8").split("      - name: Refuse a package or a feature that is not admitted\n        run: |\n")[1].split("      - name:")[0]
        listed = HARNESS.parents[2].joinpath("third_party/ALLOWLIST.md").read_text(encoding="utf-8")
        header = next(line for line in listed.splitlines(keepends=True) if line.endswith("| Features |\n"))
        separator = "|---|---|---|---|---|---|---|\n"
        listed = re.sub(re.escape(header + separator) + r"(?:\|.*\n)*", lambda _: f"{header}{separator}| `z` | 1.0.0 | `{'0' * 64}` | no | A test | MIT | wipe |\n", listed)
        plain, wiped = 'z = "=1.0.0"\n', 'z = { version = "=1.0.0", features = ["wipe"] }\n'
        tests = "[dev-dependencies]\n"
        cases = (
            ("each has the feature", wiped, wiped, ""),
            ("only one package needs it", wiped, "", ""),
            ("only its own tests switch it on", plain + tests + wiped, "", "z 1.0.0: this build gives it the features none"),
            ("only another package switches it on", plain, wiped, "z 1.0.0: this build gives it the features none"),
            ("the same in the other order", wiped, plain, "z 1.0.0: this build gives it the features none"),
            ("its tests alone do not have it", tests + plain, wiped, "z 1.0.0: this build gives it the features none"),
            ("only the tests switch another one on", wiped + tests + wiped.replace('"wipe"', '"more"'), "", "z 1.0.0: this build gives it the features more,wipe"),
            ("only the tests need a package without a row", wiped + tests + 't = "=1.0.0"\n', "", "t 1.0.0: this build needs it, and it has no row"),
        )
        for name, first, second, message in cases:
            with self.subTest(name), tempfile.TemporaryDirectory() as folder, tempfile.TemporaryDirectory() as temp:
                root = Path(folder).resolve()
                files = {"Cargo.toml": '[workspace]\nresolver = "3"\nmembers = ["a", "b"]\n'}
                for package, rest in (("a", "[dependencies]\n" + first), ("b", "[dependencies]\n" + second), ("outside/z", "[features]\nwipe = []\nmore = []\n"), ("outside/t", "")):
                    files[package + "/Cargo.toml"] = f'[package]\nname = "{package[-1]}"\nversion = "1.0.0"\nedition = "2024"\n{rest}'
                write_packages(root, files)
                for package in ("z", "t"):
                    root.joinpath("outside", package, ".cargo-checksum.json").write_text(json.dumps({"files": {}, "package": "0" * 64}), encoding="utf-8")
                for path, text in ((".cargo/config.toml", '[source.crates-io]\nreplace-with = "outside"\n[source.outside]\ndirectory = "outside"\n'), ("third_party/ALLOWLIST.md", listed), ("rust-toolchain.toml", HARNESS.parents[2].joinpath("rust-toolchain.toml").read_text(encoding="utf-8"))):
                    root.joinpath(path).parent.mkdir(exist_ok=True)
                    root.joinpath(path).write_text(text, encoding="utf-8")
                Path(temp, "scripts").mkdir()
                for script in ("check_allowlist.py", "log_text.py", "start_cargo.sh"):
                    Path(temp, "scripts", script).write_bytes(START_CARGO.with_name(script).read_bytes())
                env = ENV | {"RUNNER_TEMP": temp, "GITHUB_WORKSPACE": str(root), "CARGO_NET_OFFLINE": "true"}
                subprocess.run(["bash", str(START_CARGO), "cargo", "generate-lockfile"], cwd=root, env=env, capture_output=True, check=True, timeout=60)
                result = subprocess.run(["bash", "-eo", "pipefail", "-c", textwrap.dedent(step)], cwd=root, env=env, capture_output=True, text=True, timeout=60)
                self.assertEqual(result.returncode, 1 if message else 0, result.stdout + result.stderr)
                self.assertIn(message, result.stdout)

    def test_a_list_of_packages_that_cannot_be_made_stops_the_job(self):
        """Otherwise the loop would run for no package, and the step would be green."""
        step = HARNESS.read_text(encoding="utf-8").split("      - name: Refuse a package or a feature that is not admitted\n        run: |\n")[1].split("      - name:")[0]
        for name, cut, code in (("it works", "echo a", 0), ("it fails", "exit 3", 3), ("it gives nothing", "exit 0", 1)):
            with self.subTest(name), tempfile.TemporaryDirectory() as folder:
                root = Path(folder)
                (root / "scripts").mkdir()
                (root / "scripts/start_cargo.sh").write_text("echo 'a v1.0.0'\n", encoding="utf-8")
                (root / "scripts/check_allowlist.py").write_text("import sys\nsys.stdin.read()\n", encoding="utf-8")
                (root / "cut").write_text(f"#!/bin/sh\ncat > /dev/null\n{cut}\n", encoding="utf-8")
                (root / "cut").chmod(0o755)
                env = ENV | {"RUNNER_TEMP": folder, "PATH": f"{folder}:{ENV['PATH']}"}
                result = subprocess.run(["bash", "-eo", "pipefail", "-c", textwrap.dedent(step)], cwd=root, env=env, capture_output=True, text=True, timeout=60)
                self.assertEqual(result.returncode, code, result.stdout + result.stderr)

    def test_the_fetch_step_fills_an_empty_home_for_each_lockfile(self):
        """Cargo does not check again what is in its home, so a home that is there stops the step. In the jobs `rust` and `programs` only this step lets Cargo use the network, and the one that fetches the packages of the test programs of the item check."""
        text = HARNESS.read_text(encoding="utf-8")
        steps = [part.split("      - name:")[0] for part in text.split("      - name: Fetch the packages, before anything compiles\n        run: |\n")[1:]]
        self.assertEqual((len(steps), len(set(steps)), text.count("CARGO_NET_OFFLINE=false")), (2, 1, 3))
        step = textwrap.dedent(steps[0])
        for fuzz, fails, code, calls in ((False, "", 0, 1), (True, "", 0, 2), (True, "Cargo.toml", 7, 1), (True, "fuzz/Cargo.toml", 7, 2)):
            with self.subTest(fuzz=fuzz, fails=fails), tempfile.TemporaryDirectory() as folder:
                root = Path(folder)
                for path, content in (("Cargo.toml", ""), ("scripts/start_cargo.sh", 'ls "$RUNNER_TEMP/cargo-home"\necho "$CARGO_NET_OFFLINE $*"\n[ "$5" != "$FAILS" ] || exit 7\n'), *([("fuzz/Cargo.toml", "")] if fuzz else [])):
                    root.joinpath(path).parent.mkdir(exist_ok=True)
                    root.joinpath(path).write_text(content, encoding="utf-8")
                command, env = ["bash", "-eo", "pipefail", "-c", step], ENV | {"RUNNER_TEMP": folder, "CARGO_NET_OFFLINE": "true", "FAILS": fails}
                result = subprocess.run(command, cwd=root, env=env, capture_output=True, text=True, timeout=60)
                self.assertEqual((result.returncode, result.stdout.splitlines()), (code, [f"false cargo fetch --locked --manifest-path {name}" for name in ("Cargo.toml", "fuzz/Cargo.toml")][:calls]))
                again = subprocess.run(command, cwd=root, env=env, capture_output=True, text=True, timeout=60)
                self.assertEqual((again.returncode, again.stdout), (1, ""))

    def test_the_step_that_checks_the_fetched_packages(self):
        """The step runs as it is, with Cargo itself and a home like the one that a fetch leaves."""
        step = textwrap.dedent(HARNESS.read_text(encoding="utf-8").split("      - name: Check the fetched packages\n        run: |\n")[1].split("      - name:")[0])
        names = ("eight", "five", "four", "one", "seven", "three-x", "top", "two")
        listed = lists.lists({"Product": [(name, "1.0.0", lists.SUM) for name in names]})
        default = {"features": fetched.FEATURES | {"default": [*fetched.FEATURES["default"], "seven"]}}
        cases = (
            ("packages as published", {}, listed, None, 0, "passed"),
            ("a changed line of the index", default, listed, None, 1, "top 1.0.0: the line of the crates.io index differs"),
            ("another licence", {}, listed.replace("MIT", "ISC"), None, 1, "top 1.0.0: the fetched package does not declare the licence"),
            ("a lockfile that does not fit its manifest", {}, listed, "Cargo.toml", 2, "error: cannot update the lock file"),
            ("the same for the fuzz package", {}, listed, "fuzz/Cargo.toml", 2, "error: cannot update the lock file"),
        )
        for title, changes, rows, broken, code, message in cases:
            with self.subTest(title), tempfile.TemporaryDirectory() as root, tempfile.TemporaryDirectory() as temp:
                root = Path(root)
                fetched.cargo_home(root, Path(temp, "cargo-home"), **changes)
                for path, content in (("fuzz/Cargo.toml", '[workspace]\n[package]\nname = "kexat-fuzz"\nversion = "0.0.0"\nedition = "2024"\n[dependencies]\nkexat-own = { path = "../crates/kexat-own" }\n'), ("fuzz/src/lib.rs", ""), ("third_party/ALLOWLIST.md", rows), ("rust-toolchain.toml", HARNESS.parents[2].joinpath("rust-toolchain.toml").read_text(encoding="utf-8"))):
                    root.joinpath(path).parent.mkdir(parents=True, exist_ok=True)
                    root.joinpath(path).write_text(content, encoding="utf-8")
                Path(temp, "scripts").mkdir()
                for script in ("check_allowlist.py", "check_fetched.py", "log_text.py", "start_cargo.sh"):
                    Path(temp, "scripts", script).write_bytes(START_CARGO.with_name(script).read_bytes())
                env = ENV | {"RUNNER_TEMP": temp, "GITHUB_WORKSPACE": str(root), "CARGO_NET_OFFLINE": "true"}
                for manifest in ("Cargo.toml", "fuzz/Cargo.toml"):
                    subprocess.run(["bash", str(START_CARGO), "cargo", "fetch", "--manifest-path", manifest], cwd=root, env=env, capture_output=True, check=True, timeout=60)
                if broken:
                    lock = root.joinpath(broken).with_name("Cargo.lock")
                    lock.write_text(lock.read_text(encoding="utf-8").replace('version = "0.', 'version = "9.'), encoding="utf-8")
                result = subprocess.run(["bash", "-eo", "pipefail", "-c", step], cwd=root, env=env, capture_output=True, text=True, timeout=120)
                self.assertEqual(result.returncode, code, result.stdout + result.stderr)
                self.assertIn(message, result.stdout + result.stderr)

    def test_the_comparison_of_features_stops_when_cargo_fails(self):
        """The step starts Cargo six times for two packages. Each start that fails makes the step red, also when it has printed a good graph."""
        step = HARNESS.read_text(encoding="utf-8").split("      - name: Refuse a package or a feature that is not admitted\n        run: |\n")[1].split("      - name:")[0]
        # These functions stand in for the start script and for the check, which has tests of its own.
        script = 'bash() { echo >> starts; echo "a v1.0.0"; echo; echo "b v1.0.0"; [ "$(wc -l < starts)" -ne "$FAILS" ]; }\npython3() { cat; }\n' + textwrap.dedent(step)
        for fails in range(8):
            with self.subTest(fails=fails), tempfile.TemporaryDirectory() as folder:
                result = subprocess.run(["bash", "-eo", "pipefail", "-c", script], cwd=folder, env=ENV | {"FAILS": str(fails)}, capture_output=True, text=True, timeout=60)
                self.assertEqual(result.returncode, 1 if fails in range(1, 7) else 0, result.stdout + result.stderr)

    def test_the_jobs_with_cargo_take_their_scripts_from_the_base_commit(self):
        """A pull request that changes one of the scripts is judged by the one it found. Only a file that the base commit lacks comes from the head commit."""
        title = "      - name: Take the scripts of this job as the base commit has them\n"
        steps = [part.split("        run: |\n")[1].split("      - name:")[0] for part in HARNESS.read_text(encoding="utf-8").split(title)[1:]]
        self.assertEqual((len(steps), len(set(steps))), (2, 1))
        names = ("check_allowlist.py", "check_fetched.py", "log_text.py", "start_cargo.sh")
        for missing in (None, *names):
            with self.subTest(missing=missing), tempfile.TemporaryDirectory() as root, tempfile.TemporaryDirectory() as temp:
                repo = Repo(Path(root))
                base = repo.build({"README.md": "x\n"} | {f".github/scripts/{name}": "base\n" for name in names if name != missing})
                env = ENV | {"BASE": base, "HEAD": repo.build({f".github/scripts/{name}": "head\n" for name in names}), "RUNNER_TEMP": temp}
                command = ["bash", "-e", "-o", "pipefail", "-c", textwrap.dedent(steps[0])]
                subprocess.run(command, cwd=root, env=env, capture_output=True, check=True, timeout=60)
                self.assertEqual({name: Path(temp, "scripts", name).read_text() for name in names}, {name: "head\n" if name == missing else "base\n" for name in names})
                self.assertEqual(subprocess.run(command, cwd=root, env=env | {"BASE": "0" * 39 + "1"}, capture_output=True, timeout=60).returncode, 2)

    def test_the_members_are_read_with_nothing_of_the_machine(self):
        """A Cargo on the path does not answer the question for the members (ADR 0054, amendment of 2026-12-30, item 9), and a variable that could change the answer stops it."""
        with tempfile.TemporaryDirectory() as folder:
            Path(folder, "cargo").write_text("#!/bin/sh\nexit 9\n")
            Path(folder, "cargo").chmod(0o755)
            with unittest.mock.patch.dict(ENV, {"PATH": f"{folder}:{ENV['PATH']}"}):
                self.assertIn("kexat-types", {package["name"] for package in members_of_workspace(HARNESS.parents[2])})
        for name in ("CARGO_HOME", "RUSTC_WRAPPER", "RUSTUP_TOOLCHAIN"):
            with self.subTest(name), unittest.mock.patch.dict(ENV, {name: "x"}), self.assertRaises(subprocess.CalledProcessError):
                members_of_workspace(HARNESS.parents[2])

    def test_the_package_check_refuses_a_package_from_elsewhere(self):
        """The step passes packages of the repository and of crates.io, and fails on any other source, a second spelling of crates.io included, and on every other table of a lock file."""
        step = HARNESS.read_text(encoding="utf-8").split("      - name: Refuse a package that is not from crates.io\n        run: |\n")[1].split("      - name:")[0]
        own, good = '[[package]]\nname = "a"\n', '[[package]]\nname = "b"\nsource = "registry+https://github.com/rust-lang/crates.io-index"\n'
        cases = (
            ({"Cargo.lock": "version = 4\n"}, 0),
            ({"Cargo.lock": own + good, "fuzz/Cargo.lock": good}, 0),
            ({"Cargo.lock": good + '[[package]]\nname = "c"\nsource="sparse+https://index.crates.io/"\n'}, 1),
            ({"Cargo.lock": own, "fuzz/Cargo.lock": '[[package]]\n"s\\u006furce" = "git+https://example.com/c"\n'}, 1),
            ({"Cargo.lock": '[root]\nname = "d"\nsource = "sparse+https://index.crates.io/"\n'}, 1),
            ({"Cargo.lock": '[[patch.unused]]\nname = "e"\nversion = "1.0.0"\n'}, 1),
            ({"Cargo.lock": "[[package"}, 1),
        )
        for files, code in cases:
            with self.subTest(files=files), tempfile.TemporaryDirectory() as folder:
                for path, content in files.items():
                    Path(folder, path).parent.mkdir(exist_ok=True)
                    Path(folder, path).write_text(content, encoding="utf-8")
                result = subprocess.run(["bash", "-e", "-o", "pipefail", "-c", textwrap.dedent(step)], cwd=folder, env=ENV, capture_output=True, timeout=60)
                self.assertEqual(result.returncode, code, result.stderr)

    def test_the_package_check_refuses_paths_that_differ_in_letter_case_only(self):
        """The first step of the package check fails on a path that macOS could read as another file, and on a licence exception outside deny.toml."""
        job = HARNESS.read_text(encoding="utf-8").split("\n  packages:\n")[1]
        run = textwrap.dedent(re.search(r"(?m)^      - name: Refuse paths .*\n        run: \|\n((?:          .*\n)+)", job)[1])
        cases = (
            ({"Cargo.lock": "", "a/b.rs": "", "a/c.rs": ""}, 0),
            ({"Cargo.lock": "", "cargo.lock": ""}, 1),
            ({"a/b.rs": "", "A/c.rs": ""}, 1),
            ({"a/\u00e9.rs": ""}, 1),
            ({"deny.exceptions.toml": ""}, 1),
            ({"crates/x/.Deny.Exceptions.toml": ""}, 1),
            ({"a/\u00e9/deny.exceptions.toml": ""}, 1),
        )
        for files, code in cases:
            with self.subTest(files=list(files)), tempfile.TemporaryDirectory() as root, tempfile.TemporaryDirectory() as temp:
                repo = Repo(Path(root))
                repo.build(files)
                result = subprocess.run(["bash", "-e", "-o", "pipefail", "-c", run], cwd=root, env=ENV | {"RUNNER_TEMP": temp}, capture_output=True, timeout=60)
                self.assertEqual(result.returncode, code, result.stderr)

    def test_the_first_rust_step_admits_only_the_runs_it_names(self):
        """The step passes a public pull request against main and a push to main, on the version that the leg names, and nothing else."""
        step = HARNESS.read_text(encoding="utf-8").split("      - name: Check the machine and the start of the run\n")[1]
        script = textwrap.dedent(step.split("        run: |\n")[1].split("      - uses:")[0])
        # The case's own files stand in for the two files of the machine.
        for real, stand_in in (("/System/Library/CoreServices/SystemVersion.plist", '"$PLIST"'), ("/etc/os-release", '"$RELEASE"')):
            self.assertEqual(script.count(real), 2)
            script = script.replace(real, stand_in)
        mac = "\t<key>ProductBuildVersion</key>\n\t<string>25B1</string>\n\t<key>ProductVersion</key>\n\t<string>26.1</string>\n"
        with tempfile.TemporaryDirectory() as folder:
            for name, content in (("mac", mac), ("mac-15", mac.replace("26.1", "15.8.3")), ("mac-27", mac.replace("26.1", "27.0.1")), ("no-version", "<plist/>\n"), ("linux", 'NAME="Ubuntu"\nVERSION_ID="24.04"\nID=ubuntu\n'), ("debian", 'VERSION_ID="24.04"\nID=debian\n')):
                Path(folder, name).write_text(content, encoding="utf-8")
            admitted = {"PRIVATE": "false", "EVENT": "pull_request", "BASE": "main", "REF": "refs/pull/1/merge", "MACOS": "26", "RUNNER_OS": "macOS", "LABEL": "macos-26", "PLIST": "mac", "RELEASE": "missing"}
            linux = {"RUNNER_OS": "Linux", "MACOS": "", "LABEL": "ubuntu-24.04", "PLIST": "missing", "RELEASE": "linux"}
            for change, passes in (
                ({}, True),
                ({"EVENT": "push", "BASE": "", "REF": "refs/heads/main"}, True),
                (linux, True),
                ({"PRIVATE": "true"}, False),
                ({"PRIVATE": ""}, False),
                ({"BASE": "other"}, False),
                ({"EVENT": "push", "BASE": "", "REF": "refs/heads/other"}, False),
                ({"EVENT": "workflow_dispatch", "BASE": "", "REF": "refs/heads/main"}, False),
                ({"MACOS": "15"}, False),
                ({"MACOS": "27"}, False),
                ({"MACOS": "15", "LABEL": "macos-15", "PLIST": "mac-15"}, True),
                ({"MACOS": "27", "LABEL": "xcode-27", "PLIST": "mac-27"}, True),
                ({"MACOS": "27", "LABEL": "xcode-27", "PLIST": "mac-15"}, False),
                ({"MACOS": ""}, False),
                ({"MACOS": "", "PLIST": "no-version"}, False),
                ({"PLIST": "missing"}, False),
                ({**linux, "LABEL": "ubuntu-22.04"}, False),
                ({**linux, "RELEASE": "debian"}, False),
                ({**linux, "RELEASE": "missing"}, False),
            ):
                with self.subTest(change):
                    result = subprocess.run(["bash", "-eo", "pipefail", "-c", script], cwd=folder, env={**ENV, **admitted, **change}, capture_output=True, timeout=60)
                    self.assertEqual(result.returncode == 0, passes, result.stdout + result.stderr)

    def test_the_check_scripts_are_tested_with_these_options_alone(self):
        """Without -I, a file at the root of the checkout stands in for a module that the tests import."""
        step = HARNESS.read_text(encoding="utf-8").split("      - name: Test the check scripts\n")[1].split("      - name: ")[0]
        self.assertEqual(step, "        run: python3 -I -B -m unittest discover -s .github/scripts -p 'test_*.py' -v\n")

    def test_a_test_goes_only_by_its_approved_name(self):
        """The step passes when the named file is gone, and fails when another test is, or when the name holds something that is no file."""
        text = HARNESS.read_text(encoding="utf-8")
        step = text.split("      - name: Fail when a test the base commit has is missing\n")[1].split("      - name: ")[0]
        script = textwrap.dedent(step.split("        run: |\n")[1])
        named = ".claude/hooks/test-hooks.sh"
        approved = script.split('  if [ -z "$entry" ]; then\n')[1].split("  fi\n")[0]
        self.assertEqual(approved, f'    case "$path" in\n      "{named}") echo "$path is gone, as the maintainers approved."; continue ;;\n    esac\n')
        others = (".github/scripts/test_a.py", ".github/scripts/check_path_classes.py")
        tests = dict.fromkeys((named, *others), "x\n")
        without = {path: data for path, data in tests.items() if path != named}
        with tempfile.TemporaryDirectory() as folder:
            repo = Repo(folder)
            base = repo.build(tests)
            for name, files, passes in (
                ("nothing gone", tests, True),
                ("the named file gone", without, True),
                ("the named file is a symbolic link", {**tests, named: ("symlink", "test_a.py")}, False),
                ("the named file is a folder", {**without, named + "/a": "x\n"}, False),
                *((f"{other} gone", {path: data for path, data in tests.items() if path != other}, False) for other in others),
                *((f"the named file and {other} gone", {path: data for path, data in without.items() if path != other}, False) for other in others),
            ):
                with self.subTest(name):
                    env = {**ENV, "BASE": base, "HEAD": repo.build(files)}
                    result = subprocess.run(["bash", "-eo", "pipefail", "-c", script], cwd=folder, env=env, capture_output=True, text=True, timeout=60)
                    self.assertEqual(result.returncode, 0 if passes else 1, result.stdout + result.stderr)

    def test_the_documents_step_runs_the_rule_of_the_base_commit(self):
        """The step takes docs_only.py from the base commit, so a head that changes it is judged by the old rule; a push, or a base without the script, leaves nothing out."""
        text = HARNESS.read_text(encoding="utf-8")
        self.assertIn("    outputs:\n      base: ${{ steps.range.outputs.base }}\n      head: ${{ steps.range.outputs.head }}\n      docs_only: ${{ steps.docs.outputs.docs_only }}\n    steps:\n", text)
        step = text.split("      - name: Say whether the change is documents only\n")[1].split("\n\n")[0]
        self.assertEqual(step, DOCUMENTS_STEP)
        script = textwrap.dedent(step.split("        run: |\n")[1])
        rule = HARNESS.parents[1] / "scripts/docs_only.py"
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder, "repository")
            root.mkdir()

            def commit(files):
                """Write the files, commit them and return the commit."""
                for name, content in files.items():
                    path = root / name
                    path.parent.mkdir(parents=True, exist_ok=True)
                    path.write_text(content, encoding="utf-8")
                for args in (("add", "-A"), ("commit", "-q", "-m", "change")):
                    subprocess.run(["git", *args], cwd=root, env=ENV, check=True)
                return subprocess.run(["git", "rev-parse", "HEAD"], cwd=root, env=ENV, check=True, capture_output=True, text=True).stdout.strip()

            subprocess.run(["git", "init", "-q"], cwd=root, env=ENV, check=True)
            without = commit({"docs/a.md": "a\n"})
            with_rule = commit({".github/scripts/docs_only.py": rule.read_text(encoding="utf-8")})
            documents = commit({"docs/a.md": "b\n"})
            widened = commit({".github/scripts/docs_only.py": 'print("docs_only=true")\n'})
            for name, event, base, head, answer in (
                ("documents", "pull_request", with_rule, documents, "true"),
                ("a head that widens the rule", "pull_request", documents, widened, "false"),
                ("a base without the script", "pull_request", without, documents, "false"),
                ("a push", "push", with_rule, documents, "false"),
            ):
                with self.subTest(name):
                    output = Path(folder, "output")
                    output.write_text("", encoding="utf-8")
                    env = {**ENV, "EVENT": event, "BASE": base, "HEAD": head, "RUNNER_TEMP": folder, "GITHUB_OUTPUT": str(output)}
                    subprocess.run(["bash", "-eo", "pipefail", "-c", script], cwd=root, env=env, check=True, capture_output=True, timeout=60)
                    self.assertEqual(output.read_text(encoding="utf-8"), f"docs_only={answer}\n")

    def test_the_format_step_refuses_a_settings_file_that_switches_a_check_off(self):
        """The format step passes a tree with the root clippy.toml alone and fails one that tracks any other settings file of rustfmt or clippy, or that git cannot list."""
        step = HARNESS.read_text(encoding="utf-8").split("      - name: Check the format\n        run: |\n")[1].split("      - name:")[0]
        script = "bash() { :; }\ngrep() { return 2; }\n" + textwrap.dedent(step)
        cases = (
            (None, True, 0),
            ("rustfmt.toml", True, 1),
            (".rustfmt.toml", True, 1),
            ("crates/a/RustFmt.toml", True, 1),
            ("clippy.toml", True, 0),
            (".clippy.toml", True, 1),
            ("Clippy.toml", True, 1),
            ("crates/a/clippy.toml", True, 1),
            ("crates/a/.clippy.toml", True, 1),
            ("clippy.toml/rustfmt.toml", True, 1),
            (None, False, 128),
        )
        for name, repository, code, root_settings in [(*case, False) for case in cases] + [(*case, True) for case in cases if case[0] not in (None, "clippy.toml", "Clippy.toml", "clippy.toml/rustfmt.toml")]:
            with self.subTest(name, repository=repository, root_settings=root_settings), tempfile.TemporaryDirectory() as root:
                for file in (name, "clippy.toml" if root_settings else None):
                    if file:
                        Path(root, file).parent.mkdir(parents=True, exist_ok=True)
                        Path(root, file).write_text("disable_all_formatting = true\n", encoding="utf-8")
                if repository:
                    subprocess.run(["git", "init", "-q"], cwd=root, env=ENV, check=True)
                    subprocess.run(["git", "add", "-A"], cwd=root, env=ENV, check=True)
                result = subprocess.run(["bash", "-eo", "pipefail", "-c", script], cwd=root, env=ENV, capture_output=True, timeout=60)
                self.assertEqual(result.returncode, code, result.stderr)

    def test_every_workspace_member_takes_the_workspace_lints(self):
        """A package that does not inherit the levels of the root manifest would be linted without them. One crate has a table of its own."""
        tables = lints_of_packages(HARNESS.parents[2])
        self.assertIn("crates/kexat-types/Cargo.toml", tables)
        root = tomllib.loads(HARNESS.parents[2].joinpath("Cargo.toml").read_text(encoding="utf-8"))["workspace"]["lints"]
        self.assertEqual(wrong_lints(tables, root), [])

    def test_only_the_crate_with_unsafe_code_has_lints_of_its_own(self):
        """It takes every level of the workspace, a later one included, and differs in three lints only."""
        root = {"rust": {"unsafe_code": "forbid", "a": "deny"}, "clippy": {"b": "deny"}, "rustdoc": {"c": "deny"}}
        clippy = {"b": "deny", "undocumented_unsafe_blocks": "forbid", "multiple_unsafe_ops_per_block": "forbid"}
        exact = root | {"rust": {"unsafe_code": "deny", "a": "deny"}, "clippy": clippy}
        crate, other = "crates/kexat-sys/Cargo.toml", "crates/kexat-types/Cargo.toml"
        self.assertEqual(wrong_lints({crate: exact, other: {"workspace": True}}, root), [])
        for manifest, lints in (
            (other, exact),
            ("crates/a/crates/kexat-sys/Cargo.toml", exact),
            *((name, None) for name in (crate, other)),
            (crate, {"workspace": True}),
            (crate, root),
            *((crate, exact | {"rust": rust}) for rust in ({"unsafe_code": "warn", "a": "deny"}, {"unsafe_code": "allow", "a": "deny"}, {"a": "deny"}, {"unsafe_code": "deny"}, exact["rust"] | {"d": "allow"})),
            *((crate, exact | {"clippy": {name: level for name, level in clippy.items() if name != left_out}}) for left_out in clippy),
            *((crate, exact | {"clippy": clippy | {name: "warn"}}) for name in (*clippy, "d")),
            (crate, {name: table for name, table in exact.items() if name != "rustdoc"}),
            (crate, exact | {"e": {"f": "allow"}}),
            (crate, exact | {"workspace": True}),
            (crate, exact | {"rustdoc": {"c": "warn"}}),
            (crate, exact | {"rustdoc": {"c": "deny", "d": "allow"}}),
            (other, {"workspace": True, "e": {"f": "allow"}}),
        ):
            with self.subTest(manifest=manifest, lints=lints):
                self.assertEqual(wrong_lints({manifest: lints}, root), [manifest])

    def test_a_path_dependency_is_read_for_its_lints(self):
        """A package that only a path dependency brings into the workspace is a member, wherever it sits."""
        package = '[package]\nname = "{}"\n'
        dependencies = '[dependencies]\nb = {{ path = "b" }}\nc = {{ path = "../../experiments/c" }}\n'
        files = {
            "Cargo.toml": '[workspace]\nmembers = ["crates/a"]\n[workspace.lints.rust]\n',
            "crates/a/Cargo.toml": (package + dependencies + "[lints]\nworkspace = true\n").format("a"),
            "crates/a/b/Cargo.toml": package.format("b"),
            "experiments/c/Cargo.toml": package.format("c"),
        }
        with tempfile.TemporaryDirectory() as root:
            write_packages(root, files)
            self.assertEqual(
                lints_of_packages(Path(root)),
                {"crates/a/Cargo.toml": {"workspace": True}, "crates/a/b/Cargo.toml": None, "experiments/c/Cargo.toml": None},
            )

    def test_no_package_is_outside_the_workspace(self):
        """The lint levels reach members alone, so any other package would be built without them."""
        self.assertEqual(packages_outside_workspace(HARNESS.parents[2]), [])

    def test_a_package_outside_the_workspace_is_found(self):
        """Each case adds its text to the files of a valid workspace, which the first case leaves as they are."""
        package = '[package]\nname = "{}"\nversion = "{}.0.0"\n'
        valid = {
            "Cargo.toml": '[workspace]\nmembers = ["crates/*"]\nexclude = ["crates/x", "experiments", "fuzz"]\n',
            "crates/a/Cargo.toml": package.format("a", 1) + '[dependencies]\nb = { path = "../b" }\n',
            "crates/b/Cargo.toml": package.format("b", 1),
            "experiments/b/Cargo.toml": package.format("b", 2),
            "fuzz/Cargo.toml": package.format("f", 1),
            "../o/Cargo.toml": package.format("o", 1),
        }
        member, experiment, fuzz = "crates/a/Cargo.toml", '{ path = "../../experiments/b", package = "b" }\n', '{ path = "../../fuzz" }\n'
        cases = (
            ("valid", {}, []),
            ("excluded", {"crates/x/Cargo.toml": package.format("x", 1)}, ["crates/x/Cargo.toml"]),
            ("below a member", {"crates/a/fuzz/Cargo.toml": package.format("x", 1)}, ["crates/a/fuzz/Cargo.toml"]),
            ("folder named experiments below a member", {"crates/a/experiments/Cargo.toml": package.format("x", 1)}, ["crates/a/experiments/Cargo.toml"]),
            ("other letter case", {"x/cargo.toml": "[workspace]\n"}, ["x/cargo.toml"]),
            ("old table name", {"x/Cargo.toml": '[project]\nname = "x"\n'}, ["x/Cargo.toml"]),
            ("dependency with the name of a member", {member: "c = " + experiment}, ["b 2.0.0"]),
            ("build dependency", {member: "[build-dependencies]\nf = " + fuzz}, ["f 1.0.0"]),
            ("development dependency", {member: "[dev-dependencies]\nf = " + fuzz}, ["f 1.0.0"]),
            ("dependency of one target", {member: "[target.'cfg(windows)'.dependencies]\nf = " + fuzz}, ["f 1.0.0"]),
            ("inherited", {"Cargo.toml": '[workspace.dependencies]\nf = { path = "fuzz" }\n', member: "f.workspace = true\n"}, ["f 1.0.0"]),
            ("patch", {"Cargo.toml": '[patch.crates-io]\nf = { path = "fuzz" }\n', member: 'f = "1"\n'}, ["f 1.0.0"]),
            ("outside the repository", {member: 'o = { path = "../../../o" }\n'}, ["o 1.0.0"]),
        )
        # Lock files edited by hand: an entry as no manifest writes it.
        dependency = {member: "f = " + fuzz}
        entry = '\n[[package]]\nname = "{}"\nversion = "1.0.0"\nsource = "{}"\n'
        edited = (
            ("entry renamed to root", dependency, lambda lock: lock.replace('[[package]]\nname = "f"', '[root]\nname = "f"'), ["Cargo.lock [root]"]),
            ("entry with a path as its source", dependency, lambda lock: lock.replace('name = "f"\nversion = "1.0.0"\n', 'name = "f"\nversion = "1.0.0"\nsource = "path+file:///x/fuzz"\n'), ["f 1.0.0"]),
            ("crate of crates.io", {}, lambda lock: lock + entry.format("z", CRATES_IO), []),
            ("git package with the name of a member", {}, lambda lock: lock + entry.format("b", "git+https://example.invalid/b#0"), ["b 1.0.0"]),
            ("other registry with the name of a member", {}, lambda lock: lock + entry.format("b", "registry+https://example.invalid/index"), ["b 1.0.0"]),
        )
        for name, added, edit, expected in [(name, added, str, expected) for name, added, expected in cases] + list(edited):
            with self.subTest(name), tempfile.TemporaryDirectory() as folder:
                root = Path(folder, "repository")
                write_packages(root, {file: valid.get(file, "") + added.get(file, "") for file in {**valid, **added}})
                for command in (["cargo", "generate-lockfile", "--offline"], ["git", "init", "-q"], ["git", "add", "-A"]):
                    subprocess.run(command, cwd=root, env=ENV, capture_output=True, check=True, timeout=60)
                lock = root / "Cargo.lock"
                lock.write_text(edit(lock.read_text(encoding="utf-8")), encoding="utf-8")
                self.assertEqual(packages_outside_workspace(root), expected)

    def test_every_harness_path_is_a_rules_path_of_keel(self):
        """Keel's check is the only one that keeps these paths apart from code, and it knows only the paths of its list."""
        root = HARNESS.parents[2]
        section = root.joinpath("AGENTS.md").read_text(encoding="utf-8").split("\n- **Harness paths:** ")[1].split("\n")[0]
        named = {name + "**" if name.endswith("/") else name for name in re.findall("`([^`]+)`", section)}
        self.assertEqual(named | {"docs/adr/**"}, HARNESS_RULES)
        self.assertLessEqual(HARNESS_RULES | ALTERNATE_RULES, set(tomllib.loads(root.joinpath(".claude/keel.toml").read_text(encoding="utf-8"))["paths"]["rules"]))

    def test_the_root_settings_and_the_freedom_of_test_code_are_these_alone(self):
        """A lint level that is dropped or lowered, a build profile that is not listed, or a further freedom for test code fails here."""
        root = HARNESS.parents[2]
        self.assertIn(root_settings(root.joinpath("Cargo.toml").read_text(encoding="utf-8")), [json.dumps(settings, sort_keys=True) for settings in ROOT_SETTINGS])
        self.assertEqual(
            root_settings('[workspace.lints.rust]\nunsafe_code = "warn"\n[profile.release]\noverflow-checks = false\n'),
            '{"lints": {"rust": {"unsafe_code": "warn"}}, "profile": {"release": {"overflow-checks": false}}}',
        )
        self.assertEqual(
            tomllib.loads(root.joinpath("clippy.toml").read_text(encoding="utf-8")),
            {f"allow-{call}-in-tests": True for call in ("unwrap", "expect", "panic", "indexing-slicing")},
        )

    def test_the_lock_file_workflow_holds_these_lines_alone(self):
        comment, _, lines = LOCK_FILE.read_text(encoding="utf-8").partition("\n")
        self.assertRegex(comment, "^# [ -~]+$")
        self.assertEqual(re.sub(r"(?<=actions/checkout@)[0-9a-f]{40} # v[\d.]+", "PIN", lines), LOCK_FILE_WORKFLOW)

    def test_a_job_that_takes_a_script_from_a_commit_takes_the_shared_module_too(self):
        text = HARNESS.read_text(encoding="utf-8")
        steps = re.findall(r"(?m)^          SCRIPT: (\S+)\n        run: \|\n((?:          [ -~]*\n)+)", text)
        steps = [(script, run) for script, run in steps if "git cat-file blob" in run]
        self.assertTrue(steps)
        self.assertEqual(text.count('> "$RUNNER_TEMP/check.py"'), 2 * len(steps))
        stub = "import os, sys\nsys.path.append(os.path.dirname(os.path.abspath(__file__)))\nfrom log_text import WHO\nprint('ran', WHO)\n"
        helper = ".github/scripts/log_text.py"
        for script, run in steps:
            with self.subTest(script), tempfile.TemporaryDirectory() as root:
                repo = Repo(Path(root))
                old = {script: "print('ran old')\n"}
                new = {script: stub, helper: "WHO = 'head'\n"}
                cases = (
                    ("both at the base", {script: stub, helper: "WHO = 'base'\n"}, new, "ran base"),
                    ("first introduction of both", {"README.md": "x\n"}, new, "ran head"),
                    ("first introduction of the module", old, new, "ran old"),
                    ("a new script, the same module at both", {helper: "WHO = 'head'\n"}, new, "ran head"),
                    ("a new script, another module at the base", {helper: "WHO = 'base'\n"}, new, None),
                )
                for name, base_files, head_files, expected in cases:
                    with self.subTest(name), tempfile.TemporaryDirectory() as temp:
                        env = dict(
                            ENV, SCRIPT=script, BASE=repo.build(base_files), HEAD=repo.build(head_files),
                            RUNNER_TEMP=temp, EVENT="pull_request", GITHUB_EVENT_PATH=os.devnull,
                        )
                        result = subprocess.run(
                            ["bash", "--noprofile", "--norc", "-eo", "pipefail", "-c", textwrap.dedent(run)],
                            cwd=root, env=env, capture_output=True, timeout=120,
                        )
                        output = (result.stdout + result.stderr).decode("utf-8", "replace")
                        if expected is None:
                            self.assertEqual(result.returncode, 1, output)
                            self.assertRegex(output.splitlines()[-1], f"^::error::{re.escape(script)} is not in the base commit.*merge the change of the module first")
                            continue
                        self.assertEqual(result.returncode, 0, output)
                        self.assertEqual(output.splitlines()[-1], expected, output)

    def test_both_workflows_use_the_same_pinned_checkout_and_two_other_actions(self):
        """One takes the archive of the programs to the next job. The other hands on that archive and the package files (ADR 0054, amendments of 2027-01-01, programs for the release and the installer, and of 2027-01-02, the package files of a release)."""
        # Outside the scripts every line is a comment or a plain key, so no quoted or escaped key can hide an action.
        for line in re.sub(r"(?m)(?<=\n        run: \|\n)(?:(?: {10}[ -~]*)?\n)+|^ *#[ -~]*\n|^\n", "", HARNESS.read_text(encoding="utf-8").split("\njobs:\n")[1]).splitlines():
            self.assertRegex(line, r"\A *(?:- )?[A-Za-z][A-Za-z0-9_-]*:(?: \|| [A-Za-z0-9$.][ -~]*| \[[A-Za-z0-9_, -]*\])?\Z")
        actions = re.findall(r"(?m)^(?! *#).*\buses\b.*$", HARNESS.read_text(encoding="utf-8") + LOCK_FILE.read_text(encoding="utf-8"))
        others = [line.strip() for line in actions if "actions/checkout@" not in line]
        self.assertEqual(others, [
            *["uses: actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9 # v7.0.2"] * 2,
            "uses: actions/download-artifact@9000827ccba6bdab643e8b6fd33ac0654aef8333 # v8.0.2",
        ])
        self.assertEqual(len(set(actions)), 1 + len(set(others)), actions)

    def test_a_comment_at_the_job_of_the_experiment_code_says_that_no_rust_test_runs(self):
        self.assertRegex(HARNESS.read_text(encoding="utf-8"), r"\n  #[^\n]* No Rust test runs[^\n]*\n  experiment-tests:\n")


class SharedModuleImportTest(unittest.TestCase):
    def test_no_script_but_the_shared_module_defines_the_function(self):
        # A copy would be left behind by the next change of the shared form.
        copies = [
            path.name for path in sorted(CHECK.parent.glob("*.py"))
            if not path.name.startswith("test_") and re.search(r"(?m)^[ \t]*(?:def quoted\b|quoted[ \t]*=)", path.read_text(encoding="utf-8"))
        ]
        self.assertEqual(copies, ["log_text.py"])

    def test_every_script_that_imports_the_shared_module_appends_its_own_folder(self):
        # Put first, the folder could hide a standard module from every later import.
        folder = CHECK.parent
        scripts = [
            path for path in sorted(folder.glob("*.py"))
            if not path.name.startswith("test_") and re.search(r"(?m)^from log_text import ", path.read_text(encoding="utf-8"))
        ]
        self.assertTrue(scripts)
        probe = "import runpy, sys\nstandard = len(sys.path)\nrunpy.run_path(sys.argv[1])\nprint(sys.path.index(sys.argv[2]) == standard and len(set(sys.path[standard:])) == 1)\n"
        for script in scripts:
            with self.subTest(script.name):
                result = subprocess.run(
                    [sys.executable, "-I", "-B", "-c", probe, str(script), str(folder)], env=ENV, capture_output=True, timeout=120,
                )
                self.assertEqual(result.stdout.decode("utf-8", "replace").strip(), "True", result.stderr)


class OldestPythonTest(unittest.TestCase):
    def later_syntax(self, source):
        """Return what Python 3.11, the PYTHON_MIN of the harness, cannot read in a script: inside the braces of an f-string, the quote of that string, a backslash, a comment and, when the quote is one character, a line break. In an f-string inside another one this holds for its text too, and for the quotes of both. A Python before 3.12 has no token for an f-string, and refuses such a script when it reads it."""
        ast.parse(source, feature_version=(3, 11))
        quotes, found = [], []
        for token in tokenize.generate_tokens(io.StringIO(source).readline):
            kind, text = tokenize.tok_name[token.type], token.string
            if kind == "FSTRING_END":
                quotes.pop()
            around = quotes[:-1] if kind == "FSTRING_MIDDLE" else quotes # The text of an f-string is outside its own braces.
            if around and (any(quote in text or ("\n" in text and len(quote) == 1) for quote in around) or "\\" in text or kind == "COMMENT"):
                found.append((token.start[0], text))
            if kind == "FSTRING_START":
                quotes.append(text.lstrip("rRfF"))
        return found

    def test_every_script_reads_on_the_oldest_python(self):
        for script in sorted(CHECK.parent.glob("*.py")):
            with self.subTest(script.name):
                self.assertEqual(self.later_syntax(script.read_text(encoding="utf-8")), [])

    def test_later_syntax_is_found(self):
        for source in ('f"{x["y"]}"\n', 'f"{f"{x}"}"\n', "f'{x['y']}'\n", 'f"{chr(10).join(x) + \'\\n\'}"\n', 'f"""{\nx  # y\n}"""\n', 'f"{f\'"{x}\'}"\n', 'f"{f\'\\n{x}\'}"\n', 'f"{\nx}"\n', 'f"{f\'\'\'\n{x}\'\'\'}"\n'):
            with self.subTest(source):
                try:
                    found = self.later_syntax(source)
                except SyntaxError:
                    continue
                self.assertTrue(found)


if __name__ == "__main__":
    unittest.main()
