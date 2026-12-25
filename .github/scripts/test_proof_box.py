"""Tests for .claude/proof-box.py that need no systemd: every case must end before the command starts.

What the box refuses is shown by `proof-box.py --self-test` on the development server, because the
hosted runners do not offer what the box needs.
"""

import contextlib
import importlib.util
import io
import json
import os
import signal
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

SCRIPT = Path(__file__).resolve().parents[2] / ".claude" / "proof-box.py"


def load():
    """Return the script as a module."""
    spec = importlib.util.spec_from_file_location("proof_box", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


BOX = load()


class ProofBoxTest(unittest.TestCase):
    """Each case gets a folder laid out like a Keel round, and a file that the command would make."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.round = Path(folder.name).resolve()
        self.scratch = self.round / "scratch" / "tests-a"
        self.scratch.mkdir(parents=True)
        (self.round / "head").mkdir()
        (self.round / "head" / ".git").write_text("gitdir: /nonexistent\n", encoding="utf-8")
        (self.round / "plan.json").write_text("{}", encoding="utf-8")
        self.mark = self.scratch / "ran"

    def refused(self, *arguments):
        """Run the script and check that it says so and that the command did not run."""
        done = subprocess.run([sys.executable, "-I", SCRIPT, *arguments], capture_output=True, text=True, check=False)
        self.assertEqual(done.returncode, BOX.REFUSED, done.stderr)
        self.assertIn("proof-box: nothing was run: ", done.stderr)
        self.assertFalse(self.mark.exists())
        return done.stderr

    def test_a_scratch_folder_of_a_round_is_accepted(self):
        self.assertEqual(BOX.round_of(str(self.scratch)), str(self.round))

    def test_every_other_folder_is_refused(self):
        link = self.round / "scratch" / "link"
        link.symlink_to(self.scratch)
        folders = [Path("/"), Path.home(), self.round, self.round / "head", self.round / "scratch", link,
                   self.scratch / "..", self.round / "scratch" / "missing"]
        for folder in folders:
            with self.subTest(folder=folder):
                self.refused(folder, "touch", self.mark)

    def test_a_folder_outside_a_round_is_refused(self):
        for name in ("plan.json", "head/.git"):
            with self.subTest(missing=name):
                file = self.round / name
                text = file.read_text(encoding="utf-8")
                file.unlink()
                self.refused(self.scratch, "touch", self.mark)
                file.write_text(text, encoding="utf-8")

    def test_a_head_that_is_a_link_is_refused(self):
        (self.round / "head").rename(self.round / "other")
        (self.round / "head").symlink_to(self.round / "other")
        self.refused(self.scratch, "touch", self.mark)

    def test_a_missing_program_starts_nothing(self):
        for tool in range(len(BOX.TOOLS)):
            tools = [*BOX.TOOLS]
            tools[tool] = "/nonexistent"
            with self.subTest(tool=BOX.TOOLS[tool]), mock.patch.object(BOX, "TOOLS", tools), \
                    mock.patch.object(BOX.subprocess, "run") as run, self.assertRaises(BOX.BoxError):
                BOX.run(str(self.scratch), ["true"])
            run.assert_not_called()

    def facts(self):
        """Return what the inner step --probe is told."""
        return {"caller": os.getpid(), "head": str(self.round / "head"), "scratch": str(self.scratch), "outside": []}

    def test_the_inner_steps_start_nothing_outside_the_box(self):
        self.assertIn("memory.max is", self.refused("--limits", self.scratch, str(os.getpid()), "touch", self.mark))
        self.assertIn("only the set environment", self.refused("--probe", json.dumps(self.facts()), "touch", self.mark))

    def test_the_environment_holds_nothing_of_the_caller(self):
        self.assertEqual(BOX.environment("/scratch"), {
            "PATH": "/usr/bin:/bin", "HOME": "/scratch", "TMPDIR": "/scratch", "LC_CTYPE": "C.UTF-8"})

    def test_the_unit_starts_in_the_scratch_folder_and_ends_at_once(self):
        command = BOX.unit_command(str(self.scratch), 7, ["true"])
        for setting in (f"WorkingDirectory={self.scratch}", "RuntimeMaxSec=7", "KillSignal=SIGKILL"):
            self.assertIn(f"--property={setting}", command[:command.index("--")])

    def test_each_limit_is_read_back(self):
        """One wrong value at a time, in files that stand in for those of the kernel."""
        group = "/sys/fs/cgroup/unit"
        right = {
            "/proc/self/cgroup": "0::/unit\n",
            f"{group}/memory.max": f"{BOX.MEMORY}\n",
            f"{group}/memory.swap.max": "0\n",
            f"{group}/pids.max": f"{BOX.TASKS}\n",
            f"{group}/cpu.max": "100000 100000\n",
            "/proc/self/status": "Name:\tpython3\nNoNewPrivs:\t1\nSeccomp:\t2\n",
            "/proc/self/limits": "Limit  Soft Limit  Hard Limit  Units\nMax core file size  0  0  bytes\n",
        }
        wrong = [
            (f"{group}/memory.max", "max\n", "memory.max is max"),
            (f"{group}/memory.swap.max", "max\n", "memory.swap.max is max"),
            (f"{group}/pids.max", "max\n", "pids.max is max"),
            (f"{group}/cpu.max", "max 100000\n", "cpu.max is max 100000"),
            (f"{group}/cpu.max", None, "cpu.max is nothing"),
            ("/proc/self/status", "NoNewPrivs:\t0\nSeccomp:\t2\n", "NoNewPrivs is 0"),
            ("/proc/self/status", "NoNewPrivs:\t1\nSeccomp:\t0\n", "Seccomp is 0"),
            ("/proc/self/limits", "Max core file size  0  unlimited  bytes\n", "core file size"),
        ]

        def check(files):
            def fake_open(path, **_):
                if files[path] is None:
                    raise FileNotFoundError(path)
                return io.StringIO(files[path])

            with mock.patch.object(BOX, "open", fake_open, create=True):
                BOX.check_limits()

        check(right)
        for path, text, message in wrong:
            with self.subTest(message=message), self.assertRaisesRegex(BOX.BoxError, message):
                check({**right, path: text})

    def test_no_command_starts_when_a_step_before_it_fails(self):
        steps = {"check_limits": BOX.BoxError("limits"), "keep_signals_inside": BOX.BoxError("signals")}
        for step, error in steps.items():
            with self.subTest(step=step), mock.patch.object(BOX, "check_limits"), \
                    mock.patch.object(BOX, "outside_paths", return_value=[]), \
                    mock.patch.object(BOX, step, side_effect=error), \
                    mock.patch.object(BOX.os, "execve") as execve, self.assertRaisesRegex(BOX.BoxError, str(error)):
                BOX.enter(str(self.scratch), "1", ["true"])
            execve.assert_not_called()

    def test_a_kernel_that_cannot_keep_signals_inside_is_refused(self):
        for answers in ([-1], [3, -1]):
            with self.subTest(answers=answers), mock.patch.object(BOX, "LIBC") as libc, \
                    self.assertRaises(BOX.BoxError):
                libc.syscall.side_effect = answers
                BOX.keep_signals_inside()

    def test_the_probe_checks_the_state_of_the_command(self):
        """Each state is wrong once; with all of them right, the first action that is not refused ends the probe."""
        right = {"environment": BOX.environment(str(self.scratch)), "folder": str(self.scratch), "privileges": 1}
        wrong = [({"environment": {**right["environment"], "TOKEN": "throwaway"}}, "only the set environment"),
                 ({"environment": {"PATH": "/usr/bin"}}, "only the set environment"),
                 ({"folder": "/"}, "start in the scratch folder"),
                 ({"privileges": 0}, "ban on new privileges"),
                 ({}, "TCP socket")]
        for change, message in wrong:
            state = {**right, **change}
            with self.subTest(message=message), mock.patch.dict(BOX.os.environ, state["environment"], clear=True), \
                    mock.patch.object(BOX.os, "getcwd", return_value=state["folder"]), \
                    mock.patch.object(BOX, "LIBC") as libc, mock.patch.object(BOX.os, "execvp") as execvp, \
                    self.assertRaisesRegex(BOX.BoxError, message):
                libc.prctl.return_value = state["privileges"]
                BOX.probe(self.facts(), ["true"])
            execvp.assert_not_called()

    def self_test(self, **changes):
        """Run the self-test with a stand-in for the box; a change replaces what one run writes, or its status."""
        writes = {"time": "Finished with result: timeout", "memory": "Finished with result: oom-kill",
                  "processes": f"refused after {BOX.TASKS - 1} more", "start": BOX.STARTED, "status": 0, **changes}
        texts = iter((writes["time"], writes["memory"], writes["processes"]))

        def run(_scratch, _command, log=None, **_):
            if log is not None:
                log.write(f"{writes['start']}\n{next(texts)}\n")
            return writes["status"]

        with mock.patch.object(BOX, "run", run), contextlib.redirect_stdout(io.StringIO()):
            return BOX.self_test(str(self.scratch))

    def test_the_self_test_passes_only_when_each_limit_stopped_its_command(self):
        self.assertEqual(self.self_test(), 0)
        self.assertEqual(self.self_test(status=125), 125)
        for change in ({"time": "exit-code"}, {"memory": "exit-code"}, {"processes": "exit-code"}, {"start": ""}):
            with self.subTest(change=change), self.assertRaises(BOX.BoxError):
                self.self_test(**change)

    def test_the_self_test_fails_when_a_signal_leaves_the_box(self):
        def run(*_, **__):
            os.kill(os.getpid(), signal.SIGUSR1)
            return 0

        with mock.patch.object(BOX, "run", run), contextlib.redirect_stdout(io.StringIO()), \
                self.assertRaisesRegex(BOX.BoxError, "signal"):
            signal.signal(signal.SIGUSR1, signal.SIG_IGN)
            BOX.self_test(str(self.scratch))

    def test_a_missing_command_is_refused(self):
        self.refused()
        self.refused(self.scratch)
        self.refused("--unknown", self.scratch)


if __name__ == "__main__":
    unittest.main()
