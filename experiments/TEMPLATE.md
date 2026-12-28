# <Qualified row ID>: <goal of the row>

Copy this file to `experiments/<qualified-id with the slash written as a hyphen>/README.md` (for example `experiments/F1-SP-16/README.md`), one report per row (IMPLEMENTATION_PLAN 2.1 "Record per run"). The report sits beside the spike's code in the same folder, named as the ADR 0047 amendment of 2026-12-14 sets out. Fill every field. Write "none" or "not applicable" where a field has nothing to say; never leave a field out. Use generated throwaway values only and never write a secret, a key, a code or a token in a report (AGENTS.md section 3 rule 4). No working notes and no personal names (PD-58). Delete this paragraph.

## Purpose

Why this experiment exists, in words a reader new to the project can follow.

- **Question it answers:** `<the design question, in one or two sentences, from the row's Goal>`
- **Why it matters:** `<the work it gates or the choice it decides, from the row's Gates cell, and what happens to that work if it fails>`
- **Qualified ID (the ID of record, with its slash):** `<for example F1/SP-16>`
- **Aliases:** `<the Aliases column of the row, or none>`
- **Row type:** `<Gate, Decides or Informs; Gate rows: P0 gate, production gate, or P0 then production (plan 2.1 "Two kinds of gate")>`
- **Plan reference:** IMPLEMENTATION_PLAN section `<2.x>`, row line `<line number>` at the commit `<short hash>` of the plan used for this run.

### Pass criteria

Copied exactly from the plan row, not widened or softened (AGENTS.md section 6; plan 2.1 "Outcome"):

> `<the Pass criteria cell of the row, verbatim>`

## Method

What was done, in enough detail that a maintainer can repeat the run.

### Code in this folder

- **Files:** `<each file of this folder other than this report, and what it does>`
- **How to build and run it:** `<the build command and the run command, with the working directory of each>`
- **Imported by product code:** no. Nothing in `crates/` or `app/` depends on, builds or imports this folder (plan 2.1 "Throwaway code"). Once this report is written, the code stays here unchanged as the archive of what was run (ADR 0047, amendment of 2026-12-14).

### Environment

- **Date of the run:** `<YYYY-MM-DD>`
- **macOS version and build:** `<for example 15.x (build), one line per version of the matrix used (plan 2.1 "Matrix")>`
- **Hardware model:** `<model>`
- **Keyboard:** `<built-in Touch ID or Magic Keyboard with Touch ID, or not applicable>`
- **Where it ran:** `<host (the separate test account on the owner's Mac) or guest (a disposable local macOS guest, with the guest tool and its version, the output of csrutil status and, where it applies, the words "on a Mac that is not the owner's", without a name), as the plan row is marked (PD-98); or GitHub-hosted runners (PD-131), also for PD-167, with everything that "Recording" in the ADR 0042 amendment of 2026-12-28 lists; for every run on the owner's Mac, in a guest too, also its model and the words that it is one machine>`
- **Place of each cell:** `<place 1, 2 or 3 of plan section 2.9, or the release workflow of ADR 0027 for the attestations of TM/SP-23; for a cell that ran at another place than the one named there, the case of "Choosing the place" in the ADR 0042 amendment of 2026-12-28 that allows it, with the date and link of each start that got no machine>`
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

The raw results of each step and of each attempt count the criteria ask for (for example "0 uses in 20 attempts"), as observed, before any judgment. Never anything that condition 8 of the ADR 0042 amendment of 2026-12-28 keeps out, wherever the run was, in the commands and verdicts too:

`<raw output, counts and observations>`

### Outcome

- **Result:** `<pass, fail with the named fallback taken, or fail, stop and escalate (plan 2.1 "Outcome"); or "no result yet", which is not a pass, so work that the row gates does not start: only when every other criterion is met and at least one of these keeps the row open, each named here with what closes it: the rule on guest values in experiments/README.md ("Where and how a spike runs"); a hosted value over the bound of F2/S-6 (55 seconds plus 1 second) or of SA/S-23 (one minute); the bound that waits for PRD OQ-107; a Linux cell that "Choosing the place" keeps open, because it got no machine or because SA/S-32 has not passed what the cell needs; a failing input that a fuzz run on a hosted machine lost with the machine and that the search on the owner's Mac did not find; a hosted run that broke a condition of the ADR 0042 amendment of 2026-12-28, and so gives no pass; a folder that a scan could not search (ADR 0042, both amendments of 2026-12-28); or another rule of ADR 0042, of the plan row or of this report that keeps the row open, such as a case that cannot run or an inconclusive clause. A run that found a failing input is a fail, unless a criterion asks for such an input (SA/S-28, QA/S-2) or the input was lost in that way. A pass beside an open timing part covers the other criteria only>`
- **Timing part:** `<not applicable; or, for each value that PRD PD-134 (b) names for this row, "open until measured on the owner's Mac in the test account" with its guest value, or the result measured there. Every other guest value goes under the raw outcome, marked as a guest value>`
- **What a hosted result leaves open:** `<not applicable; or the points of "What a hosted result does not prove" in the ADR 0042 amendment of 2026-12-28 that matter for this row>`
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

UNVERIFIED facts that this spike resolves become VERIFIED with the date (AGENTS.md section 6). A result from a guest on another person's Mac does this only once its repeat on the owner's Mac, inside a guest, is recorded here; until then the fact stays UNVERIFIED (second ADR 0042 amendment of 2026-12-28, rule 2):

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
