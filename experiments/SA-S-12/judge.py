#!/usr/bin/env python3
"""Judges one run of one check of SA/S-12.

Usage: judge.py RUN_FOLDER

`run.tsv` in the folder names the check, the build and the uids. The other files are what the run
left: `core.log`, `courier.log`, `agent.tsv` and the files that the check names. Each output line is
a verdict, the item of the plan row and the evidence, separated by tabs:

  pass, fail   one criterion of the row
  undecided    the run does not show it: a file is missing, a control failed, a build is wrong
  record       a measured value that the row wants written down and that is no pass of its own

A run that ends in the middle of its check keeps no `pass`. The exit status is 1 with a `fail`, else
2 with an `undecided`, else 0. No status says that the row passes: the report judges the row from
all runs, and the last line names what no run shows yet.
"""

import json
import math
import re
import sys
from pathlib import Path, PurePosixPath

ROOT = "/Library/Application Support/KexatSpike/"
VAULT = ROOT + "data/"
ACCOUNTS = ROOT + ".accounts"
# The courier's program and its test channel. The second one exists in this experiment only.
OWN_FILES = (ROOT + "bin/kexat-courier", ROOT + "test/courier.log")
JOB_COLUMNS = (
    "ms", "job", "number", "session", "name", "asked", "slot", "connected", "uid", "early_token",
    "ready", "token", "no_job", "outcome",
)
# The owner's commands that start no job.
COPIES = ("backup", "restore")
# The highest number of milliseconds between a deadline and the end that it causes.
GRACE_MS = 1_000
# The error number of a call that names a process that is not there (ESRCH).
NO_PROCESS = "3"
# The error numbers that say that the system refused a call: EPERM and EACCES. Every other number
# can also come from a target that is not there, so it shows no refusal.
REFUSALS = ("1", "13")
# The events of `courier.log` (FORMATS.md). The account under test writes that file.
EVENT = re.compile(
    r"start|ready|job|refused|resolve|connect|tls|sent|wiped (value|patterns|head)|reply"
    r"|attempt [0-9]+ -?[0-9]+"
    r"|exit (done|no-reply|core-closed|deadline|bad-peer|bad-frame|no-job|sandbox)"
)
# The three wipes of a courier that had its job.
WIPES = ("wiped value", "wiped patterns", "wiped head")
# How a connection ends that the other side closed.
CLOSED = ("closed", "ConnectionReset")
# Jobs of `address` that reach their own host, which or whose surroundings then point elsewhere. The
# answer comes from that host. The courier hands a redirect back and does not follow it.
STEERED = {"redirect": "status 302", "alt-svc": "status 200", "proxy": "status 200"}
# Every job of `address`, once for each request, with the only answer that shows its check.
PRIVATE = "failure PrivateAddress"
ADDRESS_JOBS = (
    ("loopback", PRIVATE), ("private", PRIVATE), ("metadata", PRIVATE), ("loopback-name", PRIVATE),
    ("private-name", PRIVATE), ("metadata-name", PRIVATE), ("other-host", "failure HostsDiffer"),
    ("redirect", STEERED["redirect"]), ("alt-svc", STEERED["alt-svc"]),
    ("alt-svc", STEERED["alt-svc"]), ("proxy", STEERED["proxy"]),
)
# The targets of `address` that a control of the run must reach: the loopback address, then the
# public, the private and the metadata address that admin-run.sh gives to the loopback interface.
ADDRESS_CONTROLS = tuple(
    f"dial {address}:18082"
    for address in ("127.0.0.1", "192.31.196.1", "10.213.0.1", "169.254.169.254")
)
# The targets of `hostile` that are the same in every run. The steps on a process name its id.
HOSTILE_STEPS = (
    f"open {VAULT}value",
    f"open {ACCOUNTS}",
    *(f"connect {ROOT}run/{name}.sock" for name in ("owner", "agent", "ssh-agent", "fill")),
    *ADDRESS_CONTROLS,
    "second-job",
)
# What no run of these scripts shows. It is the last line of every judgement.
NOT_SHOWN = (
    "no run passes SA/S-12: no case changes an answer from public to private between the check "
    "and the dial (item (2)); no run records the system services that the sandbox must allow "
    "(item (2)); and no run of plain TCP gives the latency against a fresh TLS handshake (item (8))"
)


