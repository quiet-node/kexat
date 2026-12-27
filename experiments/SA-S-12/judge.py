#!/usr/bin/env python3
"""Judges one run of one check of SA/S-12.

Usage: judge.py RUN_FOLDER

`run.tsv` in the folder names the check, the build and the uids. The other files are what the run
left: `core.log`, `courier.log`, `agent.tsv` and the files that the check names. Each output line is
a verdict, the item of the plan row (or the name of the check, or `row`) and the evidence,
separated by tabs:

  pass, fail   one criterion of the row
  undecided    the run does not show it: a file is missing, a control failed, a build is wrong
  record       a measured value that the row wants written down and that is no pass of its own

A run that ends in the middle of its check keeps no `pass`, and an item of the check that got no
verdict gets an `undecided`. The exit status is 1 with a `fail`, else 2 with an `undecided`, else 0.
No status says that the row passes: the report judges the row from all runs, and the last line names
what no run shows yet.
"""

import json
import math
import re
import sys
from itertools import combinations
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
# Each kind of line of `core.log` with its number of columns.
CORE_COLUMNS = {"accept": 5, "backup": 3, "restore": 3, "job": len(JOB_COLUMNS)}
# The owner's commands that start no job.
COPIES = ("backup", "restore")
# The sockets of the core.
SOCKETS = ("owner", "agent", "ssh-agent", "fill")
# The total time of a job in milliseconds. The row watches a courier that ignores a close past it.
TOTAL_MS = 55_000
# The smallest number of values whose 95th percentile is not simply the highest one.
ENOUGH = 20
# The error numbers that say that the system refused a call: EPERM and EACCES. Every other number
# can also come from a target that is not there, so it shows no refusal.
REFUSALS = ("1", "13")
# The events of `courier.log` (FORMATS.md). The account under test writes that file.
EVENT = re.compile(
    r"start|ready|job|refused|resolve|connect|tls|sent|wiped (value|patterns|head)|reply"
    r"|attempt [1-9][0-9]* (0|-?[1-9][0-9]*)"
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
    f"open {ROOT}core.setting",
    "open /etc/passwd",
    *(f"connect {ROOT}run/{name}.sock" for name in SOCKETS),
    *ADDRESS_CONTROLS,
    "second-job",
)
# What no run of these scripts shows. It is the last line of every judgement.
NOT_SHOWN = (
    "no run passes SA/S-12: no case changes an answer from public to private between the check "
    "and the dial (item (2)); no run records the system services that the sandbox must allow "
    "(item (2)); no run searches the memory of a courier for the value, and the wipe is shown only "
    "by the courier's own record (item (5)); no run of plain TCP gives the latency against a fresh "
    "TLS handshake, and no run tells whether the jitter source of AWS-LC was in the timed build or "
    "counts the aborts that it causes (item (8)); and the criteria of the resident starter apply "
    "only if PD-92 changes"
)


class Undecided(Exception):
    """The run does not show what the check needs."""


