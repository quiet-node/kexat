# Experiments

This directory holds all of Kexat's experiment work: the Phase 0 experiments that test the design before the product is built, each with its code and a written report that explains it. The records call such an experiment a spike: a short, throwaway test with written pass criteria that settles a design question before the work that depends on it ([AGENTS.md](../AGENTS.md) section 6). Spike IDs such as `F1/SP-14` and `SA/S-10` keep their record form everywhere.

[IMPLEMENTATION_PLAN section 2](../docs/architecture/IMPLEMENTATION_PLAN.md) is the single list of spikes, with each row's goal, pass criteria, fallback and schedule. This directory keeps no second list. Whether a spike has run is shown by the status of its row in the plan's spike tables (plan Conventions: every row is "not run" until its report exists). Code and reports live together here by maintainer instruction of 2026-12-14 (ADR 0047, amendment of 2026-12-14).

## Layout

```text
experiments/
  README.md          this file: what the directory is and the rules for it
  TEMPLATE.md        the report template
  CLEANUP.md         what a spike can leave behind, and how to remove and check it
  host.sh            the owner's side of a guest run, on the host (CLEANUP.md section 2)
  test-host.sh       test of it, with stand-ins for the macOS commands
  verify-clean.sh    read-only check used by CLEANUP.md section 5
  test-verify-clean.sh  test of that check, with stand-ins for the macOS commands
  check-report.sh    read-only check of a report before it leaves the test account (CLEANUP.md step 4.21)
  test-check-report.sh  test of that check
  F1-SP-14/          one folder per spike row whose work has started, named by its qualified ID
    README.md        the report: purpose, method, result and impact
    ...              the spike's code
```

A spike folder is created when work on its row starts, never before. GitHub shows a folder's `README.md` when the folder is opened, so a reader who opens `experiments/F1-SP-14/` sees the report first and the code beside it.

## Lifecycle of an experiment

1. **Planned.** The spike has a row in IMPLEMENTATION_PLAN section 2 with its pass criteria. Nothing runs without a row (AGENTS.md section 4).
2. **Built and run.** Its code goes in its own folder here and runs under the rules below.
3. **Reported.** The report is written in the same folder as `README.md`, from [TEMPLATE.md](TEMPLATE.md): why the spike exists (purpose), what was done (method), what happened (result), and what it confirms or changes in the design (impact). Everything published from the test account is plain ASCII text, at paths of plain letters, digits, `.`, `_` and `-`, so that it can be searched for private names; the pull request is opened outside the test account (CLEANUP.md step 4.21; a convention of this directory).
4. **Recorded.** The plan row's status changes from "not run", and every record the result touches is updated in the same pull request (AGENTS.md section 5 step 5, section 6).
5. **Archived.** The code stays in its folder beside the report, frozen as the record of what was run (ADR 0047, amendment of 2026-12-14). Product code never imports it. A later run of the same row, for example on a new macOS version, is recorded in the same report (IMPLEMENTATION_PLAN section 2.1, "Record per run").

## Rules

Each rule below is the source's own rule, with its citation. Where a rule is a convention of this directory and not of a record, it says so.

### Where experiment code and reports live