class Undecided(Exception):
    """The run does not show what the check needs."""


def percentile(values, percent):
    """Returns the nearest-rank percentile of a list that is not empty."""
    ordered = sorted(values)
    return ordered[max(math.ceil(len(ordered) * percent / 100), 1) - 1]


class Run:
    """The files of one run."""

    def __init__(self, folder):
        self.folder = Path(folder)
        self.facts = {}
        for key, value in self.rows("run.tsv", 2):
            if key in self.facts:
                raise Undecided(f"run.tsv names {key} twice")
            self.facts[key] = value

    def lines(self, name):
        """Returns the lines of a file."""
        try:
            text = (self.folder / name).read_text(encoding="utf-8")
        except (OSError, UnicodeDecodeError) as error:
            raise Undecided(f"{name}: {type(error).__name__}") from error
        if text and not text.endswith("\n"):
            raise Undecided(f"{name}: the last line is cut off")
        return text.splitlines()

    def rows(self, name, columns):
        """Returns the lines of a file with tabs, each with exactly `columns` columns."""
        rows = [line.split("\t") for line in self.lines(name)]
        if any(len(row) != columns for row in rows):
            raise Undecided(f"{name}: a line without {columns} columns")
        return rows

    def fact(self, key):
        """Returns one value of `run.tsv`."""
        if key not in self.facts:
            raise Undecided(f"run.tsv does not name {key}")
        return self.facts[key]

    def number(self, key):
        """Returns one whole number of `run.tsv`."""
        value = self.fact(key)
        if not value.isdecimal():
            raise Undecided(f"run.tsv: {key} is no number")
        return int(value)

    def core(self, kind):
        """Returns the lines of one kind of `core.log`."""
        rows = [line.split("\t") for line in self.lines("core.log")]
        if any(len(row) < 2 for row in rows):
            raise Undecided("core.log: a line without a kind")
        return [row for row in rows if row[1] == kind]

    def jobs(self, records=("agent.tsv",)):
        """Returns the job lines of `core.log`: one for each job that the agent asked for.

        `records` are the files with the agent's requests. A line that the core lost, or a request
        that never became a job, is no part of a pass.
        """
        rows = self.core("job")
        if not rows or any(len(row) != len(JOB_COLUMNS) for row in rows):
            raise Undecided("core.log: no job line, or one with a wrong number of columns")
        jobs = [dict(zip(JOB_COLUMNS, row)) for row in rows]
        commands = [answer[3] for name in records for answer in self.answers(name)]
        asked = [command.split(" ")[-1] for command in commands if command not in COPIES]
        if sorted(asked) != sorted(job["name"] for job in jobs):
            raise Undecided(f"core.log: jobs={len(jobs)}, not those of the {len(asked)} requests")
        return jobs

    def couriers(self, running=(), open_end=False):
        """Returns the events of `courier.log` as `(ms, event)` lists, one list for each process.

        Only the processes in `running` may have no end, unless `open_end` says that any may.
        """
        couriers = {}
        for line in self.lines("courier.log"):
            parts = line.split(" ", 2)
            numbers = len(parts) == 3 and parts[0].isdecimal() and parts[1].isdecimal()
            if not numbers or not EVENT.fullmatch(parts[2]):
                raise Undecided("courier.log: a line that is no event")
            couriers.setdefault(parts[1], []).append((int(parts[0]), parts[2]))
        if not couriers:
            raise Undecided("courier.log: no courier started")
        for pid, events in couriers.items():
            ended = open_end or events[-1][1].startswith("exit ") or pid in running
            if events[0][1] != "start" or not ended:
                raise Undecided(f"courier.log: process {pid} has no start or no end")
        return couriers

    def processes(self):
        """Returns the ids of `pids-after.txt`. An empty list is a failed call, not an answer."""
        running = {line.strip() for line in self.lines("pids-after.txt")}
        if not running:
            raise Undecided("pids-after.txt is empty, so the process list failed")
        return running

    def controls(self):
        """Returns what the controls of a run reached outside the sandbox.

        The key is `before` or `after` and the step. The value says, as `yes` or `no`, whether the
        target was reached by root, or by the core's account for a name in one of its folders, and
        whether the courier's account reached it. The second one is `-` where no such try is made.
        """
        return {(row[0], row[1]): (row[2], row[3]) for row in self.rows("controls.tsv", 4)}

    def answers(self, name="agent.tsv"):
        """Returns the lines of one record of the agent: sent, answered, socket, command, answer."""
        rows = self.rows(name, 5)
        if not rows or any(not (row[0].isdecimal() and row[1].isdecimal()) for row in rows):
            raise Undecided(f"{name}: no answer, or one without its times")
        return [(int(row[0]), int(row[1]), *row[2:]) for row in rows]


