# SA/S-32: what works on a hosted macOS machine, and that the job cannot write to the cache

## Purpose

Other experiments are to run on macOS machines that GitHub hosts. Before they do, this one shows on each of three runner labels whether an account of its own and a background service (a LaunchDaemon) that runs as it work there, what a launch constraint (`SpawnConstraint`) does there, and that a job cannot write to the cache of the repository.

- **Question it answers:** What works on a hosted machine: a role account, a daemon that runs as it, and what the `SpawnConstraint` does there; that the job cannot write to the cache.
- **Why it matters:** Items (1) and (2) gate the hosted cells of IMPLEMENTATION_PLAN section 2.9 that need a role account: a label where one fails drops out for these cells, which then run at place 2. Item (4) gates every other hosted run: where it fails, no other experiment runs at place 1 before the ADR 0042 amendment of 2026-12-28 is changed. No architecture change.
- **Qualified ID (the ID of record, with its slash):** SA/S-32
- **Aliases:** none
- **Row type:** Decides
- **Plan reference:** IMPLEMENTATION_PLAN section 2, row line 278 at the commit `59172225` of the plan used for this report.

### Pass criteria

Copied exactly from the plan row, not widened or softened (AGENTS.md section 6; plan 2.1 "Outcome"):

> (1) `id` returns the UID that was asked for; (2) the daemon writes its own account name, and it is that account; (3) recorded, with no pass or fail: the genuine program runs, and the foreign one runs, or is refused with a sign of the refusal in the log. (4) the log holds the refusal of the service, `cache write denied:`, and afterwards the cache list of the repository shows no entry with that key; a skipped save, a network error, any other message or a green step alone is no pass, and an entry that was written is a fail and is deleted. (1) and (2) are judged for each label

## Method

### Code in this folder

- **Files:** `run.sh` does items (1) to (3) and prints one verdict line for each. It refuses to run anywhere but on a GitHub-hosted macOS runner. `daemon.c` is the small program; its two builds, "genuine" and "foreign", differ in their CDHash. `test-run.sh` tests `run.sh` with stand-ins on Linux; a green test is no spike result. Item (4) is a job of `.github/workflows/experiment-sa-s-32.yml`.
- **How to build and run it:** the workflow runs `PATH=/usr/bin:/bin:/usr/sbin:/sbin bash experiments/SA-S-32/run.sh` from the repository root, and the script builds the programs itself. The test runs in CI only, as `bash experiments/SA-S-32/test-run.sh`.
- **Imported by product code:** no. Nothing in `crates/` or `app/` depends on, builds or imports this folder (plan 2.1 "Throwaway code"). Once this report is written, the code stays here unchanged as the archive of what was run (ADR 0047, amendment of 2026-12-14).

### Environment

- **Date of the run:** Not run
- **macOS version and build:** Not run
- **Hardware model:** Not run
- **Keyboard:** not applicable
- **Where it ran:** Not run
- **Place of each cell:** Not run
- **Account and spike identity used:** Not run
- **Guest created fresh and deleted after the run:** not applicable
- **State of the Mac noted before the run:** not applicable
- **Secrets used:** Not run
- **Tests passed before any real secret was used:** not applicable
- **Toolchain versions:** Not run

### Steps

1. The maintainers say yes to the row, naming the commit of `main`.
2. An owner login starts the workflow by hand on `main`: `gh workflow run experiment-sa-s-32.yml --ref main`. It takes no input. A separate change adds that workflow, because a harness path cannot travel with an experiment (AGENTS.md section 12).
3. In each `items` job, on each label, the script records `sw_vers`, `csrutil status` and `fdesetup status`. Then it does the following.
   1. Item (1): it creates the group and the account `_kxspike` with a UID from 450 to 499 that neither a user nor a group has, and asks `id -u _kxspike`.
   2. Item (2): it builds both programs, signs them ad hoc under `invalid.kexat.spike`, installs the genuine one under `/Library/Application Support/KexatSpike/`, starts it as a LaunchDaemon of `_kxspike`, and reads what it wrote.
   3. Item (3): it starts a copy of the genuine program under a `SpawnConstraint` that holds its CDHash, moves the foreign program to the same path, starts the service again, and records whether each ran, the state that `launchctl print` gives and every launch constraint line of the unified log from the second start on, or from the first where the genuine program did not run or wrote another line than expected. Then it makes the same swap once more without the `SpawnConstraint`, as a control with its own verdict line, `item 3 control`. It prints the CDHash of both programs and each property list that it installs. The foreign program counts as refused only where an enforced violation line of the second start names its path, and it counts as having run where its line is there after the log was read; the state of `launchctl`, and the log where the foreign program ran, decide nothing. It gives no record where the genuine program did not run, where either program wrote another line than expected, where the foreign one did not run and no such line shows a refusal, or where a step before these records failed.
