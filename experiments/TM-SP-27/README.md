# TM/SP-27: Whether another same-user process can read a `kexat run` child's environment; whether `--stdin` avoids it

Status: not run. The code and the method are ready; every field that only a run can fill is empty.

## Purpose

Kexat can hand a secret to a program it starts (`kexat run`). The value travels in that program's environment (a list of named strings every program receives at start) or, with `--stdin`, through its standard input (a stream the program reads). This experiment records who else on the Mac can then see the value.

- **Question it answers:** Whether another same-user process can read a `kexat run` child's environment; whether `--stdin` avoids it. The row's method adds the grandchildren (programs the child starts in turn) and crash reports (files macOS writes when a program crashes).
- **Why it matters:** It decides facts for ADR 0024, WP-4 `kexat run` docs. It is not a pass or fail gate: no result stops the work. The row's fallback cell reads: "Guidance prefers `--stdin` (T-102); wording only". For 0.1 the row gates before its work package (plan 2.8). Environment hand-over exists in 0.1 only for secrets marked visible to agent, and a secret value is never accepted as an argument (ADR 0059 items 10 and 28).
- **Qualified ID (the ID of record, with its slash):** TM/SP-27
- **Aliases:** none
- **Row type:** Decides; guest
- **Plan reference:** IMPLEMENTATION_PLAN section 2.4, row line 224 at the commit `e4e058b` of the plan used to prepare this run.

### Pass criteria

Copied exactly from the plan row, not widened or softened (AGENTS.md section 6; plan 2.1 "Outcome"):

> Decides hand-over guidance and the SEC 11.1 hand-over row

The Method cell of the same row:

> `KERN_PROCARGS2`, `ps -E` on 15, 26, 27; grandchildren; crash reports

THREAT_MODEL section 16, row SP-27:

> `kexat run` exposure: whether another same-user process can read a child's environment (`KERN_PROCARGS2`, `ps -E`) on macOS 15, 26, 27; whether `--stdin` avoids it; grandchild inheritance; crash-report contents. Also confirms the gateway token exposure for T-101.
>
> Decides hand-over guidance and the SEC 11.1 hand-over row

SECURITY_ARCHITECTURE line 652:

> `kexat run` child environment readable by other owner processes; `--stdin`; grandchildren; crash reports
>
> Decides hand-over guidance and the 11.1 hand-over row

**Who decides what from it.** The code draws no conclusion. The security lead and the maintainers use the recorded facts to set the hand-over guidance (ADR 0024, the `kexat run` documentation of WP-4) and the hand-over row of SECURITY_ARCHITECTURE section 11.1, with its 0.1 wording in section 11.3. A change to a claim is made in SECURITY_ARCHITECTURE section 11 first.

## Method

A small child program receives two throwaway values (`CANARY-` and 48 random hex characters), one in its environment and one through a pipe on standard input, and records that it holds both. A second program, the probe, then looks for them. The probe prints only visible or not, and where.

| Case | Child | Values it holds | What is read |
|---|---|---|---|
| `plain` | ad hoc signed, no hardened runtime | environment, standard input | `KERN_PROCARGS2`, `ps -E` |
| `plain-grandchild` | started by `plain`, ad hoc signed, no hardened runtime | what it inherits | its own report, `KERN_PROCARGS2`, `ps -E` |
| `hardened` | ad hoc signed with the hardened runtime | environment, standard input | `KERN_PROCARGS2`, `ps -E` |
| `hardened-grandchild` | started by `hardened`, no hardened runtime | what it inherits | its own report, `KERN_PROCARGS2`, `ps -E` |
| `apple` | `/bin/sleep`, signed by Apple | environment | `KERN_PROCARGS2`, `ps -E` |
| `crash-plain` | crashes on purpose, no hardened runtime | environment, standard input | the crash report |
| `crash-hardened` | crashes on purpose, hardened runtime | environment, standard input | the crash report |

`KERN_PROCARGS2` is a kernel call that returns another program's arguments and environment. The reader is a different process of the same user, as the row asks. A second reader, the existing account `nobody`, repeats every case; it is extra context and not part of the row's words. No account is created.

Verdicts, one per case, reader, route and value:

- `OBSERVED VISIBLE`: at least 16 consecutive characters of the value were found. The prefix `CANARY-` has 7, so it is never enough alone.
- `OBSERVED NOT VISIBLE`: nothing was found, or the system refused the read, and every control passed.
- `INCONCLUSIVE`: an error, a missing report, a skipped part or a failed control. It is never counted as not visible.

Controls: the child must report that it holds the value; the probe must see a known non-secret argument of the same target; the probe and `ps -E` must each see a known text in their own environment; a refusal counts for `nobody` only when root could read the same object just before and, for a live process, when the process is still alive and `nobody` can read a process of its own.