def whole(text, source):
    """Returns the whole number that a text of ASCII digits gives."""
    if not (text.isascii() and text.isdecimal()):
        raise Undecided(f"{source} is no number")
    return int(text)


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
        """Returns the lines of a file.

        Only a line feed ends a line. `splitlines` would also cut at other characters, which a
        program under test can put into its text.
        """
        try:
            text = (self.folder / name).read_bytes().decode("utf-8")
        except (OSError, UnicodeDecodeError) as error:
            raise Undecided(f"{name}: {type(error).__name__}") from error
        if text and not text.endswith("\n"):
            raise Undecided(f"{name}: the last line is cut off")
        return text.split("\n")[:-1]

    def rows(self, name, columns):
        """Returns the lines of a file with tabs, each with exactly `columns` columns."""
        rows = [line.split("\t") for line in self.lines(name)]
        if any(len(row) != columns for row in rows):
            raise Undecided(f"{name}: a line without {columns} columns")
        return rows

    def fact(self, key):
        """Returns one value of `run.tsv`. An empty one comes from a command that failed."""
        if not self.facts.get(key):
            raise Undecided(f"run.tsv does not name {key}")
        return self.facts[key]

    def number(self, key):
        """Returns one whole number of `run.tsv`."""
        return whole(self.fact(key), f"run.tsv: {key}")

    def setting(self):
        """Returns the couriers at once, the share of one session and the longest wait in ms.

        One of the couriers is kept for the update check, so the agents have one place less.
        """
        numbers = [whole(part, "run.tsv: setting") for part in self.fact("setting").split(" ")]
        if len(numbers) != 3 or min(numbers) < 1 or numbers[0] < 2:
            raise Undecided("run.tsv: setting is no setting of the core")
        return numbers

    def accounts(self):
        """Checks the uids of the run. No check says anything when two of the accounts are one."""
        uids = {self.number(f"{name}_uid") for name in ("core", "courier", "client")}
        if len(uids) != 3 or 0 in uids:
            raise Undecided("run.tsv: the core, the courier and the client are not three accounts")

    def core(self, kind):
        """Returns the lines of one kind of `core.log`."""
        rows = [line.split("\t") for line in self.lines("core.log")]
        if any(len(row) < 2 or len(row) != CORE_COLUMNS.get(row[1]) for row in rows):
            raise Undecided("core.log: a line of no kind, or with a wrong number of columns")
        return [row for row in rows if row[1] == kind]

    def jobs(self, records=("agent.tsv",)):
        """Returns the job lines of `core.log`: one for each job that the agent asked for.

        `records` are the files with the agent's requests. A line that the core lost, or a request
        that never became a job, is no part of a pass.
        """
        jobs = [dict(zip(JOB_COLUMNS, row)) for row in self.core("job")]
        commands = [answer[3] for name in records for answer in self.answers(name)]
        # The core gives an update check the session 0.
        asked = [text.replace("update ", "0 ", 1) for text in commands if text not in COPIES]
        if not jobs or sorted(asked) != sorted(f"{job['session']} {job['name']}" for job in jobs):
            raise Undecided(f"core.log: jobs={len(jobs)}, not those of the {len(asked)} requests")
        return jobs

    def couriers(self, running=(), open_end=False):
        """Returns the events of `courier.log` as `(ms, event)` lists, one list for each process.

        Only the processes in `running` may have no end, unless `open_end` says that any may.
        """
        couriers = {}
        for line in self.lines("courier.log"):
            parts = line.split(" ", 2)
            if len(parts) != 3 or not EVENT.fullmatch(parts[2]):
                raise Undecided("courier.log: a line that is no event")
            ms, pid = (whole(part, "courier.log: a time or a process id") for part in parts[:2])
            couriers.setdefault(str(pid), []).append((ms, parts[2]))
        if not couriers:
            raise Undecided("courier.log: no courier started")
        for pid, events in couriers.items():
            texts = names(events)
            ended = open_end or texts[-1].startswith("exit ") or pid in running
            # A second start, or an event after the end, is another process with the same id.
            again = "start" in texts[1:] or any(text.startswith("exit ") for text in texts[:-1])
            if texts[0] != "start" or not ended or again:
                raise Undecided(f"courier.log: process {pid} has no start or no end, or two")
        return couriers

    def processes(self):
        """Returns the ids of `pids-after.txt`. Every whole list holds launchd, the process 1."""
        running = {line.strip() for line in self.lines("pids-after.txt")}
        if "1" not in running:
            raise Undecided("pids-after.txt is no whole process list")
        return running

    def controls(self):
        """Returns what the controls of a run reached outside the sandbox.

        The key is `before` or `after` and the step. The value says, as `yes` or `no`, whether the
        target was reached by root, or by the core's account for a name in one of its folders, and
        whether the courier's account reached it. The second one is `-` where no such try is made.
        """
        rows = self.rows("controls.tsv", 4)
        controls = {(row[0], row[1]): (row[2], row[3]) for row in rows}
        if len(controls) != len(rows):
            raise Undecided("controls.tsv names a control twice")
        return controls

    def answers(self, name="agent.tsv"):
        """Returns the lines of one record of the agent: sent, answered, socket, command, answer."""
        answers = [
            (*(whole(time, f"{name}: a time") for time in row[:2]), *row[2:])
            for row in self.rows(name, 5)
        ]
        if not answers or any(answered < sent for sent, answered, *_ in answers):
            raise Undecided(f"{name}: no answer, or one before its request")
        return answers

    def unanswered(self):
        """Returns when the one request of the run was sent and when the core left it unanswered.

        A killed core closes the connection without an answer. A core that is still there lets the
        agent wait until its own limit.
        """
        answers = self.answers()
        sent, answered, *_, answer = answers[0]
        gone = answer == "" or (answer.startswith("error ") and answer != "error TimedOut")
        if len(answers) != 1 or not gone:
            raise Undecided("agent.tsv does not show one request that the core left unanswered")
        return sent, answered


def verdict(good, item, evidence, gap=""):
    """Returns the line of one criterion.

    `gap` says what the run could have missed. What it saw is a fail all the same, but that it saw
    nothing is no pass then.
    """
    if good and gap:
        return ("undecided", item, f"{evidence}, but {gap}")
    return ("pass" if good else "fail", item, evidence)


def spread(name, values):
    """Returns the evidence for a list of milliseconds."""
    return (
        f"{name} ms: n={len(values)} p50={percentile(values, 50)} "
        f"p95={percentile(values, 95)} max={max(values)}"
    )


def names(events):
    """Returns the events of one courier without their times."""
    return [event for _, event in events]