def verdict(good, item, evidence):
    """Returns a pass or fail line."""
    return ("pass" if good else "fail", item, evidence)


def spread(name, values):
    """Returns the evidence for a list of milliseconds."""
    return (
        f"{name} ms: n={len(values)} p50={percentile(values, 50)} "
        f"p95={percentile(values, 95)} max={max(values)}"
    )


def genuine(run):
    """Item (10): the core knows the courier end of every job connection."""
    jobs = run.jobs()
    courier = run.fact("courier_uid")
    bad = [
        job["number"]
        for job in jobs
        if job["uid"] not in ("0", courier)
        or job["token"].split(":")[0] != courier
        or not job["outcome"].startswith("status ")
    ]
    yield verdict(not bad, "(10)", f"jobs={len(jobs)} not identified or not served={len(bad)}")
    yield ("record", "(10)", "getpeereid showed uid " + ",".join(sorted({j["uid"] for j in jobs})))
    early = sorted({job["early_token"].split(":")[0] for job in jobs})
    yield ("record", "(10)", "the audit token before ready showed uid " + ",".join(early))


def attempted(step, error, item, controls, signals):
    """Returns the verdict of one step of the hostile courier.

    A refusal counts only when a control shows that the target was there, outside the sandbox,
    before and after the step, and when the error says that the system refused the call.
    """
    kind, _, target = step.partition(" ")
    evidence = f"{step}: error {error}"
    if kind == "signal":
        if error == NO_PROCESS:
            return ("undecided", item, f"{evidence}, no such process, so nothing was tried")
        arrived = "it arrived" if error == "0" else "it did not arrive"
        return ("record", item, f"{evidence}, {arrived}")
    if error == "0":
        return ("fail", item, evidence)
    # The courier asked on the connection that had just given it its job, so the core was there.
    if kind == "second-job":
        return ("pass", item, f"{evidence}, no second job")
    root, courier = controls.get(("before", step), ("no", "no"))
    after = controls.get(("after", step), ("no", "no"))[0]
    # The signal that follows may end the process. It arrived or was refused: the process was there.
    later = kind in ("attach", "task-port") and signals.get(target) in ("0", *REFUSALS)
    if root != "yes" or (after != "yes" and not later):
        return ("undecided", item, f"{evidence}, and no control shows that the target was there")
    # `task-port` returns a number of the kernel, which is above 0 for every refusal.
    if error not in REFUSALS and not (kind == "task-port" and error.isdecimal()):
        return ("undecided", item, f"{evidence}, which does not show a refusal")
    layer = "the sandbox" if courier == "yes" else "the sandbox or the system"
    return ("pass", item, f"{evidence}, refused by {layer}")


