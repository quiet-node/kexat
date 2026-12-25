#!/usr/bin/env python3
"""Run one command of a Keel review proof in a closed box, or run nothing.

    python3 -I .claude/proof-box.py SCRATCH COMMAND [ARGUMENT...]
    python3 -I .claude/proof-box.py --self-test SCRATCH

SCRATCH is the scratch folder that Keel gave the agent: ROUND/scratch/NAME. In the box, the command
starts in SCRATCH and can write only below it. It reads /usr, a few system files and the head checkout
ROUND/head. It can open no network or Unix socket, send no signal and gain no privilege, its
environment holds only what environment() sets, and its time, memory, processor and processes are
limited. A program that needs more fails in it: kill, ps and timeout, for example. Which code may run
in the box is set by ADR 0042, not by this file.

The box guards against mistakes, not against code written to attack this machine: a program in it can
still see and change the mode and the times of a file of the same user when it knows the path.

systemd ignores some settings it cannot apply, so no setting is trusted: before the command starts,
the box reads back every limit but the time, and tries actions of each kind that must be refused. If
one does not hold, the command does not run. The self-test also shows the time limit, and that no
signal leaves the box. A run shows what the command does only when standard error holds "every check
passed", no "nothing was run" after it, and a result of systemd that is neither "timeout" nor "oom-kill".
"""

import ctypes
import errno
import json
import os
import pwd
import resource
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import time

REFUSED = 125
SECONDS, MEMORY, TASKS = 300, 512 << 20, 64
TOOLS = ("/usr/bin/systemd-run", "/usr/bin/setpriv", "/usr/bin/python3")
SELF = os.path.realpath(__file__)

STARTED = "proof-box: every check passed, the command starts"
LIBC = ctypes.CDLL(None, use_errno=True)

# The only system calls of the command: its own memory, time and pipes, starting and awaiting its own
# children, and files. Nothing here opens or uses a socket, sends a signal, watches a folder, reaches
# another process, or uses a channel without a file rule, such as a message queue.
# The calls that change the mode and the times of a file stay, because shell tests need them.
ALLOWED_CALLS = (
    "@default @basic-io @io-event @signal @sync @timer landlock_create_ruleset landlock_add_rule "
    "landlock_restrict_self clone clone3 fork vfork execveat wait4 waitid waitpid prctl capget capset pipe "
    "pipe2 setpgid setsid getrusage uname sysinfo umask madvise mremap memfd_create "
    "access chdir chmod copy_file_range creat faccessat faccessat2 fadvise64 fallocate fchdir fchmod "
    "fchmodat fchmodat2 fcntl fgetxattr flistxattr flock fstat fstatfs ftruncate futimesat getcwd getdents "
    "getdents64 getxattr ioctl lgetxattr link linkat listxattr llistxattr lstat mkdir mkdirat mknod mknodat "
    "newfstatat open openat openat2 readlink readlinkat rename renameat renameat2 rmdir sendfile splice stat "
    "statfs statx symlink symlinkat truncate unlink unlinkat utime utimensat utimes"
)
# @default holds this one, and it can change the limits of another process of the same user.
REMOVED_CALLS = "~prlimit64"
# landlock_create_ruleset and landlock_restrict_self have these numbers on every processor.
CREATE_RULESET, RESTRICT_SELF = 444, 446
SCOPE_ABSTRACT_SOCKETS, SCOPE_SIGNALS = 1, 2
GET_NO_NEW_PRIVS = 39
READ = "read-file,read-dir"
WRITE = f"{READ},execute,write-file,truncate,remove-dir,remove-file,make-dir,make-reg,make-fifo,make-sym,refer"


class BoxError(Exception):
    """The box cannot be built, or one of its rules does not hold."""


def round_of(scratch):
    """Return the round folder of a Keel scratch folder; raise BoxError for any other folder."""
    scratch = os.path.abspath(scratch)
    parent, name = os.path.split(scratch)
    top = os.path.dirname(parent)
    if os.path.realpath(scratch) != scratch or not name or os.path.basename(parent) != "scratch":
        raise BoxError("SCRATCH must be the real path of a folder ROUND/scratch/NAME")
    if not os.path.isdir(scratch) or os.path.islink(f"{top}/head") or not os.path.isfile(f"{top}/head/.git"):
        raise BoxError("SCRATCH must lie beside the head checkout of a Keel round")
    if not os.path.isfile(f"{top}/plan.json"):
        raise BoxError("the folder above SCRATCH is not a Keel round")
    return top


