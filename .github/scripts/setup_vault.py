#!/usr/bin/env python3
"""Run `kexat setup` at a pseudo terminal and type a made-up master password, as a person would (ADR 0059, amendment of 2027-01-01, a master password in 0.0.1).

Usage: setup_vault.py COMMAND [ARGUMENT ...]

Each answer goes out only after its exact prompt: text typed earlier is lost when the echo is turned off, and other lines of the setup hold the word password too.

Exit codes: that of the command; 1 when it asks for one of the two entries only, is ended by a signal or takes too long.
"""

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
    while select.select([terminal], [], [], max(0, end - time.monotonic()))[0]:
        try:
            text = os.read(terminal, 4096)
        except OSError:  # Linux says so when the command has ended; macOS sends nothing.
            text = b""
        if not text:
            break
        sys.stdout.buffer.write(text)
        sys.stdout.buffer.flush()
        unread += text
        if waiting and waiting[0] in unread:
            unread = unread.split(waiting.pop(0), 1)[1]
            os.write(terminal, MADE_UP + b"\n")
    else:
        os.kill(child, signal.SIGKILL)
        os.waitpid(child, 0)
        print(f"\nThe setup did not end within {seconds} seconds.", file=sys.stderr)
        return 1
    code = os.waitstatus_to_exitcode(os.waitpid(child, 0)[1])
    if code < 0 or len(waiting) == 1:
        print(f"\nThe setup ended with {code} and left {len(waiting)} of {len(PROMPTS)} prompts out.", file=sys.stderr)
        return code if code > 0 else 1
    return code


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    sys.exit(run(sys.argv[1:]))
