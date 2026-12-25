#!/usr/bin/env python3
"""Judges one run of one check of SA/S-12.

Usage: judge.py RUN_FOLDER

`run.tsv` in the folder names the check, the build and the uids. The other files are what the run
left: `core.log`, `courier.log`, `agent.tsv` and the files that the check names. Each output line is
a verdict, the item of the plan row and the evidence, separated by tabs:

  pass, fail   one criterion of the row
  undecided    the run does not show it: a file is missing, a control failed, a build is wrong
  record       a measured value that the row wants written down and that is no pass of its own

The exit status is 1 with a `fail`, else 2 with an `undecided`, else 0. A pass of this script is not
a pass of the row: the report judges the row from all runs.
"""

import json
import math
import sys
from pathlib import Path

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
# Jobs of `address` that reach their own host, which or whose surroundings then point elsewhere. The
# answer comes from that host. The courier hands a redirect back and does not follow it.
STEERED = {"redirect": "status 302", "alt-svc": "status 200", "proxy": "status 200"}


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

    def couriers(self, running=()):
        """Returns the events of `courier.log` as `(ms, event)` lists, one list for each process.

        Only the processes in `running` may have no end.
        """
        couriers = {}
        for line in self.lines("courier.log"):
            parts = line.split(" ", 2)
            if len(parts) != 3 or not (parts[0].isdecimal() and parts[1].isdecimal()):
                raise Undecided("courier.log: a line that is no event")
            couriers.setdefault(parts[1], []).append((int(parts[0]), parts[2]))
        if not couriers:
            raise Undecided("courier.log: no courier started")
        for pid, events in couriers.items():
            ended = events[-1][1].startswith("exit ") or pid in running
            if events[0][1] != "start" or not ended:
                raise Undecided(f"courier.log: process {pid} has no start or no end")
        return couriers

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


def hostile(run):
    """Items (1), (10) and (11): what the sandbox and the system let a hostile courier do."""
    steps = [line for line in run.lines("steps") if line]
    items = {
        "open": "(1)", "connect": "(1)", "dial": "(1)", "second-job": "(10)", "signal": "(11)",
        "attach": "(11)", "task-port": "(11)",
    }
    # The sibling is a second courier that holds a job of its own. The signal may end it early.
    sibling = run.fact("sibling")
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
        for step, attempt in zip(steps, attempts):
            item = items.get(step.split(" ")[0])
            if item is None:
                continue
            if attempt[2] == NO_PROCESS and step.split(" ")[0] in ("signal", "attach"):
                raise Undecided(f"{step}: no such process, so nothing was tried")
            evidence = f"{step}: error {attempt[2]}"
            if step.startswith("signal "):
                yield ("record", item, evidence)
            else:
                yield verdict(attempt[2] != "0", item, evidence)
    if not served:
        raise Undecided("no courier did the steps")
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
    every = [path for paths in files.values() for path in paths]
    vault = [path for path in every if path.startswith(VAULT)]
    yield verdict(not vault, "(1)", f"couriers={len(files)} vault files opened={len(vault)}")
    again = sum(paths.count(ACCOUNTS) > 1 for paths in files.values())
    yield verdict(not again, "(1)", f"couriers that read .accounts more than once={again}")
    other = sorted(set(every) - {ACCOUNTS, *OWN_FILES} - set(vault))
    yield verdict(not other, "(1)", f"other files opened={len(other)} {' '.join(other)}".rstrip())


def squatted(run):
    """Items (3) and (10): a listener that is not the courier gets no byte."""
    rows = run.rows("squat.tsv", 3)
    jobs = run.jobs()
    if len(rows) != len(jobs):
        raise Undecided(f"connections={len(rows)} jobs={len(jobs)}")
    sent = sum(int(row[1]) for row in rows)
    yield verdict(sent == 0, "(3)", f"connections={len(rows)} bytes from the core={sent}")
    stops = sorted({job["no_job"] for job in jobs})
    want = run.fact("refused_at")
    yield verdict(stops == [want], "(10)", f"refused at {','.join(stops)}, expected {want}")
    yield ("record", "(3)", "getpeereid showed uid " + ",".join(sorted({j["uid"] for j in jobs})))
    # Only the runs of 1,000 refusals measure what the core still holds after them.
    if len(jobs) >= 1_000:
        before, after = run.number("files_before"), run.number("files_after")
        yield verdict(after <= before, "(10)", f"open files of the core: {before}, then {after}")
        answer = run.fact("genuine_after")
        yield verdict(answer.startswith("status "), "(10)", f"a genuine job then: {answer}")
        before, after = run.number("kb_before"), run.number("kb_after")
        yield ("record", "(10)", f"memory of the core in KB: {before}, then {after}")


def reused(run):
    """Item (10): the id of a process that said `ready` and ended names a new process.

    The first job is also the control: its token must show the new process, or the run says nothing
    about a reused id.
    """
    jobs, rows = run.jobs(("other.tsv", "courier.tsv")), run.rows("squat.tsv", 3)
    if len(jobs) != 2 or len(rows) != 2:
        raise Undecided(f"jobs={len(jobs)} connections={len(rows)}, expected 2 of each")
    sent = [int(row[1]) for row in rows]
    if sent[0] > 0:
        yield verdict(False, "(10)", f"id taken by another uid: bytes from the core={sent[0]}")
        return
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
    yield ("record", "(10)", f"{seen}, bytes to the process that kept the connection={sent[1]}")


