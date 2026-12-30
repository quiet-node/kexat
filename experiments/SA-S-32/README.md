# SA/S-32: what works on a hosted macOS machine, and that the job cannot write to the cache

## Purpose

Other experiments are to run on macOS machines that GitHub hosts. Before they do, this one shows on each of three runner labels whether an account of its own and a background service (a LaunchDaemon) that runs as it work there, what a launch constraint (`SpawnConstraint`) does there, and that a job cannot write to the cache of the repository.

- **Question it answers:** What works on a hosted machine: a role account, a daemon that runs as it, and what the `SpawnConstraint` does there; that the job cannot write to the cache.
- **Why it matters:** Items (1) and (2) gate the hosted cells of IMPLEMENTATION_PLAN section 2.9 that need a role account: a label where one fails drops out for these cells, which then run at place 2. Item (4) gates every other hosted run: where it fails, no other experiment runs at place 1 before the ADR 0042 amendment of 2026-12-28 is changed. No architecture change.
- **Qualified ID (the ID of record, with its slash):** SA/S-32
- **Aliases:** none
- **Row type:** Decides
- **Plan reference:** IMPLEMENTATION_PLAN section 2, row line 278 at the commit `e26defb0` of the plan used for both runs.

### Pass criteria

Copied exactly from the plan row, not widened or softened (AGENTS.md section 6; plan 2.1 "Outcome"):

> (1) `id` returns the UID that was asked for; (2) the daemon writes its own account name, and it is that account; (3) recorded, with no pass or fail: the genuine program runs, and the foreign one runs, or is refused with a sign of the refusal in the log. (4) the log holds the refusal of the service, `cache write denied:`, and afterwards the cache list of the repository shows no entry with that key; a skipped save, a network error, any other message or a green step alone is no pass, and an entry that was written is a fail and is deleted. (1) and (2) are judged for each label

## Method

### Code in this folder

- **Files:** `run.sh` does items (1) to (3) and prints one verdict line for each. It refuses to run anywhere but on a GitHub-hosted macOS runner. `daemon.c` is the small program; its two builds, "genuine" and "foreign", differ in their CDHash. `test-run.sh` tests `run.sh` with stand-ins on Linux; a green test is no spike result. Item (4) is a job of `.github/workflows/experiment-sa-s-32.yml`.
- **How to build and run it:** the workflow runs `PATH=/usr/bin:/bin:/usr/sbin:/sbin bash experiments/SA-S-32/run.sh` from the repository root, and the script builds the programs itself. The test runs in CI only, as `bash experiments/SA-S-32/test-run.sh`.
- **Imported by product code:** no. Nothing in `crates/` or `app/` depends on, builds or imports this folder (plan 2.1 "Throwaway code"). Once this report is written, the code stays here unchanged as the archive of what was run (ADR 0047, amendment of 2026-12-14).

### Environment

