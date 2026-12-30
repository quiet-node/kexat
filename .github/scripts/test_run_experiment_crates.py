"""Tests for run_experiment_crates.py in temporary git repositories, with stand-ins for rustup, rustc and cargo: no toolchain is installed and no crate is fetched or built."""

import contextlib
import hashlib
import io
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from experiment_crates import CRATES_IO
from run_experiment_crates import show_compiled
from test_check_static_libraries import COFF, ELF, GOOD, MACHO, archive, member
from test_experiment_crates import AWS, LOCK, MANIFEST, MEMBER, RECORD, RING, TARGET, swap

SCRIPTS, MAIN = Path(__file__).resolve().parent, "refs/remotes/origin/main"
ENTRIES, FOLDER, OTHER = ".github/experiment-crates.toml", "experiments/F2-S-6", "experiments/SA-S-12"
WORKSPACE = {f"{FOLDER}/Cargo.toml": "[workspace]\n", f"{FOLDER}/Cargo.lock": "version = 4\n", f"{FOLDER}/READING.md": "record\n"}


def entry(files, folder=FOLDER):
    """Return the entry that admits the workspace of the folder in these files."""
    paths = {"lock": f"{folder}/Cargo.lock", "record": f"{folder}/READING.md"}
    return "[[admitted]]\n" + "".join(f'{key} = "{path}"\n{key}_sha256 = "{hashlib.sha256(files[path].encode()).hexdigest()}"\n' for key, path in paths.items())


ENTRY = entry(WORKSPACE)
NOT_TESTED, MAC = f"not tested for {TARGET}", "aarch64-apple-darwin"
NO_ENTRY = "no entry on main admits this lock file with this record"
LATE = "::error::text of a process that outlived its command"
LOG = re.compile(rf"::stop-commands::([0-9a-f]{{32}})\n(.*)\n##\[endgroup\]\n((?:##\[error\][ -~]*\n)?)((?:{LATE}\n)?)", re.DOTALL)
STAND_IN = f"""#!{sys.executable} -I
import itertools, json, os, pathlib, subprocess, sys
name = pathlib.Path(sys.argv[0]).name
with open({{log!r}}, "a") as log:
    log.write(json.dumps([[name, *sys.argv[1:]], dict(os.environ), os.getcwd()]) + chr(10))
print("::add-mask::" + " ".join([name, *sys.argv[1:]]), flush=True)
print("::error::a line without an end", end="", file=sys.stderr)
if sys.argv[1:2] == ["generate-lockfile"]:  # Like Cargo, it keeps the comment lines at the top of an old lock file.
    lock = pathlib.Path(sys.argv[3]).with_name("Cargo.lock")
    old = lock.read_text().splitlines() if lock.exists() else []
    lock.write_text(chr(10).join([*itertools.takewhile(lambda line: line.startswith("#"), old), "generated", ""]))
if sys.argv[1:2] == ["update"]:
    if sys.argv[4].startswith("broken@"):
        sys.exit(101)
    with pathlib.Path(sys.argv[3]).with_name("Cargo.lock").open("a") as lock:
        lock.write(" ".join(sys.argv[4:]) + chr(10))
temp = pathlib.Path(os.environ["CARGO_HOME"]).parent
if sys.argv[1] in ("toolchain", "-vV", "fetch") and os.listdir(temp):
    sys.exit("the temporary folder of the build is not empty")
plan = pathlib.Path({{log!r}}).with_name("plan").read_text().replace("@root@", os.getcwd()).replace("@temp@", str(temp))
step = json.loads(plan).get(sys.argv[1], {{"files": {{}}, "lines": [], "exit": 0}})
for file, text in step["files"].items():
    (temp / file).parent.mkdir(parents=True, exist_ok=True)
    (temp / file).write_bytes(text.encode("latin-1"))
for line in step["lines"]:
    print(line if isinstance(line, str) else json.dumps(line, separators=(",", ":")))
if "late" in step:
    subprocess.Popen([sys.executable, "-Ic", "import sys, time; time.sleep(1); print(sys.argv[1], file=sys.stderr)", step["late"]], stdout=subprocess.DEVNULL, start_new_session=True)
if step["exit"] < 0:
    os.kill(os.getpid(), -step["exit"])
sys.exit(step["exit"])
"""
# What the stand-ins write and print, by their first argument, in a build with TLS that passes.
BUILT, SECOND, SOURCES = f"target/{TARGET}/debug/build/aws-lc-sys-1", f"target/{TARGET}/debug/build/kit-1", "cargo-home/registry/src/index"
MESSAGES = [
    {"reason": "compiler-message", "package_id": f"path+file://@root@/{FOLDER}#kit@0.0.0", "message": {"rendered": "warning: made up"}},
    {"reason": "compiler-artifact", "package_id": f"{CRATES_IO}#aws-lc-sys@0.48.0", "executable": None, "target": {"kind": ["lib"]}, "features": ["prebuilt-nasm"], "profile": {"opt_level": "3", "test": False}},
    {"reason": "build-script-executed", "package_id": f"{CRATES_IO}#aws-lc-sys@0.48.0", "out_dir": f"@temp@/{BUILT}/out", "linked_libs": ["static=crypto"], "linked_paths": [f"native=@temp@/{BUILT}/out"]},
    {"reason": "compiler-artifact", "package_id": f"path+file://@root@/{FOLDER}/exchange#0.0.0", "executable": "@temp@/target/exchange"},
    {"reason": "build-finished", "success": True},
]
PLAN = {
    "fetch": {"files": {"cargo-home/registry/cache/index/aws-lc-sys-0.48.0.crate": "", "cargo-home/registry/cache/index/ring-0.17.14.crate": "",
                        f"{SOURCES}/aws-lc-sys-0.48.0/main.rs": "text", f"{SOURCES}/ring-0.17.14/example-nasm.o": COFF.decode("latin-1")}, "lines": [], "exit": 0},
    "build": {"files": {f"{BUILT}/output": 'cargo:warning=Building with: CC\nrunning: "cc" "-O2" "-c" "aws-lc/crypto/fipsmodule/bcm.c"\n\xff\n', f"{BUILT}/out/libcrypto.a": GOOD.decode("latin-1"),
                        f"{SECOND}/output": "text", f"{SECOND}/out/libkit.a": archive(member("kit.o/", COFF)).decode("latin-1")},  # Checked only when a message names this folder.
              "lines": MESSAGES, "exit": 0},
    "test": {"files": {}, "lines": [*MESSAGES[:3], MESSAGES[3] | {"executable": "@temp@/target/exchange-test"}, *MESSAGES[4:], "running 1 test", "\udcff"], "exit": 0},
    "-d": {"files": {}, "lines": [" 0x0000000000000001 (NEEDED)             Shared library: [libc.so.6]"], "exit": 0},
}
READING = swap(RECORD, "4" * 64, hashlib.sha256(COFF).hexdigest())