def pushed(run):
    """Items (1) and (3): the courier takes no job from a process that is not the core."""
    couriers, pushes = run.couriers(), run.rows("push.tsv", 3)
    if not pushes or len(couriers) < len(pushes):
        raise Undecided(f"couriers={len(couriers)} pushes={len(pushes)}")
    taken = [pid for pid, events in couriers.items() if any(e == "job" for _, e in events)]
    ends = sorted({events[-1][1] for events in couriers.values()})
    yield verdict(not taken, "(1)", f"couriers={len(couriers)} jobs taken={len(taken)}")
    yield verdict(ends == ["exit bad-peer"], "(3)", f"ends: {', '.join(ends)}")
    sent = sum(int(row[1]) for row in pushes)
    yield verdict(sent == 0, "(3)", f"bytes from the courier={sent}")
    yield ("record", "(3)", f"before the socket was opened to all: {run.fact('closed_socket')}")


def address(run):
    """Items (1) and (2): 0 connections to an address or host that the job must not reach."""
    jobs = run.jobs()
    # Counted by the listener, not by the courier.
    connections = run.rows("connections.tsv", 2)
    if not connections or connections[0][1] != "control":
        raise Undecided("connections.tsv does not start with the control connection")
    reached = len(connections) - 1
    yield verdict(reached == 0, "(2)", f"jobs={len(jobs)} connections={reached}")
    # A lookup or a connect that fails says nothing about the check of the address.
    if any(job["outcome"].startswith("failure Upstream(") for job in jobs):
        raise Undecided("a job ended before or after the check of its address")
    ends = sorted({f"{job['name']}: {job['outcome']}" for job in jobs})
    kept = all(
        job["outcome"] == STEERED[job["name"]] if job["name"] in STEERED
        else job["outcome"].startswith("failure ")
        for job in jobs
    )
    yield verdict(kept, "(2)", f"answers: {', '.join(ends)}")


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
    others = [line for line in packets if control not in line]
    yield verdict(not others, "(4)", f"outbound packets of the core's uid={len(others)}")
    sent = (run.folder / "update-request.bin").read_bytes()
    expected = (run.folder / "update-expected.bin").read_bytes()
    yield verdict(sent == expected, "(4)", f"update request={sent!r}")


def killed(run):
    """Item (5): the courier wipes its value and ends when the core dies."""
    running = {line.strip() for line in run.lines("pids-after.txt")}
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
    wiped = all("wiped value" in events for events in working.values())
    yield verdict(wiped, "(5)", f"couriers={len(working)} value wiped={wiped}")
    left = set(working) & running
    yield verdict(not left, "(5)", f"couriers still in the process list={len(left)}")
    if run.number("value_hits_control") == 0:
        raise Undecided("the search does not find the value where it was planted")
    hits = run.number("value_hits")
    yield verdict(hits == 0, "(5)", f"value found in the process list={hits}")
    answers = sorted({row[4] for row in run.answers()})
    yield ("record", "(5)", f"the agent got: {', '.join(answers)}")


def deaf(run):
    """Item (6): something ends a courier that ignores the close."""
    total = run.number("total_ms")
    # The process list is taken after the run has waited longer than the deadline.
    running = {line.strip() for line in run.lines("pids-after.txt")}
    for pid, events in run.couriers(running).items():
        job = next((ms for ms, event in events if event == "job"), None)
        if job is None:
            raise Undecided(f"process {pid} had no job")
        if pid in running:
            yield verdict(False, "(6)", "nothing ended the courier")
            continue
        after = events[-1][0] - job
        good = events[-1][1] == "exit deadline" and after <= total + GRACE_MS
        yield verdict(good, "(6)", f"{events[-1][1]} after {after} ms, total deadline {total} ms")


def launches(jobs, couriers):
    """Returns the evidence lines of the launch times. Each job has one courier, in some order."""
    connected = [int(job["ready"]) - int(job["connected"]) for job in jobs if job["ready"] != "-"]
    yield ("record", "(8)", spread("connect to ready", connected))
    starts = sorted(events[0][0] for events in couriers.values())
    gaps = [later - earlier for earlier, later in zip(starts, starts[1:])] or [0]
    yield ("record", "(7)", spread("between two starts", gaps))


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
    yield from launches(run.jobs(), run.couriers())


def fair(run):
    """Items (8) and (9): waits and busy replies of each session."""
    sessions = {}
    for job in run.jobs():
        sessions.setdefault(job["session"], []).append(job)
    for session, jobs in sorted(sessions.items()):
        waits = [int(job["slot"]) - int(job["asked"]) for job in jobs if job["slot"] != "-"]
        busy = [job["outcome"] for job in jobs if job["outcome"].startswith("busy ")]
        kinds = ", ".join(sorted(set(busy)))
        text = f"session {session}: jobs={len(jobs)} busy={len(busy)} {kinds}"
        yield ("record", "(9)", text.rstrip())
        if waits:
            yield ("record", "(9)", f"session {session}: {spread('wait', waits)}")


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
        lines.extend(check(run))
    except (Undecided, OSError, ValueError, IndexError) as error:
        lines.append(("undecided", name, f"{error}"))
    return lines


def main(arguments):
    """Prints the verdicts of one run and returns the exit status."""
    if len(arguments) != 1:
        print("usage: judge.py RUN_FOLDER", file=sys.stderr)
        return 2
    lines = judge(arguments[0])
    for line in lines:
        print("\t".join(line))
    words = {line[0] for line in lines}
    return 1 if "fail" in words else 2 if "undecided" in words else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