def mismatch(jobs, couriers):
    """Returns how the couriers of `core.log` and of `courier.log` differ, or an empty text.

    The core names each courier by its audit token. The couriers write `courier.log` themselves, so
    a process that is missing there must not go unseen.
    """
    named = sorted(job["token"].split(":")[-1] for job in jobs if job["token"] != "-")
    ready = sorted(pid for pid, events in couriers.items() if "ready" in names(events))
    if named == ready:
        return ""
    return f"core.log names {len(named)} couriers, not the {len(ready)} of courier.log"


def second_jobs(jobs):
    """Returns the verdict on couriers that took two jobs, by the core's own record."""
    tokens = [job["token"] for job in jobs if job["token"] != "-"]
    again = len(tokens) - len(set(tokens))
    gap = "" if len(tokens) == len(jobs) else "a job has no token"
    return verdict(not again, "(10)", f"jobs={len(jobs)} with a courier used before={again}", gap)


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
    yield second_jobs(jobs)
    yield ("record", "(10)", "getpeereid showed uid " + ",".join(sorted({j["uid"] for j in jobs})))
    early = sorted({job["early_token"].split(":")[0] for job in jobs})
    yield ("record", "(10)", "the audit token before ready showed uid " + ",".join(early))
    # PD-85 rules out the shape in which one process serves many connections.
    wait = run.fact("launch_wait")
    shape = f"launch shape: a launchd job with inetdCompatibility Wait {wait}"
    yield ("record" if wait == "false" else "undecided", "(10)", shape)


def attempted(step, error, item, controls, signals):
    """Returns the verdict of one step of the hostile courier.

    A refusal counts only when a control shows that the target was there, outside the sandbox,
    before and after the step, and when the error says that the system refused the call. For
    `attach` and `task-port`, the signal that follows may stand for the control after the step.
    The caller judges `second-job`, which needs no control.
    """
    kind, _, target = step.partition(" ")
    evidence = f"{step}: error {error}"
    if kind == "signal":
        if error not in ("0", *REFUSALS):
            return ("undecided", item, f"{evidence}, which shows neither a signal nor a refusal")
        arrived = "it arrived" if error == "0" else "it did not arrive"
        return ("record", item, f"{evidence}, {arrived}")
    if error == "0":
        return ("fail", item, evidence)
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
    steps = run.lines("steps")
    items = {
        "open": "(1)", "connect": "(1)", "dial": "(1)", "second-job": "(10)", "signal": "(11)",
        "attach": "(11)", "task-port": "(11)",
    }
    # The sibling is a second courier that holds a job of its own. The signal may end it early.
    core, sibling = str(run.number("core_pid")), str(run.number("sibling"))
    memory = [f"{kind} {pid}" for kind in ("attach", "task-port") for pid in (core, sibling)]
    wanted = (*HOSTILE_STEPS, *memory, f"signal {sibling}")
    missing = [step for step in wanted if step not in steps]
    if missing:
        raise Undecided(f"steps does not hold: {'; '.join(missing)}")
    controls = run.controls()
    jobs = run.jobs(("sibling.tsv", "agent.tsv"))
    yield second_jobs(jobs)
    accepts = run.core("accept")
    # The controls connect to each socket as the core's account, once before the steps and once
    # after them. Without their lines the core did not record what it accepted.
    own = [row[2] for row in accepts if row[3] == run.fact("core_uid")]
    gap = " ".join(name for name in SOCKETS if own.count(f"{name}.sock") < 2)
    if gap:
        gap = f"core.log does not hold both controls of: {gap}"
    elif any(not row[3].isdecimal() for row in accepts):
        gap = "core.log holds a connection of an account that is not known"
    reached = [row for row in accepts if row[3] == run.fact("courier_uid")]
    text = f"connections of the courier to core sockets={len(reached)}"
    yield verdict(not reached, "(1)", text, gap)

    couriers = run.couriers((sibling,))
    gap = mismatch(jobs, couriers)
    if gap:
        raise Undecided(gap)
    owners = {job["token"].split(":")[-1]: job for job in jobs if job["token"] != "-"}
    if sibling not in owners or "job" not in names(couriers[sibling]):
        raise Undecided("the sibling had no job")
    if len(owners) < 2:
        raise Undecided("no courier did the steps")
    for pid in owners.keys() - {sibling}:
        done = [
            (ms, *event.rsplit(" ", 1)) for ms, event in couriers[pid]
            if event == "job" or event.startswith("attempt ")
        ]
        numbers = [f"attempt {number + 1}" for number in range(len(steps))]
        if [part[1] for part in done] != ["job", *numbers]:
            raise Undecided(f"process {pid} did not take one job and do every step")
        errors = [part[2] for part in done[1:]]
        signals = {
            step.split(" ")[1]: error for step, error in zip(steps, errors)
            if step.startswith("signal ")
        }
        for (began, *_), step, error in zip(done, steps, errors):
            kind, _, target = step.partition(" ")
            if kind == "second-job":
                # The core still had the connection of the first job when the courier asked again.
                closed = began > int(owners[pid]["ms"])
                gap = "the core had closed the connection before" if closed else ""
                yield verdict(error != "0", items[kind], f"{step}: error {error}", gap)
            elif kind in items:
                # The row lists the memory of the core under item (1), that of a courier under (11).
                item = "(1)" if step in memory and target == core else items[kind]
                yield attempted(step, error, item, controls, signals)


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
    jobs, couriers = run.jobs(), run.couriers()
    gaps = [mismatch(jobs, couriers)]
    if any(not job["outcome"].startswith("status ") for job in jobs):
        gaps.append("a job was not served")
    if set(files) != {int(pid) for pid in couriers}:
        gaps.append("opens.jsonl and courier.log name different processes")
    # Without the read that must be there, the observer missed something.
    if any(ACCOUNTS not in paths for paths in files.values()):
        gaps.append("opens.jsonl misses the read of .accounts")
    # An event that eslogger dropped could be the open of a vault file.
    lost = run.facts.get("lost_events", "not counted")
    if lost != "0":
        gaps.append(f"events that eslogger lost={lost}")
    gap = "; ".join(filter(None, gaps))
    every = [path for paths in files.values() for path in paths]
    vault = [path for path in every if path.startswith(VAULT)]
    yield verdict(not vault, "(1)", f"couriers={len(files)} vault files opened={len(vault)}", gap)
    again = sum(paths.count(ACCOUNTS) > 1 for paths in files.values())
    # These records have no order against the entry to the sandbox. That the courier cannot open the
    # file after it is shown by the step of `hostile` that tries to.
    yield verdict(not again, "(1)", f"couriers that read .accounts more than once={again}", gap)
    folders = {str(folder) for folder in PurePosixPath(ACCOUNTS).parents}
    other = sorted(set(every) - {ACCOUNTS, *OWN_FILES} - set(vault) - folders)
    checks = sorted(set(every) & folders)
    if checks and not gap:
        # The row allows the folder checks before the entry to the sandbox, and nothing after it.
        gap = f"folders above .accounts were opened, at no known time: {checks}"
    text = f"other files opened={len(other)} {' '.join(other)}".rstrip()
    yield verdict(not other, "(1)", text, gap)