- Spike code lives only under `experiments/<qualified-id>/`, for example `experiments/F1-SP-16/` (plan 2.1 "Throwaway code"; AGENTS.md section 6 "Isolate"; ADR 0047, amendment of 2026-12-14). One folder per row, named by its qualified ID with the slash written as a hyphen, is set by the ADR 0047 amendment of 2026-12-14: a slash cannot appear in a directory name. The qualified ID with its slash stays the ID of record, inside each report too.
- One report per row, as `README.md` in the spike's folder (plan 2.1 "Record per run"; ADR 0047, amendment of 2026-12-14). The fields are in [the template](TEMPLATE.md). Reports hold results only: no working notes and no personal names (PD-58).
- Spike code is a prototype. It never goes in `crates/` or `app/`, and no production crate, module or target may depend on it or import it (plan 2.1; AGENTS.md section 6).
- Spike code is archived after the spike report is written: it stays frozen in its folder beside the report and is not changed afterwards (plan 2.1; AGENTS.md section 6; ADR 0047, amendment of 2026-12-14).
- A spike report is gate evidence: a row's status stays "not run" until its report exists (plan Conventions), and a passing gate needs a named regression case in TESTING_STRATEGY (plan 2.7).
- A pull request that touches `experiments/`, code or report, merges on the bar of the merge rule in AGENTS.md section 8. The CTO session merges it when, on its head commit, every required check is green, a clean review round from a `/keel:review` run is recorded, every review thread is resolved and, for a change that is S3 or may touch cryptography, a cryptography decision from a `crypto-review` session it started, with no open blocking finding, is recorded; the squash merge is pinned to that commit. That section also says when a maintainer ruling takes the place of a clean round or settles a blocking finding. Maintainer approval is still needed in every case that section lists: the maintainers decide the substance of the change once, in chat, and the CTO session merges the text that carries exactly that decision, after a comment on the pull request that names the head commit, the decision and its date and states that the text matches the decision and goes no further. Where the text goes beyond the decision, or a match is in doubt, the CTO session asks the maintainers first. The maintainers' own sign-off of a cryptography record still counts only for the head commit it names. They give it on that record, after it exists and for the head commit that merges, and it stands on the pull request before the merge, in the form that AGENTS.md section 8 sets. A decision given earlier on the substance does not stand in for it, and a new record needs a new sign-off. A pull request here is most likely to meet these: it accepts, amends, supersedes or rejects an ADR, or adds or changes a PD row or a PRD section 21 ruling, that is not an engineering matter, or that changes product scope, what the product does for the owner, a security claim of SEC section 11, money, what the project itself runs, installs or stores on the owner's Mac (spikes, guests, tools and test accounts, for example; the design of the product is not in this case by itself) or any use of the owner's real data; it settles a case that AGENTS.md section 9 sends to maintainers, for example a spike result that contradicts the design; it changes a PRD requirement (any ID of PRD sections 7 to 13, for example FR, NFR or SEC, and every AC) or decides an escalation (E-nn); or it loosens a gate, for example by deleting, disabling, skipping or weakening a check or a test, or by shrinking a corpus, a fixture or a vector. These are examples: AGENTS.md section 8 holds the full list. A decision that falls under a case of that list is never an engineering matter, however technical it is, and a change that is unsure to fall under a case counts as falling under it (AGENTS.md section 8; ADR 0047, amendments "merges by the CTO session", "engineering records approved by the CTO session" and "approval of a decision, not of a commit"; PD-97 as amended by PD-104, PD-105, PD-112, PD-113 and PD-129). The path-to-class table gives this directory S2, but a path that the table marks S3 by its file name stays S3 here: an entitlements file, an `.xcconfig` file or a `project.pbxproj` (`.github/path-classes.txt`). The table's `maintainer` mark on this directory says that it defines or evidences a gate; the mark alone does not call for maintainer approval (ADR 0047, amendment "merges by the CTO session").

### Where and how a spike runs

