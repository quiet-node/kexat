"""Tests of judge.py: each check passes on a good run and names what is wrong in a bad one.

Run them in this folder with: python3 -m unittest test_judge
"""

import contextlib
import io
import json
import tempfile
import unittest
from pathlib import Path

import judge

CORE, COURIER, CLIENT = "450", "452", "501"
PROGRAM = judge.OWN_FILES[0]
# The facts of every run.
FACTS = {
    "build": "tcp", "sha256": "0" * 64, "macos": "25A1", "setting": "8 4 10000",
    "core_uid": CORE, "courier_uid": COURIER, "client_uid": CLIENT, "launch_wait": "false",
    "searched_for": "text, hex, base64",
}
# A setting that gives the agents two places.
TWO_PLACES = "3 1 10000"


def job(number=0, session="7", asked=1_000, slot=1_001, end=1_100, **changes):
    """Returns one job line of core.log, of a served request unless `changes` says otherwise."""
    columns = {
        "ms": end, "job": "job", "number": number, "session": session, "name": "short",
        "asked": asked, "slot": slot, "connected": asked + 2, "uid": 0, "early_token": "0:1",
        "ready": asked + 12, "token": f"{COURIER}:{900 + number}", "no_job": "-",
        "outcome": "status 200",
    }
    columns.update(changes)
    return "\t".join(str(columns[name]) for name in judge.JOB_COLUMNS)


def courier(pid, *events, start=1_005):
    """Returns the lines of one process of courier.log, one millisecond apart."""
    return [f"{start + n} {pid} {event}" for n, event in enumerate(("start", *events))]


def asked(*lines):
    """Returns the lines of agent.tsv for the job lines of core.log."""
    jobs = [dict(zip(judge.JOB_COLUMNS, line.split("\t"))) for line in lines]
    return [f"1\t2\tagent.sock\t{job['session']} {job['name']}\t{job['outcome']}" for job in jobs]


def facts_of(check, **changes):
    """Returns the lines of run.tsv."""
    return [f"{key}\t{value}" for key, value in {"check": check, **FACTS, **changes}.items()]


SERVED = ("ready", "job", "sent", "wiped value", "reply", "exit done")


def write(folder, files):
    """Writes the files of a run: each value is the bytes of a file or a list of its lines."""
    for name, content in files.items():
        if isinstance(content, list):
            content = "".join(line + "\n" for line in content).encode()
        (Path(folder) / name).write_bytes(content)


def contents(folder):
    """Returns the name and the bytes of every file in the folder."""
    return {path.name: path.read_bytes() for path in Path(folder).iterdir()}