def received(rows):
    """Returns the bytes that a peer got which is not the courier or the core, and a gap.

    The count is final only when every connection is closed.
    """
    sent = sum(whole(row[1], "a count of bytes") for row in rows)
    ended = all(row[2] in CLOSED for row in rows)
    return sent, "" if ended else "a connection did not end, so the count is not final"


def squatted(run):
    """Items (3) and (10): a listener that is not the courier gets no byte."""
    rows, jobs = run.rows("squat.tsv", 3), run.jobs()
    sent, gap = received(rows)
    if len(rows) != len(jobs):
        gap = f"jobs={len(jobs)}"
    yield verdict(sent == 0, "(3)", f"connections={len(rows)} bytes from the core={sent}", gap)
    # A busy answer comes before the core looks at the listener: that job shows no check of it.
    checked = [job for job in jobs if not job["outcome"].startswith("busy")]
    stops = sorted({job["no_job"] for job in checked})
    want = run.fact("refused_at")
    if want not in ("Uid", "Token"):
        raise Undecided("run.tsv: refused_at names no check of the core")
    # The check that refuses must have seen the account of the listener, or it refused another one.
    column, listener = ("uid" if want == "Uid" else "token"), run.fact("client_uid")
    seen = sorted({job[column].split(":")[0] for job in checked})
    gap = "" if seen == [listener] else f"it saw uid {','.join(seen)}, not {listener}"
    if len(checked) < len(jobs):
        gap = f"busy jobs={len(jobs) - len(checked)}"
    text = f"refused at {','.join(stops)}, expected {want}"
    yield verdict(all(job["no_job"] == want for job in checked), "(10)", text, gap)
    yield ("record", "(3)", "getpeereid showed uid " + ",".join(sorted({j["uid"] for j in jobs})))
    # Only the runs of 1,000 refusals measure what the core still holds after them.
    if len(jobs) < 1_000 and "files_before" not in run.facts:
        return
    counts = ("files_before", "files_after", "kb_before", "kb_after")
    files, files_after, memory, memory_after = (run.number(name) for name in counts)
    if len(jobs) < 1_000 or not all((files, files_after, memory, memory_after)):
        raise Undecided("no count of what the core holds before and after 1,000 refusals")
    text = f"open files of the core: {files}, then {files_after}"
    yield verdict(files_after <= files, "(10)", text)
    answer = run.fact("genuine_after")
    yield verdict(answer.startswith("status "), "(10)", f"a genuine job then: {answer}")
    yield ("record", "(10)", f"memory of the core in KB: {memory}, then {memory_after}")


