"""Tests of try_trial_vault.py: its cases pass on two small stand-in programs and fail on a planted fault.

The stand-ins follow the commands of the two programs, not their making: nothing here protects a value.
They run on Linux only, where the process of a script has the name of the script.
"""

import contextlib
import io
import os
import pathlib
import signal
import sys
import tempfile
import unittest
from unittest import mock

import try_trial_vault as trial

# One source for both programs, which tell by their name what they are. `FAULT` names the one planted fault.
STAND_IN = r'''
import _socket, marshal, os, sys, time

# A command loads as little as it can, since each case starts many of them; `kexatd` loads the rest.
if os.path.basename(sys.argv[0]) == "kexatd":
    import fcntl, hashlib, socket

DEMO = os.environ["HOME"] + "/kexat-demo"
DATA = DEMO + "/data"
SOCKET = DEMO + "/run/agent.sock"
PAGE = 4096
CLOSED = "the vault in ~/kexat-demo cannot be opened"


class Refused(Exception):
    def __init__(self, text, code=1):
        super().__init__(text)
        self.code = code


def read(path):
    with open(path, "rb") as file:
        return file.read()


def write(path, data):
    with open(path + ".new", "wb") as file:
        file.write(data)
    os.replace(path + ".new", path)


def append(path, data):
    with open(path, "ab") as file:
        file.write(data)


def mask(key, number, data):
    stream = hashlib.shake_256(key + number.to_bytes(2, "little")).digest(len(data))
    return (int.from_bytes(data, "little") ^ int.from_bytes(stream, "little")).to_bytes(len(data), "little")


def sealed(key, number, value):
    body = mask(key, number, (len(value).to_bytes(2, "little") + value).ljust(PAGE - 32, b"\0"))
    return hashlib.sha256(number.to_bytes(2, "little") + body).digest() + body


class Store:
    def __init__(self):
        if read(DATA + "/CURRENT") != b"g1":
            raise ValueError
        stored = read(DATA + "/g1/vault.key")
        self.key = stored[:32]
        if FAULT != "key unchecked" and stored[32:] != hashlib.sha256(self.key).digest():
            raise ValueError
        data = read(DATA + "/g1/vault.db")
        if len(data) < 6 * PAGE or len(data) % PAGE:
            raise ValueError
        self.pages = [data[start:start + PAGE] for start in range(0, len(data), PAGE)]
        if FAULT != "first page unchecked":
            self.value(0)

    def value(self, number):
        page = self.pages[number]
        if page[:32] != hashlib.sha256(number.to_bytes(2, "little") + page[32:]).digest():
            raise ValueError
        plain = mask(self.key, number, page[32:])
        return plain[2:2 + int.from_bytes(plain[:2], "little")]

    def records(self):
        values = [self.value(number) for number in range(1, len(self.pages))]
        return [marshal.loads(value) for value in values if value]

    def save(self):
        write(DATA + "/g1/vault.db", b"".join(self.pages))

    def add(self, record):
        number = len(self.records()) + 1
        self.pages[number:number + 1] = [sealed(self.key, number, marshal.dumps(record))]
        if FAULT != "save not written":
            self.save()


def clear(path):
    """Removes the folder that a killed `setup` left, and nothing else."""
    if os.path.islink(path):
        if FAULT == "setup removes a link":
            os.unlink(path)
        elif FAULT != "setup writes through a link":
            if FAULT == "a refused setup makes data":
                os.mkdir(DATA)
            raise Refused("data.new is no folder", 18)
    elif os.path.isdir(path):
        import shutil

        own = {"CURRENT", "g1", "g1/vault.key", "g1/vault.db"}
        own |= {name + ".new" for name in own}
        for root, folders, files in os.walk(path):
            found = {os.path.relpath(os.path.join(root, name), path) for name in folders + files}
            if found - own and FAULT != "setup removes a file of another from data.new":
                raise Refused("data.new holds a file that is not its own", 18)
        shutil.rmtree(path)


def create():
    if FAULT == "setup replaces a file named data" and os.path.isfile(DATA):
        os.unlink(DATA)
    data = DATA
    if not os.path.isdir(DATA):
        data = DATA + ".new"
        clear(data)
    os.makedirs(data + "/g1", exist_ok=True)
    key = os.urandom(32)
    write(data + "/g1/vault.key", key + hashlib.sha256(key).digest())
    if FAULT == "wrong mode":
        os.chmod(data + "/g1/vault.key", 0o644)
    pages = [sealed(key, 0, b"stand-in")] + [sealed(key, number, b"") for number in range(1, 6)]
    write(data + "/g1/vault.db", b"".join(pages))
    write(data + "/CURRENT", b"g1")
    if data != DATA:
        os.rename(data, DATA)
    if FAULT == "data.new stays":
        os.makedirs(DATA + ".new", exist_ok=True)


def open_store():
    try:
        return Store()
    except (OSError, ValueError):
        if FAULT == "damaged vault set up anew":
            create()
            return Store()
        database = DATA + "/g1/vault.db"
        if FAULT == "damaged vault renamed" and os.path.exists(database):
            os.rename(database, database + ".bad")
        if FAULT == "damaged vault moved away" and os.path.exists(DATA):
            os.rename(DATA, DATA + ".bad")
        return None


def answer(store, command, *values):
    if store is None:
        raise Refused(CLOSED, 18)
    if command == "add":
        name, username, website, kind, password = values
        ident = os.urandom(16).hex()
        store.add((ident, name, username, password, website, kind))
        if FAULT == "password in a file":
            append(DATA + "/debug", password)
        if FAULT == "password in a temporary file":
            append(SCRAP + "/debug", password)
        if FAULT == "password in the log":
            append(LOG, password + b"\n")
        if FAULT == "no id" and name.startswith("among many"):
            return b"Saved.\n"
        extra = password if FAULT == "password in an output" else b""
        return b"Saved with the id %s. %s\n" % (ident.encode(), extra)
    if command == "list":
        between = "  " if FAULT == "list without tabs" else "\t"
        kind = {"API key": "login"} if FAULT == "an API key is shown as a login" else {}
        empty = "" if FAULT == "list leaves an empty username empty" else "-"
        rows = (between.join((record[0], kind.get(record[5], record[5]), record[1], record[2] or empty, record[4] or "-")) for record in store.records())
        return "".join(row + "\n" for row in list(rows)[:20 if FAULT == "list ends early" else None]).encode()
    if command == "get":
        try:
            records = store.records()
        except ValueError:
            if FAULT == "wrong value from a damaged page":
                return b"something else"
            raise
        found = [record for record in records if record[0] == values[0]]
        found = found or [record for record in records if record[1] == values[0]]
        if len(found) > 1 and FAULT != "equal names mixed up":
            raise Refused("more than one login: " + " ".join(record[0] for record in found), 12)
        if not found:
            raise Refused("there is no such login", 3)
        return found[0][3]
    return b""


def receive(connection):
    return b"".join(iter(lambda: connection.recv(65536), b""))


def serve():
    os.umask(0o077)
    lock = os.open(DEMO, os.O_RDONLY)
    try:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except OSError:
        if FAULT == "second kexatd removes the socket":
            os.unlink(SOCKET)
        if FAULT != "second kexatd takes over":
            return 0 if FAULT == "second kexatd ends with 0" else 3
    os.makedirs(DEMO + "/run", exist_ok=True)
    if os.path.exists(SOCKET):
        os.unlink(SOCKET)
    server = socket.socket(socket.AF_UNIX)
    server.bind(SOCKET)
    server.listen(64)
    store = open_store()
    while True:
        connection = server.accept()[0]
        with connection:
            # A command that only looks whether `kexatd` answers sends nothing.
            request = [None]
            try:
                request = marshal.loads(receive(connection))
                if request[0] == "stop":
                    if FAULT == "save not written" and store:
                        store.save()
                    os.unlink(SOCKET)
                    fcntl.flock(lock, fcntl.LOCK_UN)
                    connection.sendall(marshal.dumps((0, b"")))
                    return 0
                if request[0] == "setup":
                    create()
                    store = open_store()
                reply = (0, answer(store, *request))
            except Refused as refusal:
                reply = (refusal.code, str(refusal).encode())
            except (OSError, ValueError, EOFError):
                reply = (18, CLOSED.encode())
            try:
                connection.sendall(marshal.dumps(reply))
            except OSError:
                pass
            if FAULT == "kexatd ends on a vault it cannot open" and store is None and request[0] == "hello":
                return 1


def closed_to_others(folder, rights, access_list):
    """The folder has the rights 0700 and no access list, for which an attribute stands here. The refusal names a way out."""
    if os.path.isdir(folder):
        if os.listxattr(folder) and FAULT != "access list ignored":
            raise Refused("the folder has an access list: " + access_list)
        if os.stat(folder).st_mode & 0o777 != 0o700 and FAULT != "folder rights ignored":
            raise Refused("others can use the folder" + ("" if FAULT == "no way out named" else ": " + rights))


def connect():
    closed_to_others(DEMO, "/bin/chmod -h 0700 ~/kexat-demo", "/bin/chmod -h -N ~/kexat-demo")
    connection = _socket.socket(_socket.AF_UNIX)
    try:
        connection.connect(SOCKET)
    except OSError:
        connection.close()
        return None
    return connection


def wake():
    for attempt in range(1000):
        connection = connect()
        if connection:
            connection.close()
            return
        if not attempt:
            if FAULT != "run/ unchecked":
                closed_to_others(DEMO + "/run", *["mv ~/kexat-demo/run ~/kexat-demo/run.old"] * 2)
            program = os.path.dirname(os.path.abspath(sys.argv[0])) + "/kexatd"
            null = [(os.POSIX_SPAWN_OPEN, 0, os.devnull, os.O_RDWR, 0)]
            null += [(os.POSIX_SPAWN_DUP2, 0, 1), (os.POSIX_SPAWN_DUP2, 0, 2)]
            session = FAULT != "kexatd keeps the terminal"
            os.posix_spawn(program, [program], os.environ, file_actions=null, setsid=session)
        time.sleep(0.01)
    raise Refused("kexatd did not start", 20)


def call(*request):
    connection = connect()
    if not connection:
        raise Refused("kexatd does not run", 20)
    try:
        connection.sendall(marshal.dumps(request))
        connection.shutdown(_socket.SHUT_WR)
        code, out = marshal.loads(receive(connection))
    except (OSError, ValueError, EOFError):
        raise Refused("kexatd did not answer", 20) from None
    connection.close()
    if code:
        raise Refused(out.decode(), code)
    os.write(1, out)


def control(text):
    return any(letter < " " or "\x7f" <= letter <= "\x9f" for letter in text)


def breaks_a_line(text):
    marks = (0x061C, 0x200E, 0x200F, *range(0x2028, 0x202F), *range(0x2066, 0x206A))
    return any(ord(letter) in marks and not (letter == "\u202e" and FAULT == "a turned name is saved") for letter in text)


def checked(argument, least):
    data = os.fsencode(argument)
    text = data.decode(errors="replace")
    if not least <= len(data) <= 256 or control(text) or breaks_a_line(text) or text.encode() != data:
        raise Refused("this name cannot be saved", 2)
    return text


def typed():
    import termios

    before = termios.tcgetattr(0)
    keys = termios.tcgetattr(0)
    keys[3] &= ~(termios.ICANON | termios.ISIG | (0 if FAULT == "echo left on" else termios.ECHO))
    keys[6][termios.VMIN], keys[6][termios.VTIME] = 1, 0
    line = bytearray()
    stopped = False
    try:
        termios.tcsetattr(0, termios.TCSAFLUSH, keys)
        os.write(2, b"Password: ")
        while True:
            key = os.read(0, 1)
            if key in (b"", b"\r", b"\n") or (key == b"\x04" and FAULT != "Ctrl-D ignored"):
                break
            if key == b"\x03":
                stopped = True
                raise KeyboardInterrupt
            if key == b"\x7f":
                # One character, which in UTF-8 is its first byte and those that continue it.
                while line and line.pop() & 0xC0 == 0x80 and FAULT != "Backspace removes a byte":
                    pass
            elif key == b"\x15" and FAULT != "Ctrl-U ignored":
                del line[:]
            elif key != b"\x1a" or FAULT != "Ctrl-Z dropped":
                line += key
    finally:
        if FAULT == "terminal stays in key mode":
            before[3] &= ~termios.ICANON
        if FAULT != "echo stays off" and not (stopped and FAULT == "terminal not restored after Ctrl-C"):
            termios.tcsetattr(0, termios.TCSADRAIN, before)
    return bytes(line)


def password():
    terminal = os.isatty(0)
    value = typed() if terminal else sys.stdin.buffer.read(2000)
    value = value[:-1] if value.endswith(b"\n") and FAULT != "line feed kept" else value
    if FAULT == "long password cut" or (FAULT == "long typed password cut" and terminal):
        value = value[:255]
    limit = 1024
    if FAULT == ("typed password" if terminal else "piped password") + " over the limit cut":
        value = value[:limit]
    if FAULT == "limit one byte short":
        limit -= 1
    if terminal and len(value) > limit and FAULT == "typed refusal without a text":
        raise SystemExit(2)
    if not value or len(value) > limit or control(value.decode()):
        raise Refused("this password cannot be saved", 2)
    if FAULT == "password in the arguments of a child":
        import subprocess

        subprocess.run([sys.executable, "-IS", "-c", "import time; time.sleep(0.5)", value])
    return value


def generated():
    import random, string

    source = random.Random(1) if FAULT == "generated passwords are the same" else random.SystemRandom()
    count = 19 if FAULT == "generated password too short" else 20
    return "".join(source.choice(string.ascii_letters + string.digits) for _ in range(count)).encode()


def reusable():
    """Whether `setup` may use what is there: a folder that holds no vault."""
    if FAULT == "half setup stays":
        return False
    if FAULT == "setup overwrites" or (FAULT == "setup follows a link" and os.path.islink(DEMO)):
        return True
    if os.path.islink(DEMO) or not os.path.isdir(DEMO) or FAULT == "setup refuses a folder that is there":
        return False
    if FAULT == "setup replaces a vault without CURRENT" and not os.path.exists(DATA + "/CURRENT"):
        return True
    if FAULT == "setup replaces an empty data folder" and os.path.isdir(DATA) and not os.listdir(DATA):
        return True
    if FAULT == "setup replaces a file named data" and os.path.isfile(DATA):
        return True
    if os.path.lexists(DATA) or (FAULT == "left data.new stops setup" and os.path.lexists(DATA + ".new")):
        return False
    others = set(os.listdir(DEMO)) - {"data.new", "run"}
    if FAULT == "setup removes a file of another":
        for name in others:
            os.unlink(DEMO + "/" + name)
    return not (others and FAULT == "setup refuses a folder with a file of another")


def command(name=None, *arguments):
    if name == "setup" and not arguments:
        import fcntl

        # Held until this `setup` ends, however it ends. `kexatd` does not inherit it.
        home = os.open(os.environ["HOME"], os.O_RDONLY)
        if FAULT != "two setups at once succeed":
            try:
                fcntl.flock(home, fcntl.LOCK_EX | fcntl.LOCK_NB)
            except OSError:
                raise Refused("another setup is running", 17) from None
        if os.path.lexists(DEMO) and not reusable():
            if FAULT == "setup touches the vault it refuses":
                os.chmod(DATA + "/g1/vault.db", 0o400)
            raise Refused("~/kexat-demo exists already")
        os.umask(0o077)
        os.makedirs(DEMO, exist_ok=True)
        # A slow `setup` in the other folders of a case, so that a second one meets it.
        slow = FAULT in ("half setup stays", "slow setup", "two setups at once succeed", "1 instead of 17")
        if slow and os.path.basename(os.environ["HOME"]).startswith("o"):
            time.sleep(1)
        wake()
        call("setup")
    elif name in ("start", "list", "get", "add") and FAULT != "no vault reads as not running" and not os.path.isdir(DATA):
        raise Refused("there is no vault in ~/kexat-demo", 18)
    elif name == "start" and not arguments:
        if FAULT == "start never starts kexatd" and not connect():
            raise Refused("kexatd did not start", 20)
        wake()
        call("hello")
    elif name == "stop" and not arguments:
        if FAULT == "stop fails with no folder" and not os.path.isdir(DEMO):
            raise Refused("there is no vault")
        if os.path.exists(SOCKET):
            try:
                call("stop")
            except Refused:
                if FAULT == "stop fails after a kill":
                    raise
    elif name == "list" and not arguments:
        call("list")
    elif name == "get" and len(arguments) == 1:
        call("get", arguments[0])
    elif name == "add" and arguments:
        if arguments[0].startswith("-"):
            return 1 if FAULT == "hyphen ends with 1" else usage()
        words = list(arguments[1:])
        flags = [word for word in ("--api-key", "--generate") if word in words]
        for word in flags:
            words.remove(word)
        options = dict(zip(words[::2], words[1::2]))
        if len(words) % 2 or not options.keys() <= {"--username", "--website"}:
            return usage()
        if "--api-key" in flags and len(arguments) > 2 and FAULT != "an API key takes a username":
            return usage()
        website = options.get("--website", "")
        if FAULT != "any website is saved" and any(not (letter.isalnum() or letter in "-.") for letter in website):
            raise Refused("this is no host name", 13)
        login = checked(arguments[0], 1), checked(options.get("--username", ""), 0)
        call("add", *login, "" if FAULT == "website dropped" else website, "API key" if "--api-key" in flags else "login", generated() if "--generate" in flags else password())
    else:
        return usage()
    return 0


def usage():
    print("usage: kexat setup|start|stop|add|list|get", file=sys.stderr)
    return 2


def main():
    if os.path.basename(sys.argv[0]) == "kexatd":
        return serve()
    try:
        return command(*sys.argv[1:])
    except Refused as refusal:
        print(refusal, file=sys.stderr)
        return 1 if FAULT == "1 instead of {}".format(refusal.code) else refusal.code
    except (OSError, ValueError, EOFError, KeyboardInterrupt):
        print("the command did not work", file=sys.stderr)
    return 1


sys.exit(main())
'''