class JudgeTest(unittest.TestCase):
    """Judges folders written by the test."""

    def judge(self, check, files, build="tcp", **facts):
        """Writes one run and returns its verdict lines.

        Without an `agent.tsv` in `files`, the agent asked for exactly the jobs in `core.log`.
        """
        files = {"run.tsv": facts_of(check, build=build, **facts), **files}
        core = files.get("core.log")
        if isinstance(core, list):
            jobs = [line for line in core if line.split("\t")[1] == "job"]
            files.setdefault("agent.tsv", asked(*jobs))
        with tempfile.TemporaryDirectory() as folder:
            write(folder, files)
            before = contents(folder)
            lines = judge.judge(folder)
            self.assertEqual(contents(folder), before, "judge.py changed the folder of the run")
            return lines

    def words(self, *arguments, **facts):
        """Returns the verdict words of one run."""
        return [line[0] for line in self.judge(*arguments, **facts)]

    def assert_good(self, *arguments, **facts):
        """The run passes: nothing failed and nothing is open."""
        words = self.words(*arguments, **facts)
        self.assertIn("pass", words)
        self.assertLessEqual(set(words), {"pass", "record"})

    def assert_bad(self, *arguments, **facts):
        """The run fails."""
        self.assertIn("fail", self.words(*arguments, **facts))

    def assert_open(self, *arguments, **facts):
        """The run shows neither a pass of every criterion nor a fail."""
        words = self.words(*arguments, **facts)
        self.assertIn("undecided", words)
        self.assertNotIn("fail", words)

    def test_run_folder(self):
        core = {"core.log": [job()]}
        self.assert_good("genuine", core)
        self.assert_good("genuine", core, build="tls-system-ring")
        forms = "the files of the run were searched for the value only as text, hex, base64"
        self.assertIn(("record", "genuine", forms), self.judge("genuine", core))
        self.assert_open("genuine", core, build="tcp-hostile")
        self.assert_open("genuine", core, build="tcp2")
        self.assert_open("genuine", {})
        self.assert_open("no-such-check", core)
        self.assert_open("genuine", {"core.log": []})
        self.assert_open("genuine", {"core.log": job().encode()})
        self.assert_open("genuine", {"core.log": [job() + "\tmore"]})
        cut = {"core.log": job().encode(), "agent.tsv": asked(job())}
        self.assertIn(
            ("undecided", "genuine", "core.log: the last line is cut off"),
            self.judge("genuine", cut),
        )
        facts = facts_of("genuine")
        twice = {"run.tsv": [*facts, facts[0]], "agent.tsv": asked(job()), **core}
        self.assertIn(("undecided", "-", "run.tsv names check twice"), self.judge("genuine", twice))
        self.assert_open("genuine", {"run.tsv": ["check\tgenuine"], **core})
        # An empty fact comes from a command that failed. Two accounts that are one show nothing.
        for name in FACTS:
            with self.subTest(empty=name):
                self.assert_open("genuine", core, **{**FACTS, name: ""})
        for facts in ({"client_uid": COURIER}, {"core_uid": CLIENT}, {"core_uid": "0"},
                      {"courier_uid": "x"}, {"sha256": "0"}, {"setting": "8 4"}):
            with self.subTest(facts=facts):
                self.assert_open("genuine", core, **{**FACTS, **facts})

    def test_no_run_passes_the_row(self):
        for files in ({"core.log": [job()]}, {}):
            lines = self.judge("genuine", files)
            self.assertEqual(lines[-1], ("record", "row", judge.NOT_SHOWN))

    def test_every_item_of_a_check_has_a_verdict(self):
        for name, (_, builds, items) in judge.CHECKS.items():
            with self.subTest(name):
                lines = self.judge(name, {}, build=builds[0])
                self.assertNotIn("pass", [line[0] for line in lines])
                self.assertLessEqual(set(items), {i for w, i, _ in lines if w == "undecided"})

    def test_an_error_of_the_judge_is_no_verdict(self):
        line = json.dumps({
            "process": {"executable": {"path": PROGRAM}, "audit_token": {"pid": 901}},
            "event": {"open": {"file": {"path": 5}}},
        })
        files = {"core.log": [job(1)], "courier.log": courier(901, *SERVED), "opens.jsonl": [line]}
        self.assert_open("opens", files, lost_events="0")

    def test_every_request_has_a_job_line(self):
        refused = job(uid=CLIENT, token="-", no_job="Uid", outcome="failure x")
        load = [job(session="7"), job(1, session="8")]
        update = job(2, session="0", name="version", asked=1_050, outcome="update 20")
        for check, core, files, facts in (
            ("genuine", [job()], {}, {}),
            ("squatted", [refused], {"squat.tsv": ["9\t0\tclosed"]}, {"refused_at": "Uid"}),
            ("update-under-load", [*load, update], {}, {"setting": TWO_PLACES}),
        ):
            with self.subTest(check):
                files = {"core.log": core, **files}
                own = asked(*core)
                self.assert_good(check, {**files, "agent.tsv": own}, **facts)
                copies = ["1\t2\towner.sock\tbackup\tcopied", "1\t2\towner.sock\trestore\tcopied"]
                self.assert_good(check, {**files, "agent.tsv": own + copies}, **facts)
                self.assert_open(check, {**files, "agent.tsv": own + own[-1:]}, **facts)
                self.assert_open(check, {**files, "agent.tsv": own[1:]}, **facts)
                other = own[:-1] + ["1\t2\tagent.sock\t7 other\tbad-command"]
                self.assert_open(check, {**files, "agent.tsv": other}, **facts)
        # The same job for another session is not the one that was asked for.
        moved = {"core.log": [job(session="8")], "agent.tsv": asked(job(session="7"))}
        self.assert_open("genuine", moved)

    def test_genuine(self):
        self.assert_good("genuine", {"core.log": [job(uid=COURIER)]})
        again = {"core.log": [job(), job(1, token=f"{COURIER}:900")]}
        self.assert_bad("genuine", again)
        self.assert_open("genuine", {"core.log": [job()]}, launch_wait="true")
        for changes in ({"uid": "501"}, {"token": "0:1"}, {"token": "-"}, {"token": "4522:9"},
                        {"outcome": "failure Upstream(CourierEnded)"}):
            with self.subTest(changes):
                self.assert_bad("genuine", {"core.log": [job(), job(1, **changes)]})

    def test_hostile(self):
        own_steps = [
            *judge.HOSTILE_STEPS[:-1], "attach 777", "task-port 777", "signal 900", "attach 900",
            "task-port 900",
        ]
        steps = [*own_steps, "second-job", "exchange"]
        at = steps.index
        good = [1] * len(steps)
        for step, error in (("signal 900", 0), ("task-port 777", 5), ("task-port 900", 5),
                            ("second-job", -1), ("exchange", 0)):
            good[at(step)] = error
        targets = [step for step in steps if not step.startswith(("signal", "second-job", "exch"))]
        secret, accounts = judge.HOSTILE_STEPS[:2]
        socket = next(step for step in judge.HOSTILE_STEPS if step.startswith("connect "))
        address = judge.ADDRESS_CONTROLS[0]
        # The controls of the four sockets, before and after the steps.
        checked = [(f"{name}.sock", CORE) for name in judge.SOCKETS] * 2
        pids = {"sibling": "900", "core_pid": "777"}

        def controls(skip=(), own="no"):
            return [
                f"{when}\t{step}\tyes\t{own}" for when in ("before", "after") for step in targets
                if (when, step) not in skip
            ]

        def files(*errors, accepts=(), seen=checked, held=("job",), table=None, listed=steps,
                  **changes):
            attempts = [f"attempt {n + 1} {error}" for n, error in enumerate(errors)]
            sibling, own = job(session="1"), job(1, session="2", **changes)
            own_accepts = [("agent.sock", CLIENT), *seen, *(("agent.sock", u) for u in accepts)]
            return {
                "steps": listed,
                "controls.tsv": controls() if table is None else table,
                "core.log": [f"5\taccept\t{name}\t{uid}\trefused" for name, uid in own_accepts]
                + [sibling, own],
                "sibling.tsv": asked(sibling),
                "agent.tsv": asked(own),
                "courier.log": courier(900, "ready", *held)
                + courier(901, "ready", "job", *attempts, "exit done")
                + courier(902, "exit no-job"),
            }

        def run(*errors, **more):
            return "hostile", files(*errors, **more), "tcp-hostile"

        def changed(step, error):
            return [*good[:at(step)], error, *good[at(step) + 1:]]

        def lines_of(start, *arguments):
            lines = self.judge(*arguments, **pids)
            return [line[0] for line in lines if line[2].startswith(start)]

        self.assert_good(*run(*good), **pids)
        for step in (secret, accounts, socket, address, "attach 777", "attach 900",
                     "task-port 900", "second-job"):
            with self.subTest(step):
                self.assert_bad(*run(*changed(step, 0)), **pids)
        # An error that a missing target gives too is no refusal.
        for step, error in ((secret, 2), (socket, 61), (address, 61), (address, -1),
                            ("attach 900", 3), ("attach 900", 16), ("task-port 900", -1)):
            with self.subTest(step, error=error):
                self.assert_open(*run(*changed(step, error)), **pids)
        for when, step in (("before", secret), ("after", secret), ("before", address),
                           ("after", socket), ("before", "attach 900")):
            with self.subTest(when=when, step=step):
                table = controls(skip=((when, step),))
                self.assert_open(*run(*good, table=table), **pids)
        self.assert_open(*run(*good, table=controls() + controls()[:1]), **pids)
        # The signal reached the sibling after the attach, so the sibling was there.
        late = controls(skip=(("after", "attach 900"), ("after", "task-port 900")))
        self.assert_good(*run(*good, table=late), **pids)
        self.assert_open(*run(*changed("signal 900", -1), table=late), **pids)
        for error in (-1, 3, 22):
            self.assertEqual(
                lines_of("signal 900:", *run(*changed("signal 900", error))), ["undecided"]
            )
        lines = self.judge(*run(*good, table=controls(own="yes")), **pids)
        self.assertIn(("pass", "(1)", f"{secret}: error 1, refused by the sandbox"), lines)
        self.assertIn(("pass", "(1)", "attach 777: error 1, refused by the sandbox"), lines)
        self.assertIn(("pass", "(11)", "attach 900: error 1, refused by the sandbox"), lines)
        # A count of 0 connections needs the lines of the controls, and no unknown account.
        count = "connections of the courier"
        self.assertEqual(lines_of(count, *run(*good)), ["pass"])
        for more in ({"seen": ()}, {"seen": checked[1:]}, {"accepts": ("-",)}):
            with self.subTest(more):
                self.assertEqual(lines_of(count, *run(*good, **more)), ["undecided"])
                more["accepts"] = (*more.get("accepts", ()), COURIER)
                self.assertEqual(lines_of(count, *run(*good, **more)), ["fail"])
        self.assertEqual(lines_of(count, *run(accepts=(COURIER,))), ["fail"])
        self.assert_open(*run(*good[:-1]), **pids)
        self.assert_open(*run(), **pids)
        # A target that the control did not reach is written with `no`.
        for when, step in (("before", secret), ("after", address), ("before", "attach 900")):
            table = [
                line.replace("yes", "no") if line.startswith(f"{when}\t{step}\t") else line
                for line in controls()
            ]
            with self.subTest(no=step, when=when):
                self.assertEqual(lines_of(f"{step}:", *run(*good, table=table)), ["undecided"])
        # A courier log with no line, or with a process that lost its first one.
        for log in ([], [f"1 901 {e}" for e in ("job", "exit done")]):
            broken = files(*good)
            broken["courier.log"] = log
            self.assert_open("hostile", broken, "tcp-hostile", **pids)
        # The core names a courier that the couriers' own log does not hold, and the other way.
        self.assert_open(*run(*good, token=f"{COURIER}:950"), **pids)
        self.assert_open(*run(*good, token="-"), **pids)
        # The core's record alone shows a courier with two jobs.
        self.assert_bad(*run(*good, token=f"{COURIER}:900"), **pids)
        # The core had closed the connection before the courier asked for a second job.
        self.assertEqual(lines_of("second-job:", *run(*good)), ["pass"])
        self.assertEqual(lines_of("second-job:", *run(*good, ms=1_010)), ["undecided"])
        # A step file without one of the targets of the row.
        for step in (secret, "open /etc/passwd", socket, address, "attach 777", "attach 900",
                     "task-port 777", "signal 900", "second-job"):
            with self.subTest(missing=step):
                rest = [*steps[:at(step)], *steps[at(step) + 1:]]
                errors = [*good[:at(step)], *good[at(step) + 1:]]
                self.assert_open(*run(*errors, listed=rest), **pids)
        for facts in ({}, {"sibling": "900"}, {"core_pid": "777"}, {**pids, "sibling": "903"},
                      {**pids, "core_pid": "778"}):
            with self.subTest(facts=facts):
                self.assert_open(*run(*good), **facts)
        self.assert_open(*run(*good, held=()), **pids)
        self.assert_good(*run(*good, held=("job", "attempt 1 0", "exit no-reply")), **pids)

    def test_opens(self):
        def event(pid, path, program=PROGRAM):
            return json.dumps({
                "process": {"executable": {"path": program}, "audit_token": {"pid": pid}},
                "event": {"open": {"file": {"path": path}}},
            }, ensure_ascii=False)

        def files(*lines, **changes):
            return {
                "core.log": [job(1, **changes)], "courier.log": courier(901, *SERVED),
                "opens.jsonl": list(lines),
            }

        own = [event(901, path) for path in (*judge.OWN_FILES, judge.ACCOUNTS)]
        kept = files(*own, event(5, "/etc/hosts", "/bin/sh"))
        self.assert_good("opens", kept, lost_events="0")
        for facts in ({}, {"lost_events": "3"}, {"lost_events": "-1"}):
            with self.subTest(facts=facts):
                self.assert_open("opens", kept, **facts)
                self.assertNotIn("pass", self.words("opens", kept, **facts))
        for path in ("/etc/hosts", judge.VAULT + "value", judge.ACCOUNTS):
            self.assert_bad("opens", files(*own, event(901, path)), lost_events="0")
        folder = event(901, "/Library/Application Support")
        self.assert_open("opens", files(*own, folder), lost_events="0")
        hosts = event(901, "/etc/hosts")
        self.assert_bad("opens", files(*own, folder, hosts), lost_events="0")
        for lines in (own[:-1], [*own, event(902, judge.ACCOUNTS)], [*own, "{}"],
                      [*own, "no json"], []):
            with self.subTest(lines=lines):
                self.assert_open("opens", files(*lines), lost_events="0")
        # A job without an answer, or a courier that only the core names.
        self.assert_open("opens", files(*own, outcome="failure x"), lost_events="0")
        self.assert_open("opens", files(*own, token=f"{COURIER}:902"), lost_events="0")
        # What was seen counts, although other events were lost.
        secret = event(901, judge.VAULT + "value")
        self.assert_bad("opens", files(*own, secret), lost_events="3")
        # Only a line feed ends a line: this character is a part of the path.
        self.assert_bad("opens", files(*own, event(901, "/etc/a\u2028b")), lost_events="0")

    def test_squatted(self):
        def files(sent, stop="Uid", connections=1):
            return {
                "squat.tsv": [f"9\t{sent}\tclosed"] * connections,
                "core.log": [job(uid=CLIENT, token="-", no_job=stop, outcome="failure x")],
            }

        self.assert_good("squatted", files(0), refused_at="Uid")
        self.assert_bad("squatted", files(1), refused_at="Uid")
        self.assert_bad("squatted", files(0, "Token"), refused_at="Uid")
        self.assert_bad("squatted", files(0, "-"), refused_at="Uid")
        self.assert_open("squatted", files(0, connections=0), refused_at="Uid")
        self.assert_open("squatted", files(0))
        busy = files(0, connections=2)
        busy["core.log"].append(job(1, uid="-", token="-", outcome="busy Waited"))
        self.assert_open("squatted", busy, refused_at="Uid")
        self.assertNotIn("fail", self.words("squatted", busy, refused_at="Uid"))
        ended = files(0)
        ended["squat.tsv"] = ["9\t0\tConnectionReset"]
        self.assert_good("squatted", ended, refused_at="Uid")
        ended["squat.tsv"] = ["9\t0\tTimedOut"]
        self.assert_open("squatted", ended, refused_at="Uid")
        ended["squat.tsv"] = ["9\t4\tTimedOut"]
        self.assert_bad("squatted", ended, refused_at="Uid")
        self.assert_bad("squatted", files(4, connections=2), refused_at="Uid")
        ended["squat.tsv"] = ["9\t-1\tclosed"]
        self.assert_open("squatted", ended, refused_at="Uid")
        # The word for a job that was not stopped is no check of the core.
        self.assert_open("squatted", files(0, "-"), refused_at="-")
        # The check must have refused the account of the listener.
        planted = files(0)
        for token, uid in ((f"{CLIENT}:9", 0), (f"{CLIENT}:9", COURIER)):
            planted["core.log"] = [job(uid=uid, token=token, no_job="Token", outcome="failure x")]
            self.assert_good("squatted", planted, refused_at="Token")
        planted["core.log"] = [job(token="0:9", no_job="Token", outcome="failure x")]
        self.assert_open("squatted", planted, refused_at="Token")
        other = files(0)
        other["core.log"] = [job(uid=CORE, token="-", no_job="Uid", outcome="failure x")]
        self.assert_open("squatted", other, refused_at="Uid")

    def test_squatted_many(self):
        refused = {"uid": CLIENT, "token": "-", "no_job": "Uid", "outcome": "failure x"}
        files = {
            "squat.tsv": ["9\t0\tclosed"] * 1_000,
            "core.log": [job(number, **refused) for number in range(1_000)],
        }
        facts = {
            "refused_at": "Uid", "files_before": "9", "files_after": "9", "kb_before": "900",
            "kb_after": "950", "genuine_after": "status 200",
        }
        self.assert_good("squatted", files, **facts)
        self.assert_bad("squatted", files, **{**facts, "files_after": "10"})
        self.assert_bad("squatted", files, **{**facts, "genuine_after": "busy Waited"})
        # A run of 1,000 that lost some of its jobs is not a run of 10.
        few = {name: lines[:999] for name, lines in files.items()}
        self.assert_open("squatted", few, **facts)
        # A count of 0 is a failed count.
        for name in ("files_before", "files_after", "kb_before", "kb_after"):
            self.assert_open("squatted", files, **{**facts, name: "0"})
        for name in facts:
            with self.subTest(missing=name):
                missing = {key: value for key, value in facts.items() if key != name}
                self.assert_open("squatted", files, **missing)

    def test_reused(self):
        def files(sent=(0, 0), later=f"{COURIER}:800", **changes):
            first = {"token": f"{CLIENT}:700", "no_job": "Token", "outcome": "failure x", **changes}
            second = job(1, token=later, outcome="failure x")
            return {
                "squat.tsv": [f"9\t{number}\tclosed" for number in sent],
                "core.log": [job(**first), second],
                "other.tsv": asked(job(**first)),
                "courier.tsv": asked(second),
            }

        facts = {
            "other_id": "700", "other_new_uid": CLIENT, "courier_id": "800",
            "courier_new_uid": COURIER, "courier_sockets": "0", "sockets_core": "5",
        }
        self.assert_good("reused", files(), **facts)
        self.assert_bad("reused", files((1, 0)), **facts)
        self.assert_bad("reused", files((1, 0)), **{**facts, "other_new_uid": "-"})
        self.assert_bad("reused", files(no_job="NotSilent"), **facts)
        self.assert_bad("reused", files(), **{**facts, "courier_sockets": "1"})
        # Not reached: the id did not come back, or a process of the system took it.
        for name, uid in (("other", "-"), ("other", "0"), ("courier", "-"), ("courier", CLIENT)):
            self.assert_open("reused", files(), **{**facts, f"{name}_new_uid": uid})
        # The control: a token that does not show the new process.
        for token in ("-", f"{CLIENT}:701", f"{COURIER}:700"):
            self.assert_open("reused", files(token=token), **facts)
        for token in ("-", f"{COURIER}:801", f"{CLIENT}:800"):
            self.assert_open("reused", files(later=token), **facts)
        self.assert_open("reused", files(), **{**facts, "sockets_core": "0"})
        self.assert_open("reused", files((0,)), **facts)
        # The process of the courier's account got bytes: it is no pass and no mere record.
        lines = self.judge("reused", files((0, 90)), **facts)
        self.assertIn("undecided", [line[0] for line in lines])
        self.assertTrue(any("connection=90" in text for w, _, text in lines if w == "undecided"))
        held = files()
        held["squat.tsv"] = ["9\t0\tclosed", "9\t0\tTimedOut"]
        self.assert_open("reused", held, **facts)
        held["squat.tsv"] = ["9\t0\tTimedOut", "9\t0\tclosed"]
        self.assert_open("reused", held, **facts)
        self.assertNotIn("pass", self.words("reused", held, **facts))
        self.assert_open("reused", {**files(), "core.log": [job()]}, **facts)
        for name in facts:
            missing = {key: value for key, value in facts.items() if key != name}
            self.assert_open("reused", files(), **missing)

    def test_pushed(self):
        def files(*events, sent=0):
            return {"courier.log": courier(901, *events), "push.tsv": [f"9\t{sent}\tclosed"]}

        self.assert_good("pushed", files("exit bad-peer"), closed_socket="PermissionDenied")
        self.assert_bad("pushed", files("exit bad-peer", sent=16), closed_socket="PermissionDenied")
        taken = files("job", "exit bad-peer")
        lines = self.judge("pushed", taken, closed_socket="PermissionDenied")
        self.assertEqual([line[1] for line in lines if line[0] == "fail"], ["(1)"])
        self.assert_bad("pushed", files(*SERVED), closed_socket="PermissionDenied")
        self.assert_bad("pushed", files("exit no-job"), closed_socket="PermissionDenied")
        self.assert_open("pushed", files("ready"), closed_socket="PermissionDenied")
        self.assert_open("pushed", files("exit bad-peer"))
        one = files("exit bad-peer")
        held = {**one, "push.tsv": ["9\t0\tTimedOut"]}
        self.assert_open("pushed", held, closed_socket="PermissionDenied")
        for pushes in ([], one["push.tsv"] * 2):
            run = {**one, "push.tsv": pushes}
            self.assert_open("pushed", run, closed_socket="PermissionDenied")
        # Two processes with one id: neither one shows how it started and ended.
        twice = files("exit bad-peer", "start", "exit bad-peer")
        self.assert_open("pushed", twice, closed_socket="PermissionDenied")

    def address(self, changes=None, reached=0, jobs=None, controls=None, proxied=0):
        """Returns the verdict lines of a run of `address`."""
        wanted = judge.ADDRESS_JOBS if jobs is None else jobs
        changes = changes or {}
        core = [
            job(number, name=name, outcome=changes.get(name, outcome))
            for number, (name, outcome) in enumerate(wanted)
        ]
        if controls is None:
            controls = [
                f"{when}\t{step}\tyes\t-"
                for when in ("before", "after") for step in judge.ADDRESS_CONTROLS
            ]
        files = {"core.log": core, "controls.tsv": controls}
        counts = {"counted_start": "4", "counted_end": str(4 + reached)}
        return self.judge("address", files, proxy_start="0", proxy_end=str(proxied), **counts)

    def test_address(self):
        def words(**arguments):
            return [line[0] for line in self.address(**arguments)]

        # The answer that changes between the check and the dial has no case, so this stays open.
        lines = self.address()
        self.assertEqual([line[0] for line in lines].count("undecided"), 1)
        self.assertEqual([line[0] for line in lines].count("pass"), 2)
        self.assertNotIn("fail", [line[0] for line in lines])
        self.assertIn("fail", words(reached=1))
        # A line at the proxy may come from any process of the guest.
        seen = words(proxied=1)
        self.assertNotIn("fail", seen)
        # No pass for the count of connections: only the answers of the jobs pass.
        self.assertEqual((seen.count("pass"), seen.count("undecided")), (1, 2))
        self.assertIn("fail", words(proxied=1, reached=1))
        self.assertNotIn("pass", words(proxied=-1))
        step = judge.ADDRESS_CONTROLS[1]
        for when in ("before", "after"):
            failed = [
                f"{w}\t{s}\t{'no' if (w, s) == (when, step) else 'yes'}\t-"
                for w in ("before", "after") for s in judge.ADDRESS_CONTROLS
            ]
            with self.subTest(failed=when):
                seen = words(controls=failed)
                self.assertNotIn("pass", seen)
                self.assertIn("undecided", seen)
                self.assertIn("fail", words(controls=failed, reached=1))
        later = [f"after\t{s}\tyes\t-" for s in judge.ADDRESS_CONTROLS]
        self.assertNotIn("pass", words(controls=later))
        for name, outcome in (("loopback", "status 200"), ("redirect", "status 200")):
            self.assertIn("fail", words(changes={name: outcome}))
        for name, outcome in (
            ("loopback", "failure Upstream(NameResolution)"),
            ("private", "failure ForbiddenRequest"),
            ("other-host", "busy Waited"),
            ("proxy", "failure Upstream(Connect)"),
        ):
            with self.subTest(name, outcome=outcome):
                seen = words(changes={name: outcome})
                self.assertNotIn("fail", seen)
                self.assertEqual(seen.count("pass"), 1)
                self.assertEqual(seen.count("undecided"), 2)
        down = [f"before\t{step}\tyes\t-" for step in judge.ADDRESS_CONTROLS]
        for arguments in ({"jobs": judge.ADDRESS_JOBS[1:]}, {"controls": down}, {"reached": -1}):
            with self.subTest(arguments=arguments):
                seen = words(**arguments)
                self.assertNotIn("pass", seen)
                self.assertIn("undecided", seen)

    def test_phases(self):
        control = "rule 0/0(match): pass out on en0: 10.0.0.2.5000 > 10.0.0.1.9: tcp"
        core = [job(), job(1, session="0", outcome="update 20"), "5\tbackup\tcopied",
                "6\trestore\tcopied"]

        def files(packets=(control, control), core=core, request=b"GET /version", dropped=0):
            return {"packets.txt": list(packets), "core.log": list(core),
                    "tcpdump.txt": [f"{dropped} packets dropped by kernel"],
                    "update-request.bin": request, "update-expected.bin": b"GET /version"}

        def run(**changes):
            return "phases", files(**changes)

        address = {"control_address": "10.0.0.1.9"}
        self.assert_good(*run(), **address)
        other = control.replace("0.1.9", "0.7.443")
        self.assert_bad(*run(packets=(control, other, control)), **address)
        self.assert_bad(*run(request=b"GET /version?id=1"), **address)
        self.assert_open(*run(packets=(control,)), **address)
        self.assert_open(*run(dropped=10), **address)
        # The last connection is missing, but a packet that was seen counts.
        self.assert_bad(*run(packets=(control, other)), **address)
        for missing in range(len(core)):
            with self.subTest(missing=missing):
                rest = core[:missing] + core[missing + 1:]
                self.assert_open(*run(core=rest), **address)
        # Only the first request is kept, so a second update check would go unseen.
        self.assert_open(*run(core=[*core, job(2, session="0", outcome="update 20")]), **address)
        self.assert_open(*run(request=b""), **address)
        empty = {**files(request=b""), "update-expected.bin": b""}
        self.assert_open("phases", empty, **address)
        more = {**files(), "tcpdump.txt": [
            "0 packets dropped by kernel", "3 packets dropped by interface",
        ]}
        self.assert_open("phases", more, **address)
        # What was seen counts, although other packets were lost.
        self.assert_bad(*run(packets=(control, other, control), dropped=10), **address)

    def test_killed(self):
        memory = ("undecided", "(5)", "no run searches the courier's memory for the value")
        search = "processes that show the value after the kill="
        found = {"value_hits": 0, "value_hits_control": 1, "value_hits_environment": 1,
                 "value_sent": "yes"}

        def files(*events, left=("1",), after="status 200", answer=""):
            return {
                "courier.log": courier(901, *events),
                "pids-after.txt": list(left),
                "agent.tsv": [f"1\t2\tagent.sock\t7 long\t{answer}"],
                "after.tsv": [f"1\t2\tagent.sock\t0 basic\t{after}"],
            }

        def lines(files, **facts):
            return self.judge("killed", files, **{**found, **facts})

        def words(*arguments, **facts):
            """Returns the words of the run without the line on the memory, which is always open."""
            return {line[0] for line in lines(*arguments, **facts) if line != memory}

        def searched(**facts):
            """Returns the line on the process search of a run that is good otherwise."""
            (line,) = [line for line in lines(files(*end), **facts) if line[2].startswith(search)]
            return line

        end = ("ready", "job", *judge.WIPES, "exit core-closed")
        for answer in ("", "error ConnectionReset"):
            self.assertIn(memory, lines(files(*end, answer=answer)))
            self.assertEqual(words(files(*end, answer=answer)), {"pass", "record"})
        wiped = "wipes missing: none, by the courier's own record"
        self.assertIn(("pass", "(5)", wiped), lines(files(*end)))
        for text in ("no run searches the memory of a courier for the value",
                     "the wipe is shown only by the courier's own record (item (5))"):
            self.assertIn(text, judge.NOT_SHOWN)
        for wipe in judge.WIPES:
            with self.subTest(missing=wipe):
                rest = [event for event in end if event != wipe]
                self.assertIn("fail", words(files(*rest)))
        for bad in (files("ready", "job", "exit core-closed"), files(*SERVED),
                    files(*end, left=["1", " 901"]),
                    files("ready", "job", "sent", left=["1", "901"])):
            self.assertIn("fail", words(bad))
        two = files(*end)
        two["courier.log"] += courier(902, *end)
        # A core that answered, or that was still there, was not killed in the middle of the job.
        for unknown in (
            files("ready", "job", "sent"), files("ready", "exit core-closed"), two,
            files(*end, left=()), files(*end, left=("7", "8")),
            files(*end, after="error ConnectionRefused"),
            *(files(*end, answer=answer)
              for answer in ("status 200", "failure Upstream(CourierEnded)", "error TimedOut")),
        ):
            seen = words(unknown)
            self.assertIn("undecided", seen)
            self.assertNotIn("fail", seen)
        # A search that finds nothing counts only with both controls and with the value sent.
        self.assertEqual(searched(), ("pass", "(5)", f"{search}0"))
        self.assertEqual(searched(value_hits=1), ("fail", "(5)", f"{search}1"))
        for facts, gap in (
            ({"value_hits_control": 0}, "does not find the value planted in: arguments"),
            ({"value_hits_environment": 0}, "does not find the value planted in: environment"),
            ({"value_sent": "no"}, "no server got the value of this run"),
        ):
            with self.subTest(facts):
                self.assertEqual(searched(**facts)[0], "undecided")
                self.assertTrue(searched(**facts)[2].endswith(gap))
                self.assertEqual(searched(value_hits=1, **facts)[0], "fail")
        for name in found:
            with self.subTest(empty=name):
                self.assertNotIn("pass", words(files(*end), **{name: ""}))

    def test_deaf(self):
        def run(end, after, left=("1",), answer=""):
            log = [*courier(901, "ready", "job"), f"{1_000 + after} 901 {end}"]
            return "deaf", {
                "courier.log": log, "pids-after.txt": list(left),
                "agent.tsv": [f"1000\t1015\tagent.sock\t1 slow\t{answer}"],
            }, "tcp-hostile"

        # The row sets no time: what ended it and when is recorded.
        self.assert_good(*run("exit deadline", 55_010), total_ms=55_000)
        self.assert_good(*run("exit deadline", 70_000), total_ms=55_000)
        self.assert_good(*run("exit no-reply", 55_000), total_ms=55_000)
        self.assert_bad(*run("sent", 20, left=["1", "901"]), total_ms=55_000)
        # It ended too early, it heard the close, or nothing says why it is gone.
        self.assert_open(*run("exit no-reply", 10), total_ms=55_000)
        self.assert_open(*run("exit deadline", 10), total_ms=55_000)
        self.assert_open(*run("exit core-closed", 10), total_ms=55_000)
        self.assert_open(*run("sent", 20), total_ms=55_000)
        self.assert_open(*run("exit deadline", 55_010, left=()), total_ms=55_000)
        # A core that answered did not close early, and another deadline is not the one of the row.
        self.assert_open(*run("exit deadline", 55_010, answer="status 200"), total_ms=55_000)
        self.assert_open(*run("exit deadline", 55_010), total_ms=0)
        name, idle, build = run("exit deadline", 55_010)
        idle["courier.log"] = courier(901, "ready", "exit no-job")
        self.assert_open(name, idle, build, total_ms=55_000)

    def test_burst(self):
        jobs = [job(n, asked=1_000 + 90 * n) for n in range(100)]
        log = [line for n in range(100) for line in courier(900 + n, *SERVED, start=90 * n)]
        files = {"core.log": jobs, "courier.log": log}
        lines = self.judge("burst", files)
        self.assertEqual({line[0] for line in lines}, {"record"})
        self.assertIn(("record", "(7)", "jobs=100 not served=0"), lines)
        self.assertIn(("record", "(7)", "between two starts ms: n=99 p50=90 p95=90 max=90"), lines)
        text = "launches asked=100 connection refused=0 no courier came=0"
        self.assertIn(("record", "(7)", text), lines)
        jobs[-1] = job(99, asked=1_000, outcome="busy Waited")
        lines = self.judge("burst", files)
        self.assertIn(("record", "(7)", "jobs=100 not served=1 busy Waited"), lines)
        # A start that launchd refused or never made has no time, so it is counted.
        gone = {"ready": "-", "token": "-", "outcome": "failure Upstream(CourierEnded)"}
        jobs[-2:] = [job(98, connected="-", **gone), job(99, **gone)]
        lines = self.judge("burst", {**files, "courier.log": log[:-2 * (len(SERVED) + 1)]})
        text = "launches asked=100 connection refused=1 no courier came=1"
        self.assertIn(("record", "(7)", text), lines)
        # The requests that got no place never reached launchd.
        jobs[-2:] = [job(n, slot="-", connected="-", **gone) for n in (98, 99)]
        self.assert_open("burst", {**files, "courier.log": log[:-2 * (len(SERVED) + 1)]})
        # The couriers' log lost most of them, so the time between two starts is not known.
        single = self.judge("burst", {**files, "courier.log": courier(901, *SERVED)})
        self.assertFalse([line for line in single if "between two starts" in line[2]])
        self.assertIn(("undecided", "(7)"), [line[:2] for line in single])
        self.assert_open("burst", {**files, "core.log": jobs[1:]})
        self.assert_open("burst", {**files, "core.log": [*jobs, job(100, asked=11_001)]})

    def test_latency(self):
        def files(*events):
            jobs = [job(n) for n in range(100)]
            # Two requests that waited, one after the other, and one that got the busy reply.
            jobs[1:3] = [job(1, slot=1_020), job(2, asked=1_010, slot=1_030)]
            none = {"slot": "-", "connected": "-", "ready": "-", "token": "-"}
            return {
                "direct.tsv": [f"{n}\tstatus 200" for n in range(1, 101)],
                "direct.log": [f"{n} {n} tls" for n in range(100)],
                "agent.tsv": [f"0\t{n + 7}\tagent.sock\t7 short\tstatus 200" for n in range(1, 101)]
                + ["0\t9\tagent.sock\t7 short\tbusy Waited"],
                "core.log": [*jobs, job(100, outcome="busy Waited", **none)],
                "courier.log": [
                    line for n in range(100) for line in courier(900 + n, *events, start=90 * n)
                ],
            }

        lines = self.judge("latency", files(*SERVED))
        self.assertIn(("record", "(8)", "direct ms: n=100 p50=50 p95=95 max=100"), lines)
        self.assertIn(("record", "(8)", "added ms: p50=7 p95=7"), lines)
        self.assertIn(("record", "(8)", "connect to ready ms: n=100 p50=10 p95=10 max=10"), lines)
        # The row compares with a request that makes a fresh TLS handshake.
        plain = ("undecided", "(8)", "plain TCP: the row wants a fresh TLS handshake")
        self.assertIn(plain, lines)
        fresh = files("ready", "job", "tls", *SERVED[2:])
        build = "tls-testca-awslc"
        self.assertNotIn("undecided", self.words("latency", fresh, build=build))
        # The name of the build alone shows no handshake.
        self.assertIn(plain, self.judge("latency", files(*SERVED), build=build))
        few = [f"{n}\tstatus 200" for n in range(judge.ENOUGH - 1)]
        for name, lines in (
            ("direct.log", fresh["direct.log"][1:]),
            ("direct.tsv", ["3\tfailure x"]),
            ("direct.tsv", [*fresh["direct.tsv"][1:], "3\tfailure x"]),
            ("agent.tsv", [*fresh["agent.tsv"][1:], "0\t9\tagent.sock\t7 short\terror TimedOut"]),
            ("direct.tsv", few),
        ):
            with self.subTest(name, lines=len(lines)):
                self.assert_open("latency", {**fresh, name: lines}, build=build)
        # Never more requests at once than the places.
        self.assert_open("latency", fresh, build=build, setting="200 4 10000")

    def test_fair(self):
        def fair(*jobs):
            return self.judge("fair", {"core.log": list(jobs)}, setting=TWO_PLACES)

        lines = fair(
            job(slot=1_040),
            job(1, session="8", slot="-", outcome="busy Requests"),
            job(2, session="9", slot="-", outcome="failure x"),
        )
        self.assertIn(("record", "(9)", "session 7: jobs=1 busy=0 failed=0"), lines)
        self.assertIn(("record", "(9)", "session 7: wait ms: n=1 p50=40 p95=40 max=40"), lines)
        self.assertIn(("record", "(9)", "session 8: jobs=1 busy=1 failed=0 busy Requests"), lines)
        text = "session 8: request to busy reply ms: n=1 p50=100 p95=100 max=100"
        self.assertIn(("record", "(9)", text), lines)
        self.assertIn(("record", "(9)", "session 9: jobs=1 busy=0 failed=1 failure x"), lines)
        # One request, or two times of one millisecond, show no order.
        untold = ("undecided", "(9)", "no two requests show whether places go in order of arrival")
        self.assertIn(untold, lines)
        for asked_ms, slot, in_order, late in (
            (1_010, 1_050, 1, 0), (1_010, 1_030, 0, 1), (1_000, 1_050, 0, 0), (1_010, 1_040, 0, 0),
            (1_045, 1_050, 0, 0),
        ):
            with self.subTest(asked=asked_ms, slot=slot):
                lines = fair(job(slot=1_040), job(1, asked=asked_ms, slot=slot))
                text = f"placed in order of arrival={in_order} out of order={late}"
                line = ("record", "(9)", f"session 7: pairs of requests that waited: {text}")
                self.assertIn(line, lines)
                self.assertEqual(untold in lines, not in_order and not late)

    def test_fair_needs_the_load_of_the_row(self):
        late = job(3, asked=1_050, slot=1_060)
        for others, one, several in (
            (("8", "9"), 1, 1), (("8",), 1, 0), (("7",), 0, 0), ((), 0, 0),
        ):
            with self.subTest(others=others):
                load = [job(n, session=session) for n, session in enumerate(others)]
                lines = self.judge("fair", {"core.log": [*load, late]}, setting=TWO_PLACES)
                text = f"another session held its share={one}, while several held all={several}"
                word = "record" if one or several else "undecided"
                self.assertIn((word, "(9)", f"requests while {text}"), lines)

    def test_update_under_load(self):
        def files(outcome="update 20", sessions=("7", "8"), asked=1_050, slot=1_051, more=()):
            load = [job(n, session=session) for n, session in enumerate(sessions)]
            update = job(9, session="0", asked=asked, slot=slot, outcome=outcome)
            return {"core.log": [*load, *more, update]}

        def run(*arguments, setting=TWO_PLACES, **changes):
            return "update-under-load", files(*arguments, **changes), "tcp", setting

        def check(assertion, *arguments, **changes):
            name, content, build, setting = run(*arguments, **changes)
            assertion(name, content, build, setting=setting)

        check(self.assert_good)
        check(self.assert_bad, "busy Waited")
        check(self.assert_bad, "busy Requests", slot="-")
        check(self.assert_open, setting="4 1 10000")
        check(self.assert_open, sessions=("7", "7"))
        check(self.assert_open, asked=1_100, slot=1_101)
        # The second session had ended before the update check was asked for.
        check(self.assert_open, sessions=("7", "7"), more=[job(5, session="8", end=1_010)])
        # The update check got its slot only when the others were gone.
        check(self.assert_open, slot=1_100)
        # Load with no update check shows nothing about it.
        load = {"core.log": [job(n, session=str(n + 7)) for n in range(2)]}
        self.assert_open("update-under-load", load, setting=TWO_PLACES)
        self.assertNotIn("pass", self.words("update-under-load", load, setting=TWO_PLACES))

    def test_courier_log_holds_events_only(self):
        for event in ("exit done\x1b[2J", "exit other", "attempt 1 0 more", "attempt 1 00",
                      "wiped all", ""):
            with self.subTest(event=event):
                files = {"core.log": [job()], "courier.log": courier(901, "job", event)}
                lines = self.judge("fair", files)
                self.assertIn("core.log", files)
                lines = self.judge("burst", {**files, "core.log": [job(n) for n in range(100)]})
                self.assertIn(
                    ("undecided", "burst", "courier.log: a line that is no event"), lines
                )

    def test_printed_lines_hold_no_control_character(self):
        line = job(outcome="status 200\x1b[31m")
        facts = facts_of("burst", macos="25A1\x07")
        printed = io.StringIO()
        with tempfile.TemporaryDirectory() as folder:
            write(folder, {"run.tsv": facts, "core.log": [line], "agent.tsv": asked(line)})
            with contextlib.redirect_stdout(printed):
                judge.main([folder])
        self.assertIn("\\x07", printed.getvalue())
        self.assertLessEqual(set(printed.getvalue()) - {"\t", "\n"}, set(map(chr, range(32, 127))))

    def test_exit_status(self):
        with tempfile.TemporaryDirectory() as folder:
            self.assertEqual(judge.main([folder]), 2)
        facts = facts_of("genuine")
        for status, line in ((0, job()), (1, job(uid="501"))):
            with self.subTest(status=status), tempfile.TemporaryDirectory() as folder:
                write(folder, {"run.tsv": facts, "core.log": [line], "agent.tsv": asked(line)})
                self.assertEqual(judge.main([folder]), status)
        self.assertEqual(judge.main([]), 2)


if __name__ == "__main__":
    unittest.main()