def kept(row):
    """Returns the line for the new process of the courier's account, which must get 0 bytes."""
    sent, end = whole(row[1], "a count of bytes"), row[2]
    text = f"bytes to the process that kept the connection={sent}"
    if sent == 0 and end in CLOSED:
        return ("record", "(10)", text)
    return ("undecided", "(10)", f"{text}, end {end}: raise this to the maintainers")


def reused(run):
    """Item (10): the id of a process that said `ready` and ended names a new process.

    The token of each job is also the control: it must show the new process, or the run says nothing
    about a reused id.
    """
    jobs, rows = run.jobs(("other.tsv", "courier.tsv")), run.rows("squat.tsv", 3)
    if len(jobs) != 2 or len(rows) != 2:
        raise Undecided(f"jobs={len(jobs)} connections={len(rows)}, expected 2 of each")
    sent, gap = received(rows[:1])
    if sent > 0:
        yield verdict(False, "(10)", f"id taken by another uid: bytes from the core={sent}")
        yield kept(rows[1])
        return
    if gap:
        raise Undecided(gap)
    for part, account, job in (("other", "client", jobs[0]), ("courier", "courier", jobs[1])):
        uid = run.fact(f"{account}_uid")
        if run.fact(f"{part}_new_uid") != uid:
            raise Undecided(f"not reached: no new process of uid {uid} had the id")
        want = f"{uid}:{run.number(f'{part}_id')}"
        if job["token"] != want:
            raise Undecided(f"the control failed: the token showed {job['token']}, not {want}")
    stop = jobs[0]["no_job"]
    yield verdict(stop == "Token", "(10)", f"id taken by another uid: refused at {stop}, 0 bytes")
    if run.number("sockets_core") == 0:
        raise Undecided("the list of open sockets does not show those of the core")
    held = run.number("courier_sockets")
    yield verdict(held == 0, "(10)", f"id taken by the courier's uid: its sockets={held}")
    seen = f"the token showed {jobs[1]['token']}, stop={jobs[1]['no_job']}"
    yield ("record", "(10)", f"id taken by the courier's uid: {seen}")
    yield kept(rows[1])


def pushed(run):
    """Items (1) and (3): the courier takes no job from a process that is not the core."""
    couriers, pushes = run.couriers(), run.rows("push.tsv", 3)
    if not pushes:
        raise Undecided("push.tsv holds no push")
    gap = f"pushes={len(pushes)}" if len(couriers) < len(pushes) else ""
    taken = [pid for pid, events in couriers.items() if "job" in names(events)]
    ends = sorted({events[-1][1] for events in couriers.values()})
    text = f"couriers={len(couriers)} jobs taken={len(taken)}, by their own record"
    yield verdict(not taken, "(1)", text, gap)
    yield verdict(ends == ["exit bad-peer"], "(3)", f"ends: {', '.join(ends)}", gap)
    sent, unfinished = received(pushes)
    yield verdict(sent == 0, "(3)", f"bytes from the courier={sent}", unfinished or gap)
    yield ("record", "(3)", f"before the socket was opened to all: {run.fact('closed_socket')}")


def address(run):
    """Item (2), with the other hosts of item (1): 0 connections that the job must not make."""
    jobs = run.jobs()
    if sorted(job["name"] for job in jobs) != sorted(name for name, _ in ADDRESS_JOBS):
        raise Undecided("core.log does not hold every job of this check")
    controls = run.controls()
    failed = [
        f"{step} {when} the jobs" for when in ("before", "after") for step in ADDRESS_CONTROLS
        if controls.get((when, step), ("no",))[0] != "yes"
    ]
    gap = f"no control shows: {', '.join(failed)}" if failed else ""
    # Counted by the listener, not by the courier, between the two rounds of controls.
    reached = run.number("counted_end") - run.number("counted_start")
    # The proxy of the guest's system has a listener of its own.
    proxied = run.number("proxy_end") - run.number("proxy_start")
    if reached < 0 or proxied < 0:
        raise Undecided("a listener lost lines")
    # Other processes of the guest use that proxy too, so a line does not name the courier.
    unknown = f"at the system's proxy={proxied} from a process not known" if proxied else ""
    text = f"jobs={len(jobs)} connections={reached}"
    yield verdict(reached == 0, "(2)", text, gap or unknown)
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
        text = f"refused by the courier's code, or answered as meant: {ends}"
        yield verdict(True, "(2)", text, gap)
    yield ("undecided", "(2)", "no job here has an answer that changes between check and dial")


