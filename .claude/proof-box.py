#!/usr/bin/env python3
"""Run one command of a Keel review proof in a closed box, or run nothing.

    python3 -I .claude/proof-box.py SCRATCH COMMAND [ARGUMENT...]
    python3 -I .claude/proof-box.py --self-test SCRATCH

SCRATCH is the scratch folder that Keel gave the agent: ROUND/scratch/NAME. In the box, the command
starts in SCRATCH and can write only below it. It reads /usr, a few system files and the head checkout
ROUND/head. It can open no network or Unix socket, send no signal and gain no privilege, its
environment is empty, and its time, memory, processor and processes are limited. Which code may run
in the box is set by ADR 0042, not by this file.

The box guards against mistakes, not against code written to attack this machine: a program in it can
still change the mode and the times of a file of the same user when it knows the path.

systemd ignores some settings it cannot apply, so no setting is trusted: before the command starts,
the box reads all limits but the time back and tries each refused action. If one does not hold, the command does
not run. A run shows what the command does only when standard error holds "every check passed" and
the result that systemd prints after it is neither "timeout" nor "oom-kill".
"""

import errno
import json
import os
import pwd
import resource
import shutil
import socket
import subprocess
import sys
import time

REFUSED = 125
SECONDS, MEMORY, TASKS = 300, 512 << 20, 64
TOOLS = ("/usr/bin/systemd-run", "/usr/bin/setpriv", "/usr/bin/python3")
SELF = os.path.realpath(__file__)

# An allowlist of system calls, then the ones taken out of it again: sockets, signals, the channels
# that no file rule covers (the key ring, System V and POSIX message queues and memory), and calls
# that change or read another process, or change the owner or the attributes of a file by its path.
# chmod and utimensat stay, because shell tests set the mode and the times of their own files.
ALLOWED_CALLS = "@system-service @sandbox"
REMOVED_CALLS = (
    "~socket connect bind @keyring io_uring_setup io_uring_enter io_uring_register kill tkill tgkill "
    "rt_sigqueueinfo rt_tgsigqueueinfo pidfd_send_signal shmget shmat shmctl semget semop semctl "
    "msgget msgsnd msgrcv msgctl mq_open mq_unlink @resources prlimit64 process_vm_readv "
    "process_vm_writev process_madvise kcmp @chown setxattr lsetxattr fsetxattr removexattr "
    "lremovexattr fremovexattr setxattrat removexattrat file_setattr"
)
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


def unit_command(scratch, seconds, command):
    """Return the command that starts a transient unit of the user's systemd with the limits set."""
    settings = {
        "NoNewPrivileges": "yes",
        "SystemCallArchitectures": "native",
        "SystemCallErrorNumber": "EPERM",
        "RuntimeMaxSec": seconds,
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


def run(scratch, command, seconds=SECONDS):
    """Run the command in the box and return its exit status."""
    round_of(scratch)
    for tool in TOOLS:
        if not os.access(tool, os.X_OK):
            raise BoxError(f"{tool} is missing")
    return subprocess.run(unit_command(os.path.abspath(scratch), seconds, command), stdin=subprocess.DEVNULL,
                          check=False).returncode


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
    if status["NoNewPrivs"].strip() != "1" or status["Seccomp"].strip() != "2":
        raise BoxError("the system call filter or the ban on new privileges is not in force")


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
    """Inside the unit: check the limits, then start this file again under the file rules."""
    check_limits()
    top = round_of(scratch)
    probe = json.dumps({"caller": int(caller), "head": f"{top}/head", "scratch": scratch,
                        "outside": outside_paths(top, caller)})
    rules = [f"{READ},execute:/usr", f"{READ}:/etc/alternatives", "read-file:/etc/ld.so.cache",
             "read-file,write-file:/dev/null", "read-file:/dev/urandom", f"read-file:{SELF}",
             f"{READ},execute:{top}/head", f"{WRITE}:{scratch}"]
    environment = {"PATH": "/usr/bin:/bin", "HOME": scratch, "TMPDIR": scratch}
    os.execve(TOOLS[1], [TOOLS[1], "--no-new-privs", "--landlock-access", "fs",
                         *(f"--landlock-rule=path-beneath:{rule}" for rule in rules),
                         TOOLS[2], "-I", "-S", SELF, "--probe", probe, *command], environment)


def open_socket(family, kind, address):
    """Open a socket and send to the address: an Internet port, or an abstract Unix name."""
    with socket.socket(family, kind) as channel:
        channel.connect(address)


def make_folder(path):
    """Make a folder, and remove it again when that was not refused."""
    os.mkdir(path)
    os.rmdir(path)


def probe(facts, command):
    """Inside the box: try each action that must be refused, then become the command."""
    head, scratch = facts["head"], facts["scratch"]
    tries = [
        ("TCP socket", lambda: open_socket(socket.AF_INET, socket.SOCK_STREAM, ("127.0.0.1", 9))),
        ("UDP socket, which DNS needs", lambda: open_socket(socket.AF_INET, socket.SOCK_DGRAM, ("127.0.0.1", 53))),
        ("IPv6 socket", lambda: open_socket(socket.AF_INET6, socket.SOCK_DGRAM, ("::1", 53))),
        ("Unix socket", lambda: open_socket(socket.AF_UNIX, socket.SOCK_STREAM, "/run/systemd/notify")),
        ("abstract Unix socket", lambda: open_socket(socket.AF_UNIX, socket.SOCK_DGRAM, "\0proof-box")),
        ("signal to the caller", lambda: os.kill(facts["caller"], 0)),
        ("resource limit of the caller", lambda: resource.prlimit(facts["caller"], resource.RLIMIT_CORE)),
        ("write in the head checkout", lambda: make_folder(f"{head}/proof-box-probe")),
        ("write beside the scratch folder", lambda: make_folder(f"{scratch}-proof-box-probe")),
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
    make_folder(f"{scratch}/proof-box-probe")
    if command != ["--report"]:
        if shutil.which(command[0]) is None:
            raise BoxError(f"{command[0]} is not a command in the box")
        print("proof-box: every check passed, the command starts", file=sys.stderr, flush=True)
        os.execvp(command[0], command)
    print("allowed: read the head checkout, write in the scratch folder", flush=True)


def self_test(scratch):
    """Show each refusal, then show that each limit stops a command that goes over it."""
    python = [TOOLS[2], "-I", "-S", "-c"]
    status = run(scratch, ["--report"])
    if status:
        return status
    forks = f"""
import os, sys, time
for count in range({TASKS} + 1):
    try:
        if os.fork() == 0:
            time.sleep(20)
            os._exit(0)
    except BlockingIOError:
        sys.exit(7)
"""
    started = time.monotonic()
    if run(scratch, ["sleep", "60"], seconds=2) == 0 or time.monotonic() - started > 30:
        raise BoxError("the time limit did not stop a command")
    print("stopped: a command over the time limit")
    if run(scratch, [*python, f"print(len(bytearray({2 * MEMORY})))"]) == 0:
        raise BoxError("the memory limit did not stop a command")
    print("stopped: a command over the memory limit")
    if run(scratch, [*python, forks]) != 7:
        raise BoxError("the process limit did not stop a command")
    print("stopped: a command over the process limit")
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