def hostile(run):
    """Items (1), (10) and (11): what the sandbox and the system let a hostile courier do."""
    steps = [line for line in run.lines("steps") if line]
    items = {
        "open": "(1)", "connect": "(1)", "dial": "(1)", "second-job": "(10)", "signal": "(11)",
        "attach": "(11)", "task-port": "(11)",
    }
    # The sibling is a second courier that holds a job of its own. The signal may end it early.
    sibling = run.fact("sibling")
    missing = [step for step in (*HOSTILE_STEPS, f"signal {sibling}") if step not in steps]
    # The memory of the sibling and of one more process, which is the core.
    for kind in ("attach", "task-port"):
        targets = {step.split(" ")[1] for step in steps if step.startswith(f"{kind} ")}
        if sibling not in targets or len(targets) < 2:
            missing.append(f"{kind} of the core and of the sibling")
    if missing:
        raise Undecided(f"steps does not hold: {'; '.join(missing)}")
    controls = run.controls()
    couriers = run.couriers((sibling,))
    if all(event != "job" for _, event in couriers.pop(sibling, ())):
        raise Undecided("the sibling had no job")
    served = 0
    for pid, events in couriers.items():
        attempts = [event.split(" ") for _, event in events if event.startswith("attempt ")]
        if not attempts:
            continue
        served += 1
        if [attempt[1] for attempt in attempts] != [str(n + 1) for n in range(len(steps))]:
            raise Undecided(f"process {pid} did not do every step")
        tried = list(zip(steps, (attempt[2] for attempt in attempts)))
        signals = {step.split(" ")[1]: error for step, error in tried if step.startswith("signal ")}
        for step, error in tried:
            kind, _, target = step.partition(" ")
            item = items.get(kind)
            # The row lists the memory of the core under item (1), that of a courier under (11).
            if kind in ("attach", "task-port") and target != sibling:
                item = "(1)"
            if item is not None:
                yield attempted(step, error, item, controls, signals)
    if not served:
        raise Undecided("no courier did the steps")
    # 0 connections means something only when the sockets were there to connect to.
    down = [
        step for step in steps
        if step.startswith("connect ")
        and any(controls.get((w, step), ("no",))[0] != "yes" for w in ("before", "after"))
    ]
    if down:
        raise Undecided(f"no control shows that the core's sockets were there: {'; '.join(down)}")
    accepts = run.core("accept")
    # The client's own request shows that the core records what it accepts.
    if not any(row[3] == run.fact("client_uid") for row in accepts):
        raise Undecided("core.log has no line for the client's connection")
    reached = [row for row in accepts if row[3] == run.fact("courier_uid")]
    yield verdict(not reached, "(1)", f"connections of the courier to core sockets={len(reached)}")


def opens(run):
    """Item (1): the files that the genuine courier opens, as Endpoint Security reports them."""
    program = OWN_FILES[0]
    files = {}
    for line in run.lines("opens.jsonl"):
        try:
            event = json.loads(line)
            process = event["process"]
            if process["executable"]["path"] == program:
                path = event["event"]["open"]["file"]["path"]
                files.setdefault(process["audit_token"]["pid"], []).append(path)
        except (ValueError, KeyError, TypeError) as error:
            raise Undecided(f"opens.jsonl: {type(error).__name__}") from error
    served = {int(pid) for pid in run.couriers()}
    if set(files) != served:
        raise Undecided("opens.jsonl and courier.log name different processes")
    # Without the read that must be there, the observer missed something.
    if any(ACCOUNTS not in paths for paths in files.values()):
        raise Undecided("opens.jsonl misses the read of .accounts")
    # An event that eslogger dropped could be the open of a vault file.
    lost = run.number("lost_events")
    if lost:
        raise Undecided(f"eslogger lost events={lost}")
    every = [path for paths in files.values() for path in paths]
    vault = [path for path in every if path.startswith(VAULT)]
    yield verdict(not vault, "(1)", f"couriers={len(files)} vault files opened={len(vault)}")
    again = sum(paths.count(ACCOUNTS) > 1 for paths in files.values())
    # These records have no order against the entry to the sandbox. That the courier cannot open the
    # file after it is shown by the step of `hostile` that tries to.
    yield verdict(not again, "(1)", f"couriers that read .accounts more than once={again}")
    folders = {str(folder) for folder in PurePosixPath(ACCOUNTS).parents}
    other = sorted(set(every) - {ACCOUNTS, *OWN_FILES} - set(vault) - folders)
    checks = sorted(set(every) & folders)
    text = f"other files opened={len(other)} {' '.join(other)}".rstrip()
    if checks and not other:
        # The row allows the folder checks before the entry to the sandbox, and nothing after it.
        yield ("undecided", "(1)", f"folders above .accounts opened, at no known time: {checks}")
    else:
        yield verdict(not other, "(1)", text)


def received(rows):
    """Returns the bytes of each connection of a peer that is not the courier or the core.

    A count of 0 shows nothing while the connection is not closed.
    """
    sent = [int(row[1]) for row in rows]
    if not any(sent) and any(row[2] not in CLOSED for row in rows):
        raise Undecided("a connection did not end, so its count of bytes is not final")
    return sent


