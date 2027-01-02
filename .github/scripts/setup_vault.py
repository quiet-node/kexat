#!/usr/bin/env python3
"""Run `kexat setup` at a pseudo terminal and type a made-up master password, as a person would (ADR 0059, amendment of 2027-01-01, a master password in 0.0.1).

Usage: setup_vault.py COMMAND [ARGUMENT ...]

Each answer goes out only after its exact prompt: text typed earlier is lost when the echo is turned off, and other lines of the setup hold the word password too.

Exit codes: that of the command; 1 when it asks for one of the two entries only, whichever it is, is ended by a signal or takes too long.
"""

import contextlib
import os
import pty
import select
import signal
import sys
import time

PROMPTS = (b"Master password (not shown): ", b"Master password again (not shown): ")
MADE_UP = b"made-up value for a test, not a secret"
SECONDS = 120


def run(command, seconds=SECONDS):
    """Run the command, show what it prints, answer its prompts in their order, and return the exit code."""
    child, terminal = pty.fork()
    if child == 0:
        try:
            os.execvp(command[0], command)
        finally:
            os._exit(127)
    end, waiting, unread = time.monotonic() + seconds, list(PROMPTS), b""
    reading, status = [terminal], None
    while time.monotonic() < end:
        if status is None:
            ended, found = os.waitpid(child, os.WNOHANG)
            status = found if ended else None
        # The command can close its terminal and go on, or end while another process keeps it open. So only its end counts, and then what it has printed is read.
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
        sys.stdout.buffer.write(text)
        sys.stdout.buffer.flush()
        unread += text
        if waiting and waiting[0] in unread:
            unread = unread.split(waiting.pop(0), 1)[1]
            with contextlib.suppress(OSError):  # The command has closed its terminal; its exit code tells the rest.
                os.write(terminal, MADE_UP + b"\n")
    if status is None:
        with contextlib.suppress(OSError):  # It has ended just now.
            os.killpg(child, signal.SIGKILL)  # pty.fork made it the leader of a group. A child that a shell with job control moved to another group goes on.
    os.close(terminal)  # Before the wait: on macOS a process can wait at its end for its terminal to be read.
    if status is None:
        os.waitpid(child, 0)
        print(f"\nThe setup did not end within {seconds} seconds.", file=sys.stderr)
        return 1
    code = os.waitstatus_to_exitcode(status)
    asked = [prompt for prompt in PROMPTS if prompt not in waiting or prompt in unread]
    if code < 0 or len(asked) == 1:
        print(f"\nThe setup ended with {code} and showed {len(asked)} of {len(PROMPTS)} prompts.", file=sys.stderr)
        return 1
    return code


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    sys.exit(run(sys.argv[1:]))
