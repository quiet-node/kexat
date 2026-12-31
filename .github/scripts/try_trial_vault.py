#!/usr/bin/env python3
"""Tries the two programs of Kexat 0.0.1 from the outside: setup, use, hard kills, damage and leaks.

Usage: python3 -I -B try_trial_vault.py KEXAT KEXATD [CASE ...]

With names of cases, only these run, after the two that make a vault with logins.
It prints one line for each case, `pass NAME` or `FAIL NAME: reason`, and exits 1 after a failure.
Every name and password is made in the run and marked. The programs get a new empty folder as HOME,
which is removed at the end. It runs on a GitHub-hosted Mac only.

What it cannot show: that a confirmed save outlives a loss of power, since a killed process leaves
the caches of macOS alone; that another account is refused, since it has one account; and a leak of
less than a marker, or in an encoding that `encodings` does not name.
"""

import base64
import collections
import contextlib
import os
import pathlib
import random
import re
import secrets
import select
import shutil
import signal
import stat
import subprocess
import sys
import tempfile
import termios
import threading
import time

LIST_PROCESSES = ["/bin/ps", "-axww", "-o", "command="]
WRITE_LOG = ["/usr/bin/logger"]
SHOW_LOG = ["/usr/bin/log", "show", "--info", "--debug", "--style", "syslog", "--start"]
SET_ACCESS_LIST = ["/bin/chmod", "+a", "everyone allow list"]
REMOVE_ACCESS_LIST = ["/bin/chmod", "-N"]
CRASH_REPORTS = pathlib.Path("~/Library/Logs/DiagnosticReports").expanduser()

# The exit codes. A refusal that has a number in SA 4.12 ends with that number; one that has none there
# ends with 1, and wrong usage with 2.
REFUSED = 1  # `setup` where something is already, Ctrl-C at a prompt, and a folder that others can use
USAGE = 2
INVALID_REQUEST = 2  # a name or a password that is empty, over its limit or not allowed
NOTHING_AVAILABLE = 3  # no login has this id or name
AMBIGUOUS_SECRET = 12  # several logins have this name
INVALID_HOST = 13  # a website that is no plain host name
ANOTHER_KEXATD = 17  # another `kexatd` is starting or ending, which a second `setup` or `start` meets
STORAGE_ERROR = 18  # no vault yet, or damage of any kind, to one login too
VAULT_UNAVAILABLE = 20  # no `kexatd` answers

# How long to wait, in seconds, and how often the slow cases repeat.
COMMAND_SECONDS = 30
PROMPT_SECONDS = 15
END_SECONDS = 5
LOG_SECONDS = 5
SETTLE_SECONDS = 1
SETUPS_AT_ONCE = 5
# When `kexat setup` is killed, in seconds after its start or, with None, once the folder is there, and
# whether the `kexatd` that it started is killed too.
SETUP_KILLS = (
    (None, True),
    (None, False),
    (0.002, True),
    (0.01, False),
    (0.02, True),
    (0.05, False),
    (0.1, True),
    (0.2, False),
)
KILLS_AFTER_SAVE = 10
KILLS_DURING_SAVES = 8
LONG_LIST = 205
DAMAGED_PAGES = 12
# A folder that a program can write to without asking which temporary folder is the user's.
SHARED_TEMPORARY = pathlib.Path("/tmp")
MIN_OUTPUTS = 100

# Each run marks its values with its own random text: one for passwords, one for names and usernames.
VALUE_MARK = secrets.token_hex(12)
NAME_MARK = secrets.token_hex(12)
CONTROL_MARK = secrets.token_hex(12)

# These break a line of `list` or turn the direction of its text.
LINE_BREAKERS = "\u061c\u200e\u200f\u2028\u2029\u202a\u202b\u202c\u202d\u202e\u2066\u2067\u2068\u2069"
ID = re.compile(r"[0-9a-f]{32}")
PAGE = 4096
KEY_FILE = "g1/vault.key"
DATABASE = "g1/vault.db"

# An API key is saved like a login, with another kind. Its key stands in `password`.
Login = collections.namedtuple("Login", "name username password website kind", defaults=("", "login"))


class Failed(Exception):
    """A case did not get what it expects. The text never holds a password."""


def expect(condition, reason):
    if not condition:
        raise Failed(reason)