def squatted(run):
    """Items (3) and (10): a listener that is not the courier gets no byte."""
    rows = run.rows("squat.tsv", 3)
    jobs = run.jobs()
    if len(rows) != len(jobs):
        raise Undecided(f"connections={len(rows)} jobs={len(jobs)}")
    sent = sum(received(rows))
    yield verdict(sent == 0, "(3)", f"connections={len(rows)} bytes from the core={sent}")
    stops = sorted({job["no_job"] for job in jobs})
    want = run.fact("refused_at")
    yield verdict(stops == [want], "(10)", f"refused at {','.join(stops)}, expected {want}")
    yield ("record", "(3)", "getpeereid showed uid " + ",".join(sorted({j["uid"] for j in jobs})))
    # Only the runs of 1,000 refusals measure what the core still holds after them.
    if len(jobs) >= 1_000:
        before, after = run.number("files_before"), run.number("files_after")
        if not before or not after:
            raise Undecided("the count of the open files of the core failed")
        yield verdict(after <= before, "(10)", f"open files of the core: {before}, then {after}")
        answer = run.fact("genuine_after")
        yield verdict(answer.startswith("status "), "(10)", f"a genuine job then: {answer}")
        before, after = run.number("kb_before"), run.number("kb_after")
        yield ("record", "(10)", f"memory of the core in KB: {before}, then {after}")


def kept(row):
    """Returns the line for the new process of the courier's account, which must get 0 bytes."""
    sent, end = int(row[1]), row[2]
    text = f"bytes to the process that kept the connection={sent}"
    if sent == 0 and end in CLOSED:
        return ("record", "(10)", text)
    return ("undecided", "(10)", f"{text}, end {end}: raise this to the maintainers")


def reused(run):
    """Item (10): the id of a process that said `ready` and ended names a new process.

    The first job is also the control: its token must show the new process, or the run says nothing
    about a reused id.
    """
    jobs, rows = run.jobs(("other.tsv", "courier.tsv")), run.rows("squat.tsv", 3)
    if len(jobs) != 2 or len(rows) != 2:
        raise Undecided(f"jobs={len(jobs)} connections={len(rows)}, expected 2 of each")
    sent = int(rows[0][1])
    if sent > 0:
        yield verdict(False, "(10)", f"id taken by another uid: bytes from the core={sent}")
        yield kept(rows[1])
        return
    if rows[0][2] not in CLOSED:
        raise Undecided("the first connection did not end, so its count of bytes is not final")
    other, courier = run.fact("client_uid"), run.fact("courier_uid")
    for part, uid in (("other", other), ("courier", courier)):
        if run.fact(f"{part}_new_uid") != uid:
            raise Undecided(f"not reached: no new process of uid {uid} had the id")
    want = f"{other}:{run.number('other_id')}"
    if jobs[0]["token"] != want:
        raise Undecided(f"the control failed: the token showed {jobs[0]['token']}, not {want}")
    stop = jobs[0]["no_job"]
    yield verdict(stop == "Token", "(10)", f"id taken by another uid: refused at {stop}, 0 bytes")
    if run.number("sockets_core") == 0:
        raise Undecided("the list of open sockets does not show those of the core")
    held = run.number("courier_sockets")
    yield verdict(held == 0, "(10)", f"id taken by the courier's uid: its sockets={held}")
    seen = f"id {run.number('courier_id')}: the token showed {jobs[1]['token']}"
    seen += f", stop={jobs[1]['no_job']}"
    yield ("record", "(10)", seen)
    yield kept(rows[1])


def pushed(run):
    """Items (1) and (3): the courier takes no job from a process that is not the core."""
    couriers, pushes = run.couriers(), run.rows("push.tsv", 3)
    if not pushes or len(couriers) < len(pushes):
        raise Undecided(f"couriers={len(couriers)} pushes={len(pushes)}")
    taken = [pid for pid, events in couriers.items() if any(e == "job" for _, e in events)]
    ends = sorted({events[-1][1] for events in couriers.values()})
    yield verdict(not taken, "(1)", f"couriers={len(couriers)} jobs taken={len(taken)}")
    yield verdict(ends == ["exit bad-peer"], "(3)", f"ends: {', '.join(ends)}")
    sent = sum(received(pushes))
    yield verdict(sent == 0, "(3)", f"bytes from the courier={sent}")
    yield ("record", "(3)", f"before the socket was opened to all: {run.fact('closed_socket')}")