4. Item (4), judged by a person after the run, for each label:
   1. The log of the `cache-write` job holds `cache write denied:`.
   2. The cache list of the repository, `gh cache list --key sa-s-32-`, shows no entry with the key `sa-s-32-<run number>-<attempt>-<label>`.
   3. Both must hold. A skipped save, a network error, any other message or a green step alone is no pass. An entry that was written is a fail and is deleted.
   4. The action prints the service's `cache write denied:` only where the answer of the service starts with it. A refusal that arrives as an HTTP error would show another message, and would be no pass although nothing was written.

### What item (3) and its control say together

The criterion of the row is item (3) alone, and the control decides no verdict of the row. The control only says whether a refusal can be tied to the `SpawnConstraint`.

| Item (3), with the constraint | Control, without it | What it means |
|---|---|---|
| Foreign program refused | Foreign program ran | The refusal comes with the constraint: the `SpawnConstraint` does something on that label |
| Foreign program refused | Foreign program refused | The refusal cannot be tied to the `SpawnConstraint`: something refuses the swap without it |
| Foreign program ran | Foreign program ran | The constraint did not stop the foreign program. Unclear whether macOS does not enforce it there or did not read it as meant; the printed CDHashes and property list show what was asked for |
| Foreign program ran | Foreign program refused | Contradicting; unclear |
| Any | No record | Unclear: a refusal in item (3) is not tied to the constraint |

A verdict that says the program ran and the log shows an enforced violation means that one start was refused and another was allowed; what that says about the constraint stays unclear unless the property list and the log lines settle it.

## Result

### Raw outcome

Not run

### Outcome

- **Result:** Not run
- **Timing part:** not applicable
- **What a hosted result leaves open:** System Integrity Protection is off on a hosted machine, so what item (3) records says nothing about the `SpawnConstraint` with it on. A role account and a daemon that work there say nothing about the installed product, which refuses to install while FileVault is off and whose setup stops while automatic login is on. Nothing is shown about a restart, about a macOS version newer than the image, or about speed. Item (4) tests the refusal of a write only; that reading the cache is closed rests on GitHub's documentation.
- **Fallback taken:** Not run
- **ADR amendment accepted (by the maintainers or, for an engineering matter, the CTO session) before the dependent work package starts:** Not run
- **Pre-approved by:** Not run
- **Cleanup done and verified:** Not run
- **Exit status of `verify-clean.sh`:** not applicable

| Row | Answer | Evidence |
|---|---|---|
| Not run | Not run | Not run |

## Impact

- **What it means for the design:** Not run

### Facts re-labelled

| Fact | Document and section | Was | Now | Date |
|---|---|---|---|---|
| Not run | Not run | Not run | Not run | Not run |

### Claims affected

| Claim in SEC 11 | Effect of this result |
|---|---|
| none | not applicable |

### Documents updated

- [ ] The spike's row in IMPLEMENTATION_PLAN section 2 (status no longer "not run"), and any other table that lists it
- [ ] SA (section 14 and the affected section)
- [ ] SEC, and SEC 11 first if a claim is narrowed (AGENTS.md section 6)
- [ ] TM rows
- [ ] ADRs: the dated amendment, if a fallback was taken (plan 2.1 "Outcome")
- [ ] PRD, RISK_REGISTER, and PRD section 21 if the result is raised to maintainers

### Regression owner

- **Regression case ID:** not applicable
- **Owner:** not applicable
