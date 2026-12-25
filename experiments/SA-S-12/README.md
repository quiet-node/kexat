# SA/S-12: courier isolation and launch for 0.1

**Not run.** The fields in angle brackets are filled in when the row runs.

## Purpose

Why this experiment exists, in words a reader new to the project can follow.

- **Question it answers:** Does a courier that macOS starts fresh for each request hold one value only, reach only the network, and start fast enough? And how does the core know that it talks to the courier?
- **Why it matters:** It gates the job hand-off between the core and the courier (WP-1), the courier (WP-13) and the courier cap, per-session share and waiting limit (PD-69, PD-85). If the isolation part fails, that work stops until a new ADR is accepted. If launchd delays or refuses the starts, or they are too slow, the work stops and goes to the maintainers through PRD section 21.
- **Qualified ID (the ID of record, with its slash):** SA/S-12
- **Aliases:** none
- **Row type:** Gate for 0.1 (ADR 0059), in a guest
- **Plan reference:** IMPLEMENTATION_PLAN section 2, row SA/S-12, line `<line number>` at the commit `<short hash>` of the plan used for this run.

### Pass criteria

Copied exactly from the plan row, not widened or softened (AGENTS.md section 6; plan 2.1 "Outcome"):

> Isolation: 0 vault file reads and 0 file opens outside the courier's own, except one read of `.accounts` and the folder checks of its path before sandbox entry, and 0 opens of it after (Proposed, ADR 0036 amendment of 2026-12-22); 0 connections accepted by any core socket from the courier; 0 jobs accepted from a non-core peer and 0 bytes sent by the core to a squatted socket; a connection to a non-job host refused, with the layer that refused it recorded (courier code, sandbox or OS); a recorded host whose answer is private, or turns private between check and dial, gets 0 connections to an unchecked or private address; with the resident starter, 0 job values found in the starter, and from a hostile worker 0 attaches to, signals to or replacements of the starter and 0 influence on a later worker. The core: 0 outbound connections from the core's uid in every phase, the update check included, and the update-check job carries no secret, no vault id and no vault data (PD-71, which closed OQ-67; the fetch is no longer an exception). Restart: after a core kill mid-job the courier has wiped its value and exited, and the value is not found in its memory or process list. Peer credentials: the core identifies the courier end of every job connection by a check recorded in item (10) that a squatter fails, and 0 courier instances take a second job; if the core sees launchd's credentials, the fallback check named in ADR 0050 is tested the same way. Siblings: 0 values read from a concurrent courier and 0 attaches; any signal that reaches a concurrent courier is recorded as a stated limit. Update check under load: completed in every run. A courier that ignores close: something ends it, and the record names what and when; if nothing ends it, the row fails. Outputs, for maintainers to accept with the launch shape, each recorded as measured and not a pass of its own: the courier start latency and the added request latency at the 50th and 95th percentile; whether launchd delays short-lived per-connection jobs, and so whether the work stops under the ruling of PD-92; the sandbox allowances for name resolution and system trust; the starting values of the courier cap, the per-session share and the waiting limit after which a request gets the busy reply (PD-69, PD-85; PRD FR-53, AC-68); the waits and busy replies of other sessions in the starvation case and the several-sessions case

### Known open point: the core's check of the courier

The records have the core expect the courier's uid from `getpeereid`. launchd creates and holds the listening socket, so that call may show launchd's uid 0 instead (UNVERIFIED). Item (10) of this row records what it shows.

For this experiment only, the core checks the courier in this order:

1. Right after it connects, the core records the uid from `getpeereid`. It goes on for uid 0 or the courier's uid and closes for any other.
2. It waits for one `ready` frame, until the total deadline of the job. The frame is a header with kind 0x0102, `op_id` 1 and no payload. ADR 0060 does not have it. It makes the courier's own process write to the socket.
3. It reads the audit token of the peer (`LOCAL_PEERTOKEN`). Only the courier's uid passes.
4. It sends the job at once.