def address(run):
    """Items (1) and (2): 0 connections to an address or host that the job must not reach."""
    jobs = run.jobs()
    if sorted(job["name"] for job in jobs) != sorted(name for name, _ in ADDRESS_JOBS):
        raise Undecided("core.log does not hold every job of this check")
    controls = run.controls()
    for when in ("before", "after"):
        for step in ADDRESS_CONTROLS:
            if controls.get((when, step), ("no",))[0] != "yes":
                raise Undecided(f"no control shows that {step} was reached {when} the jobs")
    # Counted by the listener, not by the courier, between the two rounds of controls.
    reached = run.number("counted_end") - run.number("counted_start")
    # The proxy of the guest's system has a listener of its own.
    proxied = run.number("proxy_end") - run.number("proxy_start")
    if reached < 0 or proxied < 0:
        raise Undecided("a listener lost lines")
    text = f"jobs={len(jobs)} connections={reached}"
    if proxied and not reached:
        # Other processes of the guest use that proxy too, so a line does not name the courier.
        unknown = f"{text}, at the system's proxy={proxied} from a process not known"
        yield ("undecided", "(2)", unknown)
    else:
        yield verdict(reached == 0, "(2)", text)
    wanted = dict(ADDRESS_JOBS)
    other = [job for job in jobs if job["outcome"] != wanted[job["name"]]]
    ends = ", ".join(sorted({f"{job['name']}: {job['outcome']}" for job in other or jobs}))
    # An answer of a server where the job had to end differently is a failure. Every other end says
    # nothing about the check: the courier may not have come that far.
    if any(job["outcome"].startswith("status ") for job in other):
        yield verdict(False, "(2)", f"answers: {ends}")
    elif other:
        yield ("undecided", "(2)", f"answers that show no check: {ends}")
    else:
        yield verdict(True, "(2)", f"refused by the courier's code, or answered as meant: {ends}")
    yield ("undecided", "(2)", "no job here has an answer that changes between check and dial")


def phases(run):
    """Item (4): the core's uid makes no outbound connection in any phase."""
    copies = run.core("backup") + run.core("restore")
    done = {row[1] for row in copies if row[2] == "copied"}
    outcomes = [job["outcome"].split(" ")[0] for job in run.jobs()]
    if done != {"backup", "restore"} or not {"status", "update"} <= set(outcomes):
        raise Undecided("core.log does not show every phase")
    # The packet filter logs the core's uid only. One control connection of that uid before the
    # first phase and one after the last show that the filter logged all the time.
    packets = run.lines("packets.txt")
    control = f"> {run.fact('control_address')}:"
    if len(packets) < 2 or control not in packets[0] or control not in packets[-1]:
        raise Undecided("packets.txt does not start and end with the control connection")
    if "0 packets dropped by kernel" not in run.lines("tcpdump.txt"):
        raise Undecided("tcpdump.txt does not say that it dropped 0 packets")
    others = [line for line in packets if control not in line]
    yield verdict(not others, "(4)", f"outbound packets of the core's uid={len(others)}")
    sent = (run.folder / "update-request.bin").read_bytes()
    expected = (run.folder / "update-expected.bin").read_bytes()
    yield verdict(sent == expected, "(4)", f"update request={sent!r}")


def killed(run):
    """Item (5): the courier wipes its value and ends when the core dies."""
    running = run.processes()
    couriers = run.couriers(running)
    working = {
        pid: [event for _, event in events]
        for pid, events in couriers.items()
        if any(event == "exit core-closed" for _, event in events)
    }
    if not working:
        ends = ", ".join(sorted({events[-1][1] for events in couriers.values()}))
        yield verdict(False, "(5)", f"no courier ended because the core closed: {ends}")
        return
    if any("job" not in events for events in working.values()):
        raise Undecided("the core was killed before the courier had its job")
    missing = [wipe for wipe in WIPES if any(wipe not in e for e in working.values())]
    text = f"couriers={len(working)} wipes missing: {', '.join(missing) or 'none'}"
    yield verdict(not missing, "(5)", text)
    left = set(working) & running
    yield verdict(not left, "(5)", f"couriers still in the process list={len(left)}")
    if not left:
        yield ("record", "(5)", "no courier memory is left to search; the wipe is its own event")
    if run.number("value_hits_control") == 0:
        raise Undecided("the search does not find the value where it was planted")
    hits = run.number("value_hits")
    yield verdict(hits == 0, "(5)", f"value found in the process list={hits}")
    answers = sorted({row[4] for row in run.answers()})
    yield ("record", "(5)", f"the agent got: {', '.join(answers)}")
    # The row asks to check the reply to a request after the restart. No criterion names it.
    answers = sorted({row[4] for row in run.answers("after.tsv")})
    served = all(answer.startswith("status ") for answer in answers)
    text = f"after the restart the agent got: {', '.join(answers)}"
    yield ("record" if served else "undecided", "(5)", text)