APPEND = "import sys; open(sys.argv[1], 'a').write(sys.argv[2] + '\\n')"
# An attribute stands for the access list of macOS.
MARK = "import os, sys; os.setxattr(sys.argv[1], 'user.list', b'')"
UNMARK = "import os, sys; os.removexattr(sys.argv[1], 'user.list')"
PRINT = "import sys; sys.stdout.write(open(sys.argv[1]).read())"

# The counts of the slow cases, made small. The first set is for the run of all cases.
SHORT = {
    "COMMAND_SECONDS": 20,
    "PROMPT_SECONDS": 10,
    "LOG_SECONDS": 0,
    "SETTLE_SECONDS": 0.3,
    # The first moments, which include both ways.
    "SETUP_KILLS": trial.SETUP_KILLS[:5],
    "KILLS_AFTER_SAVE": 2,
    "KILLS_DURING_SAVES": 2,
    "LONG_LIST": 30,
    "DAMAGED_PAGES": 3,
}
# A planted fault can make a command or a prompt wait to the end of its time.
FAULTY = dict(SHORT, COMMAND_SECONDS=4, PROMPT_SECONDS=3, KILLS_DURING_SAVES=1, MIN_OUTPUTS=2)

SETUP = trial.setup_makes_an_empty_vault
SAVED = (SETUP, trial.logins_are_saved_and_shown)

