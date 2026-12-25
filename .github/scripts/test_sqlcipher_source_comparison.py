"""Tests of .github/workflows/sqlcipher-source-comparison.yml.

The step scripts of the workflow run on made-up data: a made-up key, release and crate in a
temporary folder. They run as they are written there, except that curl may read a file from
disk in place of an HTTPS address, and with a PATH that holds only the programs whose
versions the job records. That PATH does not reach the made-up generator: the workflow
starts it with a PATH of its own. Nothing is fetched from the network. The only file of
SQLCipher that is read is the public key file of its maker. A missing workflow, key file or
program fails the tests.
"""

import base64
import gzip
import hashlib
import io
import os
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
WORKFLOW = ROOT / ".github/workflows/sqlcipher-source-comparison.yml"
KEY_FILE = ".github/sqlcipher-release-key.gpg"
PROGRAMS = ("bash", "git", "gpg", "gpg-agent", "gpgconf", "gpg-connect-agent", "make", "cc", "curl", "tar", "gzip", "sha256sum", "awk", "diff", "cmp")
TIMEOUT_SECONDS = 60
# The programs whose versions each job must record: those that its steps name, and those that gpg, make and cc start.
RECORDED = {
    "generate": "sh bash git gpg gpg-agent gpgconf gpg-connect-agent make cc as ld curl tar gzip sha256sum awk cat cmp cp cut diff env find grep mkdir mv readlink rm sed sleep sort touch uname wc xargs",
    "compare": "bash curl tar gzip sha256sum awk cat cut find grep mkdir od readlink sed sort tail uname wc xargs",
}

RECORD = "Record the image and the tools"
SIGNATURE = "Check the signature of the release tag"
GENERATE = "Generate the source from the release"
HASHES = "Hash the generated files"
DIFFERENCE = "Show the raw difference"
CRATE_HASH = "Check the hash of the crate file"
FILE_LIST = "List every file of the crate"
BUILD_FILES = "Check which files the crate hands to the build"
DECISION = "Compare the source files"

NOT_PLAIN = "files with ordinary names, so tar and cargo may read it differently."
NOT_SIGNED = "::error::The recorded key did not sign this tag while it was valid."
FORGED = "\r::error::forged\\n::error::forged\\n x ##[add-mask]forged\\n"

# Stand in for the release's Tcl interpreter, configure script and makefile. Each fails if the workflow calls it in another way or lets it see the files of the runner.
JIMSH = """#warning ##[add-mask]forged
#include <stdio.h>
#include <stdlib.h>
int main(void) { puts("0.0"); return getenv("GITHUB_OUTPUT") || getenv("RUNNER_TEMP") ? 9 : 0; }
"""
CONFIGURE = f"""#!/bin/sh
[ "$1" = --disable-tcl ] && [ -x ./jimsh0 ] && [ -z "$GITHUB_OUTPUT$RUNNER_TEMP" ] || exit 9
printf '{FORGED}'
cp Makefile.in Makefile
"""
MAKEFILE = f"""CC = cc
B.tclsh = @SHELL@
CFLAGS.jimsh = \r::error::forged ##[add-mask]forged
sqlite3.c:
\t@[ -z "$$GITHUB_OUTPUT$$RUNNER_TEMP" ]
\t@printf '{FORGED}'
\tcp in/* .
\tcp jimsh0 jimsh
"""
SOURCES = {"sqlite3.c": "int a;\n" * 1000, "sqlite3.h": "int h;\n", "sqlite3ext.h": "int e;\n"}
CRATE_NAMES = {"sqlite3.c": "sqlcipher.c", "sqlite3.h": "sqlite3.h", "sqlite3ext.h": "sqlite3ext.h"}
# Too long for a file header, so GNU tar writes one more entry for it, as in the real crate.
LONG_NAME = "libtomcrypt/" + "made-up/" * 12 + "made_up.c"
OUTPUTS = {"sqlite3.c": "sqlite3_c", "sqlite3.h": "sqlite3_h", "sqlite3ext.h": "sqlite3ext_h"}
LIB = """pub const SOURCE_FILE: &str = "sqlcipher.c";
pub const HEADER_FILE: &str = "sqlite3.h";
pub const LIBTOMCRYPT_SOURCES: &[&str] = &include!("libtomcrypt_sources.rs");
pub fn source_dir() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/sqlcipher"))
}
"""
LIST = '["libtomcrypt/made_up.c"]\n'
MANIFEST = """[package]
name = "made-up"
build = false
[lib]
path = "src/lib.rs"
"""


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def tar_entry(name, data=b"", kind=tarfile.REGTYPE):
    """Return the blocks of one entry as GNU tar writes them, for a name of at most 100 characters."""
    entry = tarfile.TarInfo(name)
    entry.size, entry.type = len(data), kind
    return entry.tobuf(tarfile.GNU_FORMAT) + data + bytes(-len(data) % 512)


def long_name(data):
    """Return the entry that gives the next entry its name."""
    return tar_entry("././@LongLink", data, tarfile.GNUTYPE_LONGNAME)


