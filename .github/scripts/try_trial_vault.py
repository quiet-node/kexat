#!/usr/bin/env python3
"""Tries the two programs of Kexat 0.0.1 from the outside: setup, use, hard kills, damage and leaks.

Usage: python3 -I -B try_trial_vault.py KEXAT KEXATD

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
import fcntl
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
CRASH_REPORTS = pathlib.Path("~/Library/Logs/DiagnosticReports").expanduser()

# Each run marks its values with its own random text: one for passwords, one for names and usernames.
VALUE_MARK = secrets.token_hex(12)
NAME_MARK = secrets.token_hex(12)
CONTROL_MARK = secrets.token_hex(12)

ROW = re.compile(r"([0-9a-f]{32})  (.*)")
PAGE = 4096
KEY_FILE = "g1/vault.key"
DATABASE = "g1/vault.db"

Login = collections.namedtuple("Login", "name username password")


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


def new_login(text="login", username="", size=None):
    """A login with made-up values. A password of a given size repeats its mark to the end."""
    password = "made-up {} {}".format(secrets.token_hex(4), VALUE_MARK)
    if size:
        password = (password + VALUE_MARK * (size // len(VALUE_MARK) + 1))[:size]
    name = "{} {}{}".format(text, NAME_MARK, secrets.token_hex(4))
    return Login(name, username and "{} {}".format(username, NAME_MARK), password)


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
        self.environment = {"HOME": str(home), "PATH": "/usr/bin:/bin", "LANG": "en_US.UTF-8"}
        self.logins = {}

    def run(self, *arguments, password=b"", program=None, seconds=30):
        command = [program or self.kexat, *arguments]
        process = subprocess.Popen(
            command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=self.environment
        )
        try:
            out, error = process.communicate(password, timeout=seconds)
        except subprocess.TimeoutExpired:
            process.kill()
            # No second wait for the output: a program left behind can hold it open.
            process.wait()
            raise Failed("`{}` did not end, or left its output open, within {} s".format(arguments[:1], seconds))
        Vault.printed.append(error if arguments[:1] == ("get",) else out + error)
        return process.returncode, out, error

    def ok(self, *arguments, password=b""):
        code, out, error = self.run(*arguments, password=password)
        expect(code == 0, "`{}` ended with {}: {}".format(arguments[0], code, shown(error)))
        return out

    def refused(self, *arguments, password=b"", why=""):
        """The command fails with its text on standard error only, and does not crash."""
        code, out, error = self.run(*arguments, password=password)
        expect(code in (1, 2), "`{}` {} ended with {}, not with an error".format(arguments[0], why, code))
        expect(not out, "`{}` {} was refused, but wrote to standard output".format(arguments[0], why))
        expect(error.strip(), "`{}` {} was refused without a text".format(arguments[0], why))
        return error.decode(errors="replace")

    def add(self, login):
        """Saves a login and returns its id."""
        user = ["--username", login.username] if login.username else []
        out = self.ok("add", login.name, *user, password=login.password.encode())
        found = re.findall(r"\b[0-9a-f]{32}\b", out.decode())
        expect(found, "`add` did not print an id")
        self.logins[found[0]] = login
        return found[0]

    def rows(self):
        """The logins that `list` shows: a name and a username for each id."""
        rows = {}
        for line in self.ok("list").decode().splitlines():
            row = ROW.fullmatch(line)
            if row:
                expect(row[1] not in rows, "`list` shows one id twice")
                rows[row[1]] = row[2].rstrip()
        return rows

    def check(self):
        """The vault holds exactly the logins that it should hold, each with its password."""
        rows = self.rows()
        missing = len(self.logins.keys() - rows.keys())
        expect(not missing, "{} of {} saved logins are gone".format(missing, len(self.logins)))
        expect(rows.keys() == self.logins.keys(), "`list` shows a login that nobody saved")
        for key, login in self.logins.items():
            expect(rows[key] == "  ".join(filter(None, login[:2])), "`list` shows another name or username")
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
        for _ in range(100):
            if not self.processes():
                return
            time.sleep(0.05)
        raise Failed("`kexatd` still runs after 5 s")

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
        for path in folder.rglob("*"):
            # Other programs of the machine remove their files at any time.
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


class Terminal:
    """Runs a command with a terminal of its own, as an owner does."""

    def __init__(self, vault, *arguments):
        self.master, self.slave = os.openpty()
        self.output = b""
        self.process = subprocess.Popen(
            [vault.kexat, *arguments],
            stdin=self.slave,
            stdout=self.slave,
            stderr=self.slave,
            env=vault.environment,
            start_new_session=True,
            preexec_fn=lambda: fcntl.ioctl(0, termios.TIOCSCTTY, 0),
        )

    def echoes(self):
        return bool(termios.tcgetattr(self.slave)[3] & termios.ECHO)

    def read(self, seconds):
        if select.select([self.master], [], [], seconds)[0]:
            self.output += os.read(self.master, 65536)

    def answer(self, data):
        """Types after the prompt, once the terminal shows no input, and returns the exit code."""
        end = time.monotonic() + 15
        while (not self.output or self.echoes()) and time.monotonic() < end:
            self.read(0.1)
        expect(self.output, "no prompt on the terminal within 15 s")
        expect(not self.echoes(), "the terminal shows what is typed at the prompt")
        os.write(self.master, data)
        return self.end()

    def end(self):
        end = time.monotonic() + 30
        while self.process.poll() is None and time.monotonic() < end:
            self.read(0.1)
        self.read(0.1)
        if self.process.poll() is None:
            self.process.kill()
            self.process.wait()
            raise Failed("the command on the terminal did not end within 30 s")
        Vault.printed.append(self.output)
        return self.process.returncode

    def close(self):
        os.close(self.slave)
        os.close(self.master)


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


def setup_makes_an_empty_vault(vault):
    vault.ok("setup")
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
    spaces = new_login("a password with spaces and other alphabets")
    vault.add(spaces._replace(password="  пароль 密码 🔑 {}  ".format(VALUE_MARK)))
    vault.check()
    name = vault.logins[first].name
    expect(vault.ok("get", name) == vault.logins[first].password.encode(), "`get` with a name gave another password")


def one_line_feed_ends_a_password(vault):
    login = new_login("line feed")
    out = vault.ok("add", login.name, password=login.password.encode() + b"\n").decode()
    vault.logins[re.findall(r"\b[0-9a-f]{32}\b", out)[0]] = login
    vault.check()


def equal_names_are_not_mixed_up(vault):
    one = new_login("twice")
    keys = [vault.add(one), vault.add(new_login()._replace(name=one.name))]
    error = vault.refused("get", one.name, why="with a name of two logins")
    expect(all(key in error for key in keys), "`get` with a name of two logins does not show both ids")
    # A login may be named like the id of another one, and must not hide it.
    vault.add(new_login()._replace(name=keys[0]))
    vault.check()
    vault.refused("get", secrets.token_hex(16), why="with an unknown id")


def a_password_is_typed_unseen(vault):
    for size in (60, 1000):
        login = new_login("typed", size=size)
        terminal = Terminal(vault, "add", login.name)
        try:
            code = terminal.answer(login.password.encode() + b"\n")
            expect(code == 0, "`add` on a terminal ended with {} for {} bytes".format(code, size))
            expect(terminal.echoes(), "the terminal shows no input after `add`")
        finally:
            terminal.close()
        new = vault.rows().keys() - vault.logins.keys()
        expect(len(new) == 1, "`add` on a terminal saved {} logins".format(len(new)))
        vault.logins[new.pop()] = login
        vault.check()


def a_typed_password_can_be_refused_or_stopped(vault):
    for typed, reason in ((b"\x03", "Ctrl-C"), (b"\n", "nothing typed"), (b"y" * 1001 + b"\n", "1,001 bytes")):
        terminal = Terminal(vault, "add", new_login("not saved").name)
        try:
            code = terminal.answer(typed)
            expect(code == 1, "`add` on a terminal ended with {} after {}".format(code, reason))
            expect(terminal.echoes(), "the terminal shows no input after {}".format(reason))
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
        "a name that starts with a hyphen": "-" + good,
    }
    for reason, name in names.items():
        vault.refused("add", name, password=password, why="with " + reason)
    for reason, name in (("257 bytes", fill(good, 257)), ("a line feed", good + "\nx")):
        vault.refused("add", good, "--username", name, password=password, why="with a username with " + reason)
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
        vault.refused("add", good, password=value, why="with a password of " + reason)
    # A password in the arguments would stand in the process list, so no command may take one.
    vault.refused("add", good, "--password", "made-up", why="with a password in the arguments")
    vault.refused("add", good, "made-up", why="with a password in the arguments")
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
    # `add` holds the password and waits for the end of the input.
    process.stdin.write(login.password.encode())
    process.stdin.flush()
    time.sleep(0.5)
    processes = process_list()
    out, error = process.communicate(timeout=30)
    Vault.printed.append(out + error)
    expect(process.returncode == 0, "`add` ended with {} after a slow input".format(process.returncode))
    vault.logins[re.findall(r"\b[0-9a-f]{32}\b", out.decode())[0]] = login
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


def a_stop_and_a_start_keep_everything(vault):
    no_leak_in_files(vault, "while `kexatd` runs")
    vault.stop()
    no_leak_in_files(vault, "after `stop`")
    expect(not any(path.is_socket() for path in vault.folder.rglob("*")), "`stop` left the socket")
    before = contents(vault.data)
    for command in (["list"], ["get", next(iter(vault.logins))], ["add", new_login().name]):
        vault.refused(*command, password=b"made-up", why="after `stop`")
    vault.ok("stop")
    expect(not vault.processes(), "a command other than `start` started `kexatd`")
    expect(contents(vault.data) == before, "a command after `stop` changed the vault")
    vault.ok("start")
    vault.check()


def a_second_start_changes_nothing(vault):
    first = vault.one_process()
    vault.ok("start")
    code, out, error = vault.run(program=vault.kexatd)
    expect(code == 3, "a second `kexatd` ended with {}, not 3".format(code))
    expect(not out + error, "a second `kexatd` printed something")
    expect(vault.one_process() == first, "a second start replaced the running `kexatd`")
    vault.check()
    vault.stop()
    starts = [subprocess.Popen([vault.kexat, "start"], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, env=vault.environment) for _ in range(5)]
    for start in starts:
        Vault.printed.append(start.communicate(timeout=30)[0])
    expect(all(start.returncode == 0 for start in starts), "one of five starts at once failed")
    vault.one_process()
    vault.check()


def kexatd_outlives_its_terminal(vault):
    vault.stop()
    terminal = Terminal(vault, "start")
    code = terminal.end()
    terminal.close()
    expect(code == 0, "`start` on a terminal ended with {}".format(code))
    time.sleep(1)
    vault.one_process()
    vault.check()


def setup_never_touches_a_vault(vault):
    vault.refused("setup", why="while the vault runs")
    vault.check()
    vault.stop()
    before = contents(vault.folder)
    vault.refused("setup", why="over a stopped vault")
    expect(contents(vault.folder) == before, "a refused `setup` changed the vault")
    vault.run("stop")
    vault.ok("start")
    vault.check()


def setup_never_touches_another_folder(vault):
    vault.stop()
    for kind in ("folder", "file", "link"):
        other = Vault(vault.kexat, vault.kexatd, tempfile.mkdtemp(prefix="o", dir=vault.home))
        target = other.home / "target"
        target.mkdir()
        (target / "note").write_text("made-up")
        if kind == "folder":
            target.rename(other.folder)
        elif kind == "file":
            other.folder.write_text("made-up")
        else:
            other.folder.symlink_to(target)
        before = contents(other.home)
        other.refused("setup", why="over another {}".format(kind))
        expect(contents(other.home) == before, "a refused `setup` changed another {}".format(kind))
        other.run("stop")
        other.wait_for_end()
        shutil.rmtree(other.home)
    vault.ok("start")
    vault.check()


def a_setup_that_was_killed_has_a_way_out(vault):
    vault.stop()
    for part in range(8):
        other = Vault(vault.kexat, vault.kexatd, tempfile.mkdtemp(prefix="o", dir=vault.home))
        setup = subprocess.Popen([other.kexat, "setup"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, env=other.environment)
        time.sleep(0.01 * part)
        setup.kill()
        setup.wait()
        other.kill()
        if other.folder.exists():
            before = contents(other.folder)
            other.refused("setup", why="after a killed setup")
            expect(contents(other.folder) == before, "`setup` changed what a killed one left")
            code, _, error = other.run("start")
            if code == 0:
                other.add(new_login("after a killed setup"))
                other.check()
            else:
                expect(b"kexat-demo" in error, "`start` after a killed setup names no way out")
            other.run("stop")
            other.wait_for_end()
            shutil.rmtree(other.folder)
        other.ok("setup")
        other.add(new_login("second setup"))
        other.check()
        other.stop()
        shutil.rmtree(other.home)
    vault.ok("start")
    vault.check()


def a_kill_right_after_a_save_loses_nothing(vault):
    for _ in range(10):
        vault.add(new_login("before a kill"))
        vault.kill()
        no_leak_in_files(vault, "after a hard kill")
        vault.ok("start")
        vault.check()


def a_kill_during_many_saves_loses_no_confirmed_one(vault):
    for _ in range(8):
        confirmed, tried, enough = {}, {}, threading.Semaphore(0)

        def save():
            while True:
                login = new_login("among many", size=random.randrange(60, 1024))
                tried[login.name] = login
                code, out, _ = vault.run("add", login.name, password=login.password.encode())
                if code != 0:
                    return
                confirmed[re.findall(r"\b[0-9a-f]{32}\b", out.decode())[0]] = login
                enough.release()

        threads = [threading.Thread(target=save, daemon=True) for _ in range(4)]
        for thread in threads:
            thread.start()
        # After a random number of confirmed saves, and within the time of the next ones.
        for _ in range(random.randrange(1, 12)):
            expect(enough.acquire(timeout=30), "`add` confirmed no save for 30 s")
        time.sleep(random.uniform(0, 0.03))
        vault.kill()
        for thread in threads:
            thread.join(60)
            expect(not thread.is_alive(), "`add` did not end after the kill")
        vault.ok("start")
        vault.logins.update(confirmed)
        # A save that was not confirmed may be there, but then with its own password.
        for key, row in vault.rows().items():
            if key not in vault.logins:
                expect(row in tried, "`list` shows a login that nobody saved")
                vault.logins[key] = tried[row]
        vault.check()


def a_long_list_is_complete(vault):
    while len(vault.logins) < 205:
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
        shutil.rmtree(vault.data)
        kept.rename(vault.data)
        vault.ok("start")
    vault.check()


def flip(path, place):
    data = bytearray(path.read_bytes())
    data[place] ^= 1
    path.write_bytes(data)


def expect_refused_vault(vault, what):
    """Every command says that the vault cannot be opened, and no file changes."""
    before = contents(vault.data)
    commands = (["start"], ["list"], ["get", next(iter(vault.logins))], ["add", new_login().name], ["setup"])
    for command in commands:
        error = vault.refused(*command, password=b"made-up", why="with " + what)
        expect("cannot be opened" in error or command == ["setup"], "`{}` with {} does not say that the vault cannot be opened".format(command[0], what))
    vault.stop()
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
    for page in sorted(random.sample(range(1, pages), min(12, pages - 1))):
        with damage(vault):
            flip(vault.data / DATABASE, page * PAGE + random.randrange(PAGE))
            vault.run("start")
            for key, login in vault.logins.items():
                code, out, _ = vault.run("get", key)
                expect(code in (0, 1), "`get` with a damaged page ended with {}".format(code))
                expect(out == (login.password.encode() if code == 0 else b""), "`get` with a damaged page gave a wrong password")
                refused += code
    expect(refused, "no `get` noticed any of the damaged pages")


def no_password_in_other_output(vault):
    expect(len(Vault.printed) > 100, "too few commands ran")
    expect(not any(holds(text, VALUE_MARK) for text in Vault.printed), "a command other than `get` printed a password")


def nothing_is_left_outside_the_folder(vault):
    """Files of the user's temporary folder and crash reports that are younger than this run."""
    folders = [pathlib.Path(tempfile.gettempdir()), CRASH_REPORTS]
    found = files_with([VALUE_MARK, NAME_MARK], folders, since=vault.home.stat().st_ctime - 60)
    expect(not found, "a name or a password is readable in {}".format(", ".join(found)))
    outside = {path.name for path in vault.home.iterdir()} - {"kexat-demo"}
    expect(not outside, "the programs made {} beside their folder".format(", ".join(sorted(outside))))


