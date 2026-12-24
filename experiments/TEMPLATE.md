# <Qualified row ID>: <goal of the row>

Copy this file to `experiments/<qualified-id with the slash written as a hyphen>/README.md` (for example `experiments/F1-SP-16/README.md`), one report per row (IMPLEMENTATION_PLAN 2.1 "Record per run"). The report sits beside the spike's code in the same folder, named as the ADR 0047 amendment of 2026-12-14 sets out. Fill every field. Write "none" or "not applicable" where a field has nothing to say; never leave a field out. Use generated throwaway values only and never write a secret, a key, a code or a token in a report (AGENTS.md section 3 rule 4). No working notes and no personal names (PD-58), and no name of the test account, the owner's account or an online account, also not in a path or in command output: write a placeholder. Delete this paragraph.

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
- **Where it ran:** `<host (the separate test account on the owner's Mac) or guest (a disposable local macOS guest, with the guest tool and its version and the output of csrutil status), as the plan row is marked (PD-98)>`
- **Account and spike identity used:** `<account type, not its name (a Standard account on the host, PD-98); spike identifier prefix, role accounts, install root, socket paths, keychain identifier; ad hoc signed (PD-47)>`
- **Guest created fresh and deleted after the run:** `<yes, with both dates, for a guest run (PD-98); not applicable on the host, where no backup is required (PD-98)>`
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

- **Result:** `<pass, fail with the named fallback taken, or fail, stop and escalate (plan 2.1 "Outcome"); or "no result yet", which is neither pass nor fail, for a row outside the list of PRD PD-134 (b) that met its other criteria and has only a timing value measured in a guest: the row has not passed, so work that it gates does not start, until PRD OQ-107 is settled for it>`
- **Timing part:** `<not applicable, open until measured on the owner's Mac in the test account, or the measured result (PRD PD-134). "Open" beside a Result that covers the other criteria only is allowed for a guest row that PRD PD-134 (b) lists and for no other row: any other row whose timing criterion is not met is not recorded as pass, and its guest timing is written as a guest value (PRD OQ-107)>`
- **Fallback taken:** `<none, or the fallback from the row's Fallback cell>`
- **ADR amendment accepted (by the maintainers or, for an engineering matter, the CTO session) before the dependent work package starts:** `<not applicable, or the ADR, amendment date and acceptance (plan 2.1 "Outcome"; plan 2.7)>`
- **Pre-approved by:** `<the ADR or PD row that pre-approved the fallback; if none, the fallback is not taken and the work stops (AGENTS.md section 6); write the ADR or PRD section 21 entry raised instead>`
- **Cleanup done and verified:** `<yes or no, the date, what the spike created and each setting's value before it (experiments/CLEANUP.md section 1), and the evidence that experiments/CLEANUP.md section 6 asks for; required for every spike that ran on the host; for a guest run, the date the guest was deleted (PD-98) and the evidence for item 9 of that section: each place outside the guest that the spike wrote to, a cloud service, another online account, an external drive, or the test account (a folder shared with the guest or any other file of the run), with how it was checked, or "none"; not applicable only if nothing ran on the host or in a guest>`

## Impact

What this result confirms or changes in the design, and where the records now say so.

- **What it means for the design:** `<in plain words: the design holds as written, or what changes and why; the work it gates may now start, or stays stopped>`

### Facts re-labelled

UNVERIFIED facts that this spike resolves become VERIFIED with the date (AGENTS.md section 6):

| Fact | Document and section | Was | Now | Date |
|---|---|---|---|---|
| `<fact>` | `<document and section>` | UNVERIFIED | VERIFIED | `<YYYY-MM-DD>` |

### Claims affected

The claims in SEC section 11 that depend on this spike, and what happens to each (a claim is written only after the spike passes, AGENTS.md section 6):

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