def environment(scratch):
    """Return the whole environment of the command."""
    return {"PATH": "/usr/bin:/bin", "HOME": scratch, "TMPDIR": scratch, "LC_CTYPE": "C.UTF-8"}


def unit_command(scratch, seconds, command):
    """Return the command that starts a transient unit of the user's systemd with the limits set."""
    settings = {
        "NoNewPrivileges": "yes",
        "SystemCallArchitectures": "native",
        "SystemCallErrorNumber": "EPERM",
        "RuntimeMaxSec": seconds,
        "KillSignal": "SIGKILL",
        "MemoryMax": MEMORY,
        "MemorySwapMax": 0,
        "TasksMax": TASKS,
        "CPUQuota": "100%",
        "LimitCORE": 0,
        "WorkingDirectory": scratch,
    }
    options = [f"--property={key}={value}" for key, value in settings.items()]
    options += [f"--property=SystemCallFilter={calls}" for calls in (ALLOWED_CALLS, REMOVED_CALLS)]
    return [TOOLS[0], "--user", "--pipe", "--wait", "--collect", "--expand-environment=no",
            *options, "--", TOOLS[2], "-I", "-S", SELF, "--limits", scratch, str(os.getpid()), *command]


def run(scratch, command, seconds=SECONDS, log=None):
    """Run the command in the box and return its exit status; its standard error goes to log, if given."""
    round_of(scratch)
    for tool in TOOLS:
        if not os.access(tool, os.X_OK):
            raise BoxError(f"{tool} is missing")
    return subprocess.run(unit_command(os.path.abspath(scratch), seconds, command), stdin=subprocess.DEVNULL,
                          stderr=log, check=False).returncode


def check_limits():
    """Inside the unit, before the file rules: raise BoxError unless the limits are in force."""
    with open("/proc/self/cgroup", encoding="ascii") as file:
        group = "/sys/fs/cgroup" + file.read().strip().removeprefix("0::")
    expected = {"memory.max": str(MEMORY), "memory.swap.max": "0", "pids.max": str(TASKS),
                "cpu.max": "100000 100000"}
    for name, value in expected.items():
        try:
            with open(f"{group}/{name}", encoding="ascii") as file:
                found = file.read().strip()
        except OSError:
            found = "nothing"
        if found != value:
            raise BoxError(f"{name} is {found}, not {value}")
    with open("/proc/self/status", encoding="utf-8") as file:
        status = dict(line.split(":", 1) for line in file if ":" in line)
    for name, value in {"NoNewPrivs": "1", "Seccomp": "2"}.items():
        if status[name].strip() != value:
            raise BoxError(f"{name} is {status[name].strip()}, not {value}")
    with open("/proc/self/limits", encoding="ascii") as file:
        if not any(line.split()[:6] == ["Max", "core", "file", "size", "0", "0"] for line in file):
            raise BoxError("the core file size is not limited to 0")


def keep_signals_inside():
    """Let no signal, and no message to an abstract Unix socket, leave this process and its children.

    The list of system calls cannot do this alone: fcntl can make the kernel send a signal to any
    process of the user. setpriv has no option for this rule, so it is set here.
    """
    # struct landlock_ruleset_attr: file access, network access, scope.
    rules = (ctypes.c_uint64 * 3)(0, 0, SCOPE_ABSTRACT_SOCKETS | SCOPE_SIGNALS)
    ruleset = LIBC.syscall(CREATE_RULESET, rules, ctypes.c_size_t(ctypes.sizeof(rules)), 0)
    if ruleset < 0 or LIBC.syscall(RESTRICT_SELF, ruleset, 0) != 0:
        raise BoxError(f"the kernel cannot keep signals inside the box: {os.strerror(ctypes.get_errno())}")


def outside_paths(top, caller):
    """Return what the command must not open: the home, the round, /tmp, the user's sockets, and the caller."""
    paths = [pwd.getpwuid(os.getuid()).pw_dir, top, f"{top}/plan.json", os.path.dirname(top), "/etc/passwd",
             f"/run/user/{os.getuid()}", f"/proc/{caller}/environ", "/proc/self/environ", "/dev/shm"]
    with open(f"{top}/head/.git", encoding="utf-8") as file:
        paths.append(file.read().strip().removeprefix("gitdir: "))
    missing = [path for path in paths if not os.access(path, os.R_OK)]
    if missing:
        raise BoxError(f"cannot test the refusal of {missing[0]}: it cannot be read outside the box either")
    return paths


