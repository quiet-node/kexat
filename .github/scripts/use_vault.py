#!/usr/bin/env python3
"""Use each command of the installed Kexat after `kexat setup`, as a person would, and compare what each one shows. Every value is made up.

Usage: use_vault.py

Each command runs in a new zsh at a pseudo terminal, and each answer goes out only after its question. The master password and its question are those of setup_vault.py. The loop that answers stands here a second time, with an answer of its own for each question: CI takes setup_vault.py from the base commit, so a change to it would not run in its own pull request.

Exit codes: 0 when each step shows what it should; 1 at the first step that does not, with its name and what it saw.
"""

import contextlib
import os
import pty
import select
import signal
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))  # -I leaves out the folder of the script.

import setup_vault  # noqa: E402

SECONDS = 60
SHELL = ("zsh", "-ic")  # A new shell that reads ~/.zshrc, as a new Terminal window does.

MASTER = (setup_vault.PROMPTS[0], setup_vault.MADE_UP)
NAME, USERNAME = b"made-up-login", b"made-up-user"
OLD, NEW = b"made-up password of a test", b"made-up new password of a test"
# What the terminal shows once the master password is typed, and for a login that `kexat get` finds.
ASKED = MASTER[0] + b"\r\n"
LOGIN = ASKED + b"Username: " + USERNAME + b"\r\nPassword: "
# The lines by which `kexat change` and `kexat delete` name the login before their first question.
TARGET = b"Name: " + NAME + b"\r\nUsername: " + USERNAME + b"\r\n"


def at_terminal(command, answers, seconds=SECONDS):
    """Run the command at a pseudo terminal and type each answer after its question. Return all that the terminal showed, and the exit code, or None when the command did not end in time."""
    child, terminal = pty.fork()
    if child == 0:
        try:
            os.execvp(command[0], command)
        finally:
            os._exit(127)
    end, waiting, shown, answered = time.monotonic() + seconds, list(answers), b"", 0
    reading, status = [terminal], None
    while time.monotonic() < end:
        if status is None:
            ended, found = os.waitpid(child, os.WNOHANG)
            status = found if ended else None
        # As in setup_vault.py: only the end of the command counts, and then what it has printed is read.
        if not select.select(reading, [], [], 0.05 if status is None else 0)[0]:
            if status is None:
                continue
            break
        try:
            text = os.read(terminal, 4096)
        except OSError:  # Linux says so when nobody has the terminal open; macOS sends nothing.
            text = b""
        if not text:
            reading = []
        shown += text
        if waiting and (at := shown.find(waiting[0][0], answered)) >= 0:
            question, answer = waiting.pop(0)
            answered = at + len(question)
            with contextlib.suppress(OSError):  # The command has closed its terminal; its exit code tells the rest.
                os.write(terminal, answer + b"\n")
    if status is None:
        with contextlib.suppress(OSError):  # It has ended just now.
            os.killpg(child, signal.SIGKILL)
    os.close(terminal)  # Before the wait: on macOS a process can wait at its end for its terminal to be read.
    if status is None:
        os.waitpid(child, 0)
        return None, shown
    return os.waitstatus_to_exitcode(status), shown


def fail(step, what):
    """End the run, and name the step and what it saw."""
    sys.exit(f"::error::Step '{step}' failed: {what}")


def use(step, command, answers, expected):
    """Run one command of Kexat. It must end with 0, and what the terminal shows must end with `expected`: the shell may print something of its own before."""
    code, shown = at_terminal([*SHELL, command], answers)
    if code != 0 or not shown.endswith(expected):
        ended = f"no end within {SECONDS} seconds" if code is None else f"exit code {code}"
        fail(step, f"{ended}, and the terminal showed {shown!r}. Expected exit code 0 and this at the end: {expected!r}")
    print(f"Step '{step}' passed.", flush=True)


def end_kexatd(step):
    """End kexatd, as a restart of the Mac would, and wait until it is gone. None that runs is a failure."""
    if subprocess.run(["pkill", "-x", "kexatd"], timeout=SECONDS).returncode != 0:
        fail(step, "no kexatd ran.")
    end = time.monotonic() + SECONDS
    # pgrep says 1 when it finds none. Any other code is no proof that kexatd is gone.
    while subprocess.run(["pgrep", "-x", "kexatd"], stdout=subprocess.DEVNULL, timeout=SECONDS).returncode != 1:
        if time.monotonic() > end:
            fail(step, f"kexatd still ran after {SECONDS} seconds.")
        time.sleep(0.05)
    print(f"Step '{step}' passed.", flush=True)


def main():
    """Save a login, show it before and after an end of kexatd, change it, delete it."""
    name, both = NAME.decode(), f"{NAME.decode()} {USERNAME.decode()}"
    use(
        "add",
        "kexat add",
        [(b"Name: ", NAME), (b"Username (may be empty): ", USERNAME), (b"Password (not shown): ", OLD), (b"The same password again: ", OLD), MASTER],
        b"Name: " + NAME + b"\r\nUsername (may be empty): " + USERNAME + b"\r\nPassword (not shown): \r\nThe same password again: \r\n" + ASKED + b"The login is saved.\r\n",
    )
    use("list shows the name and the username only", "kexat list", [MASTER], ASKED + NAME + b"\t" + USERNAME + b"\r\n")
    use("get shows the password", f"kexat get {name}", [MASTER], LOGIN + OLD + b"\r\n")
    end_kexatd("end kexatd")
    use("get after the end of kexatd", f"kexat get {name}", [MASTER], LOGIN + OLD + b"\r\n")
    use(
        "change",
        f"kexat change {both}",
        [(b"New password (not shown): ", NEW), (b"The same password again: ", NEW), MASTER],
        TARGET + b"Change it on the website first. Kexat cannot undo this.\r\nNew password (not shown): \r\nThe same password again: \r\n" + ASKED + b"Changed: " + NAME + b", " + USERNAME + b"\r\n",
    )
    use("get shows the new password", f"kexat get {name}", [MASTER], LOGIN + NEW + b"\r\n")
    use("delete", f"kexat delete {both}", [MASTER], TARGET + b"Kexat cannot undo this.\r\n" + ASKED + b"Deleted: " + NAME + b", " + USERNAME + b"\r\n")
    use("list after the delete", "kexat list", [MASTER], ASKED + b"No secrets saved yet.\r\n")
    end_kexatd("end kexatd at the end")


if __name__ == "__main__":
    main()