def changed_header(archive, offset, value):
    """Return the tar file with value at offset in its first header, and with the checksum that fits."""
    header = bytearray(archive[:512])
    header[offset:offset + len(value)] = value
    header[148:156] = b" " * 8
    header[148:156] = b"%06o\0 " % sum(header)
    return bytes(header) + archive[512:]


def read_workflow():
    """Return the workflow's text, its env block and, per job, the (name, script) of each run step."""
    text = WORKFLOW.read_text(encoding="utf-8")
    env, jobs, job, name = {}, {}, None, None
    top = None
    lines = iter(text.splitlines())
    for line in lines:
        if re.match(r"\S", line) and not line.startswith("#"):
            top = line.split(":")[0]
        elif top == "env" and (found := re.fullmatch(r"  ([A-Z0-9_]+): (.+)", line)):
            value = found[2]
            env[found[1]] = value[1:-1] if value[0] in "'\"" else value
        elif top == "jobs" and (found := re.fullmatch(r"  ([a-z]+):", line)):
            job = jobs.setdefault(found[1], [])
        elif found := re.fullmatch(r"      - name: (.+)", line):
            name = found[1]
        elif line == "        run: |":
            script = []
            for line in lines:
                if line and not line.startswith(" " * 10):
                    raise AssertionError(f"a run block is not followed by an empty line: {line}")
                if not line:
                    break
                script.append(line[10:])
            job.append((name, "\n".join(script) + "\n"))
    return text, env, jobs


def call(*args, cwd=None, env=None, answers=None):
    return subprocess.run(
        [str(arg) for arg in args], cwd=cwd, env=env, input=answers, check=True, capture_output=True, text=True, timeout=TIMEOUT_SECONDS
    ).stdout


class Key:
    """A made-up release key: a primary key that certifies and a subkey that signs, from 2020-01-01."""

    def __init__(self, home, primary_ends="2036-01-01", subkey_ends="2036-01-01"):
        self.home = home
        home.mkdir(mode=0o700)
        self.gpg("--quick-gen-key", "made-up ##[add-mask]forged <made-up@example.invalid>", "ed25519", "cert", primary_ends)
        self.primary = self.fingerprints()[0]
        self.gpg("--quick-add-key", self.primary, "ed25519", "sign", subkey_ends)
        self.signer = self.fingerprints()[1]

    def gpg(self, *args, day="20200101", answers=None):
        return call(
            "gpg", "--homedir", self.home, "--batch", "--passphrase", "", "--faked-system-time", f"{day}T120000!", *args, answers=answers
        )

    def fingerprints(self):
        listing = call("gpg", "--homedir", self.home, "--batch", "--with-colons", "--with-subkey-fingerprint", "--list-keys")
        return [line.split(":")[9] for line in listing.splitlines() if line.startswith("fpr:")]

    def export(self):
        return subprocess.run(
            ["gpg", "--homedir", str(self.home), "--export"], check=True, capture_output=True, timeout=TIMEOUT_SECONDS
        ).stdout

    def prolong(self):
        self.gpg("--quick-set-expire", self.primary, "2036-01-01", day="20221201")
        self.gpg("--quick-set-expire", self.primary, "2036-01-01", "*", day="20221201")

    def revoke_signer(self):
        """Revoke the signing subkey and leave the primary key valid."""
        self.gpg(
            "--pinentry-mode", "loopback", "--command-fd", "0", "--edit-key", self.primary,
            day="20221201", answers="key 1\nrevkey\ny\n0\n\ny\nsave\n",
        )

    def signature(self, text, folder):
        """Return the packet of a signature of the text by the signing subkey."""
        (folder / "text").write_text(text, encoding="utf-8")
        self.gpg("--yes", "--local-user", f"{self.signer}!", "--output", folder / "signature", "--detach-sign", folder / "text", day="20250601")
        return (folder / "signature").read_bytes()

    def revocation(self):
        text = (self.home / "openpgp-revocs.d" / f"{self.primary}.rev").read_text(encoding="utf-8")
        return text.replace("\n:---", "\n---")


class SourceComparisonTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        missing = [program for program in PROGRAMS if shutil.which(program) is None]
        if sys.platform != "linux" or missing:
            raise AssertionError(f"These tests need Linux and these programs, which are missing: {missing}")
        for path in (WORKFLOW, ROOT / KEY_FILE):
            if not path.is_file():
                raise AssertionError(f"{path.relative_to(ROOT)} is missing")
        cls.text, cls.env, cls.jobs = read_workflow()
        cls.base = Path(tempfile.mkdtemp(prefix="cmp-"))
        cls.addClassCleanup(shutil.rmtree, cls.base, ignore_errors=True)
        cls.count = 0
        cls.key = cls.new_key()
        cls.release = cls.new_release(cls.key)

    @classmethod
    def folder(cls):
        cls.count += 1
        path = cls.base / str(cls.count)
        path.mkdir()
        return path

    @classmethod
    def stop_agent(cls, home):
        subprocess.run(["gpgconf", "--homedir", str(home), "--kill", "all"], capture_output=True, timeout=TIMEOUT_SECONDS)

    @classmethod
    def new_key(cls, **ends):
        home = cls.folder() / "key"
        cls.addClassCleanup(cls.stop_agent, home)
        return Key(home, **ends)

    @classmethod
    def new_release(cls, key, signed="20250601", shell="$(JIMSH)", configure=CONFIGURE, makefile=MAKEFILE):
        """Return the env entries of a made-up release: a repository with one tag, signed by key unless it is None."""
        repository = cls.folder()
        (repository / "autosetup").mkdir()
        (repository / "autosetup/jimsh0.c").write_text(JIMSH, encoding="utf-8")
        (repository / "configure").write_text(configure, encoding="utf-8")
        (repository / "Makefile.in").write_text(makefile.replace("@SHELL@", shell), encoding="utf-8")
        (repository / "configure").chmod(0o755)
        (repository / "in").mkdir()
        for name, text in SOURCES.items():
            (repository / "in" / name).write_text(text, encoding="utf-8")
        env = cls.process_env()
        call("git", "init", "-q", cwd=repository, env=env)
        call("git", "add", "-A", cwd=repository, env=env)
        call("git", "commit", "-q", "-m", "made-up", cwd=repository, env=env)
        tag = cls.env["RELEASE_TAG"]
        if key is None:
            call("git", "tag", "-a", "-m", "made-up", tag, cwd=repository, env=env)
        else:
            gpg = cls.folder() / "gpg"
            gpg.write_text(f'#!/bin/sh\nexec gpg --homedir "{key.home}" --faked-system-time {signed}T120000! "$@"\n', encoding="utf-8")
            gpg.chmod(0o755)
            call("git", "-c", f"gpg.program={gpg}", "tag", "-s", "-u", f"{key.signer}!", "-m", "made-up", tag, cwd=repository, env=env)
        return {
            "RELEASE_URL": f"file://{repository}",
            "TAG_OBJECT": call("git", "rev-parse", tag, cwd=repository, env=env).strip(),
            "RELEASE_COMMIT": call("git", "rev-parse", "HEAD", cwd=repository, env=env).strip(),
        }

    def tag_text(self, release):
        """Return the text of the tag object that its signature covers."""
        repository = release["RELEASE_URL"].removeprefix("file://")
        return call("git", "cat-file", "tag", self.env["RELEASE_TAG"], cwd=repository, env=self.process_env()).split("-----BEGIN ")[0]

    def replace_tag(self, release, text, *signatures):
        """Put a tag object with this text and these signatures in the place of the tag. Return the env entries of the release."""
        packets = base64.encodebytes(b"".join(signatures)).decode()
        text += f"-----BEGIN PGP SIGNATURE-----\n\n{packets}-----END PGP SIGNATURE-----\n"
        repository, env = release["RELEASE_URL"].removeprefix("file://"), self.process_env()
        tag_object = call("git", "hash-object", "-t", "tag", "-w", "--stdin", cwd=repository, env=env, answers=text).strip()
        call("git", "update-ref", f"refs/tags/{self.env['RELEASE_TAG']}", tag_object, cwd=repository, env=env)
        return {**release, "TAG_OBJECT": tag_object}

    @classmethod
    def new_crate(cls, sources=None, lib=LIB, manifest=MANIFEST, others=None, headers=None):
        """Return the env entries of a made-up crate file. The recorded hashes are those of LIB, LIST and MANIFEST."""
        path = cls.folder() / "made-up.crate"
        files = {f"sqlcipher/{CRATE_NAMES[name]}": text for name, text in {**SOURCES, **(sources or {})}.items()}
        files.update({"src/lib.rs": lib, "src/libtomcrypt_sources.rs": LIST, "Cargo.toml": manifest, LONG_NAME: "", **(others or {})})
        files = {name: text for name, text in files.items() if text is not None}
        with tarfile.open(path, "w:gz", format=tarfile.PAX_FORMAT if headers else tarfile.GNU_FORMAT) as archive:
            for name, text in files.items():
                entry = tarfile.TarInfo(f"made-up-1.0.0/{name}")
                entry.size = len(text.encode())
                entry.pax_headers = headers or {}
                archive.addfile(entry, io.BytesIO(text.encode()))
        return {
            "CRATE_URL": f"file://{path}",
            "CRATE_SHA256": sha256(path.read_bytes()),
            "CRATE_FILES": str(len(files)),
            "LIB_SHA256": sha256(LIB.encode()),
            "LIST_SHA256": sha256(LIST.encode()),
            "MANIFEST_SHA256": sha256(MANIFEST.encode()),
        }

    @classmethod
    def changed_crate(cls, change):
        """Return the env entries of a made-up crate whose tar file went through the function change, which returns it in gzip parts."""
        crate = cls.new_crate()
        path = Path(crate["CRATE_URL"].removeprefix("file://"))
        path.write_bytes(b"".join(gzip.compress(part) for part in change(gzip.decompress(path.read_bytes()))))
        return {**crate, "CRATE_SHA256": sha256(path.read_bytes())}

    @classmethod
    def recorded_programs(cls, job):
        """Return the programs whose versions the first step of the job records."""
        name, script = cls.jobs[job][0]
        (names,) = re.findall(r"^for tool in (.+); do$", script, re.MULTILINE)
        return names.split() if name == RECORD else []

    @classmethod
    def programs(cls, job, noisy=()):
        """Return a folder with the recorded programs of the job. The noisy ones print a forged command as an error first."""
        folder = cls.folder()
        for name in cls.recorded_programs(job):
            real = shutil.which(name)
            if real is None:
                raise AssertionError(f"{name} is recorded and missing")
            if name in noisy:
                # For git only the commands that read the release: the others print object names and fixed text.
                (folder / name).write_text(
                    f"#!/bin/bash\n[[ {name} != git || \" $* \" =~ ' '(fetch|archive)' ' ]] && printf '{FORGED}' >&2\nexec {real} \"$@\"\n",
                    encoding="utf-8",
                )
                (folder / name).chmod(0o755)
            else:
                (folder / name).symlink_to(real)
        return folder

    @classmethod
    def process_env(cls):
        return {
            "PATH": os.environ["PATH"],
            "HOME": str(cls.base),
            "GIT_CONFIG_GLOBAL": "/dev/null",
            "GIT_CONFIG_NOSYSTEM": "1",
            **{f"GIT_{role}_{field}": "made-up@example.invalid" for role in ("AUTHOR", "COMMITTER") for field in ("NAME", "EMAIL")},
        }

    def run_job(self, job, *entries, key=None, key_file=None, last=None, noisy=()):
        """Run the steps of a job up to the step last. Return the failed step or None, the output and the job outputs."""
        key = key or self.key
        exported = key.export()
        workspace, temp = self.folder(), self.folder()
        self.addCleanup(self.stop_agent, temp / "compare/gnupg")
        (workspace / ".github").mkdir()
        (workspace / KEY_FILE).write_bytes(exported if key_file is None else key_file)
        outputs = temp / "outputs"
        outputs.touch()
        env = {
            **self.process_env(),
            **self.env,
            "PATH": str(self.programs(job, noisy)),
            "ImageOS": "made-up-image",
            "ImageVersion": "1.2.3",
            "KEY_FILE_SHA256": sha256(exported),
            "SIGNING_KEY": key.signer,
            "PRIMARY_KEY": key.primary,
            "RUNNER_TEMP": str(temp),
            "GITHUB_WORKSPACE": str(workspace),
            "GITHUB_OUTPUT": str(outputs),
        }
        for entry in entries:
            env.update(entry)
        output, failed = "", None
        for name, script in self.jobs[job]:
            done = subprocess.run(
                ["bash", "--noprofile", "--norc", "-eo", "pipefail", "-c", script.replace("--proto '=https'", "--proto '=file'")],
                cwd=workspace, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=TIMEOUT_SECONDS,
            )
            output += done.stdout.decode("utf-8", "replace")
            if done.returncode:
                failed = name
            if failed or name == last:
                break
        self.assert_no_forged_command(output)
        # The shell says so for a program that is not recorded, unless the step discards its errors.
        self.assertNotIn("command not found", output)
        return failed, output, dict(line.split("=", 1) for line in outputs.read_text(encoding="utf-8").splitlines())

    def assert_no_forged_command(self, output):
        for line in re.split(r"[\r\n]", output):
            if line.lstrip().startswith("::"):
                self.assertNotIn("forged", line)
            self.assertNotIn("##[", line)

    def assert_signature_refused(self, *entries, message=NOT_SIGNED, **options):
        failed, output, _ = self.run_job("generate", *entries, last=SIGNATURE, **options)
        self.assertEqual(failed, SIGNATURE, output)
        self.assertIn(message, output)

    def decide(self, crate=None, noisy=(), **hashes):
        """Run the job compare with the hashes of the made-up sources, or with the given ones."""
        given = {OUTPUTS[name].upper(): sha256(text.encode()) for name, text in SOURCES.items()}
        return self.run_job("compare", crate or self.new_crate(), {**given, **hashes}, noisy=noisy)[:2]

    # The recorded values and the shape of the workflow

    def test_key_file_is_the_recorded_one(self):
        data = (ROOT / KEY_FILE).read_bytes()
        self.assertEqual(sha256(data), self.env["KEY_FILE_SHA256"])
        home = self.folder()
        home.chmod(0o700)
        self.addCleanup(self.stop_agent, home)
        listing = call(
            "gpg", "--homedir", home, "--batch", "--with-colons", "--with-subkey-fingerprint", "--show-keys", ROOT / KEY_FILE
        )
        prints = [line.split(":")[9] for line in listing.splitlines() if line.startswith("fpr:")]
        self.assertEqual(prints[0], self.env["PRIMARY_KEY"])
        self.assertIn(self.env["SIGNING_KEY"], prints[1:])

    def test_workflow_starts_by_hand_and_only_reads(self):
        code = "\n".join(line for line in self.text.splitlines() if not line.lstrip().startswith("#"))
        self.assertIn("\non:\n  workflow_dispatch:\n\npermissions:\n  contents: read\n\n", code)
        self.assertEqual(code.count("permissions:"), 1)
        self.assertEqual(re.findall(r"uses: (\S+)@[0-9a-f]{40} ", code), ["actions/checkout"])
        self.assertEqual(code.count("uses:"), 1)
        self.assertIn("persist-credentials: false", code)
        self.assertNotRegex(code, r"secrets|inputs|github\.token|sudo|apt")
        # GitHub gives a shell that is named here the option pipefail, which every step relies on.
        self.assertIn("\ndefaults:\n  run:\n    shell: bash\n\n", code)
        self.assertEqual(code.count("shell:"), 1)
        # Another project's code runs only on GitHub's own machines, for a limited time.
        self.assertEqual(re.findall(r"runs-on: (.+)", code), ["ubuntu-24.04"] * 2)
        self.assertEqual(re.findall(r"timeout-minutes: (.+)", code), ["20", "10"])
        downloads = [line for line in code.splitlines() if re.match(r"\s*curl ", line)]
        self.assertEqual([line.count(" --proto '=https' ") for line in downloads], [1, 1])
        self.assertIn("    name: generate\n    if: github.ref == 'refs/heads/main'\n", code)
        # Only the step that decides nothing may fail without stopping its job.
        self.assertEqual(code.count("continue-on-error:"), 1)
        self.assertIn(f"      - name: {DIFFERENCE}\n        continue-on-error: true\n", code)

    def test_deciding_job_takes_three_hashes_and_no_release_file(self):
        self.assertEqual([name for name, _ in self.jobs["generate"]][1:], [SIGNATURE, GENERATE, HASHES, DIFFERENCE])
        self.assertEqual([name for name, _ in self.jobs["compare"]][1:], [CRATE_HASH, FILE_LIST, BUILD_FILES, DECISION])
        _, compare = self.text.split("\n  compare:\n")
        self.assertIn("    needs: generate\n", compare)
        self.assertNotRegex(compare, r"RELEASE_|checkout|configure|make |cc ")
        for name in OUTPUTS.values():
            self.assertIn(f"      {name}: ${{{{ steps.hashes.outputs.{name} }}}}\n", self.text)
            self.assertIn(f"          {name.upper()}: ${{{{ needs.generate.outputs.{name} }}}}\n", compare)
        self.assertEqual(compare.count("${{"), 3)

    def test_each_job_records_the_versions(self):
        """The list is fixed here, so that no program can leave the record unnoticed."""
        packages = [
            dict(re.findall(r"^(Package|Status|Version): (.+)$", entry, re.MULTILINE))
            for entry in Path("/var/lib/dpkg/status").read_text(encoding="utf-8").split("\n\n")
        ]
        installed = [f"{entry['Package']} {entry['Version']}" for entry in packages if entry.get("Status", "").endswith(" installed")]
        self.assertGreater(len(installed), 50)
        for job in self.jobs:
            self.assertEqual(self.recorded_programs(job), RECORDED[job].split())
            failed, output, _ = self.run_job(job, last=RECORD)
            self.assertIsNone(failed, output)
            self.assertIn("image: made-up-image 1.2.3\n", output)
            for name in self.recorded_programs(job):
                with self.subTest(job=job, name=name):
                    # The shell sh has no option that prints its version, so its package gives it.
                    self.assertRegex(output, rf"(?m)^{name}: /\S+, " + (r"prints no version, see its package$" if name == "sh" else r".*\d\.\d"))
            if job == "generate":
                self.assertEqual(output.split("\npackages of the image:\n")[1].splitlines(), installed)

    def test_each_job_stops_when_a_program_is_missing(self):
        for job in self.jobs:
            with self.subTest(job):
                folder = self.programs(job)
                (folder / "find").unlink()
                failed, output, _ = self.run_job(job, {"PATH": str(folder)}, last=RECORD)
                self.assertEqual(failed, RECORD, output)
                self.assertIn("::error::The program find is missing.\n", output)

    def test_programs_that_read_outside_text_cannot_command_the_runner(self):
        """Neither can names inside the crate file, which tar repeats."""
        name = "x\r\n::error::forged ##[add-mask]forged"
        crate = self.new_crate(others={name: "x"}, headers={f"{name}\nx": "1"})
        failed, output, _ = self.run_job("generate", self.release, crate, noisy=("gpg", "git", "curl", "tar"))
        self.assertIsNone(failed, output)
        # One each for gpg (import, list), git (fetch, archive), curl, tar (release, crate), configure and make.
        self.assertEqual(output.count("| ^M::error::forged"), 9)
        failed, output = self.decide(noisy=("curl", "gzip", "od", "tail", "tar", "sort", "xargs"))
        self.assertIsNone(failed, output)
        # One each for curl, tail, tar, sort and xargs, and two each for gzip and od.
        self.assertEqual(output.count("| ^M::error::forged"), 9)
        failed, output = self.decide(noisy=("find",))
        self.assertEqual(failed, FILE_LIST, output)

    # The job generate

    def test_generate_passes_and_hands_over_the_hashes(self):
        failed, output, outputs = self.run_job("generate", self.release, self.new_crate())
        self.assertIsNone(failed, output)
        self.assertEqual(outputs, {OUTPUTS[name]: sha256(text.encode()) for name, text in SOURCES.items()})
        self.assertEqual(output.count("none, byte for byte"), 3)
        for name, text in SOURCES.items():
            self.assertIn(f"\n{sha256(text.encode())}  {name}\n", output)
        self.assertEqual(output.count("--version\n| 0.0\n"), 2)

    def test_generate_prints_the_whole_difference(self):
        crate = self.new_crate({"sqlite3.c": "int b;\n" * 999 + "last ##[add-mask]forged\r::error::forged\n"})
        failed, output, outputs = self.run_job("generate", self.release, crate)
        self.assertIsNone(failed, output)
        self.assertEqual(outputs["sqlite3_c"], sha256(SOURCES["sqlite3.c"].encode()))
        self.assertIn("\n2002 lines:\n", output)
        self.assertEqual(output.count("| < int a;\n"), 1000)
        self.assertEqual(output.count("| > int b;\n"), 999)
        self.assertIn("| > last ##\\[add-mask]forged^M::error::forged\n", output)

    def test_generate_refuses_another_tcl_shell(self):
        for shell in ("/usr/bin/tclsh", "$(JIMSH) /usr/bin/tclsh"):
            with self.subTest(shell):
                failed, output, _ = self.run_job("generate", self.new_release(self.key, shell=shell), self.new_crate())
                self.assertEqual(failed, GENERATE, output)
                self.assertIn("own Tcl interpreter is not the one", output)

    def test_generate_stops_when_the_generator_fails(self):
        """Also after it wrote every file."""
        for broken in ({"configure": f"{CONFIGURE}exit 1\n"}, {"makefile": f"{MAKEFILE}\t@exit 1\n"}):
            with self.subTest(*broken):
                failed, output, outputs = self.run_job("generate", self.new_release(self.key, **broken), self.new_crate())
                self.assertEqual((failed, outputs), (GENERATE, {}), output)

    def test_generate_shows_no_difference_to_a_wrong_or_incomplete_crate(self):
        failed, output, _ = self.run_job("generate", self.release, {**self.new_crate(), "CRATE_SHA256": "0" * 64})
        self.assertEqual(failed, DIFFERENCE, output)
        self.assertNotIn("Difference between", output)
        crate = self.new_crate({"sqlite3ext.h": None})
        failed, output, _ = self.run_job("generate", self.release, crate)
        self.assertEqual(failed, DIFFERENCE, output)
        failed, output = self.decide(crate)
        self.assertEqual(failed, DECISION, output)

    def test_signature_passes_when_the_key_expired_since(self):
        key = self.new_key(primary_ends="2023-01-01", subkey_ends="2023-01-01")
        failed, output, _ = self.run_job("generate", self.new_release(key, signed="20210601"), key=key, last=SIGNATURE)
        self.assertIsNone(failed, output)
        self.assertIn("EXPKEYSIG", output)

    def test_signature_passes_for_a_key_without_expiry_until_it_is_revoked(self):
        key = self.new_key(primary_ends="never", subkey_ends="never")
        release = self.new_release(key)
        failed, output, _ = self.run_job("generate", release, key=key, last=SIGNATURE)
        self.assertIsNone(failed, output)
        self.assertRegex(output, rf"\| {key.signer} \d+ 99999999999\n")
        key.revoke_signer()
        self.assert_signature_refused(release, key=key)

    def test_signature_refuses_a_key_that_had_expired(self):
        for ends in ({"primary_ends": "2023-01-01"}, {"subkey_ends": "2023-01-01"}):
            with self.subTest(ends):
                key = self.new_key(**ends)
                recorded = key.export()
                key.prolong()
                release = self.new_release(key)
                # The recorded file is the one from before the key was prolonged.
                self.assert_signature_refused(release, {"KEY_FILE_SHA256": sha256(recorded)}, key=key, key_file=recorded)

    def test_signature_refuses_another_signer(self):
        other = self.new_key()
        both = self.key.export() + other.export()
        # The key file holds the other key too, so only its fingerprint can refuse it.
        self.assert_signature_refused(self.new_release(other), {"KEY_FILE_SHA256": sha256(both)}, key_file=both)
        # Each recorded fingerprint alone refuses a valid key of the file that is not the recorded one.
        self.assert_signature_refused(
            self.release, {"KEY_FILE_SHA256": sha256(both), "PRIMARY_KEY": other.primary}, key_file=both
        )
        key = self.new_key()
        release = self.new_release(key)
        key.gpg("--quick-add-key", key.primary, "ed25519", "sign", "2036-01-01")
        second = (set(key.fingerprints()) - {key.primary, key.signer}).pop()
        self.assert_signature_refused(release, {"SIGNING_KEY": second}, key=key)

    def test_signature_refuses_a_revoked_key(self):
        for ends, reported in (({}, "REVKEYSIG"), ({"primary_ends": "2023-01-01", "subkey_ends": "2023-01-01"}, "EXPKEYSIG")):
            with self.subTest(reported):
                key = self.new_key(**ends)
                release = self.new_release(key, signed="20210601")
                revocation = self.folder() / "revocation"
                revocation.write_text(key.revocation(), encoding="utf-8")
                key.gpg("--import", revocation)
                self.assert_signature_refused(release, key=key, message=reported)

    def test_signature_refuses_a_revoked_signing_subkey(self):
        for ends, reported in (({}, "REVKEYSIG"), ({"subkey_ends": "2023-01-01"}, "EXPKEYSIG")):
            with self.subTest(reported):
                key = self.new_key(**ends)
                release = self.new_release(key, signed="20210601")
                key.revoke_signer()
                listing = key.gpg("--with-colons", "--list-keys", day="20221201")
                self.assertEqual(re.findall(r"^(pub|sub):(.)", listing, re.MULTILINE), [("pub", "u"), ("sub", "r")])
                self.assert_signature_refused(release, key=key, message=reported)

    def test_signature_refuses_a_second_signature(self):
        release = self.new_release(self.key)
        text = self.tag_text(release)
        good = self.key.signature(text, self.folder())
        failed, output, _ = self.run_job("generate", self.replace_tag(release, text, good), last=SIGNATURE)
        self.assertIsNone(failed, output)
        for reported, second in (
            ("VALIDSIG", good),
            ("ERRSIG", self.new_key().signature(text, self.folder())),
            ("BADSIG", self.key.signature(text + "x", self.folder())),
        ):
            with self.subTest(reported):
                self.assert_signature_refused(self.replace_tag(release, text, good, second), message=reported)

    def test_signature_refuses_a_signed_tag_of_another_version(self):
        release = self.new_release(self.key)
        text = self.tag_text(release).replace(f"\ntag {self.env['RELEASE_TAG']}\n", "\ntag v4.5.0\n")
        self.assertIn("\ntag v4.5.0\n", text)
        release = self.replace_tag(release, text, self.key.signature(text, self.folder()))
        self.assert_signature_refused(release, message="::error::The signed tag object names another tag.")

    def test_signature_refuses_an_unsigned_tag(self):
        self.assert_signature_refused(self.new_release(None))

    def test_signature_refuses_other_recorded_values(self):
        for name, message in (
            ("TAG_OBJECT", "::error::The tag is not the recorded tag object."),
            ("RELEASE_COMMIT", "::error::The tag does not point to the recorded commit."),
        ):
            with self.subTest(name):
                self.assert_signature_refused(self.release, {name: "0" * 40}, message=message)
        self.assert_signature_refused(self.release, {"KEY_FILE_SHA256": "0" * 64}, message="FAILED")

    # The job compare

    def test_compare_passes_for_identical_files(self):
        failed, output = self.decide()
        self.assertIsNone(failed, output)
        self.assertIn("the crate offers sqlcipher/sqlcipher.c and sqlcipher/sqlite3.h to a build.\n", output)
        self.assertIn("Every compared file is identical.", output)
        for name, text in (("src/lib.rs", LIB), ("src/libtomcrypt_sources.rs", LIST), ("Cargo.toml", MANIFEST)):
            self.assertIn(f"\n| {sha256(text.encode())}  ./{name}\n", output)
        for name, text in SOURCES.items():
            self.assertIn(f"\n| {sha256(text.encode())}  ./sqlcipher/{CRATE_NAMES[name]}\n", output)
            self.assertIn(f"\nrelease {name}: {sha256(text.encode())}\n", output)
            self.assertIn(f"\ncrate sqlcipher/{CRATE_NAMES[name]}: {sha256(text.encode())}\n", output)

    def test_compare_refuses_each_differing_file(self):
        for name, text in SOURCES.items():
            for other in (text + "\n", text[:-1], text.replace("int", "Int", 1)):
                with self.subTest(name=name, other=other[-10:]):
                    failed, output = self.decide(self.new_crate({name: other}))
                    self.assertEqual(failed, DECISION, output)
                    self.assertIn(f"::error::DIFFERENT: {name} of the release", output)
                    self.assertIn("If that step failed, report that the raw difference is missing.", output)
                    self.assertNotIn("Every compared file is identical.", output)

    def test_compare_refuses_a_value_that_is_no_hash(self):
        good = sha256(SOURCES["sqlite3.c"].encode())
        for value in ("", good[:-1], good + "0", good.upper(), good + "\n", " " + good, "$(touch forged)", "*"):
            with self.subTest(value):
                failed, output = self.decide(SQLITE3_C=value)
                self.assertEqual(failed, DECISION, output)
                self.assertIn("::error::No SHA-256 of the generated sqlite3.c arrived.", output)

    def test_compare_refuses_another_crate_file(self):
        failed, output = self.decide({**self.new_crate(), "CRATE_SHA256": "0" * 64})
        self.assertEqual(failed, CRATE_HASH, output)

    def assert_form_refused(self, crate):
        failed, output = self.decide(crate)
        self.assertEqual(failed, FILE_LIST, output)
        self.assertIn(NOT_PLAIN, output)

    def test_compare_refuses_an_archive_that_tar_and_cargo_may_read_differently(self):
        """Each case is one that only its own condition refuses."""
        extra = tar_entry("made-up-1.0.0/extra")
        for name, change in {
            "a hard link": lambda tar: [changed_header(tar, 156, tarfile.LNKTYPE)],
            "a folder": lambda tar: [changed_header(tar, 156, tarfile.DIRTYPE)],
            "an extended header": lambda tar: [changed_header(tar, 156, tarfile.XHDTYPE)],
            "the old type of a plain file": lambda tar: [changed_header(tar, 156, tarfile.AREGTYPE)],
            "a size in another notation": lambda tar: [changed_header(tar, 124, b"\x80")],
            "a wrong checksum": lambda tar: [tar[:148] + b"000001" + tar[154:]],
            "another format": lambda tar: [changed_header(tar, 257, b"ustar\x0000")],
            "a prefix of the name": lambda tar: [changed_header(tar, 345, b"x")],
            "a long name that ends early": lambda tar: [long_name(b"made-up-1.0.0/x\0\0") + tar],
            "a long name without a zero byte at its end": lambda tar: [long_name(b"x" * 512) + tar],
            "an empty long name": lambda tar: [long_name(b"\0") + tar],
            "two long names": lambda tar: [long_name(b"made-up-1.0.0/x\0") * 2 + tar],
            "a long name without a file": lambda tar: [tar.rstrip(b"\0") + bytes(-len(tar.rstrip(b"\0")) % 512) + long_name(b"x\0") + bytes(1024)],
            "files after the end": lambda tar: [bytes(1024) + tar],
            "data in the last block": lambda tar: [tar[:-1] + b"x"],
            "no end": lambda tar: [tar.rstrip(b"\0") + bytes(-len(tar.rstrip(b"\0")) % 512)],
            "two gzip parts": lambda tar: [tar[:512], tar[512:]],
        }.items():
            with self.subTest(name):
                self.assert_form_refused(self.changed_crate(change))
        with self.subTest("a long name of more than one block, which hides the header of a file"):
            hidden = long_name(b"x" * 512 + tar_entry("made-up-1.0.0/x"))
            crate = self.changed_crate(lambda tar: [changed_header(hidden, 124, b"%011o" % 513) + tar])
            self.assert_form_refused({**crate, "CRATE_FILES": str(int(crate["CRATE_FILES"]) + 1)})

    def test_compare_refuses_another_number_of_files(self):
        """One entry can replace another one, so the entries and the files on the disk both count."""
        self.assert_form_refused({**self.new_crate(), "CRATE_FILES": "3"})
        twice = self.changed_crate(lambda tar: [tar_entry("made-up-1.0.0/sqlcipher/sqlcipher.c", b"int b;\n") + tar])
        self.assert_form_refused(twice)
        failed, output = self.decide({**twice, "CRATE_FILES": str(int(twice["CRATE_FILES"]) + 1)})
        self.assertEqual(failed, FILE_LIST, output)
        self.assertIn("::error::The crate holds two entries of one file.", output)

    def test_compare_refuses_names_that_another_disk_may_not_keep_apart(self):
        for name in ("sqlcipher/SQLCipher.c", "SQLCIPHER/other.c", "src/LIB.RS/x", "sqlcipher/sqlcipher\u212a.c", "a b/made_up.c", "a\nb", "a\\b",
                     "./sqlcipher/SQLCipher.c", "sqlcipher//SQLCipher.c", "../made-up-1.0.0/sqlcipher/SQLCipher.c"):
            for locale in ("C", "C.UTF-8"):
                with self.subTest(name=name, locale=locale):
                    self.assert_form_refused({**self.new_crate(others={name: "int b;\n"}), "LC_ALL": locale})

    def test_compare_refuses_another_library_file_or_manifest(self):
        wanted = 'pub const SOURCE_FILE: &str = "sqlcipher.c";\n'
        for name, changed in (
            ("src/lib.rs", {"lib": LIB.replace("sqlcipher.c", "other.c")}),
            ("src/lib.rs", {"lib": LIB.replace("sqlite3.h", "other.h")}),
            ("src/lib.rs", {"lib": LIB.replace('"/sqlcipher"', '"/other"')}),
            ("src/lib.rs", {"lib": LIB.replace('"/sqlcipher"))', '"/sqlcipher"))\n        .parent()')}),
            ("src/lib.rs", {"lib": f"/*\n{wanted}*/\n" + LIB.replace("sqlcipher.c", "other.c")}),
            ("src/libtomcrypt_sources.rs", {"others": {"src/libtomcrypt_sources.rs": LIST.replace("made_up", "other")}}),
            ("Cargo.toml", {"manifest": MANIFEST.replace("src/lib.rs", "src/other.rs")}),
            ("Cargo.toml", {"manifest": MANIFEST.replace("false", '"build.rs"')}),
        ):
            with self.subTest(changed):
                self.assertNotIn(*changed.values(), (LIB, MANIFEST))
                failed, output = self.decide(self.new_crate(**changed))
                self.assertEqual(failed, BUILD_FILES, output)
                self.assertRegex(output, rf"::error::The crate does not hold the recorded file: [0-9a-f]{{64}}  \./{name}\n")
        for name in ("LIB_SHA256", "LIST_SHA256", "MANIFEST_SHA256"):
            for value in ("", "0" * 64):
                with self.subTest(name=name, value=value):
                    failed, output = self.decide({**self.new_crate(), name: value})
                    self.assertEqual(failed, BUILD_FILES, output)


if __name__ == "__main__":
    unittest.main()