# Each fault, the cases to run up to the one that has to fail, and words of its reason.
FAULTS = [
    ("password in a file", (*SAVED, trial.a_stop_and_a_start_keep_everything), "readable in debug"),
    ("password in a temporary file", (*SAVED, trial.nothing_is_left_outside_the_folder), "readable in debug"),
    ("password in an output", (*SAVED, trial.no_password_in_other_output), "printed a password"),
    ("password in the arguments of a child", (SETUP, trial.no_password_in_the_process_list), "process list"),
    ("password in the log", (*SAVED, trial.nothing_is_in_the_system_log), "lines of the system log"),
    ("save not written", (SETUP, trial.a_kill_right_after_a_save_loses_nothing), "saved logins are gone"),
    ("no id", (SETUP, trial.a_kill_during_many_saves_loses_no_confirmed_one), "did not print an id"),
    ("wrong mode", (SETUP, trial.only_the_owner_can_read_the_folder), "has the mode 644"),
    ("key unchecked", (*SAVED, trial.a_damaged_key_file_is_refused), "ended with 0, not 18"),
    ("damaged vault set up anew", (*SAVED, trial.a_vault_with_a_missing_or_cut_file_is_refused), "ended with 0, not 18"),
    ("damaged vault renamed", (*SAVED, trial.a_damaged_key_file_is_refused), "the refused vault was changed"),
    ("damaged vault moved away", (*SAVED, trial.a_damaged_key_file_is_refused), "ended with 0, not 1"),
    ("setup overwrites", (*SAVED, trial.setup_never_touches_a_vault), "`setup` while the vault runs"),
    ("echo left on", (SETUP, trial.a_password_is_typed_unseen), "shows what is typed"),
    ("echo stays off", (SETUP, trial.a_password_is_typed_unseen), "not as before after `add`"),
    ("terminal stays in key mode", (SETUP, trial.a_password_is_typed_unseen), "not as before after `add`"),
    ("Ctrl-U ignored", (SETUP, trial.a_typed_password_can_be_corrected), "ended with 2 for a corrected"),
    ("Backspace removes a byte", (SETUP, trial.a_typed_password_can_be_corrected), "`get` gave another password"),
    ("Ctrl-Z dropped", (SETUP, trial.a_typed_password_can_be_refused_or_stopped), "ended with 0 after Ctrl-Z"),
    ("Ctrl-D ignored", (SETUP, trial.a_typed_password_can_be_refused_or_stopped), "did not end"),
    (
        "terminal not restored after Ctrl-C",
        (SETUP, trial.a_typed_password_can_be_refused_or_stopped),
        "not as before after Ctrl-C",
    ),
    ("long password cut", (SETUP, trial.logins_are_saved_and_shown), "another password"),
    ("long typed password cut", (SETUP, trial.a_password_is_typed_unseen), "another password"),
    ("second kexatd takes over", (SETUP, trial.a_second_start_changes_nothing), "did not end"),
    ("second kexatd ends with 0", (SETUP, trial.a_second_start_changes_nothing), "ended with 0, not with an error"),
    ("second kexatd removes the socket", (SETUP, trial.a_second_start_changes_nothing), "`list` ended with 20"),
    ("kexatd keeps the terminal", (SETUP, trial.kexatd_outlives_its_terminal), "0 `kexatd` run"),
    ("equal names mixed up", (SETUP, trial.equal_names_are_not_mixed_up), "ended with 0, not 12"),
    ("list without tabs", SAVED, "not an id and four fields"),
    ("an API key is shown as a login", (SETUP, trial.an_api_key_is_saved_and_shown), "another kind, name, username"),
    ("an API key takes a username", (SETUP, trial.an_api_key_is_saved_and_shown), "ended with 0, not 2"),
    ("website dropped", (SETUP, trial.a_website_is_saved_and_shown), "another kind, name, username or website"),
    ("any website is saved", (SETUP, trial.a_website_is_saved_and_shown), "ended with 2, not 13"),
    ("generated password too short", (SETUP, trial.a_generated_password_is_saved), "20 letters and digits"),
    ("generated passwords are the same", (SETUP, trial.a_generated_password_is_saved), "one password twice"),
    ("access list ignored", (SETUP, trial.a_folder_that_others_can_use_is_refused), "with an access list on the folder"),
    ("folder rights ignored", (SETUP, trial.a_folder_that_others_can_use_is_refused), "with other rights on the folder"),
    ("run/ unchecked", (SETUP, trial.a_folder_that_others_can_use_is_refused), "with other rights on run/ ended with 0"),
    ("no way out named", (SETUP, trial.a_folder_that_others_can_use_is_refused), "does not name"),
    ("list leaves an empty username empty", SAVED, "another kind, name, username or website"),
    ("a turned name is saved", (SETUP, trial.wrong_input_is_refused), "U+202E in the name ended with 0"),
    ("hyphen ends with 1", (SETUP, trial.wrong_input_is_refused), "starts with a hyphen"),
    ("stop fails with no folder", (trial.stop_succeeds_with_no_vault_folder,), "`stop` ended with 1"),
    ("stop fails after a kill", (SETUP, trial.a_kill_right_after_a_save_loses_nothing), "`stop` ended with 20"),
    ("half setup stays", (SETUP, trial.a_setup_that_was_killed_can_be_run_again), "after a killed one ended with 1"),
    ("no vault reads as not running", (SETUP, trial.without_a_vault_every_command_says_so), "ended with 20, not 18"),
    (
        "setup refuses a folder that is there",
        (SETUP, trial.without_a_vault_every_command_says_so),
        "`setup` ended with 1",
    ),
    ("setup replaces a file named data", (SETUP, trial.setup_never_touches_another_folder), "data ended with 0"),
    (
        "setup removes a file of another from data.new",
        (SETUP, trial.setup_never_removes_a_file_of_another),
        "ended with 0, not 18",
    ),
    ("start never starts kexatd", (SETUP, trial.a_second_start_changes_nothing), "`start` ended with 20"),
    ("data.new stays", (SETUP,), "left data.new behind"),
    ("left data.new stops setup", (SETUP, trial.setup_clears_what_a_killed_one_left), "`setup` ended with 1"),
    ("setup writes through a link", (SETUP, trial.setup_never_writes_through_a_link), "wrote through a link"),
    ("setup removes a link", (SETUP, trial.setup_never_writes_through_a_link), "ended with 0, not 18"),
    ("a refused setup makes data", (SETUP, trial.setup_never_writes_through_a_link), "a refused `setup` made `data`"),
    ("1 instead of 17", (SETUP, trial.setups_at_the_same_time_make_one_vault), "ended with 1, not 17"),
    ("two setups at once succeed", (SETUP, trial.setups_at_the_same_time_make_one_vault), "succeeded"),
    (
        "setup replaces a vault without CURRENT",
        (*SAVED, trial.a_vault_with_a_missing_or_cut_file_is_refused),
        "`setup` with no CURRENT ended with 0",
    ),
    (
        "setup replaces an empty data folder",
        (*SAVED, trial.a_vault_with_a_missing_or_cut_file_is_refused),
        "`setup` with an empty data folder ended with 0",
    ),
    ("setup removes a file of another", (SETUP, trial.setup_never_touches_another_folder), "changed a file"),
    (
        "setup refuses a folder with a file of another",
        (SETUP, trial.setup_never_touches_another_folder),
        "`setup` ended with 1",
    ),
    ("setup follows a link", (SETUP, trial.setup_never_touches_another_folder), "over another link"),
    ("setup touches the vault it refuses", (SETUP, trial.setup_never_touches_a_vault), "the running vault"),
    ("kexatd ends on a vault it cannot open", (*SAVED, trial.a_damaged_key_file_is_refused), "ended with 20, not 18"),
    ("limit one byte short", (*SAVED,), "`add` ended with 2"),
    ("piped password over the limit cut", (SETUP, trial.wrong_input_is_refused), "1,025 bytes ended with 0"),
    ("typed password over the limit cut", (SETUP, trial.a_typed_password_can_be_refused_or_stopped), "after 1,025"),
    ("typed refusal without a text", (SETUP, trial.a_typed_password_can_be_refused_or_stopped), "showed no text"),
    ("1 instead of 2", (SETUP, trial.wrong_input_is_refused), "ended with 1, not 2"),
    ("1 instead of 3", (SETUP, trial.equal_names_are_not_mixed_up), "unknown id ended with 1, not 3"),
    ("1 instead of 18", (*SAVED, trial.a_damaged_key_file_is_refused), "ended with 1, not 18"),
    ("1 instead of 18", (*SAVED, trial.a_damaged_page_never_gives_a_wrong_password), "damaged page ended with 1"),
    ("1 instead of 12", (SETUP, trial.equal_names_are_not_mixed_up), "two logins ended with 1, not 12"),
    ("1 instead of 20", (*SAVED, trial.a_stop_and_a_start_keep_everything), "ended with 1, not 20"),
    ("first page unchecked", (*SAVED, trial.a_damaged_database_is_refused), "of vault.db changed ended with 0"),
    ("list ends early", (SETUP, trial.a_long_list_is_complete), "saved logins are gone"),
    ("line feed kept", (SETUP, trial.one_line_feed_ends_a_password), "`add` ended with 2"),
    ("wrong value from a damaged page", (*SAVED, trial.a_damaged_page_never_gives_a_wrong_password), "wrong password"),
]