class Jobs(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.top = Path(folder.name).resolve()
        self.root, self.log, self.tokens = self.top / "checkout", self.top / "log", []
        programs = self.top / "home" / ".cargo" / "bin"
        for path in (self.root, programs, self.top / "temp", self.top / "scripts"):
            path.mkdir(parents=True)
        for name in ("run_experiment_crates.py", "experiment_crates.py", "check_static_libraries.py"):
            shutil.copy(SCRIPTS / name, self.top / "scripts")
        (self.top / "scripts" / "tomllib.py").write_text("raise SystemExit(0)  # A module beside the script must not replace one of the standard library.\n")
        for name in ("rustup", "rustc", "cargo", "readelf", "otool"):
            (programs / name).write_text(STAND_IN.replace("{log!r}", repr(str(self.log))))
            (programs / name).chmod(0o755)
        (self.top / "plan").write_text("{}")
        self.git("init", "-q", "-b", "main")
        self.main = self.commit({"rust-toolchain.toml": '[toolchain]\nchannel = "1.100.1"\n', ENTRIES: "# none\n"})
        self.git("update-ref", MAIN, self.main)

    def git(self, *arguments):
        environment = {"PATH": os.environ["PATH"], "GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1", "GIT_AUTHOR_NAME": "Test Author", "GIT_COMMITTER_NAME": "Test Author",
                       "GIT_AUTHOR_EMAIL": "author@example.invalid", "GIT_COMMITTER_EMAIL": "author@example.invalid"}
        return subprocess.run(["git", "-c", "commit.gpgsign=false", *arguments], cwd=self.root, env=environment, check=True, capture_output=True, text=True).stdout.strip()

    def commit(self, files):
        """Commit the files on the checked-out branch; None deletes one and a Path makes a symbolic link."""
        for name, text in files.items():
            path = self.root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.unlink(missing_ok=True)
            if isinstance(text, Path):
                path.symlink_to(text)
            elif text is not None:
                path.write_text(text)
        self.git("add", "-A")
        self.git("commit", "-q", "--allow-empty", "-m", "change")
        return self.git("rev-parse", "HEAD")

    def run_job(self, *arguments, **variables):
        """Return the exit code and the output of a job. The runner may take no command from it after the first line: the token that would allow it is never printed again."""
        environment = {"PATH": os.environ["PATH"], "HOME": str(self.top / "home"), "RUNNER_TEMP": str(self.top / "temp"), "GITHUB_ACTIONS": "true", "RUNNER_ENVIRONMENT": "github-hosted", "CC": "/evil",
                       "RUNNER_OS": "Linux", "TARGET": TARGET, "GITHUB_OUTPUT": str(self.top / "output")}
        (self.top / "output").write_text("")
        result = subprocess.run([sys.executable, "-IB", str(self.top / "scripts" / "run_experiment_crates.py"), *arguments], cwd=self.root, env=environment | variables, capture_output=True, text=True)
        found = LOG.fullmatch(result.stdout)
        self.assertTrue(found, result.stdout)
        self.assertEqual((result.stderr, bool(found[3]), result.stdout.count(found[1])), ("", result.returncode != 0, 1))
        self.tokens.append(found[1])
        return result.returncode, found[2] + found[3] + found[4]

    def commands(self):
        return [json.loads(line) for line in self.log.read_text().splitlines()] if self.log.exists() else []

    def check(self, code, *expected, arguments=None, main=None, **variables):
        """Run the build job for main and the checked-out commit and compare the result; no command may have started."""
        main = self.git("rev-parse", MAIN) if main is None else main
        status, output = self.run_job("build", main, *(arguments or (main, "HEAD")), **variables)
        self.assertEqual((status, (self.top / "output").read_text()), (code, "" if code else "admitted=false\n"), output)
        for line in expected:
            self.assertIn(line + "\n", output)
        self.assertEqual(self.commands(), [])

    def test_the_build_job_does_not_take_the_folder_of_the_crate_list(self):
        folder = "third_party/crypto-crates/lock"
        self.commit({f"{folder}/Cargo.toml": "[workspace]\n", f"{folder}/Cargo.lock": "version = 4\n"})
        self.check(0, *(f"{name}: not tested for {TARGET}: there is no lock file" for name in (FOLDER, OTHER)))  # No command started.

    def test_no_lock_file(self):
        for target in (TARGET, MAC):  # The runner is one with Linux for both, as in the two jobs of the harness workflow.
            self.check(0, *(f"{folder}: not tested for {target}: there is no lock file" for folder in (FOLDER, OTHER)), TARGET=target)

    def test_without_entry(self):
        self.commit(WORKSPACE)
        self.check(1, f"{FOLDER}: {NOT_TESTED}: {NO_ENTRY}", f"{OTHER}: {NOT_TESTED}: there is no lock file", f"##[error]{FOLDER}: the change touches the folder")

    def test_change_touches_the_folder(self):
        base = self.commit(WORKSPACE | {f"{FOLDER}/old.rs": "the text of a file\n", ".gitmodules": f'[submodule "x"]\n\tpath = {FOLDER}/x\n\turl = x\n\tignore = all\n'})
        for code, files in ((0, {"docs/other.md": "text"}), (0, {f"{OTHER}/new.rs": "text"}), (0, {f"{FOLDER}0/new.rs": "text"}), (0, {f"{FOLDER}\udcff/new.rs": "text"}), (1, {f"{FOLDER}/\udcff.rs": "text"}),
                            (1, {f"{FOLDER}/\u00e9.rs": "text"}), (1, {f"{FOLDER}/old.rs": None, "docs/old.rs": "the text of a file\n"})):
            with self.subTest(files):
                self.git("checkout", "-q", "--detach", base)
                self.commit(files)
                self.check(code, f"{FOLDER}: {NOT_TESTED}: {NO_ENTRY}", arguments=(base, "HEAD"))
        self.git("checkout", "-q", "--detach", base)
        self.git("update-index", "--add", "--cacheinfo", f"160000,{base},{FOLDER}/x")
        self.git("commit", "-q", "-m", "change")
        self.check(1, f"##[error]{FOLDER}: the change touches the folder", arguments=(base, "HEAD"))

    def test_base_branch_moved_on(self):
        fork = self.commit(WORKSPACE)
        head = self.commit({"docs/other.md": "text"})
        self.git("checkout", "-q", "--detach", fork)
        base = self.commit({f"{FOLDER}/new.rs": "text"})
        self.git("merge", "-q", "--no-edit", head)
        self.check(0, f"{FOLDER}: {NOT_TESTED}: {NO_ENTRY}", arguments=(base, head))

    def test_only_main_itself_holds_entries(self):
        base = self.commit(WORKSPACE | {ENTRIES: ENTRY})
        self.git("tag", "origin/main")
        self.git("branch", "origin/main")
        self.git("update-ref", MAIN, base)  # The state of a push run whose commit is no longer the tip of main.
        self.check(0, f"Tested commit: {base}", f"Entries: {ENTRIES} of main at {self.main}", f"{FOLDER}: {NOT_TESTED}: {NO_ENTRY}", arguments=(base, "HEAD"), main=self.main)

    def test_entry_of_the_change_has_no_effect(self):
        self.commit(WORKSPACE | {ENTRIES: ENTRY})
        self.check(1, f"{FOLDER}: {NOT_TESTED}: {NO_ENTRY}")

    def admitted(self, plan=PLAN, lock=LOCK, record=READING, other="", runner="Linux", target=TARGET, **files):
        """Run the build job for a change that brings a workspace which main admits. Return the exit code, the output and the first argument of each command."""
        self.log.unlink(missing_ok=True)
        (self.top / "plan").write_text(json.dumps(plan))
        workspace = {f"{FOLDER}/Cargo.lock": lock, f"{FOLDER}/READING.md": record, f"{FOLDER}/Cargo.toml": MANIFEST, f"{FOLDER}/exchange/Cargo.toml": MEMBER}
        self.git("checkout", "-q", "--detach", self.main)
        self.git("update-ref", MAIN, self.commit({ENTRIES: entry(workspace) + other}))
        self.git("checkout", "-q", "--detach", self.main)
        self.commit(workspace | files)
        status, output = self.run_job("build", MAIN, self.main, "HEAD", RUNNER_OS=runner, TARGET=target)
        self.assertEqual((self.top / "output").read_text(), "admitted=true\n")  # Also after a failed build, since the job for macOS then still needs its runner.
        return status, output, [command[1] for command, _, _ in self.commands()]

    def check_variables(self, target):
        """Compare all variables and the folder of every command of the one build that ran."""
        home, (temporary,) = str(self.top / "home"), (self.top / "temp").iterdir()
        for _, environment, folder in self.commands():
            environment.pop("LC_CTYPE", None)
            self.assertEqual(environment, {
                "PATH": f"{home}/.cargo/bin:/usr/bin:/bin", "HOME": home, "CARGO_HOME": f"{temporary}/cargo-home", "CARGO_TARGET_DIR": f"{temporary}/target", "RUSTUP_TOOLCHAIN": "1.100.1",
                f"AWS_LC_SYS_USE_SYSTEM_{target.replace('-', '_')}": "0", "CC_ENABLE_DEBUG_OUTPUT": "1"})
            self.assertEqual(folder, str(self.root))

    def test_build_with_tls(self):
        # The same package a second time, a target that is no table and an artifact without a package: all pass.
        extra = [MESSAGES[1] | {"target": {"kind": ["custom-build"]}, "features": []}, MESSAGES[1] | {"target": 1}, {"reason": "compiler-artifact"}]
        status, output, _ = self.admitted(PLAN | {step: PLAN[step] | {"lines": [*extra, *PLAN[step]["lines"]]} for step in ("build", "test")})
        self.assertEqual((status, (self.top / "output").read_text()), (0, "admitted=true\n"), output)
        options = ["--manifest-path", f"{FOLDER}/Cargo.toml"]
        built = [*options, "--workspace", "--locked", "--offline", "--target", TARGET, "--message-format=json", "--features", "exchange/tls"]
        temporary, = (self.top / "temp").iterdir()
        self.assertEqual([command for command, _, _ in self.commands()], [
            ["rustup", "toolchain", "install", "1.100.1", "--profile", "minimal", "--no-self-update"],
            ["rustc", "-vV"],
            ["cargo", "fetch", *options, "--locked", "--target", TARGET],
            ["cargo", "build", *built],
            ["cargo", "test", *built],
            ["readelf", "-d", "-W", f"{temporary}/target/exchange", f"{temporary}/target/exchange-test"],
        ])
        self.check_variables(TARGET)
        for line in (f"  CARGO_HOME={temporary}/cargo-home", "warning: made up", "running 1 test", "\ufffd", "  cargo:warning=Building with: CC", '  compiler arguments: "cc" "-O2" "-c" {file}', '    "aws-lc/crypto/fipsmodule/bcm.c"', PLAN["-d"]["lines"][0], f"{FOLDER}: built and tested for {TARGET}"):
            self.assertIn(line + "\n", output)
        profile = 'profile {"opt_level": "3", "test": false}\n'
        for kind, features in (('["lib"]', '["prebuilt-nasm"]'), ('["custom-build"]', "[]"), ("null", '["prebuilt-nasm"]')):
            self.assertEqual(output.count(f"  aws-lc-sys@0.48.0: kind {kind}, features {features}, {profile}"), 2, output)  # Once for cargo build and once for cargo test.
        self.assertEqual((output.count("exchange#0.0.0: kind"), output.count("kit@0.0.0: kind")), (0, 0), output)
        self.assertEqual(output.count("aws-lc-sys@0.48.0: kind"), 6, output)  # No line for a message of another reason, such as the one of the build script.

    def test_features_are_logged_when_a_step_fails(self):
        line = '  aws-lc-sys@0.48.0: kind ["lib"], features ["prebuilt-nasm"], profile {"opt_level": "3", "test": false}\n'
        for step, times, old, new in (
            ("build", 1, '"exit": 0', '"exit": 101'),
            ("test", 2, '"exit": 0', '"exit": 101'),
            ("test", 2, "running 1 test", 'text{\\"reason\\":'),  # A line that is no message.
            ("test", 2, "running 1 test", '[{\\"reason\\":1}]'),  # A line that is a list, not a message.
        ):
            with self.subTest(step=step, new=new):
                status, output, _ = self.admitted(PLAN | {step: json.loads(swap(json.dumps(PLAN[step]), old, new))})
                self.assertEqual((status, output.count(line)), (1, times), output)

    def test_name_of_a_package_from_elsewhere(self):
        printed = io.StringIO()
        with contextlib.redirect_stdout(printed):
            show_compiled(Path("/root"), [{"reason": "compiler-artifact", "package_id": "path+file:///root/ring#0.17.14"}])
        self.assertIn("\n  path+file:///root/ring#0.17.14: kind null, ", printed.getvalue())

    def test_messages_that_name_no_package(self):
        printed = io.StringIO()
        with contextlib.redirect_stdout(printed):
            show_compiled(Path("/root"), [["no table"], {"reason": "compiler-artifact", "package_id": 1}, {"reason": "compiler-artifact", "package_id": ["ring"]}, {"reason": "build-script-executed", "package_id": "other"}])
        self.assertEqual(printed.getvalue(), "Features and build profile of each outside package that Cargo compiled:\n")

    def test_tls_without_the_provider(self):
        for name, version, checksum in (("rustls", "0.23.49", "4f50569e424c72a5b49c9f321ca3ecde65f8eb362d4e4c97d651575eb6bec11f"), ("aws-lc-rs", "1.20.0", "2dbbdc8722ddc7f6da71858a981715a41419aec33c97fee383567cece1b67ba8")):
            plan, lock, record = (text.replace("aws-lc-sys@0.48.0", f"{name}@{version}").replace("aws-lc-sys-0.48.0", f"{name}-{version}").replace("aws-lc-sys 0.48.0", f"{name} {version}")
                                  .replace('name = "aws-lc-sys"\nversion = "0.48.0"', f'name = "{name}"\nversion = "{version}"').replace(AWS, checksum) for text in (json.dumps(PLAN), LOCK, READING))
            status, output, commands = self.admitted(json.loads(plan), lock, record)
            self.assertEqual((status, commands[-1]), (1, "build"), output)
            self.assertIn("##[error]the build script of aws-lc-sys did not run\n", output)

    def test_process_that_outlives_its_command(self):
        for code in (0, 1):
            status, output, _ = self.admitted(PLAN | {"test": PLAN["test"] | {"late": LATE, "exit": code}})
            self.assertEqual((status, output.count(LATE)), (code, 1), output)

    def test_library_of_a_package(self):
        library, file = archive(member("aes.o/", ELF)), f"{SOURCES}/ring-0.17.14/example-nasm.o"
        plan = PLAN | {"fetch": PLAN["fetch"] | {"files": PLAN["fetch"]["files"] | {file: library.decode("latin-1")}}}
        status, output, commands = self.admitted(plan, record=swap(READING, hashlib.sha256(COFF).hexdigest(), hashlib.sha256(library).hexdigest()))
        self.assertEqual((status, commands[-1]), (1, "build"), output)
        self.assertIn("libcrypto.a: member /0 is an object file that a package brings\n", output)

    def test_build_without_tls(self):
        subtle = "13c2bddecc57b384dee18652358fb23172facb8a2c51ccc10d74c157bdea3292"
        lock = LOCK + f'[[package]]\nname = "subtle"\nversion = "2.6.1"\nsource = "{CRATES_IO}"\nchecksum = "{subtle}"\n'
        record = swap(swap(READING, 'compiled = ["aws-lc-sys 0.48.0"]', 'compiled = ["subtle 2.6.1"]'), 'fetched = ["ring 0.17.14"]', 'fetched = ["aws-lc-sys 0.48.0", "ring 0.17.14"]')
        record = swap(record, "[packages]\n", f'[packages]\n"subtle 2.6.1" = "{subtle}"\n')
        used = MESSAGES[1] | {"package_id": f"{CRATES_IO}#subtle@2.6.1"}
        plan = PLAN | {step: PLAN[step] | {"files": {}, "lines": [MESSAGES[0], used, MESSAGES[3], MESSAGES[4]]} for step in ("build", "test")}
        fetch = json.loads(swap(json.dumps(PLAN["fetch"]), '"text"', '"MZ"'))  # An object file that the record does not list.
        plan["fetch"] = fetch | {"files": fetch["files"] | {"cargo-home/registry/cache/index/subtle-2.6.1.crate": "", f"{SOURCES}/subtle-2.6.1/lib.rs": "text"}}
        status, output, commands = self.admitted(plan, lock, record)
        self.assertEqual((status, commands), (0, ["toolchain", "-vV", "fetch", "build", "test"]), output)

    def test_each_build_has_new_folders(self):
        status, output, commands = self.admitted(record=READING.removesuffix("```\n") + READING[READING.index("[[build]]"):])
        self.assertEqual((status, commands), (0, ["toolchain", "-vV", "fetch", "build", "test", "-d"] * 2), output)
        self.assertEqual([len({environment[name] for _, environment, _ in self.commands()}) for name in ("CARGO_HOME", "CARGO_TARGET_DIR")], [2, 2])
        self.assertEqual(re.findall("(?m)^.*: built and tested for|^[+] cargo test", output), ["+ cargo test", "+ cargo test", f"{FOLDER}: built and tested for"])

    def test_stops_before_any_command(self):
        features = "the features of rustls are not those of ADR 0044"
        other = swap(MANIFEST, '"tls12", ', "")
        for reason, changed in (
            (f"{OTHER}/kit/Cargo.toml: {features}", {f"{OTHER}/kit/Cargo.toml": other}),
            (f"{OTHER}/kit/cargo.toml: {features}", {f"{OTHER}/kit/cargo.toml": other}),
            (f"{OTHER}/a\\n::add-mask::b\\r%/Cargo.toml: {features}", {f"{OTHER}/a\n::add-mask::b\r%/Cargo.toml": other}),  # A line of its own could look like one of the script.
            (f"command line: {features}", {"record": swap(READING, 'exchange/tls"\ntest', 'rustls/logging"\ntest')}),
            (f"command line: {features}", {"record": swap(READING, 'exchange/tls"\ncompiled', 'rustls/logging"\ncompiled')}),
        ):
            with self.subTest(reason):
                status, output, commands = self.admitted(**changed)
                self.assertEqual((status, commands), (1, []), output)
                self.assertIn(f"##[error]{reason}\n", output)

    def test_manifest_of_another_letter_case(self):
        name = f"{FOLDER}/kit/Cargo.toml"  # The file system of macOS puts both files into one folder.
        (self.root / ".git/info/exclude").write_text(name)
        self.commit({name: MEMBER})
        status, output, commands = self.admitted(**{name.lower().replace("cargo", "Cargo"): MEMBER})
        self.assertEqual((status, commands), (1, []), output)
        self.assertIn(f"'HEAD:{name}']' returned non-zero exit status 128.\n", output)

    def test_two_admitted_folders(self):
        files = {f"{OTHER}/Cargo.lock": LOCK, f"{OTHER}/READING.md": READING.replace(FOLDER, OTHER), f"{OTHER}/Cargo.toml": MANIFEST, f"{OTHER}/exchange/Cargo.toml": MEMBER}
        status, output, commands = self.admitted(json.loads(json.dumps(PLAN).replace(FOLDER, OTHER)), other=entry(files, OTHER), **files)
        self.assertEqual((status, commands), (0, ["toolchain", "-vV", "fetch", "build", "test", "-d"] * 2), output)
        self.assertEqual([command[3] for command, _, _ in self.commands() if command[1] == "fetch"], [f"{FOLDER}/Cargo.toml", f"{OTHER}/Cargo.toml"])
        self.assertEqual(re.findall("(?m)^(.*): built and tested for (.*)$|^[+] (cargo test)", output), [("", "", "cargo test"), (FOLDER, TARGET, ""), ("", "", "cargo test"), (OTHER, TARGET, "")])

    def test_each_target_on_each_runner(self):
        script = self.top / "scripts" / "experiment_crates.py"
        script.write_text(swap(script.read_text(), "/opt/homebrew/opt/rustup/bin", "{home}/.cargo/bin"))  # The stand-ins are there.
        library, texts = "/usr/lib/libSystem.B.dylib", [json.dumps(data.decode("latin-1"))[1:-1] for data in (GOOD, archive(member("a.o/", MACHO)))]
        plan, record = (text.replace(TARGET, MAC).replace(TARGET.replace("-", "_"), MAC.replace("-", "_")) for text in (swap(json.dumps(PLAN), *texts), swap(READING, "libc.so.6", library)))
        plan = json.loads(plan) | {"-L": {"files": {}, "lines": [f"\t{library} (compatibility version 1.0.0, current version 1356.0.0)"], "exit": 0}}
        status, output, commands = self.admitted(plan, record=record, runner="macOS", target=MAC)
        self.assertEqual((status, commands, self.commands()[-1][0][0]), (0, ["toolchain", "-vV", "fetch", "build", "test", "-L"], "otool"), output)
        self.check_variables(MAC)
        for runner, target in (("Linux", MAC), ("macOS", TARGET)):
            status, output, commands = self.admitted(runner=runner, target=target)
            self.assertEqual((status, commands), (1, []), output)
            self.assertIn(f"{FOLDER}: to be tested for {target}: an entry on main admits the lock file\n", output)
            self.assertIn(f"##[error]{FOLDER}: admitted, but this runner does not build for {target}; if an entry is new on main, run all jobs again\n", output)

    def test_stops_after_a_failed_check(self):
        ring, objects = f"{CRATES_IO}#ring@0.17.14", "object files in the fetched packages and in the record differ"
        for step, old, new, reason in (
            ("fetch", "cache/index/ring-0.17.14", "cache/index/other-1.0.0", "downloaded packages (cache) and record differ: other-1.0.0, ring-0.17.14"),
            ("fetch", "src/index/ring-0.17.14/", "src/index/other-1.0.0/", "downloaded packages (src) and record differ: other-1.0.0, ring-0.17.14"),
            ("fetch", '"text"', '"MZ"', f"{objects}: aws-lc-sys-0.48.0/main.rs"),
            ("build", f"path+file://@root@/{FOLDER}/exchange#0.0.0", ring, f"Cargo compiled {ring}, which is not on the list of the record"),
            ("build", f"{FOLDER}/exchange", "elsewhere", f"Cargo compiled path+file://{self.root}/elsewhere#0.0.0, which is not on the list of the record"),
            ("build", f"{FOLDER}/exchange", f"{FOLDER}-other", f"Cargo compiled path+file://{self.root}/{FOLDER}-other#0.0.0, which is not on the list of the record"),
            ("build", "build-script-executed", "compiler-artifact", "the build script of aws-lc-sys did not run"),
            ("build", "Building with", "Other text", "the output of the build script of aws-lc-sys does not show its warnings"),
            ("build", "static=crypto", "framework=Security", "a build script links framework=Security"),
            ("build", "!<arch>\\n/ ", "!<thin>\\n/ ", "libcrypto.a: is a thin archive or a universal file"),
            ("build", json.dumps(GOOD.decode("latin-1"))[1:-1], json.dumps(archive(member("nasm.o/", COFF)).decode("latin-1"))[1:-1], "libcrypto.a: member nasm.o/ is an object file that a package brings"),
            ("test", "static=crypto", "framework=Security", "a build script links framework=Security"),
            ("test", "running 1 test", '{\\"reason\\":\\"compiler-artifact\\",\\"package_id\\":\\"other\\"}', "Cargo compiled other, which is not on the list of the record"),
            ("test", "running 1 test", json.dumps(r'{"reason":"compiler-artifact","package_id":"\ud800\n::add-mask::text"}')[1:-1], r"Cargo compiled \ud800\n::add-mask::text, which is not on the list of the record"),  # Not a character that can be printed.
            ("test", "running 1 test", 'text{\\"reason\\":', "the script failed for a reason it does not know; see the lines above"),
            ("test", f"path+file://@root@/{FOLDER}/exchange#0.0.0", ring, f"Cargo compiled {ring}, which is not on the list of the record"),
            *(("test", '"files": {}', json.dumps({"files": {f"{BUILT}/output": text}})[1:-1], reason) for text, reason in (
                ("text", "the output of the build script of aws-lc-sys does not show its warnings"),
                (PLAN["build"]["files"][f"{BUILT}/output"] + "jitter entropy", "aws-lc-sys leaves out its jitter entropy source"))),
            *(("build", '{"reason": "build-finished"', json.dumps(MESSAGES[2] | second)[:-1] + '}, {"reason": "build-finished"', reason) for second, reason in (  # A second build script.
                ({"package_id": MESSAGES[0]["package_id"], "out_dir": f"@temp@/{SECOND}/out", "linked_libs": [], "linked_paths": []}, "libkit.a: member kit.o/ is an object file that a package brings"),
                ({"package_id": MESSAGES[0]["package_id"], "linked_libs": ["framework=Security"]}, "a build script links framework=Security"),
                ({"out_dir": f"@temp@/{SECOND}/out"}, "the output of the build script of aws-lc-sys does not show its warnings"))),
            ("-d", "libc.so.6", "other.so", "the finished programs and the record name different libraries: libc.so.6, other.so"),
            *((step, '"exit": 0', f'"exit": {code}', reason) for step in ("fetch", "build", "test", "-d") for code, reason in ((101, "returned non-zero exit status 101."), (-9, "died with <Signals.SIGKILL: 9>."))),
        ):
            with self.subTest(step=step, new=new):
                status, output, commands = self.admitted(PLAN | {step: json.loads(swap(json.dumps(PLAN[step]), old, new))})
                self.assertEqual((status, commands[-1]), (1, step), output)
                self.assertRegex(output, "##\\[error\\].*" + re.escape(reason) + "\n\\Z")
                self.assertNotIn("built and tested", output)
        self.assertNotIn(1, [len(set(digits)) for digits in zip(*self.tokens)])  # No digit of the random token is a fixed one.

    def test_change_removes_the_entry(self):
        self.git("update-ref", MAIN, self.commit(WORKSPACE | {ENTRIES: ENTRY}))
        head = self.commit({ENTRIES: "# none\n"})
        self.check(0, f"{FOLDER}: {NOT_TESTED}: the tested change removes the entry")
        self.commit({ENTRIES: ENTRY})
        self.check(0, f"{FOLDER}: {NOT_TESTED}: the tested change removes the entry", arguments=(MAIN, head))

    def test_change_breaks_the_entries(self):
        for text in ("other = 1\n", None, Path("#")):
            self.commit({ENTRIES: text})
            self.check(1, f"##[error]the change leaves {ENTRIES} missing or in another form")

    def test_entries_are_broken_on_main(self):
        for files in ({ENTRIES: "other = 1\n"}, {ENTRIES: None, f"{ENTRIES}/folder": "text"}):
            self.git("update-ref", MAIN, self.commit(WORKSPACE | files))
            self.commit({"docs/other.md": "text"})
            self.check(0, f"{FOLDER}: {NOT_TESTED}: {NO_ENTRY}")

    def test_files_are_those_of_the_commit(self):
        build = ("build", self.main, self.main, "HEAD")
        for name, job in (("rust-toolchain.toml", build), (f"{FOLDER}/Cargo.lock", build), (f"{FOLDER}/READING.md", build), (f"{FOLDER}/Cargo.toml", ("lock",))):
            self.git("checkout", "-q", "--detach", self.main)
            self.commit(WORKSPACE | {".gitattributes": f"{name} ident\n", name: "# $Id$\n"})
            (self.root / name).unlink()
            deleted = self.run_job(*job, WORKSPACE=FOLDER, UPDATES="")
            self.git("checkout", "--", name)
            for status, output in (deleted, self.run_job(*job, WORKSPACE=FOLDER, UPDATES="")):
                with self.subTest(name):
                    self.assertEqual((status, self.commands()), (1, []))
                    self.assertIn(f"##[error]{name} is not the file of the tested commit\n", output)

    def test_symbolic_links(self):
        self.commit({f"{FOLDER}/READING.md": Path("nowhere"), OTHER: Path("../elsewhere")})
        self.check(0, f"{FOLDER}: {NOT_TESTED}: there is no lock file", f"{OTHER}: {NOT_TESTED}: there is no lock file")
        self.commit({"elsewhere/Cargo.lock": "version = 4\n"})
        self.check(1, f"##[error]{OTHER}/Cargo.lock is reached through a symbolic link")

    def check_order(self, job, files, variables, steps, printed=""):
        """Walk through a table of (reason, repair). Every fault of the table is in place at the start, except where another fault hides it, as a symbolic link or an earlier fault in the same file does: it then comes with the repair of that one. After each repair the job must name the reason of the next row, and after the last one it must pass. A folder has one result at a time, so a repair can also give a folder the result that the next step expects."""
        self.commit(files | {".cargo/config": "", ".cargo/config.toml": "[registry]\n", "rust-toolchain.toml": '[toolchain]\nchannel = "stable"\n'})
        variables |= {"GITHUB_ACTIONS": ""}
        for number, (end, repair) in enumerate((
            ("##[error]this is not a GitHub-hosted runner", lambda: variables.update(GITHUB_ACTIONS="true", RUNNER_ENVIRONMENT="self-hosted")),
            ("##[error]this is not a GitHub-hosted runner", lambda: variables.update(RUNNER_ENVIRONMENT="github-hosted")),
            (f"##[error]Cargo configuration file: {self.root}/.cargo/config", lambda: self.commit({".cargo/config": None})),
            ("##[error]rust-toolchain.toml names no version number", lambda: self.commit({"rust-toolchain.toml": None})),
            ("##[error]rust-toolchain.toml names no version number", lambda: self.commit({"rust-toolchain.toml": '[toolchain]\nchannel = "1.100.1"\n'})),
            *steps)):
            status, output = self.run_job(*job, **variables)
            self.assertEqual((self.root / ".cargo" / "config.toml").exists(), number < 2)  # Only a GitHub-hosted runner deletes it.
            self.assertEqual((status, self.commands()), (1, []), output)
            self.assertRegex(output, rf"\A{printed if number > 4 else ''}{re.escape(end)}\n\Z")
            repair()
        self.assertEqual(self.run_job(*job, **variables)[0], 0)

    def test_order_of_the_build_job(self):
        lock, manifest, record, features = swap(LOCK, AWS, "5" * 64), swap(MANIFEST, '"tls12", ', ""), swap(READING, "1.100.1", "1.100.0"), "the features of rustls are not those of ADR 0044"
        undefined = swap(record, 'temp = "a new', 'temp = "an old')
        ours, other = [{f"{FOLDER}/Cargo.lock": one, f"{FOLDER}/READING.md": two} for one, two in ((lock, "record\n"), (lock, undefined), (LOCK, undefined), (LOCK, record), (LOCK, READING))], {f"{OTHER}/Cargo.lock": "version = 4\n", f"{OTHER}/READING.md": "record\n"}
        entries, link = self.commit({ENTRIES: "".join(map(entry, ours)) + entry(other, OTHER)}), Path("../../rust-toolchain.toml")
        self.git("checkout", "-q", "--detach", self.main)
        variables = {"RUNNER_OS": "macOS"}
        self.check_order(("build", "refs/heads/entries", "refs/heads/base", "HEAD"), dict.fromkeys([*ours[0], f"{OTHER}/Cargo.lock"], link) | {ENTRIES: None, f"{FOLDER}/Cargo.toml": "[package]\n", f"{OTHER}/kit": Path("../..")}, variables, (
            ("##[error]Command '['git', 'rev-parse', '--verify', 'refs/heads/entries']' returned non-zero exit status 128.", lambda: self.git("branch", "entries", entries)),
            ("##[error]Command '['git', 'merge-base', 'refs/heads/base', 'HEAD']' returned non-zero exit status 128.", lambda: self.git("branch", "base", self.main)),
            (f"##[error]the change leaves {ENTRIES} missing or in another form", lambda: self.commit({ENTRIES: "# none\n"})),
            (f"##[error]{FOLDER}/Cargo.lock is reached through a symbolic link", lambda: self.commit({f"{FOLDER}/Cargo.lock": lock})),
            (f"##[error]{FOLDER}/READING.md is reached through a symbolic link", lambda: self.commit({f"{FOLDER}/READING.md": "record\n"})),
            (f"##[error]{OTHER}/Cargo.lock is reached through a symbolic link", lambda: self.commit({f"{OTHER}/Cargo.lock": "version = 4\n"})),
            (f"{FOLDER}: to be tested for {TARGET}: an entry on main admits the lock file\n{OTHER}: {NOT_TESTED}: {NO_ENTRY}\n##[error]{OTHER}: the change touches the folder", lambda: self.commit(other | {f"{FOLDER}/Cargo.lock": "other\n"})),
            (f"##[error]{FOLDER}: the change touches the folder", lambda: self.commit(ours[0])),
            (f"##[error]{FOLDER}, {OTHER}: admitted, but this runner does not build for {TARGET}; if an entry is new on main, run all jobs again", lambda: variables.update(RUNNER_OS="Linux")),
            ("##[error]the manifest has no [workspace] table of its own", lambda: self.commit({f"{FOLDER}/Cargo.toml": manifest})),
            ("##[error]the record is not one ```toml block in its fixed form", lambda: self.commit(ours[1])),
            ("##[error]lock file and record differ: aws-lc-sys 0.48.0", lambda: self.commit(ours[2])),
            ("##[error]the record does not define {home} and {temp} as the script fills them", lambda: self.commit(ours[3])),
            (f"##[error]{TARGET}: the variables of the record are not those that the script allows (to move the toolchain: remove the entries on main, change rust-toolchain.toml, add a new record and a new entry): RUSTUP_TOOLCHAIN", lambda: self.commit(ours[4])),
            (f"##[error]{OTHER}/kit is a symbolic link", lambda: self.commit({f"{OTHER}/kit": None})),
            (f"##[error]{FOLDER}/Cargo.toml: {features}", lambda: self.commit({f"{FOLDER}/Cargo.toml": MANIFEST})),
            ("##[error]the manifest has no [workspace] table of its own", lambda: self.commit(dict.fromkeys([*ours[0], *other]))),
        ), printed=r"(?:fatal: .*\n|Tested commit: .*\nEntries: .*\n(?:experiments/.*\n)*?)")

    def test_order_of_the_lock_file_job(self):
        variables, manifest = {"WORKSPACE": f"{FOLDER}/.", "UPDATES": "--quiet"}, f"{FOLDER}/Cargo.toml"
        self.check_order(("lock",), {manifest: Path("nowhere"), f"{FOLDER}/Cargo.lock": Path("nowhere")}, variables, (
            ("##[error]the typed workspace is not one of the three", lambda: variables.update(WORKSPACE=FOLDER)),
            ("##[error]'--quiet': not a package name", lambda: variables.update(UPDATES="")),
            (f"##[error]{manifest} is reached through a symbolic link", lambda: self.commit({manifest: '[package]\nname = "member"\n'})),
            ("##[error]the manifest has no [workspace] table of its own", lambda: self.commit({manifest: "[workspace]\n"})),
            (f"##[error]{FOLDER}/Cargo.lock is reached through a symbolic link", lambda: self.commit({f"{FOLDER}/Cargo.lock": None})),
        ))

    def test_output_of_git(self):
        (self.top / "git").write_text(f'#!/bin/sh\necho "::add-mask::text" >&2\nexec "{shutil.which("git")}" "$@"\n')
        (self.top / "git").chmod(0o755)
        self.check(0, "::add-mask::text", f"{FOLDER}: {NOT_TESTED}: there is no lock file", PATH=f"{self.top}:{os.environ['PATH']}")

    def test_errors_of_the_system_and_of_git(self):
        self.commit(WORKSPACE | {f"{FOLDER}/READING.md": None, f"{FOLDER}/READING.md/text": "text"})
        self.check(1, f"##[error][Errno 21] Is a directory: '{self.root}/{FOLDER}/READING.md'")
        self.check(1, "##[error]Command '['git', 'merge-base', 'nothing', 'HEAD']' returned non-zero exit status 128.", arguments=("nothing", "HEAD"))
        self.check(1, "##[error]Command '['git', 'rev-parse', '--verify', '']' returned non-zero exit status 128.", arguments=(self.main, "HEAD"), main="")

    def test_unexpected_exception(self):
        status, output = self.run_job("lock")  # Without the variable WORKSPACE.
        self.assertEqual(status, 1)
        self.assertRegex(output, r"(?s)Traceback .*KeyError: 'WORKSPACE'\n.*##\[error\]the script failed for a reason it does not know; see the lines above\n$")

    def test_wrong_arguments(self):
        for arguments in ((), ("build", "HEAD", "HEAD"), ("lock", "HEAD"), ("other", "HEAD", "HEAD", "HEAD")):
            self.assertEqual(self.run_job(*arguments), (1, "##[error]usage: run_experiment_crates.py build MAIN BASE HEAD, or run_experiment_crates.py lock\n"))
        self.assertEqual(len(set(self.tokens)), 4)

    def test_lock_file_job_and_the_manifest_of_the_crate_list(self):
        folder = "third_party/crypto-crates/lock"
        good = '[package]\nname = "crate-list"\n[workspace]\n[dependencies]\nsha2 = { version = "=0.11.3" }\n'
        self.commit({f"{folder}/Cargo.toml": good.replace('"=0.11.3"', '"=0.11.3", git = "https://x.invalid/a"')})
        status, output = self.run_job("lock", WORKSPACE=folder, UPDATES="")
        self.assertEqual((status, self.commands()), (1, []), output)
        self.assertIn("##[error]a dependency of the crate list is not one version from crates.io\n", output)
        self.commit({f"{folder}/Cargo.toml": good})
        status, output = self.run_job("lock", WORKSPACE=folder, UPDATES="")
        self.assertEqual(status, 0, output)
        self.assertEqual([command for command, _, _ in self.commands()][-1], ["cargo", "generate-lockfile", "--manifest-path", f"{folder}/Cargo.toml"])

    def test_lock_file_job(self):
        self.commit(WORKSPACE | {f"{FOLDER}/Cargo.lock": "##[group]text of the branch\nversion = 4\n"})
        status, output = self.run_job("lock", WORKSPACE=FOLDER, UPDATES="cc@1.2.60=1.2.50 ring@0.17.15=0.17.14")
        self.assertEqual(status, 0, output)
        manifest = ["--manifest-path", f"{FOLDER}/Cargo.toml"]
        commands = self.commands()
        self.assertEqual([command for command, _, _ in commands], [
            ["rustup", "toolchain", "install", "1.100.1", "--profile", "minimal", "--no-self-update"],
            ["rustc", "-vV"],
            ["cargo", "generate-lockfile", *manifest],
            ["cargo", "update", *manifest, "cc@1.2.60", "--precise", "1.2.50"],
            ["cargo", "update", *manifest, "ring@0.17.15", "--precise", "0.17.14"],
        ])
        lines = [" ".join(command) for command, _, _ in commands]
        self.assertIn("".join(f"+ {line}\n::add-mask::{line}\n::error::a line without an end" for line in lines), output)
        temporary, = (self.top / "temp").iterdir()
        self.assertEqual(list(temporary.iterdir()), [])  # The stand-ins write nothing there, so the Cargo home was new and empty.
        home = str(self.top / "home")
        for _, environment, folder in commands:
            environment.pop("LC_CTYPE", None)  # Python itself sets it in the stand-in when no locale is given.
            self.assertEqual(environment, {"PATH": f"{home}/.cargo/bin:/usr/bin:/bin", "HOME": home, "CARGO_HOME": f"{temporary}/cargo-home", "RUSTUP_TOOLCHAIN": "1.100.1", "CARGO_REGISTRY_GLOBAL_MIN_PUBLISH_AGE": "21 days"})
            self.assertEqual(folder, str(self.root))
            self.assertIn("".join(f"  {name}={value}\n" for name, value in environment.items()), output)
        written = "generated\ncc@1.2.60 --precise 1.2.50\nring@0.17.15 --precise 0.17.14\n"
        self.assertIn(f"{FOLDER}/Cargo.lock, SHA-256 {hashlib.sha256(written.encode()).hexdigest()}:\n{written}", output)
        self.commit({f"{FOLDER}/Cargo.lock": None})
        status, output = self.run_job("lock", WORKSPACE=FOLDER, UPDATES="")
        self.assertEqual(status, 0, output)
        self.assertEqual(len({environment["CARGO_HOME"] for _, environment, _ in self.commands()}), 2)

    def test_lock_file_job_and_symbolic_links(self):
        manifest = {"elsewhere/Cargo.toml": "[workspace]\n"}
        for name, files in ((f"{FOLDER}/Cargo.lock", {f"{FOLDER}/Cargo.toml": "[workspace]\n", f"{FOLDER}/Cargo.lock": Path("../../../outside")}),
                            (f"{FOLDER}/Cargo.lock", {f"{FOLDER}/Cargo.toml": "[workspace]\n", f"{FOLDER}/Cargo.lock": Path("Cargo.lock/##[error]text of the branch")}),
                            (f"{FOLDER}/Cargo.toml", manifest | {f"{FOLDER}/Cargo.toml": Path("../../elsewhere/Cargo.toml")}),
                            (f"{FOLDER}/Cargo.toml", manifest | {FOLDER: Path("../elsewhere")})):
            with self.subTest(files):
                self.git("checkout", "-q", "--detach", self.main)
                self.commit(files)
                self.assertEqual(self.run_job("lock", WORKSPACE=FOLDER, UPDATES=""), (1, f"##[error]{name} is reached through a symbolic link\n"))
                self.assertEqual((self.commands(), os.path.lexists(self.top / "outside")), ([], False))

    def test_lock_file_job_stops(self):
        self.assertEqual(self.run_job("lock", WORKSPACE=OTHER, UPDATES=""), (1, "##[error]the manifest has no [workspace] table of its own\n"))  # There is no manifest.
        self.commit(WORKSPACE)
        status, output = self.run_job("lock", WORKSPACE=FOLDER, UPDATES="broken@1.0.0=1.0.1 cc@1.0.0=1.0.1")
        self.assertEqual((status, len(self.commands())), (1, 4), output)
        self.assertIn(f"##[error]Command '['cargo', 'update', '--manifest-path', '{FOLDER}/Cargo.toml', 'broken@1.0.0', '--precise', '1.0.1']' returned non-zero exit status 101.\n", output)
        self.assertNotIn("SHA-256", output)


if __name__ == "__main__":
    unittest.main()
