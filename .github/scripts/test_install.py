#!/usr/bin/env python3
"""Tests of install.sh on any machine. Stand-ins take the place of `curl` and of the commands that describe the Mac; everything else is real. The job `install` of the harness workflow runs the same file on a Mac with the real programs."""

import hashlib
import os
import subprocess
import tarfile
import tempfile
import unittest
from pathlib import Path

INSTALLER = Path(__file__).resolve().parents[2] / "install.sh"
VERSION = next(line.removeprefix("VERSION=") for line in INSTALLER.read_text(encoding="utf-8").splitlines() if line.startswith("VERSION="))
ARCHIVE = f"kexat-{VERSION}-aarch64-apple-darwin.tar.gz"
RELEASE = f"https://github.com/quiet-node/kexat/releases/download/{VERSION}"
PATH_LINE = 'export PATH="$HOME/.local/bin:$PATH"'
STAND_INS = {
    "uname": '[ "$1" = -s ] && echo "$SYSTEM" || echo "$MACHINE"',
    "sysctl": '[ "$ARM" = 1 ] && echo 1 || { echo "sysctl: unknown oid" >&2; exit 1; }',
    "sw_vers": 'echo "$MACOS"',
    "id": 'echo "$USER_ID"',
    # Writes down its words, then copies the file that the address names. Like curl, it takes the page of an error for the file unless it is started with -f.
    "curl": 'words=$*\necho "$*" >> "$TOP/curl.txt"\nwhile [ $# -gt 1 ]; do [ "$1" = -o ] && out=$2; shift; done\ncp "$TOP/release/${1##*/}" "$out" 2>/dev/null && exit\ncase "$words" in -f*) exit 22 ;; esac\necho "Not Found" > "$out"',
}


class Mac:
    """A home folder, a release and the stand-ins, below the folder `top`."""

    def __init__(self, top):
        """Describe a supported Mac with an empty home folder, and a release that can be installed."""
        self.top = Path(top)
        self.home = self.top / "home"
        self.bin = self.home / ".local/bin"
        self.zshrc = self.home / ".zshrc"
        for name in ("home", "release", "stand-ins", "temporary"):
            (self.top / name).mkdir()
        for name, script in STAND_INS.items():
            self.stand_in(name, script)
        self.env = {
            "TOP": top, "HOME": str(self.home), "TMPDIR": f"{top}/temporary", "PATH": f"{top}/stand-ins:/usr/bin:/bin", "SHELL": "/bin/zsh",
            "SYSTEM": "Darwin", "MACHINE": "arm64", "ARM": "1", "MACOS": "15.0", "USER_ID": "501",
        }
        self.publish("kexat", "kexatd")

    def stand_in(self, name, script):
        """Let this shell script take the place of a command."""
        path = self.top / "stand-ins" / name
        path.write_text(f"#!/bin/sh\n{script}\n")
        path.chmod(0o755)

    def publish(self, *programs, text="new"):
        """Put an archive with these programs and its checksum into the release."""
        with tarfile.open(self.top / "release" / ARCHIVE, "w:gz") as archive:
            for program in programs:
                path = self.top / program
                path.write_text(text)
                path.chmod(0o755)
                archive.add(path, program)
        self.checksum(hashlib.sha256((self.top / "release" / ARCHIVE).read_bytes()).hexdigest() + f"  {ARCHIVE}\n")

    def checksum(self, text):
        """Replace the published checksum file."""
        (self.top / "release" / f"{ARCHIVE}.sha256").write_text(text)

    def install(self, script=None):
        """Run the installer as `curl ... | sh` does, and return its exit code and the lines of its two outputs."""
        script = INSTALLER.read_text(encoding="utf-8") if script is None else script
        done = subprocess.run(["sh"], input=script, env=self.env, cwd=self.top, capture_output=True, text=True, check=False, timeout=60)
        return done.returncode, done.stdout.splitlines(), done.stderr.splitlines()

    def programs(self):
        """Return the text of each program that is in its place."""
        return {name: (self.bin / name).read_text() for name in ("kexat", "kexatd") if (self.bin / name).is_file()}