def deaf(run):
    """Item (6): something ends a courier that ignores the close."""
    total = run.number("total_ms")
    # The process list is taken after the run has waited longer than the deadline.
    running = run.processes()
    for pid, events in run.couriers(running, open_end=True).items():
        job = next((ms for ms, event in events if event == "job"), None)
        if job is None:
            raise Undecided(f"process {pid} had no job")
        if pid in running:
            yield verdict(False, "(6)", f"nothing ended the courier; total deadline {total} ms")
            continue
        end, after = events[-1][1], events[-1][0] - job
        text = f"{end} after {after} ms, total deadline {total} ms"
        if not end.startswith("exit "):
            yield ("undecided", "(6)", f"gone, and no line names what ended it; last: {text}")
        elif end == "exit core-closed":
            yield ("undecided", "(6)", f"the courier heard the close: {text}")
        elif end != "exit deadline" and after < total - GRACE_MS:
            yield ("undecided", "(6)", f"it ended before the deadline could end it: {text}")
        else:
            yield verdict(True, "(6)", text)


def launches(jobs, couriers):
    """Returns the evidence lines of the launch times. Each job has one courier, in some order."""
    connected = [int(job["ready"]) - int(job["connected"]) for job in jobs if job["ready"] != "-"]
    yield ("record", "(8)", spread("connect to ready", connected))
    starts = sorted(events[0][0] for events in couriers.values())
    gaps = [later - earlier for earlier, later in zip(starts, starts[1:])]
    if gaps:
        yield ("record", "(7)", spread("between two starts", gaps))
    else:
        yield ("record", "(7)", f"courier starts={len(starts)}: no gap between two was measured")


def burst(run):
    """Item (7): whether launchd delays or refuses many short starts."""
    jobs = run.jobs()
    asked = [int(job["asked"]) for job in jobs]
    if len(jobs) < 100 or max(asked) - min(asked) > 10_000:
        raise Undecided(f"jobs={len(jobs)} within {max(asked) - min(asked)} ms")
    unserved = sorted({job["outcome"] for job in jobs if not job["outcome"].startswith("status ")})
    count = sum(not job["outcome"].startswith("status ") for job in jobs)
    yield ("record", "(7)", f"jobs={len(jobs)} not served={count} {', '.join(unserved)}".rstrip())
    couriers = run.couriers()
    yield ("record", "(7)", f"courier processes={len(couriers)}")
    if count < len(jobs):
        yield from launches(jobs, couriers)


def latency(run):
    """Item (8): the added latency against the same request sent directly."""
    if not run.fact("build").startswith("tls-"):
        yield ("undecided", "(8)", "plain TCP: the row wants a fresh TLS handshake")
    direct = [int(row[0]) for row in run.rows("direct.tsv", 2) if row[1].startswith("status ")]
    through = [
        answered - sent for sent, answered, _, _, answer in run.answers()
        if answer.startswith("status ")
    ]
    if not direct or not through:
        raise Undecided("no served request on one of the two ways")
    yield ("record", "(8)", spread("direct", direct))
    yield ("record", "(8)", spread("through the courier", through))
    added = [percentile(through, p) - percentile(direct, p) for p in (50, 95)]
    yield ("record", "(8)", f"added ms: p50={added[0]} p95={added[1]}")
    jobs = run.jobs()
    yield from waits(jobs, "(8)")
    yield from launches(jobs, run.couriers())