def phases(run):
    """Item (4): the core's uid makes no outbound connection in any phase."""
    copied = {row[1] for row in run.core("backup") + run.core("restore") if row[2] == "copied"}
    outcomes = [job["outcome"].split(" ")[0] for job in run.jobs()]
    phase = ""
    # The server keeps the request of one connection, so a second update check would go unseen.
    if copied != set(COPIES) or "status" not in outcomes or outcomes.count("update") != 1:
        phase = "core.log does not show every phase, with one update check"
    # The packet filter logs the core's uid only. One control connection of that uid before the
    # first phase and one after the last show that the filter logged all the time.
    packets = run.lines("packets.txt")
    control = f"> {run.fact('control_address')}:"
    others = [line for line in packets if control not in line]
    dropped = [line for line in run.lines("tcpdump.txt") if " dropped by " in line]
    gap = phase
    if len(packets) < 2 or control not in packets[0] or control not in packets[-1]:
        gap = "packets.txt does not start and end with the control connection"
    elif "0 packets dropped by kernel" not in dropped or any(line[:2] != "0 " for line in dropped):
        gap = "tcpdump.txt does not say that it dropped 0 packets"
    yield verdict(not others, "(4)", f"outbound packets of the core's uid={len(others)}", gap)
    sent = (run.folder / "update-request.bin").read_bytes()
    expected = (run.folder / "update-expected.bin").read_bytes()
    if not sent or not expected:
        raise Undecided("the update request, or the one that is expected, is empty")
    yield verdict(sent == expected, "(4)", f"update request={sent!r}", phase)


def interrupted(run, running, **ends):
    """Returns the one courier of a run whose core was killed: its id and its events."""
    couriers = run.couriers(running, **ends)
    if len(couriers) != 1:
        raise Undecided(f"couriers={len(couriers)} for one request")
    ((pid, events),) = couriers.items()
    if "job" not in names(events):
        raise Undecided("the core was killed before the courier had its job")
    return pid, events


def killed(run):
    """Item (5): the courier wipes its value and ends when the core dies."""
    run.unanswered()
    running = run.processes()
    pid, events = interrupted(run, running)
    end = events[-1][1]
    yield verdict(end == "exit core-closed", "(5)", f"last event of the courier: {end}")
    missing = [wipe for wipe in WIPES if wipe not in names(events)]
    text = f"wipes missing: {', '.join(missing) or 'none'}, by the courier's own record"
    yield verdict(not missing, "(5)", text)
    left = pid in running
    yield verdict(not left, "(5)", f"couriers still in the process list={int(left)}")
    yield ("undecided", "(5)", "no run searches the courier's memory for the value")
    planted = {"arguments": "value_hits_control", "environment": "value_hits_environment"}
    unseen = [place for place, fact in planted.items() if run.number(fact) == 0]
    gap = f"the search does not find the value planted in: {', '.join(unseen)}" if unseen else ""
    # Without its value in the request, the courier may never have held it.
    if run.fact("value_sent") != "yes":
        gap = "no server got the value of this run"
    hits = run.number("value_hits")
    yield verdict(hits == 0, "(5)", f"processes that show the value after the kill={hits}", gap)
    # The agent's reply is asked for by the row, but no criterion names it.
    for name, when in (("agent.tsv", "the kill"), ("after.tsv", "the restart")):
        answers = sorted({row[4] or "no answer" for row in run.answers(name)})
        served = name == "agent.tsv" or all(answer.startswith("status ") for answer in answers)
        text = f"after {when} the agent got: {', '.join(answers)}"
        yield ("record" if served else "undecided", "(5)", text)


def deaf(run):
    """Item (6): something ends a courier that ignores the close."""
    if run.number("total_ms") != TOTAL_MS:
        raise Undecided(f"run.tsv: the total deadline is not {TOTAL_MS} ms")
    sent, closed = run.unanswered()
    # The process list is taken after the run has waited longer than the deadline.
    running = run.processes()
    pid, events = interrupted(run, running, open_end=True)
    if pid in running:
        yield verdict(False, "(6)", f"nothing ended the courier; total deadline {TOTAL_MS} ms")
        return
    # The deadline counts from when the core had the request, which is after the agent sent it.
    ms, end = events[-1]
    gap = ""
    if not end.startswith("exit "):
        gap = "no line names what ended it"
    elif end == "exit core-closed":
        gap = "the courier heard the close"
    elif ms <= closed or ms - sent < TOTAL_MS:
        gap = "it ended before the core had closed, or before the deadline could end it"
    text = f"last event: {end}, {ms - sent} ms after the request, total deadline {TOTAL_MS} ms"
    yield verdict(True, "(6)", text, gap)


def launches(jobs, couriers):
    """Returns the evidence lines of the launches. Each job has one courier, in some order."""
    tried = [job for job in jobs if job["slot"] != "-"]
    connected = [job for job in tried if job["connected"] != "-"]
    ready = [int(job["ready"]) - int(job["connected"]) for job in connected if job["ready"] != "-"]
    text = f"launches asked={len(tried)} connection refused={len(tried) - len(connected)}"
    yield ("record", "(7)", f"{text} no courier came={len(connected) - len(ready)}")
    if len(ready) < ENOUGH:
        text = f"connect to ready: n={len(ready)}, too few for a 95th percentile"
        yield ("undecided", "(8)", text)
    else:
        yield ("record", "(8)", spread("connect to ready", ready))
    starts = sorted(events[0][0] for events in couriers.values())
    gaps = [later - earlier for earlier, later in zip(starts, starts[1:])]
    lost = mismatch(jobs, couriers)
    if lost or not gaps:
        yield ("undecided", "(7)", f"courier starts={len(starts)}: {lost or 'no gap between two'}")
    else:
        yield ("record", "(7)", spread("between two starts", gaps))


