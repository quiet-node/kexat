# <Qualified row ID>: <goal of the row>

Copy this file to `docs/spikes/<qualified-id with the slash written as a hyphen>.md` (for example `F1-SP-16.md`; the hyphenated name is a convention of this directory, not of a record), one report per row (IMPLEMENTATION_PLAN 2.1 "Record per run"). Fill every field. Write "none" or "not applicable" where a field has nothing to say; never leave a field out. Use generated throwaway values only and never write a secret, a key, a code or a token in a report (AGENTS.md section 3 rule 4). No working notes and no personal names (PD-58). Delete this paragraph.

## Row

- **Qualified ID (the ID of record, with its slash):** `<for example F1/SP-16>`
- **Aliases:** `<the Aliases column of the row, or none>`
- **Row type:** `<Gate, Decides or Informs; Gate rows: P0 gate, production gate, or P0 then production (plan 2.1 "Two kinds of gate")>`
- **Plan reference:** IMPLEMENTATION_PLAN section `<2.x>`, row line `<line number>` at the commit `<short hash>` of the plan used for this run.

## Run

- **Date of the run:** `<YYYY-MM-DD>`
- **macOS version and build:** `<for example 15.x (build), one line per version of the matrix used (plan 2.1 "Matrix")>`
- **Hardware model:** `<model>`
- **Keyboard:** `<built-in Touch ID or Magic Keyboard with Touch ID, or not applicable>`
- **Where it ran:** `<host (the separate test account on the owner's Mac) or guest (a disposable local macOS guest, with the guest tool and its version and the output of csrutil status), as the plan row is marked (PD-98)>`
- **Account and spike identity used:** `<test account name and type (a Standard account on the host, PD-98), spike identifier prefix, role accounts, install root, socket paths, keychain identifier; ad hoc signed (PD-47)>`
- **Guest created fresh and deleted after the run:** `<yes, with both dates, for a guest run (PD-98); not applicable on the host, where no backup is required (PD-98)>`
- **Secrets used:** `<generated throwaway values only, or which low-value real secrets (PD-46 (b)); never the values>`
- **Tests passed before any real secret was used:** `<yes or no, with the date; real secrets only after yes (PD-46 (b), ADR 0042); not applicable if none used>`
- **Toolchain versions:** `<Rust (rust-toolchain.toml), Xcode and Swift, Go where used, and any other tool, each with its exact version>`

## Pass criteria

Copied exactly from the plan row, not widened or softened (AGENTS.md section 6; plan 2.1 "Outcome"):

> `<the Pass criteria cell of the row, verbatim>`

## Steps

The exact commands, in order, with the working directory of each, so that a maintainer can repeat the run:

1. `<command>`
2. `<command>`

## Raw outcome

The raw results of each step and of each attempt count the criteria ask for (for example "0 uses in 20 attempts"), as observed, before any judgment:

`<raw output, counts and observations>`

## Result

- **Result:** `<pass, fail with the named fallback taken, or fail, stop and escalate (plan 2.1 "Outcome")>`
- **Fallback taken:** `<none, or the fallback from the row's Fallback cell>`
- **ADR amendment accepted by maintainers before the dependent work package starts:** `<not applicable, or the ADR, amendment date and acceptance (plan 2.1 "Outcome"; plan 2.7)>`
- **Pre-approved by:** `<the ADR or PD row that pre-approved the fallback; if none, the fallback is not taken and the work stops (AGENTS.md section 6); write the ADR or PRD section 21 entry raised instead>`
- **Cleanup done and verified:** `<yes or no, the date, and the evidence that spikes/CLEANUP.md section 6 asks for; not applicable only if the spike changed nothing outside the test account; for a guest run, deleting the guest is its cleanup (PD-98)>`

## Facts re-labelled

UNVERIFIED facts that this spike resolves become VERIFIED with the date (AGENTS.md section 6):

| Fact | Document and section | Was | Now | Date |
|---|---|---|---|---|
| `<fact>` | `<document and section>` | UNVERIFIED | VERIFIED | `<YYYY-MM-DD>` |

## Documents updated

Tick each one changed in the same pull request, or write "none needed" with the reason (AGENTS.md section 5 step 5, section 6):

- [ ] The spike's row in IMPLEMENTATION_PLAN section 2 (status no longer "not run"), and any other table that lists it
- [ ] SA (section 14 and the affected section)
- [ ] SEC, and SEC 11 first if a claim is narrowed (AGENTS.md section 6)
- [ ] TM rows
- [ ] ADRs: the dated amendment, if a fallback was taken (plan 2.1 "Outcome")
- [ ] PRD, RISK_REGISTER, and PRD section 21 if the result is raised to maintainers

## Regression owner

For a passing gate, the named T2 or T3 regression case that keeps it passing, with its owner in TESTING_STRATEGY (plan 2.1 "Record per run", plan 2.7; TESTING_STRATEGY section 10):

- **Regression case ID:** `<ID in TESTING_STRATEGY>`
- **Owner:** `<the owner named there>`

## Claims affected

The claims in SEC section 11 that depend on this spike, and what happens to each (a claim is written only after the spike passes, AGENTS.md section 6):

| Claim in SEC 11 | Effect of this result |
|---|---|
| `<claim, or none>` | `<kept, narrowed or still not made>` |