- Outside the place where its spike runs, a test of a script or a crate in this directory runs only on a standard GitHub-hosted runner, with stand-ins, no root and no secret (PRD PD-152; ADR 0042, amendment of 2026-12-25). Nothing in this directory is executed on a development machine. No such test is a result of a spike row.
- Each row runs at the first place that can do it (PD-167): a macOS machine that GitHub hosts, a disposable macOS guest on any suitable Mac, or the owner's real Mac. Plan section 2.9 names the place of each row. A hosted run needs every condition of the ADR 0042 amendment of 2026-12-28, and every row needs the maintainers' yes before its first run.
- No backup is required before a spike (PD-98). A guest runs in UTM with Apple's Virtualization framework, is created fresh and deleted after use, with at most two guest installations at a time. A row that needs root, an installer, a role account, a LaunchDaemon, a system-wide file, a packet-filter change or any other state outside the test account's home never runs on the host. Only rows that need Touch ID or the Secure Enclave and no root, and the timing parts of PD-134 (once the release candidate exists, those of SA/S-12 and QA/S-3 on the installed candidate), run on the owner's own Mac, in the separate macOS user account used only for testing, a Standard account in which no spike uses `sudo`. A row that needs both does not run until maintainers rule on it (PRD OQ-106). Each plan row is marked host, guest or blocked (plan 2.1 "Where a row runs"; read "guest" with "Order of places" there). Every spike uses the spike identity and ad hoc signing (PD-42 as amended by PD-46 and PD-98; plan 2.2 item 1; AGENTS.md section 4 and section 6).
- The spike identity is a spike-only reverse-DNS prefix, spike role-account names, a spike install root, spike socket paths and a spike-only keychain identifier that no production build ever uses (plan 2.1 "Identity"). PD-99 fixes the prefix `invalid.kexat.spike`, the role accounts `_kxspike`, `_kxspike-parse` and `_kxspike-courier`, and the install root `/Library/Application Support/KexatSpike/`, which exists only in a guest; the socket paths, the keychain identifier and the package receipt identifier are fixed in plan 2.1 "Identity values" (PRD OQ-103). Every spike is ad hoc signed (PD-47, ADR 0043).
- A spike never touches a production vault (AGENTS.md section 6). Apple Development certificates are used only on Macs that hold no production vault (plan 2.1; AGENTS.md section 4).
- Generated throwaway secrets only until the tests pass; then a few low-value real secrets; then important ones (PD-46 (b); ADR 0042; AGENTS.md section 4). Once a real vault exists on that Mac, spikes on the host run only in the test account (plan 2.2 item 1).
- No code, install or experiment runs on a real Mac outside an approved spike. Phase 0 allows only the rows of plan section 2 (AGENTS.md section 4; plan 2.2 item 1). The one trial on a GitHub-hosted runner (PRD PD-140) runs no code from this directory. A test of a script or a crate in this directory is not a spike run: it may also run on a standard GitHub-hosted runner, never on a development machine, and only when every condition of the ADR 0042 amendment of 2026-12-25 holds, and its result is never a spike result (PRD PD-152; AGENTS.md section 6).
- A value measured in a guest never meets a performance, latency or timing-equivalence criterion. The report records it as a guest value (PRD PD-134). In the report:
  - **Values that PD-134 (b) names for the row** may stay open while the row's other criteria pass in the guest. They stay open until they are measured on the owner's Mac in the test account, when PD-134 (d) says. An open timing part does not block the work package that the row gates; it blocks the release and every statement that rests on it (PD-134 (c)).
  - **SA/S-12:** if the guest values already show that one courier launch per request is too slow, the result is "fail, stop and escalate", whatever the other criteria show (PD-134 (c)).
  - **Values that PRD OQ-107 holds open** are the timing parts of SA/S-2, F1/SP-16, F5/SP-3, QA/S-6 and F4/S7, also where the Pass criteria cell gives no limit for them. While one of them has only a guest value, the row is not recorded as a pass. A guest value that misses its limit is also raised to maintainers (AGENTS.md section 9).
  - **The bound of F2/S-6 criterion (4) of 55 seconds plus 1 second and the bound of SA/S-23 (Free resumes within one minute)** are not timing criteria, and a guest result counts for them (PRD PD-144). The report says that the result shows only that the job stops or that Free resumes, and no speed. A guest value over one of these two bounds is never a pass; for the F2/S-6 one, a miss that could come from the guest alone leaves the row open, still gating, and not failed. The other bound of F2/S-6 criterion (4), 1 second after the core closes the connection of a job stalled in name resolution or in trust evaluation, is not ruled (PRD OQ-107, part (3)): a guest result for it is recorded as a guest value and not as a pass.
  - **Any other time limit:** if it is a timing criterion, a guest value leaves the row without a pass. If the records do not say whether it is one, raise it through PRD section 21 and record no pass until that is ruled.
- After every spike, the steps of [CLEANUP.md](CLEANUP.md) for the place where it ran are carried out and checked before the next spike starts. On the Mac the owner does this. Deleting a guest removes what the run made inside it (PD-98), but not what it left on the host, in online accounts or on a drive. Where a spike report describes its cleanup differently, CLEANUP.md wins. Test software is removed with its data when the result is recorded (PD-133). Apart from PD-98 and PD-133, this is a convention set by this directory against the risk of RISK_REGISTER R-54, not a rule of a record.