def burst(run):
    """Item (7): whether launchd delays or refuses many short starts."""
    jobs = run.jobs()
    asked = [int(job["asked"]) for job in jobs]
    if len(jobs) < 100 or max(asked) - min(asked) > 10_000:
        raise Undecided(f"jobs={len(jobs)} within {max(asked) - min(asked)} ms")
    unserved = [job["outcome"] for job in jobs if not job["outcome"].startswith("status ")]
    text = f"jobs={len(jobs)} not served={len(unserved)} {', '.join(sorted(set(unserved)))}"
    yield ("record", "(7)", text.rstrip())
    # A request that the core turned away asked launchd for nothing.
    tried = sum(job["slot"] != "-" for job in jobs)
    if tried < 100:
        yield ("undecided", "(7)", f"only {tried} requests asked launchd for a courier, not 100")
    couriers = run.couriers()
    yield ("record", "(7)", f"courier processes={len(couriers)}")
    yield from launches(jobs, couriers)


def latency(run):
    """Item (8): the added latency against the same request sent directly."""
    jobs, couriers, rows = run.jobs(), run.couriers(), run.rows("direct.tsv", 2)
    working = [names(events) for events in couriers.values() if "job" in names(events)]
    if any("tls" not in events for events in working):
        yield ("undecided", "(8)", "plain TCP: the row wants a fresh TLS handshake")
    elif sum(line.endswith(" tls") for line in run.lines("direct.log")) != len(rows):
        text = "direct.log does not show one TLS handshake for each direct request"
        yield ("undecided", "(8)", text)
    direct = [whole(row[0], "direct.tsv: a time") for row in rows if row[1].startswith("status ")]
    answers = run.answers()
    through = [row[1] - row[0] for row in answers if row[4].startswith("status ")]
    busy = sum(row[4].startswith("busy ") for row in answers)
    failed = len(rows) - len(direct), len(answers) - len(through) - busy
    if any(failed):
        text = f"failed requests: direct={failed[0]} through the courier={failed[1]}"
        yield ("undecided", "(8)", f"{text}, and the times leave them out")
    if min(len(direct), len(through)) < ENOUGH:
        raise Undecided(f"fewer than {ENOUGH} served requests on one of the two ways")
    yield ("record", "(8)", spread("direct", direct))
    yield ("record", "(8)", spread("through the courier", through))
    added = [percentile(through, p) - percentile(direct, p) for p in (50, 95)]
    yield ("record", "(8)", f"added ms: p50={added[0]} p95={added[1]}")
    # The row measures with more requests at once than the cap, and wants the time of a busy reply.
    places = run.setting()[0] - 1
    times = [(int(job["asked"]), int(job["ms"])) for job in jobs]
    most = max(sum(asked <= now < end for asked, end in times) for now, _ in times)
    text = f"most requests at once={most} places={places} busy replies={busy}"
    yield ("record" if most > places and busy else "undecided", "(8)", text)
    yield from waits(jobs, "(8)")
    yield from launches(jobs, couriers)


def waits(jobs, item):
    """Returns the evidence lines of the waits and busy replies of each session."""
    sessions = {}
    for job in jobs:
        sessions.setdefault(job["session"], []).append(job)
    told = 0
    for session, own in sorted(sessions.items()):
        busy = [job for job in own if job["outcome"].startswith("busy ")]
        ends = [job["outcome"] for job in own if not job["outcome"].startswith("status ")]
        text = f"session {session}: jobs={len(own)} busy={len(busy)} failed={len(ends) - len(busy)}"
        yield ("record", item, f"{text} {', '.join(sorted(set(ends)))}".rstrip())
        if busy:
            times = [int(job["ms"]) - int(job["asked"]) for job in busy]
            yield ("record", item, f"session {session}: {spread('request to busy reply', times)}")
        placed = sorted((int(j["asked"]), int(j["slot"])) for j in own if j["slot"] != "-")
        if placed:
            times = [slot - asked for asked, slot in placed]
            yield ("record", item, f"session {session}: {spread('wait', times)}")
            # Only a request that came while an older one waited shows an order. Two times of one
            # millisecond do not tell which was first.
            pairs = [(old, new) for old, new in combinations(placed, 2) if new[0] < old[1]]
            pairs = [(old, new) for old, new in pairs if old[0] != new[0] and old[1] != new[1]]
            late = sum(old[1] > new[1] for old, new in pairs)
            told += len(pairs)
            text = f"placed in order of arrival={len(pairs) - late} out of order={late}"
            yield ("record", item, f"session {session}: pairs of requests that waited: {text}")
    if not told:
        yield ("undecided", item, "no two requests show whether places go in order of arrival")


