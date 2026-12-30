---
name: spikes
description: "Kexat Phase 0 spikes. Use before planning, running, recording or citing a spike (ids like F1/SP-14, F2/S-6, SA/S-1, TM/SP-01, QA/S-n): pass criteria, the experiments/ directory, where a spike runs (the first place that can do it, as IMPLEMENTATION_PLAN section 2.9 names it: a GitHub-hosted machine, then a disposable guest run from a separate test account, then the Standard test account of the project's Mac, only for Touch ID or Secure Enclave rows with no root and the timing parts of PD-134; no backup needed), spike identity and ad hoc signing, throwaway secrets, writing the result, what to do when a spike fails, and not writing a claim before its spike passes."
---

# Spikes

## Overview

A spike is a short, throwaway experiment with written pass criteria that settles a design question before the work that depends on it. The rules below are quoted or closely paraphrased from [AGENTS.md](../../../AGENTS.md) section 6 and section 4, and from [IMPLEMENTATION_PLAN](../../../docs/architecture/IMPLEMENTATION_PLAN.md) sections 2.1, 2.2, 2.7 and 2.9. The record wins over this file; never restate a rule more loosely than its source.

"[IMPLEMENTATION_PLAN section 2] is the single spike list: it holds each spike's pass criteria, fallback and schedule." "A **Gate** spike must pass before the work that depends on it starts, with three exceptions. First, in the rows that PD-134 (b) lists, an open timing part does not block that work; it blocks the release and every statement that rests on it, and if guest values already show that one courier launch per request is too slow, the work stops as SA/S-12 says (PD-134 (c)). Second, the three rows that PD-174 (a) names do not block the building of 0.1: while `F3/S3`, `SA/S-16` or `SA/S-17` is open, 0.1 may be built in the order of PD-174, but nothing is released, and no real secret goes in until every row of PD-174 (e) has passed, timing parts included, and what PD-174 (f) and (h) ask before it is done. Third, the rows that PD-177 lists have new times in 0.1 (ADR 0059, amendment of 2026-12-30): the product's own tests meet some of them, in the pull request that brings the code, and the others pass in a virtual Mac before the first real secret and the release, without holding back the building." (AGENTS.md section 6) The state of each spike is in the spike table of IMPLEMENTATION_PLAN section 2, not in this file.

## When to Use

- Before running, planning or scripting any spike.
- Before writing a spike result, a report under `experiments/`, or changing the table that lists one.
- Before writing any text (code comment, README, UI text, docs) that depends on what a spike would show.
- When a spike fails or its result contradicts the design.
- When you cite a spike id.

## Process