def nothing_is_in_the_system_log(vault, start=time.time()):
    subprocess.run([*WRITE_LOG, "control " + CONTROL_MARK], check=True)
    time.sleep(5)
    since = time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(start - 1))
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
    setup_makes_an_empty_vault,
    logins_are_saved_and_shown,
    one_line_feed_ends_a_password,
    equal_names_are_not_mixed_up,
    a_password_is_typed_unseen,
    a_typed_password_can_be_refused_or_stopped,
    wrong_input_is_refused,
    no_password_in_the_process_list,
    only_the_owner_can_read_the_folder,
    a_stop_and_a_start_keep_everything,
    a_second_start_changes_nothing,
    kexatd_outlives_its_terminal,
    setup_never_touches_a_vault,
    setup_never_touches_another_folder,
    a_setup_that_was_killed_has_a_way_out,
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
        else:
            print("pass {} ({:.1f} s)".format(case.__name__, time.monotonic() - start), flush=True)
    return failed


def main(arguments):
    if os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted" or sys.platform != "darwin":
        sys.exit("This test runs on a GitHub-hosted Mac only.")
    if len(arguments) != 2:
        sys.exit(__doc__)
    kexat, kexatd = (pathlib.Path(path).resolve(strict=True) for path in arguments)
    os.umask(0)
    # A short path: the address of a socket on macOS has at most 103 bytes.
    home = pathlib.Path(tempfile.mkdtemp(prefix="k", dir=os.environ["RUNNER_TEMP"]))
    vault = Vault(kexat, kexatd, home)
    try:
        failed = run_cases(vault, CASES)
    finally:
        vault.kill()
        shutil.rmtree(home)
    print("{} of {} cases failed".format(len(failed), len(CASES)))
    return bool(failed)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