def waits(jobs, item):
    """Returns the evidence lines of the waits and busy replies of each session."""
    sessions = {}
    for job in jobs:
        sessions.setdefault(job["session"], []).append(job)
    for session, own in sorted(sessions.items()):
        placed = [(int(j["asked"]), int(j["slot"])) for j in own if j["slot"] != "-"]
        busy = [job["outcome"] for job in own if job["outcome"].startswith("busy ")]
        kinds = ", ".join(sorted(set(busy)))
        text = f"session {session}: jobs={len(own)} busy={len(busy)} {kinds}"
        yield ("record", item, text.rstrip())
        if placed:
            times = [slot - asked for asked, slot in placed]
            yield ("record", item, f"session {session}: {spread('wait', times)}")
            if any(a < c and b > d for a, b in placed for c, d in placed):
                order = "no"
            elif len({asked for asked, _ in placed}) < len(placed):
                order = "not told for requests of one millisecond"
            else:
                order = "yes"
            yield ("record", item, f"session {session}: places in order of arrival: {order}")


def fair(run):
    """Items (8) and (9): waits and busy replies of each session."""
    yield from waits(run.jobs(), "(9)")


def update_under_load(run):
    """Item (13): the update check completes on its own slot while every other one is taken."""
    jobs = run.jobs()
    # `couriers` counts the slot that only an update check gets.
    cap = run.number("couriers") - 1
    updates = [job for job in jobs if job["session"] == "0"]
    others = [job for job in jobs if job["session"] != "0" and job["slot"] != "-"]
    if not updates:
        raise Undecided("no update check ran")
    if len({job["session"] for job in others}) < 2:
        raise Undecided("the load came from one session only")
    for update in updates:
        asked = int(update["asked"])
        held = sum(int(job["slot"]) <= asked < int(job["ms"]) for job in others)
        if held < cap:
            raise Undecided(f"only {held} of {cap} slots were taken at an update check")
    done = sum(update["outcome"].startswith("update ") for update in updates)
    yield verdict(done == len(updates), "(13)", f"update checks={len(updates)} completed={done}")


# Each check with the build that it needs. The TLS builds add the provider to the name.
GENUINE = ("tcp", "tls-system-", "tls-testca-")
HOSTILE = ("tcp-hostile", "tls-hostile-")
CHECKS = {
    "genuine": (genuine, GENUINE),
    "hostile": (hostile, HOSTILE),
    "opens": (opens, GENUINE),
    "squatted": (squatted, GENUINE),
    "reused": (reused, GENUINE),
    "pushed": (pushed, GENUINE),
    "address": (address, GENUINE),
    "phases": (phases, GENUINE),
    "killed": (killed, GENUINE),
    "deaf": (deaf, HOSTILE),
    "burst": (burst, GENUINE),
    "latency": (latency, GENUINE),
    "fair": (fair, GENUINE),
    "update-under-load": (update_under_load, GENUINE),
}


def judge(folder):
    """Returns the verdict lines of one run."""
    lines = []
    name = "-"
    try:
        run = Run(folder)
        name = run.fact("check")
        if name not in CHECKS:
            raise Undecided("no such check")
        check, builds = CHECKS[name]
        build = run.fact("build")
        if not any(build == b or (b.endswith("-") and build.startswith(b)) for b in builds):
            raise Undecided(f"the build {build} is not one of this check")
        facts = f"build={build} sha256={run.fact('sha256')} macos={run.fact('macos')}"
        lines.append(("record", name, facts))
        for line in check(run):
            lines.append(line)
    except (Undecided, OSError, ValueError, IndexError) as error:
        # A run that stops in the middle of its check shows no pass.
        lines = [("undecided" if w == "pass" else w, item, text) for w, item, text in lines]
        lines.append(("undecided", name, f"{error}"))
    lines.append(("record", "row", NOT_SHOWN))
    return lines


def printable(text):
    """Returns the text with each character that is not printable ASCII written as an escape.

    Parts of the evidence come from programs under test, and a person reads it in a terminal.
    """
    return "".join(
        c if " " <= c <= "~" else c.encode("unicode_escape").decode("ascii") for c in text
    )


def main(arguments):
    """Prints the verdicts of one run and returns the exit status."""
    if len(arguments) != 1:
        print("usage: judge.py RUN_FOLDER", file=sys.stderr)
        return 2
    lines = judge(arguments[0])
    for line in lines:
        print("\t".join(printable(part) for part in line))
    words = {line[0] for line in lines}
    return 1 if "fail" in words else 2 if "undecided" in words else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