### Code in this folder

- **Files:** `run.sh` is the entry command: it builds, starts the cases and calls the probe. `admin-other-user.sh` is the part for `nobody`, started by a person as root in the guest. `target.c` is the child and grandchild. `probe.c` is the reader. `test-scripts.sh` checks the two scripts with stub programs and is not part of a run.
- **How to build and run it:** `./run.sh` in this folder builds and runs everything; there is no separate build command. It builds into a new directory `~/invalid.kexat.spike.tm-sp-27.XXXXXX` in the guest user's home, which also holds the raw output `raw.txt`.
- **Imported by product code:** no. Nothing in `crates/` or `app/` depends on, builds or imports this folder (plan 2.1 "Throwaway code"). Once this report is written, the code stays here unchanged as the archive of what was run (ADR 0047, amendment of 2026-12-14).

### Environment

The row names macOS 15, 26 and 27. The first run uses the newest guest the host can run, and the row stays open until it is rerun on each named version (PRD OQ-130). The row has no timing criterion (PRD OQ-107).

- **Date of the run:**
- **macOS version and build:**
- **Hardware model:**
- **Keyboard:** not applicable
- **Where it ran:** guest, as the plan row is marked (PD-98). Guest tool and version, and output of `csrutil status`:
- **Account and spike identity used:** the guest's own user account and, for the extra reader, the existing account `nobody`. Spike identifier prefix `invalid.kexat.spike`; ad hoc signed (PD-47). Role accounts, install root, socket paths, keychain identifier: none used.
- **Guest created fresh and deleted after the run:**
- **State of the Mac noted before the run:**
- **Secrets used:** generated throwaway values only
- **Tests passed before any real secret was used:** not applicable, none used
- **Toolchain versions:**

### Steps

**Before step 1,** the owner writes the private note that [CLEANUP.md](../CLEANUP.md) section 2 describes. The checks after the run compare with it.

Expected time: about 10 minutes, plus creating the guest and installing the tools. Use the Terminal app on the guest's own screen, not a remote login, because macOS chooses the crash report directory by how the program was started; `run.sh` stops in an SSH session.

1. A person, on the host in the separate test account: create the guest with UTM, with a guest user that is an administrator of the guest. Generate the password of the guest's administrator account in the Terminal of the test account with `echo "throwaway-$(openssl rand -hex 6)"`, and use exactly that password, not one of your own. (Guest creation time.)
2. A person, in the guest: `xcode-select --install`, then accept the dialog. This installs `git` and `clang`. (About 10 minutes, once.)
3. Anyone in the guest: `git clone https://github.com/quiet-node/kexat.git ~/kexat`, then `git -C ~/kexat checkout <commit of this folder>`. Nothing is shared from the host. (1 minute.)
4. Anyone in the guest: `cd ~/kexat/experiments/TM-SP-27 && ./run.sh`. The tester sees the macOS version, `System Integrity Protection status: enabled.`, then one line per check. The crash part waits up to 3 minutes for each report. (2 to 7 minutes.)
5. The person as administrator, in a second Terminal window, when `run.sh` asks for it: type the command that `run.sh` prints. It has the form `sudo '<folder>/admin-other-user.sh' '<output directory>' | tee '<output directory>/other-user.txt'`. It must end with `other-user part complete`; a case whose probe failed shows as INCONCLUSIVE. (1 minute.) Leaving it out makes only the `nobody` lines INCONCLUSIVE.
6. Anyone in the guest: press Return in the first window. `run.sh` prints the lines of the second part and the path of `raw.txt`, then ends its child programs.
7. Anyone in the guest: read `raw.txt` and copy it into "Raw outcome" below, without the guest user's name. It holds no value. The `.env` and `.stdin` files in its directory do hold the throwaway values. Copy no other file from there.
8. The owner cleans up: rows 1 to 4 of [CLEANUP.md](../CLEANUP.md) section 3 first, then delete the guest (row 5), then the other rows that name a guest run, and last its section 5. Deleting the guest removes only what the run made inside it. In the guest are the values, the crash reports and the programs.

If `run.sh` is stopped early, its child programs end by themselves within one hour.

### Facts this method relies on

