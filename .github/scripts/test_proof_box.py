"""Tests for .claude/proof-box.py that need no systemd: every case must end before the command starts.

What the box refuses is shown by `proof-box.py --self-test` on the development server, because the
hosted runners do not offer what the box needs.
"""

import contextlib
import errno
import importlib.util
import io
import itertools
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

    def folder_refused(self, folder, message):
        """Check that a folder is refused for the stated reason, and that no unit is started for it."""
        errors = io.StringIO()
        with mock.patch.object(BOX.subprocess, "run") as run, contextlib.redirect_stderr(errors):
            self.assertEqual(BOX.main([str(folder), "true"]), BOX.REFUSED)
        run.assert_not_called()
        self.assertIn(f"nothing was run: {message}", errors.getvalue())

    def test_every_other_folder_is_refused(self):
        link = self.round / "scratch" / "link"
        link.symlink_to(self.scratch)
        other = self.round / "other" / "tests-a"
        other.mkdir(parents=True)
        for folder in (Path("/"), Path.home(), self.round, self.round / "head", self.round / "scratch", link,
                       self.scratch / "..", other):
            with self.subTest(folder=folder):
                self.folder_refused(folder, "SCRATCH must be the real path")
        self.folder_refused(self.round / "scratch" / "missing", "SCRATCH must lie beside the head checkout")

    def test_a_folder_outside_a_round_is_refused(self):
        for name, message in {"plan.json": "the folder above SCRATCH", "head/.git": "SCRATCH must lie beside"}.items():
            with self.subTest(missing=name):
                file = self.round / name
                text = file.read_text(encoding="utf-8")
                file.unlink()
                self.folder_refused(self.scratch, message)
                file.write_text(text, encoding="utf-8")

    def test_a_head_that_is_a_link_is_refused(self):
        (self.round / "head").rename(self.round / "other")
        (self.round / "head").symlink_to(self.round / "other")
        self.folder_refused(self.scratch, "SCRATCH must lie beside")

    def test_an_ordinary_command_has_the_stated_time_limit(self):
        def start(command, stdin, **_):
            self.assertIn("--property=RuntimeMaxSec=300", command)
            os.write(stdin.fileno(), b"started")
            return mock.Mock(returncode=7)

        with mock.patch.object(BOX.subprocess, "run", start):
            self.assertEqual(BOX.main([str(self.scratch), "true"]), 7)

    def test_a_box_that_does_not_start_is_reported_as_such(self):
        """Whatever fails before the command starts, and whatever status it leaves, nothing was run."""
        for status in (0, 1, 127, BOX.REFUSED):
            for arguments in ([str(self.scratch), "true"], ["--self-test", str(self.scratch)]):
                errors = io.StringIO()
                with self.subTest(status=status, arguments=arguments), contextlib.redirect_stderr(errors), \
                        mock.patch.object(BOX.subprocess, "run", return_value=mock.Mock(returncode=status)):
                    self.assertEqual(BOX.main(arguments), BOX.REFUSED)
                    self.assertIn("nothing was run: ", errors.getvalue())

    def test_a_relative_path_of_the_head_checkout_is_followed(self):
        (self.round / "real.git").mkdir()
        for text in ("../real.git", str(self.round / "real.git")):
            (self.round / "head" / ".git").write_text(f"gitdir: {text}\n", encoding="utf-8")
            with self.subTest(text=text), mock.patch.object(BOX.os, "access", return_value=True):
                path = BOX.outside_paths(str(self.round), os.getpid())[-1]
                self.assertEqual(Path(path).resolve(), self.round / "real.git")

    def facts(self):
        """Return what the inner step --probe is told."""
        return {"caller": os.getpid(), "head": str(self.round / "head"), "scratch": str(self.scratch), "outside": []}

    def test_the_inner_steps_start_nothing_outside_the_box(self):
        self.assertRegex(self.refused("--limits", self.scratch, str(os.getpid()), "touch", self.mark),
                         "memory.max is|/proc/self/cgroup")
        self.assertIn("only the set environment", self.refused("--probe", json.dumps(self.facts()), "touch", self.mark))

    def test_the_environment_holds_nothing_of_the_caller(self):
        self.assertEqual(BOX.environment("/scratch"), {
            "PATH": "/usr/bin:/bin", "HOME": "/nonexistent", "TMPDIR": "/scratch", "LC_CTYPE": "C.UTF-8",
            "GIT_CONFIG_NOSYSTEM": "1"})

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
        }
        wrong = [
            (f"{group}/memory.max", "max\n", "memory.max is max"),
            (f"{group}/memory.swap.max", "max\n", "memory.swap.max is max"),
            (f"{group}/pids.max", "max\n", "pids.max is max"),
            (f"{group}/cpu.max", "max 100000\n", "cpu.max is max 100000"),
            (f"{group}/cpu.max", None, "cpu.max is nothing"),
            ("/proc/self/status", "NoNewPrivs:\t0\nSeccomp:\t2\n", "NoNewPrivs is 0"),
            ("/proc/self/status", "NoNewPrivs:\t1\nSeccomp:\t0\n", "Seccomp is 0"),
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
        steps = {"check_limits": BOX.BoxError("limits"), "keep_inside": BOX.BoxError("signals")}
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
                BOX.keep_inside()

    @contextlib.contextmanager
    def probe(self, *allowed, **changes):
        """Stand in for the box: refuse each action but those with the given numbers; yield what was started."""
        state = {"environment": BOX.environment(str(self.scratch)), "folder": str(self.scratch), "privileges": 1,
                 "terminal": False, **changes}
        actions = itertools.count()

        def act(*_, **__):
            if next(actions) not in allowed:
                raise PermissionError(errno.EPERM, "refused")

        with contextlib.ExitStack() as stack:
            for name in ("open_socket", "send_from_pair", "libc_call", "use_device", "make_folder"):
                stack.enter_context(mock.patch.object(BOX, name, act))
            for name in ("kill", "chown", "setxattr"):
                stack.enter_context(mock.patch.object(BOX.os, name, act, create=True))
            stack.enter_context(mock.patch.object(BOX.os, "open", lambda path, _: path == "/dev/null" or act()))
            stack.enter_context(mock.patch.object(BOX.resource, "prlimit", act, create=True))
            stack.enter_context(mock.patch.dict(BOX.os.environ, state["environment"], clear=True))
            stack.enter_context(mock.patch.object(BOX.os, "getcwd", return_value=state["folder"]))
            stack.enter_context(mock.patch.object(BOX.os, "isatty", return_value=state["terminal"]))
            stack.enter_context(mock.patch.object(BOX, "LIBC")).prctl.return_value = state["privileges"]
            stack.enter_context(mock.patch.object(BOX.shutil, "which", return_value="/usr/bin/true"))
            for name in ("close", "dup2", "write"):
                stack.enter_context(mock.patch.object(BOX.os, name))
            yield stack.enter_context(mock.patch.object(BOX.os, "execvp"))

    def test_the_probe_checks_the_state_of_the_command(self):
        """Each state is wrong once."""
        right = BOX.environment(str(self.scratch))
        wrong = [({"environment": {**right, "TOKEN": "throwaway"}}, "only the set environment"),
                 ({"environment": {"PATH": "/usr/bin"}}, "only the set environment"),
                 ({"folder": "/"}, "start in the scratch folder"),
                 ({"privileges": 0}, "ban on new privileges"),
                 ({"terminal": True}, "no terminal")]
        for change, message in wrong:
            with self.subTest(message=message), self.probe(**change) as execvp:
                with self.assertRaisesRegex(BOX.BoxError, message):
                    BOX.probe(self.facts(), ["true"])
                execvp.assert_not_called()

    def test_the_probe_starts_nothing_when_one_action_is_not_refused(self):
        """Each action that must be refused is allowed once; the last one, a folder in the scratch folder, always."""
        facts = {**self.facts(), "outside": ["/outside"]}
        names = [
            "TCP socket", "UDP socket, which DNS needs", "IPv6 socket", "Unix socket", "abstract Unix socket",
            "Unix socket from a socket pair", "signal to the caller", "resource limit of the caller",
            "memory of the caller", "inotify watch", "shared memory", "semaphore", "message queue", "owner of a file",
            "attribute of a file", "control of a device", "write in the head checkout",
            "write beside the scratch folder", "read /outside"]
        output = io.StringIO()
        with self.probe(len(names)), contextlib.redirect_stdout(output), contextlib.redirect_stderr(io.StringIO()):
            BOX.probe(facts, ["--report"])
        lines = output.getvalue().splitlines()
        self.assertEqual([line for line in lines if line.startswith("refused: ")], [f"refused: {n}" for n in names])
        for number, name in enumerate(names):
            with self.subTest(name=name), self.probe(number, len(names)) as execvp:
                with self.assertRaisesRegex(BOX.BoxError, f"^{name}: not refused"):
                    BOX.probe(facts, ["true"])
                execvp.assert_not_called()

    def test_the_command_starts_with_the_usual_answer_to_signals(self):
        """Python ignores two signals for itself; a command that inherits that behaves in another way."""
        names = (signal.SIGPIPE, signal.SIGXFSZ)
        for name in names:
            self.addCleanup(signal.signal, name, signal.signal(name, signal.SIG_IGN))
        found = []
        with self.probe(18) as execvp, contextlib.redirect_stderr(io.StringIO()):
            execvp.side_effect = lambda *_: found.extend(map(signal.getsignal, names))
            BOX.probe(self.facts(), ["true"])
        self.assertEqual(found, [signal.SIG_DFL, signal.SIG_DFL])

    def self_test(self, **changes):
        """Run the self-test with a stand-in for the box; a change replaces what one run writes, or its status."""
        writes = {"time": "Finished with result: timeout", "memory": "Finished with result: oom-kill",
                  "signal": 0, **changes}
        texts = iter((writes["time"], writes["memory"]))

        def run(_scratch, command, log=None, **_):
            if log is not None:
                log.write(f"{next(texts)}\n")
            return writes["signal"] if "F_SETSIG" in command[-1] else 0

        with mock.patch.object(BOX, "run", run), contextlib.redirect_stdout(io.StringIO()):
            return BOX.self_test(str(self.scratch))

    def test_the_self_test_passes_only_when_each_limit_stopped_its_command(self):
        self.assertEqual(self.self_test(), 0)
        for change in ({"time": "exit-code"}, {"memory": "exit-code"}, {"signal": 1}):
            with self.subTest(change=change), self.assertRaises(BOX.BoxError):
                self.self_test(**change)

    def test_the_self_test_fails_when_a_signal_leaves_the_box(self):
        def run(*_, **__):
            os.kill(os.getpid(), signal.SIGUSR1)
            return 0

        self.addCleanup(signal.signal, signal.SIGUSR1, signal.signal(signal.SIGUSR1, signal.SIG_IGN))
        with mock.patch.object(BOX, "run", run), contextlib.redirect_stdout(io.StringIO()), \
                self.assertRaisesRegex(BOX.BoxError, "signal"):
            BOX.self_test(str(self.scratch))

    def test_a_missing_command_is_refused(self):
        self.refused()
        self.refused(self.scratch)
        self.refused("--unknown", self.scratch)

    def test_a_command_that_looks_like_an_option_is_refused(self):
        self.assertIn("usage: ", self.refused(self.scratch, "--report"))


if __name__ == "__main__":
    unittest.main()
