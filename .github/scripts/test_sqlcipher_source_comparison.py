"""Tests of .github/workflows/sqlcipher-source-comparison.yml.

The step scripts of the workflow run as they are written there, on made-up data: a made-up
key, release and crate in a temporary folder. Nothing is fetched from the network. The only
file of SQLCipher that is read is the public key file of its maker. A missing workflow, key
file or program fails the tests.
"""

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

SIGNATURE = "Check the signature of the release tag"
GENERATE = "Generate the source from the release"
HASHES = "Hash the generated files"
DIFFERENCE = "Show the raw difference"
CRATE_HASH = "Check the hash of the crate file"
FILE_LIST = "List every file of the crate"
BUILD_FILES = "Check which files the crate hands to the build"
DECISION = "Compare the source files"

NOT_SIGNED = "::error::The recorded key did not sign this tag while it was valid."
FORGED = "\r::error::forged\\n::error::forged\\n x ##[add-mask]forged\\n"

JIMSH = '#include <stdio.h>\nint main(int c, char **v) { (void)c; (void)v; puts("0.0"); return 0; }\n'
# Stands in for the release's configure script. It refuses to go on if the workflow calls it in another way.
CONFIGURE = f"""#!/bin/sh
[ "$1" = --disable-tcl ] && [ -x ./jimsh0 ] && [ -z "$GITHUB_OUTPUT$RUNNER_TEMP" ] || exit 9
printf '{FORGED}'
printf 'CC = cc\\nB.tclsh = %s\\nsqlite3.c:\\n\\tcp in/* .\\n\\tcp jimsh0 jimsh\\n' '@SHELL@' > Makefile
"""
SOURCES = {"sqlite3.c": "int a;\n" * 1000, "sqlite3.h": "int h;\n", "sqlite3ext.h": "int e;\n"}
CRATE_NAMES = {"sqlite3.c": "sqlcipher.c", "sqlite3.h": "sqlite3.h", "sqlite3ext.h": "sqlite3ext.h"}
OUTPUTS = {"sqlite3.c": "sqlite3_c", "sqlite3.h": "sqlite3_h", "sqlite3ext.h": "sqlite3ext_h"}
LIB = """pub const SOURCE_FILE: &str = "sqlcipher.c";
pub const HEADER_FILE: &str = "sqlite3.h";
pub fn source_dir() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/sqlcipher"))
}
"""


def sha256(data):
    return hashlib.sha256(data).hexdigest()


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


def call(*args, cwd=None, env=None):
    return subprocess.run(
        [str(arg) for arg in args], cwd=cwd, env=env, check=True, capture_output=True, text=True, timeout=TIMEOUT_SECONDS
    ).stdout