class Installer(unittest.TestCase):
    def setUp(self):
        top = tempfile.TemporaryDirectory()
        self.addCleanup(top.cleanup)
        self.mac = Mac(top.name)

    def test_it_installs_both_programs_and_says_what_to_do_next(self):
        code, out, err = self.mac.install()
        self.assertEqual((code, err), (0, []))
        self.assertEqual(self.mac.programs(), {"kexat": "new", "kexatd": "new"})
        self.assertTrue(all(os.access(self.mac.bin / name, os.X_OK) for name in ("kexat", "kexatd")))
        self.assertEqual(self.mac.zshrc.read_text(), f"\n{PATH_LINE}\n")
        self.assertIn("for made-up secrets only", out[0])
        self.assertEqual(out[-2:], [f"Kexat {VERSION} is installed. Made-up secrets only.", "Open a new Terminal window and type: kexat setup"])
        self.assertEqual(sorted(path.name for path in self.mac.bin.iterdir()), ["kexat", "kexatd"])
        self.assertEqual(list((self.mac.top / "temporary").iterdir()), [])

    def test_it_downloads_two_files_of_the_release_over_https_alone(self):
        self.mac.install()
        calls = (self.mac.top / "curl.txt").read_text().splitlines()
        self.assertEqual([call.split()[-1] for call in calls], [f"{RELEASE}/{ARCHIVE}", f"{RELEASE}/{ARCHIVE}.sha256"])
        for call in calls:
            self.assertIn("--proto =https --proto-redir =https ", call)

    def test_a_second_run_replaces_the_programs_and_adds_no_second_line(self):
        self.mac.zshrc.write_text(f"# {PATH_LINE}")  # Only the whole line counts, and a last line without an end stays whole.
        self.mac.install()
        self.mac.publish("kexat", "kexatd", text="newer")
        self.assertEqual(self.mac.install()[0], 0)
        self.assertEqual(self.mac.programs(), {"kexat": "newer", "kexatd": "newer"})
        self.assertEqual(self.mac.zshrc.read_text(), f"# {PATH_LINE}\n{PATH_LINE}\n")

    def test_the_path_line_goes_where_new_windows_read_it(self):
        """What the PATH of the running shell holds says nothing about a new window, and zsh reads its file from ZDOTDIR."""
        self.mac.env["PATH"] += f":{self.mac.bin}"
        self.mac.env["ZDOTDIR"] = str(self.mac.top)
        (self.mac.home / ".zshenv").write_text(f"export ZDOTDIR={self.mac.top}\n")
        self.assertEqual(self.mac.install()[1][-1], "Open a new Terminal window and type: kexat setup")
        self.assertEqual((self.mac.top / ".zshrc").read_text(), f"\n{PATH_LINE}\n")
        self.assertFalse(self.mac.zshrc.exists())

    def test_the_settings_of_zsh_are_read_and_never_run(self):
        """A ZDOTDIR that is not exported moves .zshrc to a folder that the installer cannot know, so the full path is the answer."""
        for settings, command, changed in (("printf Hello; exit 1", "kexat setup", True), ("ZDOTDIR=~/zsh", "~/.local/bin/kexat setup", False)):
            with self.subTest(settings):
                self.mac.zshrc.unlink(missing_ok=True)
                (self.mac.home / ".zshenv").write_text(settings)
                code, out, err = self.mac.install()
                self.assertEqual((code, err, out[-1]), (0, [], f"Open a new Terminal window and type: {command}"))
                self.assertEqual(self.mac.zshrc.exists(), changed)

    def test_another_shell_than_zsh_gets_the_full_path(self):
        for shell in ("/bin/bash", "/opt/homebrew/bin/fish", None):
            with self.subTest(shell=shell):
                self.mac.env.pop("SHELL", None)
                if shell:
                    self.mac.env["SHELL"] = shell
                code, out, err = self.mac.install()
                self.assertEqual((code, err, out[-1]), (0, [], "Open a new Terminal window and type: ~/.local/bin/kexat setup"))
                self.assertFalse(self.mac.zshrc.exists())

    def test_it_runs_on_apple_silicon_under_rosetta(self):
        self.mac.env["MACHINE"] = "x86_64"
        self.assertEqual(self.mac.install()[0], 0)

    def test_a_script_that_is_cut_off_does_nothing(self):
        script = INSTALLER.read_text(encoding="utf-8")
        self.assertTrue(script.endswith("\n}\n\nmain\n"))
        self.assertEqual(self.mac.install(script.removesuffix("main\n")), (0, [], []))

    def test_every_failure_is_one_sentence_and_places_nothing(self):
        """The programs of an earlier install stay as they are, both of them."""
        def release(name):
            return lambda mac: (mac.top / "release" / name).unlink()

        def folder(name):
            return lambda mac: ((mac.bin / name).unlink(missing_ok=True), (mac.bin / name).mkdir())

        def link(name):
            return lambda mac: ((mac.bin / name).unlink(), (mac.bin / name).symlink_to(mac.top / "release"))

        def no_folder(mac):
            (mac.home / ".local").rename(mac.top / "local")
            (mac.home / ".local").write_text("")

        cases = {
            "Linux": (lambda mac: mac.env.update(SYSTEM="Linux"), "Kexat runs on macOS only."),
            "Intel": (lambda mac: mac.env.update(MACHINE="x86_64", ARM="0"), "Kexat needs a Mac with Apple silicon."),
            "macOS 14": (lambda mac: mac.env.update(MACOS="14.7"), "Kexat needs macOS 15 or later."),
            "no version": (lambda mac: mac.stand_in("sw_vers", "echo sw_vers: broken >&2; exit 1"), "Kexat needs macOS 15 or later."),
            "root": (lambda mac: mac.env.update(USER_ID="0"), "run this as your own user, without sudo."),
            "no HOME": (lambda mac: mac.env.pop("HOME"), "HOME does not name your home folder."),
            "wrong HOME": (lambda mac: mac.env.update(HOME="/absent"), "HOME does not name your home folder."),
            "no temporary folder": (lambda mac: mac.stand_in("mktemp", "echo mktemp: no folder >&2; exit 1"), "could not create a temporary folder."),
            "no archive": (release(ARCHIVE), f"could not download {RELEASE}/{ARCHIVE}."),
            "no checksum": (release(f"{ARCHIVE}.sha256"), f"could not download {RELEASE}/{ARCHIVE}.sha256."),
            "wrong checksum": (lambda mac: mac.checksum(f"{'0' * 64}  {ARCHIVE}\n"), "nothing was installed, because the download does not match its checksum."),
            "empty checksum": (lambda mac: mac.checksum(""), "nothing was installed, because the download does not match its checksum."),
            "checksum of another file": (lambda mac: mac.checksum(f"{'0' * 64}  other\n"), "nothing was installed, because the download does not match its checksum."),
            "checksum of nothing": (lambda mac: mac.checksum(f"{hashlib.sha256(b'').hexdigest()}  /dev/null\n"), "nothing was installed, because the download does not match its checksum."),
            "checksum with another line": (lambda mac: mac.checksum((mac.top / "release" / f"{ARCHIVE}.sha256").read_text() + "more\n"), "nothing was installed, because the download does not match its checksum."),
            "no shasum": (lambda mac: (mac.checksum(""), mac.stand_in("shasum", "echo shasum: broken >&2; exit 1")), "nothing was installed, because the download does not match its checksum."),
            "one program": (lambda mac: mac.publish("kexat"), "nothing was installed, because the download could not be unpacked."),
            "no folder": (no_folder, "could not create the folder {bin}."),
            "closed folder": (lambda mac: mac.bin.chmod(0o500), "could not write into {bin}."),
            "no replacement": (lambda mac: mac.stand_in("mv", "echo mv: broken >&2; exit 1"), "could not replace {bin}/kexat."),
            "folder kexat": (folder("kexat"), "nothing was installed, because {bin}/kexat is a folder."),
            "folder kexatd": (folder("kexatd"), "nothing was installed, because {bin}/kexatd is a folder."),
            "link to a folder": (link("kexatd"), "nothing was installed, because {bin}/kexatd is a folder."),
            "folder beside": (folder(".kexatd.new"), "nothing was installed, because {bin}/.kexatd.new is a folder."),
        }
        for name, (change, sentence) in cases.items():
            with self.subTest(name), tempfile.TemporaryDirectory() as top:
                mac = Mac(top)
                mac.bin.mkdir(parents=True)
                for program in ("kexat", "kexatd"):
                    (mac.bin / program).write_text("old")
                change(mac)
                before = mac.programs()
                code, out, err = mac.install()
                self.assertIn(len(out), (0, 2), "More than the warning is printed.")
                self.assertEqual((code, err), (1, ["Kexat installer: " + sentence.format(bin=mac.bin)]))
                self.assertEqual(mac.programs(), before)
                self.assertFalse(mac.zshrc.exists())

    def test_a_settings_file_that_cannot_be_changed_is_an_error_too(self):
        self.mac.zshrc.mkdir()
        code, _, err = self.mac.install()
        self.assertEqual((code, err), (1, [f"Kexat installer: the programs are in {self.mac.bin}, but {self.mac.zshrc} could not be changed to add that folder to your PATH."]))


if __name__ == "__main__":
    unittest.main()