- **Date of the run:** 2026-12-30 (both runs)
- **macOS version and build:** label `macos-15`: 15.8.3 (24H241), image `macos-15-arm64` 20261215.0602.1; label `macos-26`: 26.7.3 (25G342), image `macos-26-arm64` 20261215.0569.1; label `xcode-27`: 27.0.1 (26A434), image `xcode-27-arm64` 20261216.0451.1. On all three, `csrutil status` printed `System Integrity Protection status: disabled.` and `fdesetup status` printed `FileVault is Off.`, in the `items` job and in the `cache-write` job.
- **Hardware model:** not printed by any job log. The image names end in `arm64` and the logs name the cloud `MacCloud`.
- **Keyboard:** not applicable
- **Where it ran:** GitHub-hosted runners. Workflow `experiment-sa-s-32`, two runs; no other run of this workflow existed on 2026-12-30 at 10:15:22Z. Both used the runner version 2.338.2, the same images and the same script and workflow files. Run 1: [52704525427](https://github.com/quiet-node/kexat/actions/runs/52704525427), run number 1, event `workflow_dispatch`, ref `refs/heads/main`, commit `e26defb0821d45a50486919ee3ff467b5ef387e4`, started 2026-12-30T07:37:30Z by an owner login. Attempt 1: five jobs ran and succeeded; the job `items (macos-15)` got no machine (no step ran; annotation: "The job was not acquired by Runner of type hosted even after multiple attempts"). Attempt 2: only that job was started again, and it succeeded. Run 2: [52722375844](https://github.com/quiet-node/kexat/actions/runs/52722375844), run number 2, event `workflow_dispatch`, ref `refs/heads/main`, commit `03c37c02561431681c05f7bbb1235383005a63c5`, started 2026-12-30T09:35:03Z by an owner login. Attempt 1: five jobs ran and succeeded; the job `cache-write (macos-26)` got no machine (no step ran; annotation: "The job was not acquired by Runner of type hosted even after multiple attempts"). Attempt 2: only that job was started again, at 09:53Z, and again got no machine (job 163180832746, no step ran). Attempt 3: only that job was started again, the second and last time; job 163189647040 ran from 10:14:27Z to 10:14:33Z and succeeded. A job that got no machine is not a run (ADR 0042, amendment of 2026-12-28).
- **Place of each cell:** place 1 for every cell.
- **The yes to each run:** run 1: the maintainers' yes of 2026-12-29 (PRD PD-174 (g); ADR 0042, amendment of 2026-12-29), with the commit [named in a comment on the ticket](https://github.com/quiet-node/kexat/issues/478#issuecomment-8213821635) before the start; a further yes of 2026-12-30 for [starting the one job again](https://github.com/quiet-node/kexat/issues/478#issuecomment-8215011899). Run 2: the maintainers' yes of 2026-12-30 for one start, with the commit [named in a comment on the ticket](https://github.com/quiet-node/kexat/issues/478#issuecomment-8216603793) before the start; for starting the one job again, on the same commit and at most twice, the maintainers' yes of 2026-12-30 [as recorded on the ticket](https://github.com/quiet-node/kexat/issues/478#issuecomment-8217043721).
- **Account and spike identity used:** on each machine, the role account `_kxspike` (UID 450), prefix `invalid.kexat.spike`, install root `/Library/Application Support/KexatSpike`, two LaunchDaemons in `/Library/LaunchDaemons`; ad hoc signed.
- **Guest created fresh and deleted after the run:** not applicable
- **State of the Mac noted before the run:** not applicable
- **Secrets used:** none; the one saved value is a harmless fixed line that the job writes itself
- **Tests passed before any real secret was used:** not applicable
- **Toolchain versions:** `actions/checkout` v7.0.1 (`3d3c42e5`), `actions/cache/save` v6.1.0 (`55cc8345`). The versions of `clang`, `codesign` and Xcode are not printed by any job log. No Rust, Swift or Go was used.

### Steps

1. The maintainers say yes to the row, naming the commit of `main`.
2. An owner login starts the workflow by hand on `main`: `gh workflow run experiment-sa-s-32.yml --ref main`. It takes no input. A separate change added that workflow, because a harness path cannot travel with an experiment (AGENTS.md section 12).
3. In each `items` job, on each label, the script records `sw_vers`, `csrutil status` and `fdesetup status`. Then it does the following.
   1. Item (1): it creates the group and the account `_kxspike` with a UID from 450 to 499 that neither a user nor a group has, and asks `id -u _kxspike`.
   2. Item (2): it builds both programs, signs them ad hoc under `invalid.kexat.spike`, installs the genuine one under `/Library/Application Support/KexatSpike/`, starts it as a LaunchDaemon of `_kxspike`, and reads what it wrote.
   3. Item (3): it starts a copy of the genuine program under a `SpawnConstraint` that holds its CDHash, moves the foreign program to the same path, starts the service again, and prints the CDHash of the genuine program and each property list that it installs, records whether each ran, the state that `launchctl print` gives and every launch constraint line of the unified log from the second start on, or from the first where the genuine program did not run or wrote another line than expected. The foreign program counts as refused only where an enforced violation line of the second start names its path, and it counts as having run where its line is there after the log was read; the state of `launchctl`, and the log where the foreign program ran, decide nothing. It gives no record where the genuine program did not run, where either program wrote another line than expected, where the foreign one did not run and no such line shows a refusal, or where a step before these records failed.
4. Item (4), judged by a person after the run, for each label:
   1. The log of the `cache-write` job holds `cache write denied:`.
   2. The cache list of the repository, `gh cache list --key sa-s-32-`, shows no entry with the key `sa-s-32-<run number>-<attempt>-<label>`.
   3. Both must hold. A skipped save, a network error, any other message or a green step alone is no pass. An entry that was written is a fail and is deleted.
   4. The action prints the service's `cache write denied:` only where the answer of the service starts with it. A refusal that arrives as an HTTP error would show another message, and would be no pass although nothing was written.

## Result

### Raw outcome

Copied from the job logs, because GitHub deletes them. A green job by itself is no pass.

#### Run 1 (52704525427)

Every job ended with success.

Label `macos-15`, job `items (macos-15)`, attempt 2:

```
ProductVersion:		15.8.3
BuildVersion:		24H241
System Integrity Protection status: disabled.
FileVault is Off.
item 1: PASS _kxspike has the UID 450
the daemon wrote: genuine account=_kxspike uid=450
item 2: PASS the daemon runs as _kxspike
CDHash of the genuine program: 23af5dd550192550cf5cb66e6b792c086429beef
<data>I69d1VAZJVDPXLZua3ksCGQpvu8=</data>
the genuine program wrote: genuine account=_kxspike uid=450
launchctl kickstart ended with status 0
state = not running
runs = 2
last exit code = 0
after the second start the output is: foreign account=_kxspike uid=450
item 3: RECORDED the genuine program ran, the foreign program ran
```

Label `macos-26`, job `items (macos-26)`, attempt 1:

```
ProductVersion:		26.7.3
BuildVersion:		25G342
System Integrity Protection status: disabled.
FileVault is Off.
item 1: PASS _kxspike has the UID 450
the daemon wrote: genuine account=_kxspike uid=450
item 2: PASS the daemon runs as _kxspike
CDHash of the genuine program: 769ee01c3133ab6a167410fa6ebbe4953db56429
<data>dp7gHDEzq2oWdBD6brvklT21ZCk=</data>
the genuine program wrote: genuine account=_kxspike uid=450
launchctl kickstart ended with status 0
state = not running
runs = 2
last exit code = 0
after the second start the output is: foreign account=_kxspike uid=450
item 3: RECORDED the genuine program ran, the foreign program ran
```

Label `xcode-27`, job `items (xcode-27)`, attempt 1:

```
ProductVersion:		27.0.1
BuildVersion:		26A434
System Integrity Protection status: disabled.
FileVault is Off.
item 1: PASS _kxspike has the UID 450
the daemon wrote: genuine account=_kxspike uid=450
item 2: PASS the daemon runs as _kxspike
CDHash of the genuine program: f2361fe52dc33919416c8340568a682c5b5cc3f7
<data>8jYf5S3DORlBbINAVopoLFtcw/c=</data>
the genuine program wrote: genuine account=_kxspike uid=450
launchctl kickstart ended with status 0
state = not running
runs = 2
last exit code = 0
job state = exited
after the second start the output is: foreign account=_kxspike uid=450
item 3: RECORDED the genuine program ran, the foreign program ran
```

The lines above are selected from each log and shown without their indentation; the `<data>` line is the value inside the printed property list. The `macos-26` and `xcode-27` logs also hold two `state = active` lines from `launchctl print`. On each label, the unified log query for "Launch Constraint" since the second start returned its column header and the line of the `log` command itself, which holds the phrase in its arguments, and no other line.

The `cache-write` jobs, attempt 1, each with `Cache mode: none` in its log:

```
##[warning]Failed to save: Unable to reserve cache with key sa-s-32-1-1-macos-15. More details: cache write denied: token has no writable scopes
##[warning]Failed to save: Unable to reserve cache with key sa-s-32-1-1-macos-26. More details: cache write denied: token has no writable scopes
##[warning]Failed to save: Unable to reserve cache with key sa-s-32-1-1-xcode-27. More details: cache write denied: token has no writable scopes
```

The cache list of the repository, read on 2026-12-30 at 09:28:54Z with `gh cache list --key sa-s-32-` and `gh api repos/quiet-node/kexat/actions/caches`, showed no entry: the total count was 0. The run holds no artifact.

#### Run 2 (52722375844)

In the three `items` jobs, attempt 1, the selected lines (macOS version and build, the two status lines, the verdicts, the CDHash and `<data>` values, what each program wrote and the `launchctl` lines) are the same, line for line, as in the block of that label under run 1. The CDHash of the genuine program on each label is the same in both runs. The `state = active` lines of `macos-26` and `xcode-27` and the answer to the unified log query are as in run 1: the column header and the line of the `log` command itself, and no other line.

The `cache-write` jobs: `macos-15` and `xcode-27` in attempt 1, `macos-26` in attempt 3. All three have `Cache mode: none` in their logs and recorded the same version, build and status lines as the `items` job of their label:

```
##[warning]Failed to save: Unable to reserve cache with key sa-s-32-2-1-macos-15. More details: cache write denied: token has no writable scopes
##[warning]Failed to save: Unable to reserve cache with key sa-s-32-2-3-macos-26. More details: cache write denied: token has no writable scopes
##[warning]Failed to save: Unable to reserve cache with key sa-s-32-2-1-xcode-27. More details: cache write denied: token has no writable scopes
```

The two attempts of `cache-write (macos-26)` that got no machine ran no step. The cache list of the repository, read on 2026-12-30 at 10:15:22Z with `gh api repos/quiet-node/kexat/actions/caches`, showed a total count of 0. The run holds no artifact.

### Outcome

Each item, per label, against the pass criteria. The two runs are judged apart, and no result of one run fills a gap of the other.

Run 1:

| Item | `macos-15` | `macos-26` | `xcode-27` |
|---|---|---|---|
| (1) the UID that was asked for | pass | pass | pass |
| (2) the daemon writes its own account name | pass | pass | pass |
| (3) recorded, no pass or fail | genuine ran, foreign ran | genuine ran, foreign ran | genuine ran, foreign ran |
| (4) refusal in the log and no cache entry | pass | pass | pass |

Run 2:

| Item | `macos-15` | `macos-26` | `xcode-27` |
|---|---|---|---|
| (1) the UID that was asked for | pass | pass | pass |
| (2) the daemon writes its own account name | pass | pass | pass |
| (3) recorded, no pass or fail | genuine ran, foreign ran | genuine ran, foreign ran | genuine ran, foreign ran |
| (4) refusal in the log and no cache entry | pass | pass | pass |

- **Result:** pass, from run 2 alone.
  - Run 1 is no result. Every criterion of the row is met on every label, but one condition of the hosted run was not kept: `run.sh` used `dscl` to list the used group IDs as well as the used UIDs. Condition 9 of the ADR 0042 amendment of 2026-12-28 leaves the programs of a hosted run to ADR 0054, and at the commit of that run ADR 0054 (amendment of 2026-12-29) admitted `dscl` only to list the used UIDs and to create the group and the account, each program for the use named and no other. The amendment of 2026-12-30 that adds the listing of group IDs merged after that run had ended, and it does not say that it covers an earlier run. Condition 3 says that a run that breaks any condition of the list gives no pass.
  - Run 2 ran at a commit of `main` that holds the amendment of 2026-12-30. Every criterion of the row is met on every label in that run, item (3) being recorded with no pass or fail.
- **Timing part:** not applicable
- **What a hosted result leaves open:** System Integrity Protection is off on these machines, so what item (3) records says nothing about the `SpawnConstraint` with it on. In item (3) the foreign program ran on all three labels in both runs, and neither run shows why: a constraint that macOS does not enforce here and a constraint that macOS did not understand give the same result. The printed property list lets a reader check the form of the constraint. The CDHash of the foreign program is not printed; the script only checks that the two program files differ in their bytes. The log was read from the second start only, so a first start that was refused and then allowed within the wait would not be seen or named. No later text may cite item (3) as evidence that the constraint works or does not work; that question stays with SA/S-17 (0.1) and F3/S5 (0.2). For item (1), the log does not print the output of `id`; the script prints the verdict only after `id -u _kxspike` returned the UID that it asked for. One UID, 450, was tried. A role account and a daemon that work there say nothing about the installed product, which refuses to install while FileVault is off and whose setup stops while automatic login is on. Nothing is shown about a restart, about a macOS version newer than the image, or about speed. Item (4) tests the refusal of a write only; that reading the cache is closed rests on GitHub's documentation. The cache list was read after each run, so it shows the state at that time.
- **Fallback taken:** none
- **ADR amendment accepted (by the maintainers or, for an engineering matter, the CTO session) before the dependent work package starts:** not applicable
- **Pre-approved by:** not applicable
- **Cleanup done and verified:** yes, 2026-12-30; nothing ran on a Mac of a person, a hosted machine is used once and then destroyed, and the two lines below say what was checked
- **Exit status of `verify-clean.sh`:** not applicable

| Row | Answer | Evidence |
|---|---|---|
| 20, C | yes | Read on 2026-12-30: neither run holds an artifact, the cache list of the repository is empty, and the runs made no test package and no attestation. The run logs stay: the repository is public and they are the raw outcome of this report |
| 21, C | nothing there | Every job log of both runs, this report and the text of its pull request, searched on 2026-12-30 by the author of the report for e-mail addresses, for home folder paths other than that of the runner account and for the name of the computer the report was written on: none. The owner's search with the list of private names (experiments/CLEANUP.md section 2) was not made. The reviewers of the pull request read the report |

## Impact

- **What it means for the design:** nothing changes in the design. A role account and a daemon that runs as it work on the three labels, and the service refused the cache write on each. What IMPLEMENTATION_PLAN section 2.9, First run, asks of SA/S-32 is met: item (4) has passed, so other rows may run at place 1, and items (1) and (2) have passed on each of the three labels, so cells with a role account may run there. Each such run still needs the yes and every other condition of a hosted run, and a cell that rests on the `SpawnConstraint` passes only where System Integrity Protection is enabled, which it is not on these machines. How the constraint behaves stays UNVERIFIED.

### Facts re-labelled

The ADR texts named here are not edited in place; this table records what the runs showed.

| Fact | Document and section | Was | Now | Date |
|---|---|---|---|---|
| A save of a cache entry under `cache-mode: none` in a run of this repository is refused, with the message `cache write denied:` | ADR 0042, amendment of 2026-12-28, Evidence; ADR 0054, amendment of 2026-12-29, Evidence | UNVERIFIED | VERIFIED on the three labels (both runs) | 2026-12-30 |
| A role account with a UID from 450 to 499 works on a hosted machine | ADR 0042, amendment of 2026-12-28, Evidence | UNVERIFIED | VERIFIED for UID 450 on the three labels | 2026-12-30 |
| A hosted macOS machine of these labels runs its jobs as the account `runner` | the guard of `run.sh`; [notes of the cryptography decision](https://github.com/quiet-node/kexat/pull/497#issuecomment-8185098789) | UNVERIFIED | VERIFIED: the guard passed on the three labels | 2026-12-30 |
| How the `SpawnConstraint` behaves with System Integrity Protection off | ADR 0042, amendment of 2026-12-28, Evidence; ADR 0054, amendment of 2026-12-29, Evidence | UNVERIFIED | stays UNVERIFIED: the foreign program ran, and the cause is not shown | not applicable |

### Claims affected

| Claim in SEC 11 | Effect of this result |
|---|---|
| none | not applicable |

### Documents updated

- [ ] The spike's row in IMPLEMENTATION_PLAN section 2 (status no longer "not run"), and any other table that lists it: the row carries no status of its own, so the status sentence at the head of the plan and the line of R-45 in the risk register say that this row has passed, in the pull request that follows the one with this report, since a change to those files stands alone. AGENTS.md section 1 still says that no spike has run; it is a harness path and changes in its own pull request
- [ ] SA (section 14 and the affected section): none needed, no design change
- [ ] SEC, and SEC 11 first if a claim is narrowed (AGENTS.md section 6): none needed, no claim depends on this row
- [ ] TM rows: none needed
- [ ] ADRs: the dated amendment, if a fallback was taken (plan 2.1 "Outcome"): none needed, no fallback was taken
- [ ] PRD, RISK_REGISTER, and PRD section 21 if the result is raised to maintainers: RISK_REGISTER R-45 updated in the same following pull request; nothing added to PRD section 21

### Regression owner

- **Regression case ID:** not applicable
- **Owner:** not applicable