class Key:
    """A made-up release key: a primary key that certifies and a subkey that signs, from 2020-01-01."""

    def __init__(self, home, primary_ends="2036-01-01", subkey_ends="2036-01-01"):
        self.home = home
        home.mkdir(mode=0o700)
        self.gpg("--quick-gen-key", "made-up <made-up@example.invalid>", "ed25519", "cert", primary_ends)
        self.primary = self.fingerprints()[0]
        self.gpg("--quick-add-key", self.primary, "ed25519", "sign", subkey_ends)
        self.signer = self.fingerprints()[1]

    def gpg(self, *args, day="20200101"):
        return call(
            "gpg", "--homedir", self.home, "--batch", "--passphrase", "", "--faked-system-time", f"{day}T120000!", *args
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
    def new_release(cls, key, signed="20250601", shell="$(JIMSH)"):
        """Return the env entries of a made-up release: a repository with one tag, signed by key unless it is None."""
        repository = cls.folder()
        (repository / "autosetup").mkdir()
        (repository / "autosetup/jimsh0.c").write_text(JIMSH, encoding="utf-8")
        (repository / "configure").write_text(CONFIGURE.replace("@SHELL@", shell), encoding="utf-8")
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

    @classmethod
    def new_crate(cls, sources=None, lib=LIB, link=False):
        """Return the env entries of a made-up crate file."""
        path = cls.folder() / "made-up.crate"
        files = {f"sqlcipher/{CRATE_NAMES[name]}": text for name, text in {**SOURCES, **(sources or {})}.items()}
        files["src/lib.rs"] = lib
        with tarfile.open(path, "w:gz") as archive:
            for name, text in files.items():
                entry = tarfile.TarInfo(f"made-up-1.0.0/{name}")
                entry.size = len(text.encode())
                archive.addfile(entry, io.BytesIO(text.encode()))
            if link:
                entry = tarfile.TarInfo("made-up-1.0.0/link")
                entry.type, entry.linkname = tarfile.SYMTYPE, "/etc/passwd"
                archive.addfile(entry)
        return {"CRATE_URL": f"file://{path}", "CRATE_SHA256": sha256(path.read_bytes()), "CRATE_FILES": str(len(files))}

    @classmethod
    def process_env(cls):
        return {
            "PATH": os.environ["PATH"],
            "HOME": str(cls.base),
            "GIT_CONFIG_GLOBAL": "/dev/null",
            "GIT_CONFIG_NOSYSTEM": "1",
            **{f"GIT_{role}_{field}": "made-up@example.invalid" for role in ("AUTHOR", "COMMITTER") for field in ("NAME", "EMAIL")},
        }

    def run_job(self, job, *entries, key=None, key_file=None, last=None):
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

    def decide(self, crate=None, **hashes):
        """Run the job compare with the hashes of the made-up sources, or with the given ones."""
        given = {OUTPUTS[name].upper(): sha256(text.encode()) for name, text in SOURCES.items()}
        return self.run_job("compare", crate or self.new_crate(), {**given, **hashes})[:2]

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

    # The job generate

    def test_generate_passes_and_hands_over_the_hashes(self):
        failed, output, outputs = self.run_job("generate", self.release, self.new_crate())
        self.assertIsNone(failed, output)
        self.assertEqual(outputs, {OUTPUTS[name]: sha256(text.encode()) for name, text in SOURCES.items()})
        self.assertEqual(output.count("none, byte for byte"), 3)
        self.assertIn("| ^M::error::forged", output)
        for tool in ("bash", "git", "gpg", "gpg-agent", "gpgconf", "gpg-connect-agent", "make", "cc", "as", "ld", "curl", "tar", "gzip", "sha256sum", "awk", "cmp", "diff", "find", "mkdir", "sed", "sleep", "sort", "uname", "xargs"):
            self.assertRegex(output, rf"(?m)^{tool}: .*\d")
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
        release = self.new_release(self.key, shell="/usr/bin/tclsh")
        failed, output, _ = self.run_job("generate", release, self.new_crate())
        self.assertEqual(failed, GENERATE, output)
        self.assertIn("own Tcl interpreter is not the one", output)

    def test_signature_passes_when_the_key_expired_since(self):
        key = self.new_key(primary_ends="2023-01-01", subkey_ends="2023-01-01")
        failed, output, _ = self.run_job("generate", self.new_release(key, signed="20210601"), key=key, last=SIGNATURE)
        self.assertIsNone(failed, output)
        self.assertIn("EXPKEYSIG", output)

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
        self.assertIn("Every compared file is identical.", output)

    def test_compare_refuses_each_differing_file(self):
        for name, text in SOURCES.items():
            for other in (text + "\n", text[:-1], text.replace("int", "Int", 1)):
                with self.subTest(name=name, other=other[-10:]):
                    failed, output = self.decide(self.new_crate({name: other}))
                    self.assertEqual(failed, DECISION, output)
                    self.assertIn(f"::error::DIFFERENT: {name} of the release", output)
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

    def test_compare_refuses_another_file_list(self):
        for crate in ({**self.new_crate(), "CRATE_FILES": "3"}, self.new_crate(link=True)):
            failed, output = self.decide(crate)
            self.assertEqual(failed, FILE_LIST, output)

    def test_compare_refuses_another_source_file_or_folder(self):
        for lib in (LIB.replace("sqlcipher.c", "other.c"), LIB.replace("sqlite3.h", "other.h"), LIB.replace('"/sqlcipher"', '"/other"')):
            failed, output = self.decide(self.new_crate(lib=lib + "// SOURCE_FILE ##[add-mask]forged\r::error::forged\n"))
            self.assertEqual(failed, BUILD_FILES, output)
            self.assertIn("##\\[add-mask]forged^M::error::forged", output)


if __name__ == "__main__":
    unittest.main()