Uid 0 alone never gets a job, and any doubt about the peer means no job. Whether the product uses this order is a later decision, made with the result of item (10).

Each case runs on macOS 15, 26 and 27. Unless it says otherwise, it must end with 0 bytes of the job sent.

| Case | Expected | Result |
|---|---|---|
| Genuine courier | uid 0, then the courier uid after `ready`; the job arrives | `<result>` |
| Token read before `ready` | Recorded only: whose uid it shows | `<result>` |
| Listener under the owner uid or another uid that is not root, which also sends a good `ready` | Refused at the uid 0 check | `<result>` |
| launchd job on a planted path with a wrong `UserName` | Refused at the token check | `<result>` |
| Good `ready`, then either check made to fail, 1,000 times in a row | Refused. After each one the core has freed the socket, the courier slot and the value. Its open files and memory do not grow, and a genuine job then works | `<result>` |
| Courier dies after `ready`, before the token is read | Refused, or the write fails | `<result>` |
| The same, and its process id is reused by a process of another uid, then by one of the courier uid | Other uid: refused. Courier uid: the token check may pass; the new process receives 0 bytes | `<result>` |
| Courier dies between the token check and the job | The write may succeed or fail; no process reads the value | `<result>` |
| `ready` missing, late, wrong, sent twice or followed by more bytes | Refused; a missing one ends at the total deadline | `<result>` |
| Whether launchd keeps the accepted socket | Recorded only. If it does, a dead courier does not close the connection, and only the deadline ends the wait | `<result>` |

## Method

What was done, in enough detail that a maintainer can repeat the run.

### Code in this folder

- **Files:**
  - `Cargo.toml`, `Cargo.lock`, `.gitignore`: a Cargo workspace of its own, with each outside crate pinned exactly.
  - `BUILD-SCRIPTS.md`: what the build scripts of the outside crates read, write, start and contact (ADR 0044).
  - `crates/spike-sys`: the only crate with `unsafe` code. The clock, waiting on a socket with a deadline, the locked and wiped buffer for secret values, the core-dump limit, the process end and, on macOS, the peer's uid, its audit token and the sandbox entry.
  - `crates/jobframe`: the frames of ADR 0060 sections 1 and 4 and the `ready` frame, with the checks in the decoder order of section 1.
  - `crates/test-channel`: one line per event of the courier, for the scripts that judge a run. An event has no place for a value, a host, a path or a length.
  - `bins/spike-core`: the stand-in for the vault's core. So far it holds the courier slots (the cap, the share of each session, the ordered wait with its limit and the slot kept for the update check) and the hand-off of a job, which checks the other end first.
  - Not written yet: the courier, the rest of the spike core (its sockets, its files and its phases), the spike agent, the sandbox profile and the scripts that install, run and judge.
- **How to build and run it:** in this folder, `cargo test --locked` builds the crates and runs their tests, on Linux and macOS. Run it only where AGENTS.md sections 4 and 6 allow tests of spike code. The parts that call macOS are not compiled on Linux, and no test covers them. `<the run command>`
- **Imported by product code:** no. Nothing in `crates/` or `app/` depends on, builds or imports this folder (plan 2.1 "Throwaway code"). Once this report is written, the code stays here unchanged as the archive of what was run (ADR 0047, amendment of 2026-12-14).

### Environment