| Fact | Label |
|---|---|
| `KERN_PROCARGS2` refuses a caller with another uid unless it is root, and leaves out the environment when the target carries the code-signing flag `CS_RESTRICT`, SIP is on, the target is not the caller and the caller lacks an Apple private entitlement. | VERIFIED as source text only (`bsd/kern/kern_sysctl.c`, tags `xnu-11417.140.69` and `xnu-12377.121.6`, 2026-12-22). How each macOS version behaves is what the run records. |
| Which of the three kinds of child carry `CS_RESTRICT`. | UNVERIFIED; the run shows the effect. |
| `ps` is set-uid root, and shows an environment with `-E` only to root or to the user that owns the process. | VERIFIED (`ls -l /bin/ps` on macOS 27; `ps/print.c`, tag `adv_cmds-237`, 2026-12-22) |
| `ps -E` shows the environment, and `ps` does not cut its lines when its output is not a terminal. | VERIFIED (`man ps` on macOS 27, 2026-12-22) |
| Crash reports of programs in the user's session go to `~/Library/Logs/DiagnosticReports/`, those of system processes to `/Library/Logs/DiagnosticReports`. | VERIFIED as documented (`man ReportCrash`, 2026-12-22) |
| The report's file name holds the program name, the report holds `"pid"`, and it appears within 3 minutes. | UNVERIFIED; if one is false, the crash lines are INCONCLUSIVE. |
| `codesign -s - -o runtime` sets the hardened runtime on an ad hoc signature. | Checked by `run.sh` before any case starts. |

### Limits

- The environment control of `KERN_PROCARGS2` and `ps -E` reads the reader's own process, which the kernel never hides from itself. That the reader can see the environment of another process shows only where another case, such as `plain`, is VISIBLE by the same route. If no case is, a "not visible" line does not tell a hidden environment from a reader that cannot see any.
- The child is started by a shell and not by `kexat run`, which does not exist yet. The values reach it by the same two routes.
- "Not visible" for standard input covers the routes named here only. Another program that opens the pipe, the child's memory or its files is not tested.
- The grandchild starts after its parent has read standard input to the end. A parent that leaves input unread passes the open stream on, and a parent that copies the value onward discloses it; neither is tested.
- The crash part covers one kind of crash, a write to an invalid address. The search looks for text; a value that a report holds as numbers, for example in processor registers, is not found.
- `nobody` is an ordinary unprivileged account. An administrator account can have more access to crash reports, so the run also records the access rules of the report and the members of the group `_analyticsusers`.
- The sentence "Also confirms the gateway token exposure for T-101." stays open after this run. The gateway is a day-two item that is design only (ADR 0021), so no gateway and no token exist to test. The nearest case is the environment value of `plain` and `hardened`, read by the same user: T-101 places the token in shell environments. It is a stand-in for that one route and not a test of the token. A shell that loads the output of `kexat env`, the agent's model context and the gateway socket are not covered.
- A result with SIP off would not apply to an ordinary Mac, so `run.sh` stops unless SIP is enabled.

## Result

What happened, first as observed, then as judged against the pass criteria.

### Raw outcome

The raw results of each step and of each attempt count the criteria ask for (for example "0 uses in 20 attempts"), as observed, before any judgment:


### Outcome

- **Result:**
- **Fallback taken:**
- **ADR amendment accepted (by the maintainers or, for an engineering matter, the CTO session) before the dependent work package starts:**
- **Pre-approved by:**
- **Cleanup done and verified:** the answer, the exit status of `verify-clean.sh` and the table with one line per row, as [TEMPLATE.md](../TEMPLATE.md) asks under "Cleanup done and verified"

## Impact

What this result confirms or changes in the design, and where the records now say so.

- **What it means for the design:**

### Facts re-labelled

UNVERIFIED facts that this spike resolves become VERIFIED with the date (AGENTS.md section 6):

| Fact | Document and section | Was | Now | Date |
|---|---|---|---|---|
| | | | | |

### Claims affected

The claims in SEC section 11 that depend on this spike, and what happens to each (a claim is written only after the spike passes, AGENTS.md section 6):

| Claim in SEC 11 | Effect of this result |
|---|---|
| | |

### Documents updated

Tick each one changed in the same pull request, or write "none needed" with the reason (AGENTS.md section 5 step 5, section 6):

- [ ] The spike's row in IMPLEMENTATION_PLAN section 2 (status no longer "not run"), and any other table that lists it
- [ ] SA (section 14 and the affected section)
- [ ] SEC, and SEC 11 first if a claim is narrowed (AGENTS.md section 6)
- [ ] TM rows
- [ ] ADRs: the dated amendment, if a fallback was taken (plan 2.1 "Outcome")
- [ ] PRD, RISK_REGISTER, and PRD section 21 if the result is raised to maintainers

### Regression owner

For a passing gate, the named T2 or T3 regression case that keeps it passing, with its owner in TESTING_STRATEGY (plan 2.1 "Record per run", plan 2.7; TESTING_STRATEGY section 10):

- **Regression case ID:**
- **Owner:**