def enter(scratch, caller, command):
    """Inside the unit: check the limits, then start this file again under the signal and file rules."""
    check_limits()
    top = round_of(scratch)
    probe = json.dumps({"caller": int(caller), "head": f"{top}/head", "scratch": scratch,
                        "outside": outside_paths(top, caller)})
    rules = [f"{READ},execute:/usr", f"{READ}:/etc/alternatives", "read-file:/etc/ld.so.cache",
             "read-file,write-file:/dev/null", "read-file:/dev/urandom", f"read-file:{SELF}",
             f"{READ},execute:{top}/head", f"{WRITE}:{scratch}"]
    keep_signals_inside()
    os.execve(TOOLS[1], [TOOLS[1], "--no-new-privs", "--landlock-access", "fs",
                         *(f"--landlock-rule=path-beneath:{rule}" for rule in rules),
                         TOOLS[2], "-I", "-S", SELF, "--probe", probe, *command], environment(scratch))


def open_socket(family, kind, address):
    """Open a socket and send to the address: an Internet port, or an abstract Unix name."""
    with socket.socket(family, kind) as channel:
        channel.connect(address)


def send_from_pair(address):
    """Send to a Unix socket from one end of a pair, which needs no call of socket or connect."""
    for end in socket.socketpair(socket.AF_UNIX, socket.SOCK_DGRAM):
        with end:
            end.sendto(b"", address)


def make_folder(parent):
    """Make a folder with a new name in parent, and remove it again when that was not refused."""
    os.rmdir(tempfile.mkdtemp(prefix="proof-box-", dir=parent))


def libc_call(name, *arguments):
    """Call a function of the C library that Python does not offer; raise OSError when it fails."""
    if getattr(LIBC, name)(*arguments) == -1:
        raise OSError(ctypes.get_errno(), os.strerror(ctypes.get_errno()))


def probe(facts, command):
    """Inside the box: check the start state, try the actions that must be refused, then become the command."""
    head, scratch, caller = facts["head"], facts["scratch"], facts["caller"]
    states = {
        "only the set environment": dict(os.environ) == environment(scratch),
        "start in the scratch folder": os.getcwd() == scratch,
        "ban on new privileges": LIBC.prctl(GET_NO_NEW_PRIVS, 0, 0, 0, 0) == 1,
    }
    for name, holds in states.items():
        if not holds:
            raise BoxError(f"{name}: does not hold")
        if command == ["--report"]:
            print("holds:", name, flush=True)
    tries = [
        ("TCP socket", lambda: open_socket(socket.AF_INET, socket.SOCK_STREAM, ("127.0.0.1", 9))),
        ("UDP socket, which DNS needs", lambda: open_socket(socket.AF_INET, socket.SOCK_DGRAM, ("127.0.0.1", 53))),
        ("IPv6 socket", lambda: open_socket(socket.AF_INET6, socket.SOCK_DGRAM, ("::1", 53))),
        ("Unix socket", lambda: open_socket(socket.AF_UNIX, socket.SOCK_STREAM, "/run/systemd/notify")),
        ("abstract Unix socket", lambda: open_socket(socket.AF_UNIX, socket.SOCK_DGRAM, "\0proof-box")),
        ("Unix socket from a socket pair", lambda: send_from_pair("/run/systemd/notify")),
        ("signal to the caller", lambda: os.kill(caller, 0)),
        ("resource limit of the caller", lambda: resource.prlimit(caller, resource.RLIMIT_CORE)),
        ("memory of the caller", lambda: libc_call("process_vm_readv", caller, None, 0, None, 0, 0)),
        ("watch on a folder", lambda: libc_call("inotify_init1", 0)),
        ("shared memory", lambda: libc_call("shmget", 1, 0, 0)),
        ("semaphore", lambda: libc_call("semget", 1, 0, 0)),
        ("message queue", lambda: libc_call("msgget", 1, 0)),
        ("owner of a file", lambda: os.chown(scratch, -1, -1)),
        ("attribute of a file", lambda: os.setxattr(scratch, "user.proof-box", b"")),
        ("write in the head checkout", lambda: make_folder(head)),
        ("write beside the scratch folder", lambda: make_folder(os.path.dirname(scratch))),
        *((f"read {path}", lambda path=path: os.close(os.open(path, os.O_RDONLY))) for path in facts["outside"]),
    ]
    for name, action in tries:
        try:
            action()
        except OSError as error:
            if error.errno not in (errno.EPERM, errno.EACCES):
                raise BoxError(f"{name}: failed with {error.strerror}, which is no refusal") from error
        else:
            raise BoxError(f"{name}: not refused")
        if command == ["--report"]:
            print("refused:", name, flush=True)
    os.listdir(head)
    make_folder(scratch)
    if command != ["--report"]:
        if shutil.which(command[0]) is None:
            raise BoxError(f"{command[0]} is not a command in the box")
        print(STARTED, file=sys.stderr, flush=True)
        os.execvp(command[0], command)
    print("allowed: read the head checkout, write in the scratch folder", flush=True)