- **Date of the run:** `<YYYY-MM-DD>`
- **macOS version and build:** `<for example 15.x (build), one line per version of the matrix used (plan 2.1 "Matrix")>`
- **Hardware model:** `<model>`
- **Keyboard:** `<built-in Touch ID or Magic Keyboard with Touch ID, or not applicable>`
- **Where it ran:** `<host (the separate test account on the owner's Mac) or guest (a disposable local macOS guest, with the guest tool and its version and the output of csrutil status), as the plan row is marked (PD-98); or GitHub-hosted runners (PD-131), with the runner image and a link to each run>`
- **Account and spike identity used:** `<the type of account (a Standard account on the host, PD-98), never its name; spike identifier prefix, role accounts, install root, socket paths, keychain identifier; ad hoc signed (PD-47)>`
- **Guest created fresh and deleted after the run:** `<yes, with both dates, for a guest run (PD-98); not applicable on the host, where no backup is required (PD-98), or on GitHub>`
- **State of the Mac noted before the run:** `<yes, with the date: the private note of experiments/CLEANUP.md section 2 was written before the run; not applicable for a run on GitHub. The note itself stays out of the repository>`
- **Secrets used:** `<generated throwaway values only, or which low-value real secrets (PD-46 (b)); never the values>`
- **Tests passed before any real secret was used:** `<yes or no, with the date; real secrets only after yes (PD-46 (b), ADR 0042); not applicable if none used>`
- **Toolchain versions:** `<Rust (rust-toolchain.toml), Xcode and Swift, Go where used, and any other tool, each with its exact version>`

### Steps

The exact commands, in order, with the working directory of each:

1. `<command>`
2. `<command>`

## Result

What happened, first as observed, then as judged against the pass criteria.

### Raw outcome

The raw results of each step and of each attempt count the criteria ask for (for example "0 uses in 20 attempts"), as observed, before any judgment:

`<raw output, counts and observations>`

### Outcome

- **Result:** `<pass, fail with the named fallback taken, or fail, stop and escalate (plan 2.1 "Outcome"); or "no result yet", which is not a pass, so work that the row gates does not start: only when every other criterion is met and the rule on guest values in experiments/README.md ("Where and how a spike runs") does not allow a pass. A pass beside an open timing part covers the other criteria only>`
- **Timing part:** `<not applicable; or, for each value that PRD PD-134 (b) names for this row, "open until measured on the owner's Mac in the test account" with its guest value, or the result measured there. Every other guest value goes under the raw outcome, marked as a guest value>`
- **Fallback taken:** `<none, or the fallback from the row's Fallback cell>`
- **ADR amendment accepted (by the maintainers or, for an engineering matter, the CTO session) before the dependent work package starts:** `<not applicable, or the ADR, amendment date and acceptance (plan 2.1 "Outcome"; plan 2.7)>`
- **Pre-approved by:** `<the ADR or PD row that pre-approved the fallback; if none, the fallback is not taken and the work stops (AGENTS.md section 6); write the ADR or PRD section 21 entry raised instead>`
- **Cleanup done and verified:** `<yes or no, with the date; yes only if no line below says no (experiments/CLEANUP.md section 5)>`
- **Exit status of `verify-clean.sh`:** `<the number; 3 is the accepted one; not applicable only for a run on GitHub>`

One line for each row of the table in experiments/CLEANUP.md section 3 that names the place of the run (H, G or C), with no row left out and no "not applicable". A deleted guest is row 5 only: the other rows marked G still need their line.

| Row | Answer | Evidence |
|---|---|---|
| `<number and place>` | `<yes, nothing there, no, or no check possible>` | `<the check that was made and what it showed; what stays, and why; no account name, home path or secret>` |

## Impact

What this result confirms or changes in the design, and where the records now say so.

- **What it means for the design:** `<in plain words: the design holds as written, or what changes and why; the work it gates may now start, or stays stopped>`

### Facts re-labelled

UNVERIFIED facts that this spike resolves become VERIFIED with the date (AGENTS.md section 6):

| Fact | Document and section | Was | Now | Date |
|---|---|---|---|---|
| `<fact>` | `<document and section>` | UNVERIFIED | VERIFIED | `<YYYY-MM-DD>` |

### Claims affected

The claims in SEC section 11 that depend on this spike, and what happens to each (a claim is written only after the spike passes and, if it rests on an open timing part, after that part is met, AGENTS.md section 6):

| Claim in SEC 11 | Effect of this result |
|---|---|
| `<claim, or none>` | `<kept, narrowed or still not made>` |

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

- **Regression case ID:** `<ID in TESTING_STRATEGY>`
- **Owner:** `<the owner named there>`