def encodings(mark):
    """The forms in which a leak of the mark is searched."""
    raw = mark.encode()
    forms = [raw, raw[::-1], raw.hex().encode(), raw.hex().upper().encode(), mark.encode("utf-16-le")]
    for before in range(3):
        # The first and the last characters of base64 also depend on the bytes around the mark.
        whole = base64.b64encode(b"\0" * before + raw + b"\0" * 3)
        forms.append(whole[4 if before else 0 : (before + len(raw)) // 3 * 4])
    return forms


def holds(data, *marks):
    return any(form in data for mark in marks for form in encodings(mark))


def new_login(text="login", username="", size=None, website="", kind="login"):
    """A login with made-up values. A password of a given size repeats its mark to the end."""
    password = "made-up {} {}".format(secrets.token_hex(4), VALUE_MARK)
    if size:
        password = (password + VALUE_MARK * (size // len(VALUE_MARK) + 1))[:size]
    name = "{} {}{}".format(text, NAME_MARK, secrets.token_hex(4))
    return Login(name, username and "{} {}".format(username, NAME_MARK), password, website, kind)


def fields(login):
    """The fields after the id in the line of `list` for a login. A hyphen stands for an empty one."""
    return login.kind, login.name, login.username or "-", login.website or "-"


def saved_id(out):
    """The id that `add` printed."""
    found = re.search(rb"\b[0-9a-f]{32}\b", out)
    expect(found, "`add` did not print an id")
    return found[0].decode()


def fill(text, size):
    """Fills the text with plain letters up to a size in bytes."""
    return text + "x" * (size - len(text.encode()))


class Vault:
    """The two programs with one folder as HOME."""

    # What every command other than `get` printed, in every folder of the run.
    printed = []

    def __init__(self, kexat, kexatd, home):
        self.kexat, self.kexatd, self.home = str(kexat), str(kexatd), pathlib.Path(home)
        self.folder = self.home / "kexat-demo"
        self.data = self.folder / "data"
        self.started = time.time()
        self.environment = {"HOME": str(home), "PATH": "/usr/bin:/bin", "LANG": "en_US.UTF-8"}
        self.logins = {}

    def run(self, *arguments, password=b"", program=None):
        command = [program or self.kexat, *arguments]
        process = subprocess.Popen(
            command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=self.environment
        )
        try:
            out, error = process.communicate(password, timeout=COMMAND_SECONDS)
        except subprocess.TimeoutExpired:
            process.kill()
            # No second wait for the output: a program left behind can hold it open.
            process.wait()
            raise Failed("`{}` did not end, or left its output open, within {} s".format(arguments[:1], COMMAND_SECONDS))
        Vault.printed.append(error if arguments[:1] == ("get",) else out + error)
        return process.returncode, out, error

    def ok(self, *arguments, password=b""):
        code, out, error = self.run(*arguments, password=password)
        expect(code == 0, "`{}` ended with {}: {}".format(arguments[0], code, shown(error)))
        return out

    def refused(self, *arguments, code, password=b"", why=""):
        """The command ends with this code, with its text on standard error only."""
        ended, out, error = self.run(*arguments, password=password)
        expect(ended == code, "`{}` {} ended with {}, not {}".format(arguments[0], why, ended, code))
        expect(not out, "`{}` {} was refused, but wrote to standard output".format(arguments[0], why))
        expect(error.strip(), "`{}` {} was refused without a text".format(arguments[0], why))
        return error.decode(errors="replace")

    def add(self, login):
        """Saves a login and returns its id."""
        options = ["--username", login.username] if login.username else []
        options += ["--website", login.website] if login.website else []
        options += ["--api-key"] if login.kind == "API key" else []
        out = self.ok("add", login.name, *options, password=login.password.encode())
        key = saved_id(out)
        self.logins[key] = login
        return key

    def rows(self):
        """What `list` shows: the kind, the name, the username and the website for each id."""
        rows = {}
        *lines, rest = self.ok("list").decode().split("\n")
        expect(not rest, "`list` ends in the middle of a line")
        for line in lines:
            key, *row = line.split("\t")
            expect(ID.fullmatch(key) and len(row) == 4, "`list` shows a line that is not an id and four fields")
            expect(key not in rows, "`list` shows one id twice")
            rows[key] = tuple(row)
        return rows

    def check(self):
        """The vault holds exactly the logins that it should hold, each with its password."""
        rows = self.rows()
        missing = len(self.logins.keys() - rows.keys())
        expect(not missing, "{} of {} saved logins are gone".format(missing, len(self.logins)))
        expect(rows.keys() == self.logins.keys(), "`list` shows a login that nobody saved")
        for key, login in self.logins.items():
            expect(rows[key] == fields(login), "`list` shows another kind, name, username or website")
            expect(self.ok("get", key) == login.password.encode(), "`get` gave another password")

    def processes(self):
        found = subprocess.run(["/usr/bin/pgrep", "-x", "kexatd"], stdout=subprocess.PIPE)
        return [int(line) for line in found.stdout.split()]

    def one_process(self):
        running = self.processes()
        expect(len(running) == 1, "{} `kexatd` run, not one".format(len(running)))
        return running[0]

    def kill(self):
        for process in self.processes():
            with contextlib.suppress(ProcessLookupError):
                os.kill(process, signal.SIGKILL)
        self.wait_for_end()

    def wait_for_end(self):
        end = time.monotonic() + END_SECONDS
        while self.processes():
            expect(time.monotonic() < end, "`kexatd` still runs after {} s".format(END_SECONDS))
            time.sleep(0.05)

    def stop(self):
        self.ok("stop")
        self.wait_for_end()


def shown(error):
    """The text of a program for the log of the run, unless it holds a marked value."""
    return "(its text holds a password)" if holds(error, VALUE_MARK) else error.decode(errors="replace").strip()[:300]


def contents(folder):
    """Every path below a folder with its mode and its bytes."""
    found = {}
    for path in sorted(folder.rglob("*")):
        state = path.lstat()
        found[str(path.relative_to(folder))] = (state.st_mode, path.read_bytes() if stat.S_ISREG(state.st_mode) else b"")
    return found


def files_with(marks, folders, since=0):
    """The files below the folders, changed since a time, that hold one of the marks."""
    found = []
    for folder in folders:
        # Other programs of the machine remove their files at any time, which `os.walk` passes over.
        for path in (pathlib.Path(root, name) for root, _, names in os.walk(folder) for name in names):
            with contextlib.suppress(OSError):
                state = path.lstat()
                if not stat.S_ISREG(state.st_mode) or state.st_mtime < since or state.st_size > 200_000_000:
                    continue
                if holds(path.read_bytes(), *marks):
                    found.append(path.name)
    return found


def no_leak_in_files(vault, when):
    expect(any(vault.data.iterdir()), "there is no vault to search")
    found = files_with([VALUE_MARK, NAME_MARK], [vault.home])
    expect(not found, "{}: a name or a password is readable in {}".format(when, ", ".join(found)))


# Leads the session of a terminal for one command and stays after it: macOS takes a terminal away from
# every process when the leader of its session ends, and the case still has to read the echo state.
LEADER = """
import fcntl, os, signal, subprocess, sys, termios
signal.signal(signal.SIGHUP, signal.SIG_DFL)
fcntl.ioctl(0, termios.TIOCSCTTY, 0)
command = subprocess.Popen(sys.argv[2:])
# Ctrl-C reaches this process too. A handler, unlike an ignored signal, is not passed to the command.
signal.signal(signal.SIGINT, lambda *_: None)
os.write(int(sys.argv[1]), str(command.wait()).encode())
signal.pause()
"""


class Terminal:
    """Runs a command with a terminal of its own, as an owner does."""

    def __init__(self, vault, *arguments, stdout=None):
        self.master, self.slave = os.openpty()
        self.output = b""
        self.before = self.settings()
        self.status, status = os.pipe()
        self.leader = subprocess.Popen(
            [sys.executable, "-I", "-S", "-c", LEADER, str(status), vault.kexat, *arguments],
            stdin=self.slave,
            stdout=self.slave if stdout is None else stdout,
            stderr=self.slave,
            env=vault.environment,
            start_new_session=True,
            pass_fds=[status],
        )
        os.close(status)

    def settings(self):
        """The settings of the terminal, without the one that the system of macOS sets on its own."""
        settings = termios.tcgetattr(self.slave)
        settings[3] &= ~getattr(termios, "PENDIN", 0)
        return settings

    def restored(self):
        return self.settings() == self.before

    def echoes(self):
        return bool(termios.tcgetattr(self.slave)[3] & termios.ECHO)

    def read(self, seconds):
        if select.select([self.master], [], [], seconds)[0]:
            self.output += os.read(self.master, 65536)

    def ended(self):
        return bool(select.select([self.status], [], [], 0)[0])

    def answer(self, data):
        """Types after the prompt, once the terminal shows no input, and returns the exit code."""
        end = time.monotonic() + PROMPT_SECONDS
        while (not self.output or self.echoes()) and not self.ended() and time.monotonic() < end:
            self.read(0.1)
        expect(self.output, "no prompt on the terminal within {} s".format(PROMPT_SECONDS))
        expect(not self.echoes(), "the terminal shows what is typed at the prompt")
        self.prompted = len(self.output)
        self.type(data)
        return self.end()

    def type(self, data):
        """Writes the keys as the command takes them: a command that has ended takes no more."""
        end = time.monotonic() + COMMAND_SECONDS
        os.set_blocking(self.master, False)
        while data and not self.ended():
            expect(time.monotonic() < end, "the command did not take what was typed")
            if select.select([], [self.master], [], 0.01)[1]:
                with contextlib.suppress(BlockingIOError):
                    data = data[os.write(self.master, data) :]
            self.read(0)
        os.set_blocking(self.master, True)

    def end(self):
        end = time.monotonic() + COMMAND_SECONDS
        while not self.ended():
            expect(time.monotonic() < end, "the command on the terminal did not end within {} s".format(COMMAND_SECONDS))
            self.read(0.1)
        self.read(0.1)
        Vault.printed.append(self.output)
        code = os.read(self.status, 16)
        expect(code, "the terminal of the test ended before the command")
        return int(code)

    def standard_output(self):
        """What the command wrote to a standard output that is not the terminal."""
        stream = self.leader.stdout
        out = os.read(stream.fileno(), 65536) if select.select([stream], [], [], 0)[0] else b""
        Vault.printed.append(out)
        return out

    def close(self):
        """Hangs the terminal up, as closing its window does."""
        waiting = not self.ended()
        # A command that still runs, after a failed case, is ended with its group.
        if waiting:
            os.killpg(self.leader.pid, signal.SIGKILL)
        for descriptor in (self.slave, self.master, self.status):
            os.close(descriptor)
        if self.leader.stdout:
            self.leader.stdout.close()
        try:
            self.leader.wait(timeout=END_SECONDS)
        except subprocess.TimeoutExpired:
            self.leader.kill()
            self.leader.wait()


# The cases, in their order. Each leaves the vault running, with the logins of `vault.logins`.


def the_searches_find_a_planted_value(vault):
    planted = vault.home / "planted"
    for form in encodings(CONTROL_MARK):
        planted.write_bytes(b"before " + form + b" after")
        expect(files_with([CONTROL_MARK], [vault.home]) == ["planted"], "the search in files misses an encoding")
    planted.write_bytes(base64.b64encode(b"ab" + CONTROL_MARK.encode() + b"cd"))
    expect(files_with([CONTROL_MARK], [vault.home]) == ["planted"], "the search in files misses base64")
    planted.unlink()
    expect(not files_with([CONTROL_MARK], [vault.home]), "the search in files finds what is not there")
    sleeper = subprocess.Popen([sys.executable, "-c", "import time; time.sleep(60)", CONTROL_MARK])
    try:
        time.sleep(0.5)
        expect(holds(process_list(), CONTROL_MARK), "the search in the process list finds nothing")
    finally:
        sleeper.kill()
        sleeper.wait()


def stop_succeeds_with_no_vault_folder(vault):
    vault.ok("stop")
    expect(not vault.folder.exists(), "`stop` made the folder")
    expect(not vault.processes(), "`stop` started `kexatd`")


def no_unfinished_vault(vault):
    """`setup` builds in `data.new` and renames it to `data`, so a vault exists exactly when `data` does."""
    expect(not os.path.lexists(vault.folder / "data.new"), "`setup` left data.new behind")


def setup_makes_an_empty_vault(vault):
    vault.ok("setup")
    no_unfinished_vault(vault)
    vault.one_process()
    vault.check()


def logins_are_saved_and_shown(vault):
    first = vault.add(new_login("plain", "somebody"))
    vault.add(new_login("  Bücher  東京 חשבון 🔑 'quoted' \"$HOME\" ", "Ünal  Örnek"))
    vault.add(
        Login(
            fill("ä€🔑 " + new_login().name, 256),
            fill("ü " + NAME_MARK, 256),
            new_login(size=1024).password,
        )
    )
    vault.add(new_login("one byte under the limit", size=1023))
    spaces = new_login("a password with spaces and other alphabets")
    vault.add(spaces._replace(password="  пароль 密码 🔑 {}  ".format(VALUE_MARK)))
    vault.check()
    name = vault.logins[first].name
    expect(vault.ok("get", name) == vault.logins[first].password.encode(), "`get` with a name gave another password")


def a_website_is_saved_and_shown(vault):
    vault.add(new_login("website", website="login.example.org"))
    vault.add(new_login("website and username", "somebody", website="example.com"))
    vault.check()
    good = new_login("not saved").name
    hosts = {
        "a scheme": "https://example.com",
        "a space": "exa mple",
        "a path": "example.com/login",
        "a tab": "example.com\tx",
        "a line feed": "example.com\nx",
        "U+202E": "example.com\u202e",
    }
    for reason, host in hosts.items():
        # Without a password: the website is refused before `add` asks for one.
        vault.refused("add", good, "--website", host, code=INVALID_HOST, why="with a website with " + reason)
    vault.check()


def an_api_key_is_saved_and_shown(vault):
    key = vault.add(new_login("key", kind="API key"))
    vault.add(new_login("login beside a key"))
    vault.check()
    name = vault.logins[key].name
    expect(vault.ok("get", name) == vault.logins[key].password.encode(), "`get` with a name gave another API key")
    vault.refused("add", name, "--api-key", code=INVALID_REQUEST, why="with an empty API key")
    for options in (("--username", "somebody"), ("--website", "example.com"), ("--generate",)):
        why = "with `--api-key` and `{}`".format(options[0])
        vault.refused("add", name, "--api-key", *options, password=b"made-up", code=USAGE, why=why)
    vault.check()


def a_generated_password_is_saved(vault):
    made = []
    for text in ("generated", "generated again"):
        login = new_login(text)
        # Nothing on standard input: `add` asks for nothing.
        key = saved_id(vault.ok("add", login.name, "--generate"))
        password = vault.ok("get", key).decode()
        expect(re.fullmatch("[A-Za-z0-9]{20}", password), "`add --generate` did not save 20 letters and digits")
        # Without the marker of the run, so the searches for a leak use the password itself.
        expect(password.encode() not in b"".join(Vault.printed), "`add --generate` printed the password")
        vault.logins[key] = login._replace(password=password)
        made.append(password)
    expect(made[0] != made[1], "`add --generate` saved one password twice")
    vault.check()


def one_line_feed_ends_a_password(vault):
    login = new_login("line feed")
    out = vault.ok("add", login.name, password=login.password.encode() + b"\n")
    vault.logins[saved_id(out)] = login
    vault.check()


def equal_names_are_not_mixed_up(vault):
    one = new_login("twice")
    keys = [vault.add(one), vault.add(new_login()._replace(name=one.name))]
    error = vault.refused("get", one.name, code=AMBIGUOUS_SECRET, why="with a name of two logins")
    expect(all(key in error for key in keys), "`get` with a name of two logins does not show both ids")
    # A login may be named like the id of another one, and must not hide it.
    vault.add(new_login()._replace(name=keys[0]))
    vault.check()
    vault.refused("get", secrets.token_hex(16), code=NOTHING_AVAILABLE, why="with an unknown id")


def add_typed(vault, login, typed, what):
    """Types a password, which `add` saves, and leaves the terminal as it was."""
    terminal = Terminal(vault, "add", login.name)
    try:
        code = terminal.answer(typed)
        expect(code == 0, "`add` on a terminal ended with {} for {}".format(code, what))
        expect(terminal.restored(), "the terminal is not as before after `add`")
    finally:
        terminal.close()
    new = vault.rows().keys() - vault.logins.keys()
    expect(len(new) == 1, "`add` on a terminal saved {} logins".format(len(new)))
    vault.logins[new.pop()] = login
    vault.check()


def a_password_is_typed_unseen(vault):
    # A terminal of macOS cuts a line near 1,024 bytes unless the program reads it key by key.
    for size in (60, 1023, 1024):
        login = new_login("typed", size=size)
        add_typed(vault, login, login.password.encode() + b"\r", "{} bytes".format(size))


def a_typed_password_can_be_corrected(vault):
    login = new_login("corrected")
    # Ctrl-U clears what was typed, and Backspace removes one character, also one of two bytes.
    typed = b"wrong\x15" + login.password.encode() + "x\u00e9".encode() + b"\x7f\x7f\r"
    add_typed(vault, login, typed, "a corrected password")


def a_typed_password_can_be_refused_or_stopped(vault):
    password = new_login().password.encode()
    refusals = (
        (password + b"\x03", "Ctrl-C", (REFUSED,)),
        (b"\r", "nothing typed", (INVALID_REQUEST,)),
        # Ctrl-D ends the input of an empty line, as no password or as a stop.
        (b"\x04", "Ctrl-D", (REFUSED, INVALID_REQUEST)),
        # Ctrl-Z is a key like any other, and no password holds it.
        (password + b"\x1a\r", "Ctrl-Z", (INVALID_REQUEST,)),
        (new_login(size=1025).password.encode() + b"\r", "1,025 bytes", (INVALID_REQUEST,)),
        (new_login(size=5000).password.encode() + b"\r", "5,000 bytes", (INVALID_REQUEST,)),
    )
    for typed, reason, codes in refusals:
        terminal = Terminal(vault, "add", new_login("not saved").name, stdout=subprocess.PIPE)
        try:
            code = terminal.answer(typed)
            expect(code in codes, "`add` on a terminal ended with {} after {}".format(code, reason))
            expect(terminal.restored(), "the terminal is not as before after {}".format(reason))
            expect(not terminal.standard_output(), "`add` wrote to standard output after {}".format(reason))
            said = terminal.output[terminal.prompted :].strip()
            expect(said or REFUSED in codes, "`add` showed no text after {}".format(reason))
        finally:
            terminal.close()
    vault.check()


def wrong_input_is_refused(vault):
    good, password = new_login().name, new_login().password.encode()
    names = {
        "an empty name": "",
        "a name of 257 bytes": fill(good, 257),
        "a name of 129 characters in 258 bytes": "ä" * 129,
        "a line feed in the name": good + "\nx",
        "a tab in the name": good + "\tx",
        "an escape in the name": good + "\x1b[2J",
        "a delete character in the name": good + "\x7f",
        "a control character of two bytes in the name": good + "\u0085",
        "a name that is not UTF-8": good.encode() + b"\xff",
        **{"U+{:04X} in the name".format(ord(mark)): good + mark + "x" for mark in LINE_BREAKERS},
    }
    for reason, name in names.items():
        vault.refused("add", name, password=password, code=INVALID_REQUEST, why="with " + reason)
    hyphen = "with a name that starts with a hyphen"
    vault.refused("add", "-" + good, password=password, code=USAGE, why=hyphen)
    usernames = {"257 bytes": fill(good, 257), "a line feed": good + "\nx", "a tab": good + "\tx"}
    usernames.update(("U+{:04X}".format(ord(mark)), good + mark + "x") for mark in LINE_BREAKERS)
    for reason, name in usernames.items():
        why = "with a username with " + reason
        vault.refused("add", good, "--username", name, password=password, code=INVALID_REQUEST, why=why)
    passwords = {
        "nothing": b"",
        "a line feed alone": b"\n",
        "1,025 bytes": fill(password.decode(), 1025).encode(),
        "50 million bytes": password * (50_000_000 // len(password)),
        "two lines": password + b"\n" + password,
        "two line feeds": password + b"\n\n",
        "a carriage return": password + b"\r\n",
        "a tab": password + b"\tx",
        "a zero byte": password + b"\0",
    }
    for reason, value in passwords.items():
        vault.refused("add", good, password=value, code=INVALID_REQUEST, why="with a password of " + reason)
    # A password in the arguments would stand in the process list, so no command may take one.
    for arguments in (("--password", "made-up"), ("made-up",)):
        vault.refused("add", good, *arguments, code=USAGE, why="with a password in the arguments")
    vault.check()


def no_password_in_the_process_list(vault):
    login = new_login("held")
    process = subprocess.Popen(
        [vault.kexat, "add", login.name],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        env=vault.environment,
    )
    try:
        # `add` holds the password and waits for the end of the input.
        process.stdin.write(login.password.encode())
        process.stdin.flush()
        time.sleep(0.5)
        processes = process_list()
        # A program may hand the password on only now, so the list is read until `add` ends.
        process.stdin.close()
        end = time.monotonic() + COMMAND_SECONDS
        while process.poll() is None:
            expect(time.monotonic() < end, "`add` did not end after a slow input")
            processes += process_list()
        # `add` prints a few lines, which fit in the pipes until they are read here.
        out, error = process.stdout.read(), process.stderr.read()
    finally:
        process.kill()
        process.wait()
    Vault.printed.append(out + error)
    expect(process.returncode == 0, "`add` ended with {} after a slow input".format(process.returncode))
    vault.logins[saved_id(out)] = login
    expect(holds(processes, NAME_MARK), "the process list does not show the running `add`")
    expect(not holds(processes, VALUE_MARK), "a password stands in the process list")
    vault.check()


def process_list():
    return subprocess.run(LIST_PROCESSES, stdout=subprocess.PIPE, check=True).stdout


def only_the_owner_can_read_the_folder(vault):
    """The whole run has a umask of 0, so each mode is one that the programs set."""
    for path in [vault.folder, *vault.folder.rglob("*")]:
        state = path.lstat()
        mode = stat.S_IMODE(state.st_mode)
        name = path.relative_to(vault.home)
        expect(state.st_uid == os.getuid(), "{} belongs to another account".format(name))
        if stat.S_ISDIR(state.st_mode):
            expect(mode == 0o700, "{} has the mode {:o}, not 700".format(name, mode))
        elif stat.S_ISREG(state.st_mode):
            expect(mode == 0o600, "{} has the mode {:o}, not 600".format(name, mode))
        else:
            expect(stat.S_ISSOCK(state.st_mode), "{} is no file, folder or socket".format(name))


def a_folder_that_others_can_use_is_refused(vault):
    changes = (
        ("other rights", lambda path: path.chmod(0o755), lambda path: path.chmod(0o700), "/bin/chmod -h 0700"),
        (
            "an access list",
            lambda path: subprocess.run([*SET_ACCESS_LIST, path], check=True),
            lambda path: subprocess.run([*REMOVE_ACCESS_LIST, path], check=True),
            "/bin/chmod -h -N",
        ),
    )
    inner = vault.folder / "run"
    for what, change, undo, way_out in changes:
        change(vault.folder)
        try:
            error = vault.refused("list", code=REFUSED, why="with {} on the folder".format(what))
            expect(way_out in error, "the refusal of {} on the folder does not name `{}`".format(what, way_out))
        finally:
            undo(vault.folder)
        # Nobody else gets through the closed folder around it, so a running `kexatd` still answers.
        change(inner)
        try:
            vault.check()
            vault.stop()
            error = vault.refused("start", code=REFUSED, why="with {} on run/".format(what))
            expect("mv ~/kexat-demo/run " in error, "the refusal of {} on run/ does not name `mv`".format(what))
        finally:
            undo(inner)
        # The way out that the text names.
        inner.rename(vault.folder / "run.old")
        vault.ok("start")
        vault.check()
        shutil.rmtree(vault.folder / "run.old")


def a_stop_and_a_start_keep_everything(vault):
    no_leak_in_files(vault, "while `kexatd` runs")
    vault.stop()
    no_leak_in_files(vault, "after `stop`")
    expect(not any(path.is_socket() for path in vault.folder.rglob("*")), "`stop` left the socket")
    before = contents(vault.data)
    for command in (["list"], ["get", next(iter(vault.logins))], ["add", new_login().name]):
        vault.refused(*command, password=b"made-up", code=VAULT_UNAVAILABLE, why="after `stop`")
    vault.ok("stop")
    expect(not vault.processes(), "a command other than `start` started `kexatd`")
    expect(contents(vault.data) == before, "a command after `stop` changed the vault")
    vault.ok("start")
    vault.check()


def a_second_start_changes_nothing(vault):
    first = vault.one_process()
    vault.ok("start")
    code = vault.run(program=vault.kexatd)[0]
    expect(code > 0, "a second `kexatd` ended with {}, not with an error".format(code))
    expect(vault.one_process() == first, "a second start replaced the running `kexatd`")
    vault.check()
    vault.stop()
    command = [vault.kexat, "start"]
    pipes = dict(stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    starts = [subprocess.Popen(command, env=vault.environment, **pipes) for _ in range(5)]
    try:
        for start in starts:
            Vault.printed.append(start.communicate(timeout=COMMAND_SECONDS)[0])
    finally:
        for start in starts:
            start.kill()
    codes = [start.returncode for start in starts]
    reason = "five starts at once ended with {}".format(codes)
    # Under load a `start` can give up before `kexatd` answers; the next one then finds it.
    expect(set(codes) <= {0, ANOTHER_KEXATD, VAULT_UNAVAILABLE} and {0, VAULT_UNAVAILABLE} & set(codes), reason)
    vault.ok("start")
    # A `kexatd` that lost against another one may still be on its way out.
    end = time.monotonic() + END_SECONDS
    while len(vault.processes()) > 1 and time.monotonic() < end:
        time.sleep(0.05)
    vault.one_process()
    vault.check()


def kexatd_outlives_its_terminal(vault):
    vault.stop()
    terminal = Terminal(vault, "start")
    try:
        code = terminal.end()
    finally:
        terminal.close()
    expect(code == 0, "`start` on a terminal ended with {}".format(code))
    time.sleep(1)
    vault.one_process()
    vault.check()


def setup_never_touches_a_vault(vault):
    before = contents(vault.folder)
    vault.refused("setup", code=REFUSED, why="while the vault runs")
    expect(contents(vault.folder) == before, "a refused `setup` changed the running vault")
    vault.check()
    vault.stop()
    before = contents(vault.folder)
    vault.refused("setup", code=REFUSED, why="over a stopped vault")
    expect(contents(vault.folder) == before, "a refused `setup` changed the vault")
    vault.run("stop")
    vault.ok("start")
    vault.check()


def setup_never_touches_another_folder(vault):
    """A file or a link at the place of the folder is refused. A folder is used, and keeps its files."""
    vault.stop()
    for kind in ("file", "link", "data"):
        other = Vault(vault.kexat, vault.kexatd, tempfile.mkdtemp(prefix="o", dir=vault.home))
        target = other.home / "target"
        # The rights of a real one, so that the refusal is for the kind and not for the rights.
        target.mkdir(0o700)
        (target / "note").write_text("made-up")
        if kind == "file":
            other.folder.write_text("made-up")
        elif kind == "data":
            other.folder.mkdir(0o700)
            other.data.write_text("made-up")
        else:
            other.folder.symlink_to(target)
        before = contents(other.home)
        other.refused("setup", code=REFUSED, why="over another {}".format(kind))
        expect(contents(other.home) == before, "a refused `setup` changed another {}".format(kind))
        other.run("stop")
        other.wait_for_end()
        shutil.rmtree(other.home)
    other = Vault(vault.kexat, vault.kexatd, tempfile.mkdtemp(prefix="o", dir=vault.home))
    other.folder.mkdir()
    other.folder.chmod(0o700)
    note = other.folder / "note"
    note.write_bytes(b"made-up")
    other.ok("setup")
    other.add(new_login("beside a file of another"))
    other.check()
    other.stop()
    expect(note.is_file() and note.read_bytes() == b"made-up", "`setup` changed a file that was in the folder")
    shutil.rmtree(other.home)
    vault.ok("start")
    vault.check()


def without_a_vault_every_command_says_so(vault):
    """No vault yet: with no folder, and with a folder that holds no `data`, over which `setup` works."""
    vault.stop()
    other = Vault(vault.kexat, vault.kexatd, tempfile.mkdtemp(prefix="o", dir=vault.home))
    # `start` comes last, so the others are asked while no `kexatd` runs.
    commands = (["list"], ["get", secrets.token_hex(16)], ["add", new_login().name], ["start"])
    for what in ("no folder", "an empty folder"):
        if what == "an empty folder":
            other.folder.mkdir(exist_ok=True)
            other.folder.chmod(0o700)
        for command in commands:
            other.refused(*command, password=b"made-up", code=STORAGE_ERROR, why="with " + what)
        expect(not other.data.exists(), "a command other than `setup` made a vault")
        other.run("stop")
        other.wait_for_end()
    other.ok("setup")
    other.add(new_login("in a folder that was there"))
    other.check()
    other.stop()
    shutil.rmtree(other.home)
    vault.ok("start")
    vault.check()


def wait_for_folder(vault, setup):
    """Waits until `setup` has made the folder, or has ended."""
    end = time.monotonic() + COMMAND_SECONDS
    while not vault.folder.exists() and setup.poll() is None and time.monotonic() < end:
        time.sleep(0.001)


def leave_unfinished(vault):
    """Leaves what a `setup` that was killed while it wrote the key file leaves, and returns `data.new`."""
    left = vault.folder / "data.new" / "g1"
    left.mkdir(parents=True)
    for folder in (vault.folder, left.parent, left):
        folder.chmod(0o700)
    (left / "vault.key").write_bytes(b"cut short")
    return left.parent


def setup_never_removes_a_file_of_another(vault):
    """`data.new` is cleared only while it holds nothing but the files of `setup`."""
    vault.stop()
    for place in ("note", "g1/note"):
        other = Vault(vault.kexat, vault.kexatd, tempfile.mkdtemp(prefix="o", dir=vault.home))
        unfinished = leave_unfinished(other)
        (unfinished / place).write_bytes(b"made-up")
        before = contents(unfinished)
        other.refused("setup", code=STORAGE_ERROR, why="with a file of another in data.new")
        expect(contents(unfinished) == before, "a refused `setup` changed what was in data.new")
        expect(not os.path.lexists(other.data), "a refused `setup` made `data`")
        other.run("stop")
        other.wait_for_end()
        shutil.rmtree(other.home)
    vault.ok("start")
    vault.check()


def setup_clears_what_a_killed_one_left(vault):
    vault.stop()
    other = Vault(vault.kexat, vault.kexatd, tempfile.mkdtemp(prefix="o", dir=vault.home))
    leave_unfinished(other)
    other.ok("setup")
    no_unfinished_vault(other)
    other.add(new_login("after what was left"))
    other.check()
    other.stop()
    shutil.rmtree(other.home)
    vault.ok("start")
    vault.check()


def setup_never_writes_through_a_link(vault):
    """A link named `data.new` stops `setup`, and once it is gone `setup` works."""
    # `setup` clears only a folder with that name that holds nothing but its own files (ADR 0060,
    # amendment of 2026-12-31, item 4). A link is no such folder, so this is a storage error (SA 4.12).
    vault.stop()
    other = Vault(vault.kexat, vault.kexatd, tempfile.mkdtemp(prefix="o", dir=vault.home))
    target = other.home / "elsewhere"
    target.mkdir(0o700)
    (target / "note").write_text("made-up")
    other.folder.mkdir()
    other.folder.chmod(0o700)
    link = other.folder / "data.new"
    link.symlink_to(target)
    before = target.stat().st_mode, contents(target)
    code, _, _ = other.run("setup")
    expect((target.stat().st_mode, contents(target)) == before, "`setup` wrote through a link named data.new")
    expect(code == STORAGE_ERROR, "`setup` with a link named data.new ended with {}, not {}".format(code, STORAGE_ERROR))
    expect(not os.path.lexists(other.data), "a refused `setup` made `data`")
    link.unlink()
    other.ok("setup")
    no_unfinished_vault(other)
    other.add(new_login("after a link"))
    other.check()
    other.run("stop")
    other.wait_for_end()
    shutil.rmtree(other.home)
    vault.ok("start")
    vault.check()


def setups_at_the_same_time_make_one_vault(vault):
    """A `setup` beside a running one ends with its own code, one that comes after it as over a vault."""
    vault.stop()
    quiet = dict(stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    # First a second `setup` while one is held, then several at once, for programs too fast to be held.
    for held in (True, False):
        other = Vault(vault.kexat, vault.kexatd, tempfile.mkdtemp(prefix="o", dir=vault.home))
        count = 1 if held else SETUPS_AT_ONCE
        setups = [subprocess.Popen([other.kexat, "setup"], env=other.environment, **quiet) for _ in range(count)]
        codes = []
        try:
            if held:
                wait_for_folder(other, setups[0])
                code, _, _ = other.run("setup")
                # While the first still runs and no vault is there, only that one can be the reason.
                if code and setups[0].poll() is None and not other.data.exists():
                    reason = "a `setup` beside a running one ended with {}, not {}"
                    expect(code == ANOTHER_KEXATD, reason.format(code, ANOTHER_KEXATD))
                codes.append(code)
            codes += [setup.wait(COMMAND_SECONDS) for setup in setups]
        finally:
            for setup in setups:
                setup.kill()
                setup.wait()
        expect(set(codes) <= {0, ANOTHER_KEXATD, REFUSED}, "`setup` at the same time ended with {}".format(codes))
        expect(codes.count(0) == 1, "{} of {} `setup` at once succeeded".format(codes.count(0), len(codes)))
        no_unfinished_vault(other)
        other.add(new_login("after setups at once"))
        other.check()
        other.stop()
        shutil.rmtree(other.home)
    vault.ok("start")
    vault.check()


def a_setup_that_was_killed_can_be_run_again(vault):
    """The next `setup` works by itself, with nothing to remove by hand."""
    vault.stop()
    for moment, with_kexatd in SETUP_KILLS:
        other = Vault(vault.kexat, vault.kexatd, tempfile.mkdtemp(prefix="o", dir=vault.home))
        quiet = dict(stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        setup = subprocess.Popen([other.kexat, "setup"], env=other.environment, **quiet)
        if moment is None:
            wait_for_folder(other, setup)
        else:
            time.sleep(moment)
        setup.kill()
        setup.wait()
        if with_kexatd:
            other.kill()
        else:
            # A `kexatd` that still runs first ends what it was asked to do.
            time.sleep(SETTLE_SECONDS)
        if other.data.exists():
            # The killed `setup` had made the vault: it opens, and the next one leaves it as it is.
            before = contents(other.folder)
            other.refused("setup", code=REFUSED, why="over the vault of a killed one")
            expect(contents(other.folder) == before, "a refused `setup` changed the vault")
            other.ok("start")
        else:
            code, _, error = other.run("setup")
            expect(code == 0, "`setup` after a killed one ended with {}: {}".format(code, shown(error)))
            no_unfinished_vault(other)
        other.add(new_login("after a killed setup"))
        other.check()
        other.stop()
        shutil.rmtree(other.home)
    vault.ok("start")
    vault.check()


def a_kill_right_after_a_save_loses_nothing(vault):
    for _ in range(KILLS_AFTER_SAVE):
        vault.add(new_login("before a kill"))
        vault.kill()
        no_leak_in_files(vault, "after a hard kill")
        # A killed `kexatd` leaves its socket behind, and `stop` still succeeds.
        vault.ok("stop")
        vault.ok("start")
        vault.check()


def a_kill_during_many_saves_loses_no_confirmed_one(vault):
    for _ in range(KILLS_DURING_SAVES):
        confirmed, tried, errors, enough = {}, {}, [], threading.Semaphore(0)

        def save():
            # An error of a thread fails no case by itself, so it is kept for the case to raise.
            try:
                while True:
                    login = new_login("among many", size=random.randrange(60, 1024))
                    tried[fields(login)] = login
                    code, out, _ = vault.run("add", login.name, password=login.password.encode())
                    if code != 0:
                        expect(code == VAULT_UNAVAILABLE, "`add` without `kexatd` ended with {}".format(code))
                        return
                    confirmed[saved_id(out)] = login
                    enough.release()
            except Exception as error:
                errors.append(error)
                enough.release()

        threads = [threading.Thread(target=save, daemon=True) for _ in range(4)]
        for thread in threads:
            thread.start()
        # After a random number of confirmed saves, and within the time of the next ones.
        for _ in range(random.randrange(1, 12)):
            expect(enough.acquire(timeout=30), "`add` confirmed no save for 30 s")
            if errors:
                break
        time.sleep(random.uniform(0, 0.03))
        vault.kill()
        for thread in threads:
            thread.join(60)
            expect(not thread.is_alive(), "`add` did not end after the kill")
        if errors:
            raise errors[0]
        vault.ok("start")
        vault.logins.update(confirmed)
        # A save that was not confirmed may be there, but then with its own password.
        for key, row in vault.rows().items():
            if key not in vault.logins:
                expect(row in tried, "`list` shows a login that nobody saved")
                vault.logins[key] = tried[row]
        vault.check()


def a_long_list_is_complete(vault):
    while len(vault.logins) < LONG_LIST:
        vault.add(new_login("one of many"))
    vault.check()


@contextlib.contextmanager
def damage(vault):
    """Stops the vault for a change of its files, and puts the files back at the end."""
    vault.stop()
    kept = vault.home / "kept"
    shutil.copytree(vault.data, kept)
    try:
        yield
    finally:
        vault.kill()
        # A faulty program may have moved the folder away.
        if vault.data.exists():
            shutil.rmtree(vault.data)
        kept.rename(vault.data)
        vault.ok("start")
    vault.check()


def flip(path, place):
    data = bytearray(path.read_bytes())
    data[place] ^= 1
    path.write_bytes(data)


def expect_refused_vault(vault, what):
    """Every command but `stop` is refused, `setup` as over any vault, and no file changes."""
    before = contents(vault.data)
    commands = (["start"], ["list"], ["get", next(iter(vault.logins))], ["add", new_login().name], ["setup"])
    for command in commands:
        code = REFUSED if command == ["setup"] else STORAGE_ERROR
        vault.refused(*command, password=b"made-up", code=code, why="with " + what)
    vault.one_process()
    vault.stop()
    expect(vault.data.is_dir(), "`data` is gone after the refusals, with {}".format(what))
    expect(contents(vault.data) == before, "the refused vault was changed, with {}".format(what))


def key_file(vault):
    return vault.data / KEY_FILE


def a_damaged_key_file_is_refused(vault):
    size = key_file(vault).stat().st_size
    for place in sorted({0, 1, size // 4, size // 2, size * 3 // 4, size - 1}):
        with damage(vault):
            flip(key_file(vault), place)
            expect_refused_vault(vault, "byte {} of the key file changed".format(place))


def a_vault_with_a_missing_or_cut_file_is_refused(vault):
    for name in (KEY_FILE, DATABASE, "CURRENT"):
        with damage(vault):
            (vault.data / name).unlink()
            expect_refused_vault(vault, "no {}".format(name))
    for size in (0, key_file(vault).stat().st_size - 1):
        with damage(vault):
            os.truncate(key_file(vault), size)
            expect_refused_vault(vault, "a key file of {} bytes".format(size))
    # A `data` that lacks everything is still the vault of the owner.
    with damage(vault):
        shutil.rmtree(vault.data)
        vault.data.mkdir(mode=0o700)
        expect_refused_vault(vault, "an empty data folder")


def a_damaged_database_is_refused(vault):
    for place in (0, 15, 16, 100, PAGE // 2, PAGE - 1):
        with damage(vault):
            flip(vault.data / DATABASE, place)
            expect_refused_vault(vault, "byte {} of vault.db changed".format(place))
    for size in (0, PAGE // 2):
        with damage(vault):
            os.truncate(vault.data / DATABASE, size)
            expect_refused_vault(vault, "a vault.db of {} bytes".format(size))


def a_damaged_page_never_gives_a_wrong_password(vault):
    """A later page may be read only when a request needs it, so `start` may succeed."""
    pages = (vault.data / DATABASE).stat().st_size // PAGE
    expect(pages > 4, "vault.db is too small for this case")
    refused = 0
    for page in sorted(random.sample(range(1, pages), min(DAMAGED_PAGES, pages - 1))):
        with damage(vault):
            flip(vault.data / DATABASE, page * PAGE + random.randrange(PAGE))
            vault.run("start")
            for key, login in vault.logins.items():
                code, out, _ = vault.run("get", key)
                expect(code in (0, STORAGE_ERROR), "`get` with a damaged page ended with {}".format(code))
                expect(out == (login.password.encode() if code == 0 else b""), "`get` with a damaged page gave a wrong password")
                refused += code != 0
    expect(refused, "no `get` noticed any of the damaged pages")


def no_password_in_other_output(vault):
    expect(len(Vault.printed) > MIN_OUTPUTS, "too few commands ran")
    expect(not any(holds(text, VALUE_MARK) for text in Vault.printed), "a command other than `get` printed a password")


def nothing_is_left_outside_the_folder(vault):
    """Files of the user's temporary folder and crash reports that are younger than this run."""
    folders = [pathlib.Path(tempfile.gettempdir()), SHARED_TEMPORARY, CRASH_REPORTS]
    found = files_with([VALUE_MARK, NAME_MARK], folders, since=vault.started - 60)
    expect(not found, "a name or a password is readable in {}".format(", ".join(found)))
    outside = {path.name for path in vault.home.iterdir()} - {"kexat-demo"}
    expect(not outside, "the programs made {} beside their folder".format(", ".join(sorted(outside))))


def nothing_is_in_the_system_log(vault):
    subprocess.run([*WRITE_LOG, "control " + CONTROL_MARK], check=True)
    time.sleep(LOG_SECONDS)
    since = time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(vault.started - 1))
    control, leaks = False, 0
    with subprocess.Popen([*SHOW_LOG, since], stdout=subprocess.PIPE) as log:
        for line in log.stdout:
            control = control or holds(line, CONTROL_MARK)
            leaks += holds(line, VALUE_MARK, NAME_MARK)
    expect(log.returncode == 0, "the system log cannot be read")
    expect(control, "the search in the system log does not find the control")
    expect(not leaks, "{} lines of the system log hold a name or a password".format(leaks))


CASES = [
    the_searches_find_a_planted_value,
    stop_succeeds_with_no_vault_folder,
    setup_makes_an_empty_vault,
    logins_are_saved_and_shown,
    a_website_is_saved_and_shown,
    an_api_key_is_saved_and_shown,
    a_generated_password_is_saved,
    one_line_feed_ends_a_password,
    equal_names_are_not_mixed_up,
    a_password_is_typed_unseen,
    a_typed_password_can_be_corrected,
    a_typed_password_can_be_refused_or_stopped,
    wrong_input_is_refused,
    no_password_in_the_process_list,
    only_the_owner_can_read_the_folder,
    a_folder_that_others_can_use_is_refused,
    a_stop_and_a_start_keep_everything,
    a_second_start_changes_nothing,
    kexatd_outlives_its_terminal,
    setup_never_touches_a_vault,
    setup_never_touches_another_folder,
    without_a_vault_every_command_says_so,
    a_setup_that_was_killed_can_be_run_again,
    setup_clears_what_a_killed_one_left,
    setup_never_removes_a_file_of_another,
    setup_never_writes_through_a_link,
    setups_at_the_same_time_make_one_vault,
    a_damaged_key_file_is_refused,
    a_vault_with_a_missing_or_cut_file_is_refused,
    a_damaged_database_is_refused,
    a_damaged_page_never_gives_a_wrong_password,
    a_kill_right_after_a_save_loses_nothing,
    a_kill_during_many_saves_loses_no_confirmed_one,
    a_long_list_is_complete,
    no_password_in_other_output,
    nothing_is_left_outside_the_folder,
    nothing_is_in_the_system_log,
]


def clean_up(vault):
    """Ends what a failed case left running and makes a new vault with logins, so that the next case fails for a reason of its own."""
    # Without this the next case shows what is wrong, so an error here does not end the run.
    with contextlib.suppress(Failed, OSError):
        vault.kill()
        for folder in [*vault.home.glob("o*"), vault.folder]:
            shutil.rmtree(folder)
        vault.logins.clear()
        vault.ok("setup")
        vault.add(new_login("after a failed case"))


def run_cases(vault, cases):
    """Runs the cases in their order and returns the names of the failed ones."""
    failed = []
    for case in cases:
        start = time.monotonic()
        try:
            case(vault)
        except Exception as error:
            # Another error than Failed may hold a password in its text, so only its kind is shown.
            reason = str(error) if isinstance(error, Failed) else "error of the test: " + type(error).__name__
            print("FAIL {}: {}".format(case.__name__, reason), flush=True)
            failed.append(case.__name__)
            clean_up(vault)
        else:
            print("pass {} ({:.1f} s)".format(case.__name__, time.monotonic() - start), flush=True)
    return failed


def main(arguments):
    if os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted" or sys.platform != "darwin":
        sys.exit("This test runs on a GitHub-hosted Mac only.")
    named = {case.__name__: case for case in CASES}
    if len(arguments) < 2 or not named.keys() >= set(arguments[2:]):
        sys.exit(__doc__)
    first = [setup_makes_an_empty_vault, logins_are_saved_and_shown]
    cases = first + [named[name] for name in arguments[2:] if named[name] not in first] if arguments[2:] else CASES
    kexat, kexatd = (pathlib.Path(path).resolve(strict=True) for path in arguments[:2])
    os.umask(0)
    # A short path: the address of a socket on macOS has at most 103 bytes.
    home = pathlib.Path(tempfile.mkdtemp(prefix="k", dir=os.environ["RUNNER_TEMP"]))
    vault = Vault(kexat, kexatd, home)
    try:
        failed = run_cases(vault, cases)
    finally:
        vault.kill()
        shutil.rmtree(home)
    print("{} of {} cases failed".format(len(failed), len(cases)))
    return bool(failed)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