1. Find the spike's row in IMPLEMENTATION_PLAN section 2 and read its goal, method, pass criteria, gates and fallback. Use the criteria exactly as written.
2. Check the preconditions below (where the row runs, as its plan row is marked host, guest or blocked and as section 2.9 places it, where "guest" for the place reads "place 1 or 2, as section 2.9 says" (2.1, Order of places); the maintainers' yes for the row; the spike identity). Stop if one is missing or the row is blocked.
3. Run it under the rules below, with its code in its own folder under `experiments/` (ADR 0047, amendment of 2026-12-14).
4. Record the result. Update the table that lists it.
5. Pass, fail with the pre-approved fallback, or fail and stop: act only as the rules below allow.

### Ids and order (AGENTS.md sections 2 and 6)

- "Spike names are always qualified (`F1/SP-1`, `F2/S-6`, `SA/S-1`, `TM/SP-10`) because IDs collide across documents. `TR/SP-nn` means a test from TECHNICAL_RESEARCH. `QA/S-n` means a QA spike from TESTING_STRATEGY section 13.3." (section 2)
- "Do not renumber spikes and never reuse a retired or replaced ID. New spikes get a new ID and a line in IMPLEMENTATION_PLAN section 2." (section 6)
- Order: "for 0.1, PD-174 and PD-177 say which gate comes before what (section 1). Otherwise design-changing gates run first" as AGENTS.md section 6 lists them (`F1/SP-14`, `F1/SP-1`, `F1/SP-16`, `TM/SP-01`, `SA/S-1`, `SA/S-2` and `F2/S-3`, `F2/S-6`, `SA/S-10`; `SA/S-9` is void for the first release; `SA/S-11` gates only the website login, signup and passkey work). Read that bullet for the full wording. "SA/S-32 runs before every other row at place 1. No other row runs there before its item (4) has passed, and no other cell with a role account before its items (1) and (2) have passed on that label." (2.9, First run) "Check the risk register before picking a work package." (section 6)
- "If `F1/SP-14` or `F1/SP-16` fails, stop and raise it with maintainers through PRD section 21." (section 6)

### Pass criteria are never softened (section 6, IMPLEMENTATION_PLAN 2.1)

- "A spike is a short, throwaway test with written pass criteria. Use the exact criteria in IMPLEMENTATION_PLAN section 2. Do not widen or soften them to get a pass." (section 6)
- "Pass criteria are used exactly as written here; they are never widened or softened to get a pass." (2.1, Outcome)
- Two kinds of gate (2.1): "A **P0 gate** is answered by a prototype before the dependent work package starts. A **production gate** can only be passed by the shipped code (for example 24-hour fuzzing, PD-10 timing, durability under load)." Rows marked "P0 then production" are restated as milestone exit criteria.
- Re-scoped rows (2.1): "Each re-scoped row keeps its ID and keeps or tightens its original pass criteria; only the mechanism under test changes."

### Where and how a spike runs (section 4, section 6, 2.1, 2.2)

- "Each spike row runs at the first place that can do it (PD-167): first a GitHub-hosted macOS machine, only when every condition of the ADR 0042 amendment of 2026-12-28 holds (read them there first, since this file does not repeat them all: among them a standard label in this public repository, a start by hand from `main` with the code that the maintainers' yes names (for the first runs of the four rows of PD-174 (g), the code that the CTO session names in a comment before the start), a time limit, no secret, no access to the cache, no artifact except the corpus that its condition 7 names); then a disposable macOS guest on any suitable Mac (on one that is not the owner's, only generated or published test values and throwaway accounts, no fuzzing, no hostile or damaged input, and no memory dump, which is made on the owner's Mac only, inside a guest). IMPLEMENTATION_PLAN section 2.9 names the place of each row, and the maintainers say yes to each row before its first run. A row that PD-177 has the product's own tests meet is no spike run and needs no such yes (ADR 0059, amendment of 2026-12-30). No spike program that needs root or any state outside the test account's home runs directly on a Mac of a person. Only two kinds of cells run directly on the project's Mac, both in the separate test macOS user account, a Standard account in which no spike uses `sudo`: those that need Touch ID or the Secure Enclave and no root, and, once the release candidate exists, the timing parts of PD-134. The timing values of SA/S-12 and QA/S-3 need root, so no spike program measures the values that count: they are read from the release candidate, which the owner installs in person. Values from a virtual Mac are still measured before, for trend and for the stop rule of PD-134 (c). Every spike program, at every place, uses the spike identity and ad hoc signing, and no backup is required (PD-42, PD-46, PD-98, PD-99, PD-167). A row that needs root or such state and also Touch ID or the Secure Enclave waits for a ruling (PRD OQ-106). The guest tool is installed for, and guests are created, run and deleted only from, the host's separate test account; nothing of a spike runs in the owner's daily account. Any administrator step is performed in person by the one the Mac belongs to, on the project's Mac the owner; no agent uses `sudo` or enters an administrator password. On a GitHub-hosted machine a spike may use `sudo` as that amendment allows, and never a credential of the machine. The trial of PD-140 had its own terms, which PD-140 holds, and is over. Tests of spike code are not spike runs and follow section 6 (PD-152). Throwaway generated secrets come first, then a few low-value real secrets, then important ones. For 0.1, until all rows of PD-174 (e) and of PD-177 have passed: made-up data only (a real key of a throwaway account counts as real); the Kexat programs are installed and started only on a GitHub-hosted machine or in a disposable virtual Mac (one exception, for the timing parts of `SA/S-12` and `SA/S-3` and the 1 ms isolation check of `QA/S-3`: the finished release candidate on the owner's Mac, in the separate test account, with an approval of its own for each run; the timing part of `SA/S-3` is a spike program and needs no installed Kexat), and each use of a virtual Mac on the owner's Mac needs an approval of its own; and no text promises what these rows test. A public installer waits longer: it comes only after the owner has used 0.1 with a few real secrets, and only when every release gate is met." (section 4)
- "Authorization to run spikes. Met by PD-42 (formerly OQ-44) as amended by PD-46 (2026-12-08, ADR 0042) and by PD-98 (2026-12-13, ADR 0042 amendment): there is no dedicated test Mac, and no backup is required before a spike. Since PD-167 the ADR 0042 amendment of 2026-12-28 says where a row runs and under which conditions, section 2.9 names the place of each row, and each row needs the maintainers' yes before its first run. No spike program that needs root or any state outside the test account's home runs directly on a host Mac. A row that needs root or such state and also Touch ID or the Secure Enclave waits for a ruling (PRD OQ-106). The guest tool is installed for, and guests are created, run and deleted only from, a separate Standard account used only for testing; nothing of a spike runs in the owner's daily account. Any administrator step is performed in person by the one the Mac belongs to; no agent uses `sudo` or enters an administrator password, except that a run on a hosted machine may use `sudo` as that amendment allows. The trial of PD-140 had its own terms, which PD-140 holds, and is over. Every spike uses the spike identity (PD-99) and ad hoc signing. On the owner's Mac generated throwaway secrets come first, then a few low-value real secrets, then important ones; once a real vault exists there, spikes on the host run only in the test account." (2.2 item 1)
- The spike identity's prefix is `invalid.kexat.spike`, with role accounts `_kxspike`, `_kxspike-parse` and `_kxspike-courier` and the install root `/Library/Application Support/KexatSpike/` (PD-99); spikes never use the test identity. Rows that need root or any other state outside the test account's home, and also Touch ID or the Secure Enclave, are blocked until maintainers rule on each (PRD OQ-106).
- "No code, install or experiment on a real Mac outside an approved spike or milestone task." "Experiments outside an approved spike are not allowed (AGENTS.md section 4); Phase 0 allows only the rows below and the tests of spike code of PD-152." (section 4; 2.2 item 1)
- "Spike code lives under a clearly marked `experiments/` directory (created at M0), in one folder per spike beside its report (its `README.md` is added by the move of the spike folders into `experiments/`, ticket #51; ADR 0047, amendment of 2026-12-14), runs only on a GitHub-hosted machine under the ADR 0042 amendment of 2026-12-28 (PD-167), in a disposable macOS guest run from a separate test account or, for rows that need Touch ID or the Secure Enclave and no root and for the timing parts of PD-134, in the separate test account of the project's Mac (PD-98), with the spike identity (PD-99), never touches a production vault, and is never imported by product crates or targets. When the result is recorded, the code is archived: it stays frozen in its folder beside the report (ADR 0047, amendment of 2026-12-14). The one trial on a GitHub-hosted runner (PD-140, section 4) is no exception to this rule: no code from `experiments/` runs on the machine of that trial. Tests of spike code are the one exception (PD-152): a test of a script or a crate under `experiments/` may also run on a standard GitHub-hosted runner from a workflow of this repository, and only when every condition of the ADR 0042 amendment of 2026-12-25 holds; read them there first, since this file does not repeat them. Such a test is not a spike run, and its result is never a spike result, also when it runs on the same kind of machine as a spike." (section 6)
- "Spike code is a prototype. It lives under `experiments/` (section 3), in its spike's folder beside the report, never in `crates/` or `app/`, and is archived after the spike report is written: it stays frozen in that folder (ADR 0047, amendment of 2026-12-14). Tests of that code are not spike runs and may also run on a standard GitHub-hosted runner, under the conditions of PD-152 (ADR 0042, amendment of 2026-12-25). No production crate or module may depend on it." (2.1)
- Identity (2.1): "a spike-only reverse-DNS prefix, spike role-account names (the courier's included, SA/S-10), a spike install root, spike socket paths and a spike-only keychain identifier that no production build ever uses." "Every spike is ad hoc signed under that spike identity" (no Developer ID exists in the first release, PD-47, ADR 0043).
- "Apple Development certificates are used only on Macs that hold no production vault (SEC 8)" (2.1), and: "Once a real vault exists on that Mac, T3 runs only in the test account and no Apple Development signing is used on that Mac (F1 RT-5)." (section 4)
- "No Apple account of any kind is needed (PD-47, ADR 0043)" (2.2 item 2).
- Matrix (2.1): "macOS 15, 26 and 27 for every row that touches launchd, local sockets, keychain, Secure Enclave, sandbox, TCC or the Installer (SA 11)."
- Touch ID in a VM is "UNVERIFIED and not relied on" (section 4, tier T3).

### Recording the result (section 6, 2.1)

- "Record the result (date, macOS versions, hardware, exact steps, raw outcome, pass or fail) in the spike's own entry, its report `experiments/<row-id>/README.md` written from the report template `experiments/TEMPLATE.md` (added by that move), then update the table that lists it. UNVERIFIED facts that the spike resolves are re-labelled VERIFIED with the date. After a result from another person's Mac that happens only after the repeat on the owner's Mac, inside a guest (second ADR 0042 amendment of 2026-12-28)." (section 6)
- "Record per run. macOS version and build, hardware model, keyboard (built-in Touch ID or Magic Keyboard with Touch ID), toolchain versions (Rust, Xcode and Swift, Go where used), exact commands, raw results, but never what the rule on fuzz runs in condition 8 of the ADR 0042 amendment of 2026-12-28 keeps out. One report per row in `experiments/<row-id>/README.md`, written from the report template `experiments/TEMPLATE.md` (added by the move of the spike folders into `experiments/`, ticket #51). Each passing gate becomes a permanent T2 or T3 regression case with an owner (OPE-04 item 4, OPE-10; owned by TESTING_STRATEGY)." (2.1)
- A pull request that records a result merges by the merge rule of AGENTS.md section 8, including its maintainer-approval cases.
- No secret in a report: "No secrets in logs, tests, fixtures, errors, crash reports, commits or chat" (section 3 rule 4).

### When a spike fails (section 6, 2.1)

- "If a spike fails, stop the dependent work and follow the named fallback only if the ADR or PD row pre-approved it (for example the FND-01 root session watcher, FND-02 fallback (a) in the ADR 0004 amendment, the `SA/S-3` fallback egress). Anything else is an ADR." (section 6)
- Each row ends as "**pass**, **fail with the named fallback taken** (the ADR named in the row gets a dated amendment, accepted through the ADR flow by the maintainers or, for an engineering matter, the CTO session (PD-112), before the dependent work package starts), or **fail, stop and escalate**." (2.1)
- "A spike result contradicts the design" is a stop-and-ask trigger (section 9). Use the `adr-flow` skill.
- "Every fallback taken is reflected in SA, SEC and the ADRs before the dependent work package starts. The Build agent never builds against a fallback that is not yet in the documents." (2.7)

### Claims follow spikes (section 6)

- "A claim that depends on a spike is not written in any text until the spike passes. Where a result narrows a claim, change SEC 11 first."
- SEC section 11 is the only claims list (section 2). See the `kexat-security` skill.

## Common Rationalizations

| Thought | Answer |
|---|---|
| "It passed 18 of 20, close enough." | Section 6 and 2.1: pass criteria are used exactly as written, never widened or softened. |
| "I will run it on my main account, it is quicker." | Section 4: nothing of a spike runs in the owner's daily account. A row runs at the first place that can do it, as IMPLEMENTATION_PLAN section 2.9 names it: a GitHub-hosted machine, then a disposable guest run from a separate test account, then, only for Touch ID or Secure Enclave rows with no root and the timing parts of PD-134, the Standard test account, with no `sudo` on the host. |
| "I will reuse the spike code in the crate." | Section 6: spike code is never imported by product crates or targets; it stays archived in its experiment folder. |
| "The spike will obviously pass, so I will write the claim now." | Section 6: claims follow spikes. |
| "It failed, so I will pick the fallback that seems best." | Section 6: follow the named fallback only if the ADR or PD row pre-approved it. Anything else is an ADR. |
| "I will run the test of this script or crate here first." | PD-152 and the ADR 0042 amendment of 2026-12-25: nothing under `experiments/` is executed on a development machine, and no crate there and no package from outside this repository that it needs is built, checked or linted there. Outside the place where its spike runs, a test of spike code runs only on a standard GitHub-hosted runner, started by a workflow of this repository, and only when every condition of that amendment holds. It is never a spike result. The two checks of the cleanup guide are no exception and never run on a development machine: after a host run or a guest run, `verify-clean.sh` runs in the test account of the host (`experiments/CLEANUP.md` section 5), and `check-report.sh` runs in the test account before the report leaves it; step 4.21 there says how the copy is checked after that. |
| "I will sign it with my Apple Development identity." | 2.1 and section 4: spikes are ad hoc signed under the spike identity; no Apple Development signing on a Mac that holds a production vault. |
| "The id is the same number, so it is the same spike." | Section 2: ids collide across documents; always qualify them, and never reuse a retired id. |

## Red Flags

- A spike run in the owner's daily account; a spike program that needs root or other state outside the test account's home run on the host; a cell run out of the order of places (a GitHub-hosted machine, then a disposable virtual Mac, then the owner's real Mac; IMPLEMENTATION_PLAN section 2.9 names the place of each row); a fuzz run, hostile or damaged input, a memory dump or a search of memory (PRD OQ-206) on a Mac that is not the owner's; a hosted run that breaks a condition of the ADR 0042 amendment of 2026-12-28, or a failed cell moved to another place to get a pass; `sudo` on the host; a blocked row (PRD OQ-106) run; the test identity used instead of the spike identity.
- Spike code outside its folder under `experiments/`, changed after its report was written, or imported by a product crate or target.
- A pass recorded against criteria that differ from the plan's row.
- An unqualified spike id.
- A real high-value secret used before throwaway generated ones, any real secret on a GitHub-hosted machine or on a Mac that is not the owner's, or a secret in a report.
- A claim in text whose spike has not passed.
- Work started that a Gate spike gates, before the spike resolved (three exceptions: an open timing part of a row that PD-134 (b) lists, which ends where PD-134 (c) says that the work stops, the rows that PD-174 (a) names for 0.1, and the rows that PD-177 gives new times for 0.1).
- A fallback taken that no ADR or PD row pre-approved.

## Verification

- The result entry holds date, macOS versions, hardware, exact steps, raw outcome and pass or fail, and matches the criteria in the plan's row.
- The table that lists the spike is updated, and UNVERIFIED facts the spike resolved are re-labelled VERIFIED with the date; after a result from another person's Mac, only after the repeat on the owner's Mac, inside a guest.
- The spike code is archived, frozen in its folder under `experiments/` beside the report, and nothing imports it.
- No claim in any text depends on a spike that has not passed; SEC 11 was changed first where a result narrowed a claim.
- Run [checklist.md](checklist.md).