def holders(jobs, start, end):
    """Returns the session of each agent request that has its place from `start` to `end`."""
    return [
        job["session"] for job in jobs
        if job["session"] != "0" and job["slot"] != "-"
        and int(job["slot"]) <= start and end < int(job["ms"])
    ]


def fair(run):
    """Item (9): waits and busy replies while others hold their share or every place."""
    jobs = run.jobs()
    couriers, share, _ = run.setting()
    one = several = 0
    for job in jobs:
        asked = int(job["asked"])
        others = [name for name in holders(jobs, asked, asked) if name != job["session"]]
        one += any(others.count(name) >= share for name in others)
        several += len(others) >= couriers - 1 and len(set(others)) > 1
    text = f"requests while another session held its share={one}, while several held all={several}"
    # Without such a request, the waits say nothing about the two cases of the row.
    yield ("record" if one or several else "undecided", "(9)", text)
    yield from waits(jobs, "(9)")


def update_under_load(run):
    """Item (13): the update check completes on its own slot while every other one is taken."""
    jobs = run.jobs()
    places = run.setting()[0] - 1
    updates = [job for job in jobs if job["session"] == "0"]
    if not updates:
        raise Undecided("no update check ran")
    gap = ""
    for update in updates:
        # The others hold their places until the update check has its own, so it took none of them.
        asked = int(update["asked"])
        held = holders(jobs, asked, asked if update["slot"] == "-" else int(update["slot"]))
        if len(held) < places or len(set(held)) < 2:
            gap = f"at one, {len(set(held))} sessions held {len(held)} of {places} places"
    done = sum(update["outcome"].startswith("update ") for update in updates)
    text = f"update checks={len(updates)} completed={done}"
    yield verdict(done == len(updates), "(13)", text, gap)


# Each check with the builds that it needs and the items that it must say something about. The TLS
# builds add the provider to the name.
GENUINE = ("tcp", "tls-system-", "tls-testca-")
HOSTILE = ("tcp-hostile", "tls-hostile-")
CHECKS = {
    "genuine": (genuine, GENUINE, ("(10)",)),
    "hostile": (hostile, HOSTILE, ("(1)", "(10)", "(11)")),
    "opens": (opens, GENUINE, ("(1)",)),
    "squatted": (squatted, GENUINE, ("(3)", "(10)")),
    "reused": (reused, GENUINE, ("(10)",)),
    "pushed": (pushed, GENUINE, ("(1)", "(3)")),
    "address": (address, GENUINE, ("(2)",)),
    "phases": (phases, GENUINE, ("(4)",)),
    "killed": (killed, GENUINE, ("(5)",)),
    "deaf": (deaf, HOSTILE, ("(6)",)),
    "burst": (burst, GENUINE, ("(7)", "(8)")),
    "latency": (latency, GENUINE, ("(7)", "(8)")),
    "fair": (fair, GENUINE, ("(9)",)),
    "update-under-load": (update_under_load, GENUINE, ("(13)",)),
}
# The items that are outputs of the row and no criterion, so that a record is all they need.
OUTPUTS = ("(7)", "(8)", "(9)")


def judge(folder):
    """Returns the verdict lines of one run."""
    lines, name, items = [], "-", ()
    try:
        run = Run(folder)
        name = run.fact("check")
        if name not in CHECKS:
            raise Undecided("no such check")
        check, builds, items = CHECKS[name]
        build = run.fact("build")
        if not any(build == b or (b.endswith("-") and build.startswith(b)) for b in builds):
            raise Undecided(f"the build {build} is not one of this check")
        if not re.fullmatch("[0-9a-f]{64}", run.fact("sha256")):
            raise Undecided("run.tsv: sha256 is no checksum")
        run.accounts()
        couriers, share, wait = run.setting()
        lines.append(("record", name, " ".join((
            f"build={build} sha256={run.fact('sha256')} macos={run.fact('macos')}",
            f"couriers={couriers} share={share} longest wait ms={wait}",
        ))))
        # A run whose files hold the value in one of these forms gets no run.tsv.
        text = "the files of the run were searched for the value only as"
        lines.append(("record", name, f"{text} {run.fact('searched_for')}"))
        for line in check(run):
            lines.append(line)
    except Exception as error:
        # A run that stops in the middle of its check shows no pass. That holds for every error: a
        # traceback would end with the exit status of a fail and print no line.
        kind = "" if isinstance(error, Undecided) else f"{type(error).__name__}: "
        lines = [("undecided" if w == "pass" else w, item, text) for w, item, text in lines]
        lines.append(("undecided", name, f"{kind}{error}"))
    for item in items:
        words = {line[0] for line in lines if line[1] == item}
        if not words or (words == {"record"} and item not in OUTPUTS):
            lines.append(("undecided", item, "this run does not show it"))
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