PD-98 (2026-12-13, ADR 0042 amendment of 2026-12-13) settles where spike rows run, which PD-46 (a), ADR 0042, AGENTS.md sections 4 and 6 and plan 2.2 items 1 and 4 had worded differently. Every rule in this file (spike identity, ad hoc signing, the order of secrets, never near a production vault) applies inside a guest too. PD-167 (2026-12-28, ADR 0042 amendment of 2026-12-28) puts a GitHub-hosted machine before the guest. The guest tool is installed for, and guests are created, run and deleted only from, the host's separate test account; nothing of a spike runs in the owner's daily account. Any administrator step is performed by the owner in person; no agent uses `sudo` on a host or enters an administrator password.

### Pass criteria and failure

- Pass criteria are the exact ones in plan section 2. They are never widened or softened to get a pass (AGENTS.md section 6; plan 2.1 "Outcome").
- A row ends as pass, fail with the named fallback taken, or fail, stop and escalate (plan 2.1 "Outcome"). If a spike fails, stop the dependent work and follow the named fallback only if the ADR or PD row pre-approved it; anything else is an ADR (AGENTS.md section 6, section 5). A fallback's ADR amendment must be accepted through the ADR flow, by the maintainers or, for an engineering matter, the CTO session (PD-112), before the dependent work package starts (plan 2.1 "Outcome"; plan 2.7).
- If `F1/SP-14` or `F1/SP-16` fails, stop and raise it with maintainers through PRD section 21 (AGENTS.md section 6).
- A claim that depends on a spike is not written in any text until the spike passes; a claim that rests on an open timing part waits until that part is met too. Where a result narrows a claim, change SEC 11 first (AGENTS.md section 6).

### Spike IDs

- Spike names are always qualified (`F1/SP-1`, `F2/S-6`, `SA/S-1`, `TM/SP-10`) because IDs collide across documents (AGENTS.md section 2).
- Do not renumber spikes and never reuse a retired or replaced ID. A new spike gets a new ID and a line in plan section 2 (AGENTS.md section 6).

### Third-party code

- AGENTS.md section 3 rule 5 applies to spike code: no build scripts that fetch code, no generated code from outside this repository, and third-party runtime crates only from the allowlist of ADR 0044, with any other crate needing its own ADR.
- No record says that spikes are exempt from rule 5, and no record sets a rule for dependencies inside spikes. Where a row needs a crate outside the allowlist, the row says how it is admitted: for `F1/SP-3` the crate is named by an ADR 0045 amendment before the row runs (plan section 2.3). Ask before adding any dependency to a spike.
- AGENTS.md section 3 rule 4 applies: a spike never prints or logs a secret, a key, a code or a token, and its tests use generated throwaway values.

## Not decided yet

Each item below is open; where a PRD section 21 question covers it, the question is named. This list adds no question and decides none.

- **Rows that need both Touch ID or the Secure Enclave and root.** They do not run until maintainers rule on each (PRD OQ-106).
- **The script that builds `experiments/` targets under the spike identity.** Named as spike tooling in plan 2.2 item 6; no record fixes its name, place or content. A script under `scripts/` is a harness path (ADR 0047 item 7), so it arrives in its own pull request.
- **The Xcode and Swift pin, Go for the age reference binary and cargo-fuzz.** Listed with the toolchain in plan 2.2 item 6; only the Rust toolchain is pinned so far (`rust-toolchain.toml`). ADR 0054 decided that fuzzing runs `cargo-fuzz` 0.13.2 on a separately pinned, dated nightly; the nightly's date, its components and the file that pins it are not set yet, and are set by the harness change that first needs them (the fuzz spikes of M0, QA/S-2 and F2/S-1, or at the latest the CI change at M1).
- **Timing in a guest, the rest.** Whether work may start while the timing part of SA/S-2, F1/SP-16, F5/SP-3, QA/S-6 or F4/S7 is open (PRD OQ-107, part (1)), and whether a guest result counts for the bound of F2/S-6 of 1 second after the close (part (3)). Until that is ruled, the rules on guest values above apply.