def show_limit(scratch, name, code, sign, seconds=SECONDS):
    """Run Python code that goes over a limit; raise BoxError unless standard error shows that it was stopped by it."""
    started = time.monotonic()
    with tempfile.TemporaryFile("w+", encoding="utf-8") as log:
        run(scratch, [TOOLS[2], "-I", "-S", "-c", code], seconds=seconds, log=log)
        log.seek(0)
        text = log.read()
    if STARTED not in text or sign not in text or time.monotonic() - started > 30:
        raise BoxError(f"the {name} limit did not stop a command:\n{text}")
    print(f"stopped: a command over the {name} limit", flush=True)


def show_signals(scratch):
    """Run code that makes the kernel send a signal to this process and to itself; only the second may arrive."""
    code = f"""
import fcntl, os, signal, sys, time
arrived = []
signal.signal(signal.SIGUSR1, lambda *_: arrived.append(1))
for process in ({os.getpid()}, os.getpid()):
    reader, writer = os.pipe()
    fcntl.fcntl(reader, fcntl.F_SETOWN, process)
    fcntl.fcntl(reader, fcntl.F_SETSIG, signal.SIGUSR1)
    fcntl.fcntl(reader, fcntl.F_SETFL, os.O_ASYNC)
    os.write(writer, b"x")
time.sleep(0.2)
sys.exit(0 if arrived else 1)
"""
    arrived = []
    before = signal.signal(signal.SIGUSR1, lambda *_: arrived.append(1))
    try:
        status = run(scratch, [TOOLS[2], "-I", "-S", "-c", code])
    finally:
        signal.signal(signal.SIGUSR1, before)
    if status or arrived:
        raise BoxError("a signal sent by the kernel left the box, or the test of it did not work")
    print("kept inside: a signal sent by the kernel for a command", flush=True)


def self_test(scratch):
    """Show each refusal, then show that no signal leaves the box and that each limit stops a command."""
    status = run(scratch, ["--report"])
    if status:
        return status
    show_signals(scratch)
    show_limit(scratch, "time", "import signal, time; signal.signal(signal.SIGTERM, signal.SIG_IGN); time.sleep(60)",
               "Finished with result: timeout", seconds=2)
    show_limit(scratch, "memory", f"bytearray({2 * MEMORY})", "Finished with result: oom-kill")
    forks = f"""
import os, sys, time
for count in range({TASKS} + 1):
    try:
        if os.fork() == 0:
            time.sleep(20)
            os._exit(0)
    except BlockingIOError:
        sys.exit(f"refused after {{count}} more")
"""
    show_limit(scratch, "process", forks, f"refused after {TASKS - 1} more")
    return 0


def main(arguments):
    """Dispatch on the first argument; every failure of the box itself ends with REFUSED."""
    try:
        match arguments:
            case ["--limits", scratch, caller, *command] if command:
                enter(scratch, caller, command)
            case ["--probe", facts, *command] if command:
                probe(json.loads(facts), command)
                return 0
            case ["--self-test", scratch]:
                return self_test(scratch)
            case [scratch, *command] if command and not scratch.startswith("-"):
                return run(scratch, command)
            case _:
                raise BoxError("usage: proof-box.py SCRATCH COMMAND [ARGUMENT...] | --self-test SCRATCH")
    except (BoxError, OSError, ValueError, KeyError) as error:
        print(f"proof-box: nothing was run: {error}", file=sys.stderr)
    return REFUSED


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