@unittest.skipUnless(sys.platform == "linux", "the stand-ins are programs for Linux")
class TrialVaultTest(unittest.TestCase):
    """Run the cases of the trial on stand-ins in a folder of their own."""

    def run_cases(self, fault, cases, counts):
        """Runs the cases on stand-ins with the fault. Returns the failed names and the printed lines."""
        # A short path: the address of a socket has a small limit.
        with tempfile.TemporaryDirectory(prefix="t", dir="/tmp") as name:
            root = pathlib.Path(name)
            for folder in ("bin", "home", "scrap", "crash"):
                (root / folder).mkdir()
            log = root / "log"
            log.touch()
            start = "#!{} -IS\nFAULT, LOG, SCRAP = {!r}, {!r}, {!r}\n"
            start = start.format(sys.executable, fault, str(log), str(root / "scrap"))
            for program in ("kexat", "kexatd"):
                (root / "bin" / program).write_text(start + STAND_IN, encoding="utf-8")
                (root / "bin" / program).chmod(0o755)
            find = trial.Vault.processes

            def processes(vault):
                """Only the processes of this folder: the machine can run others of the same name."""
                found = []
                for process in find(vault):
                    with contextlib.suppress(OSError):
                        if os.fsencode(root) in pathlib.Path("/proc", str(process), "cmdline").read_bytes():
                            found.append(process)
                return found

            changes = dict(
                counts,
                WRITE_LOG=[sys.executable, "-IS", "-c", APPEND, str(log)],
                SHOW_LOG=[sys.executable, "-IS", "-c", PRINT, str(log)],
                SET_ACCESS_LIST=[sys.executable, "-IS", "-c", MARK],
                REMOVE_ACCESS_LIST=[sys.executable, "-IS", "-c", UNMARK],
                CRASH_REPORTS=root / "crash",
                SHARED_TEMPORARY=root / "scrap",
            )
            output = io.StringIO()
            mask = os.umask(0)
            try:
                with mock.patch.multiple(trial, **changes), mock.patch.object(tempfile, "tempdir", str(root / "scrap")):
                    with mock.patch.multiple(trial.Vault, processes=processes, printed=[]):
                        vault = trial.Vault(root / "bin" / "kexat", root / "bin" / "kexatd", root / "home")
                        try:
                            with contextlib.redirect_stdout(output):
                                failed = trial.run_cases(vault, cases)
                        finally:
                            for process in vault.processes():
                                with contextlib.suppress(ProcessLookupError):
                                    os.kill(process, signal.SIGKILL)
            finally:
                os.umask(mask)
        return failed, output.getvalue()

    def test_every_case_passes_without_a_fault(self):
        failed, output = self.run_cases("", trial.CASES, SHORT)
        self.assertEqual(failed, [], output)

    def test_a_second_setup_beside_a_slow_one_passes(self):
        failed, output = self.run_cases("slow setup", (SETUP, trial.setups_at_the_same_time_make_one_vault), SHORT)
        self.assertEqual(failed, [], output)

    def test_a_failed_case_does_not_fail_the_next_ones(self):
        def leaves_a_vault_running(vault):
            # A login that the trial does not know, and a second vault.
            vault.ok("add", "unknown", password=b"made-up")
            vault.stop()
            trial.Vault(vault.kexat, vault.kexatd, tempfile.mkdtemp(prefix="o", dir=vault.home)).ok("setup")
            raise trial.Failed("made up")

        cases = (*SAVED, leaves_a_vault_running, trial.a_stop_and_a_start_keep_everything, trial.nothing_is_left_outside_the_folder)
        failed, output = self.run_cases("", cases, SHORT)
        self.assertEqual(failed, ["leaves_a_vault_running"], output)

    def test_every_planted_fault_fails_its_case(self):
        for fault, cases, reason in FAULTS:
            with self.subTest(fault):
                failed, output = self.run_cases(fault, cases, FAULTY)
                self.assertEqual(failed, [cases[-1].__name__], output)
                self.assertIn(reason, output.splitlines()[-1])


if __name__ == "__main__":
    unittest.main()
