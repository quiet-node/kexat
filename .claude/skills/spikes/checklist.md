# Spikes checklist

Walk this list before running a spike and before recording one. Rules are in [SKILL.md](SKILL.md); citations are to [AGENTS.md](../../../AGENTS.md) and [IMPLEMENTATION_PLAN](../../../docs/architecture/IMPLEMENTATION_PLAN.md) section 2.

## Before running

- Is the spike named with its qualified id, and does it have a row in IMPLEMENTATION_PLAN section 2?
- Did I copy the pass criteria from that row exactly, with nothing widened or softened?
- Is this the right order (for 0.1 as PD-174, PD-177 and PD-186 set it, AGENTS.md section 1; otherwise design-changing gates first; the risk register checked)?
- Does each cell of the row run at the place that IMPLEMENTATION_PLAN section 2.9 names (AGENTS.md section 4, PD-98, PD-167), and have the maintainers said yes to the row before its first run? Place 1, a GitHub-hosted machine: only when every condition of the ADR 0042 amendment of 2026-12-28 holds, never for a cell that dumps or searches memory (its condition 7), and, for every row but SA/S-32, what section 2.9, First run, asks has passed. Place 2: only in a disposable macOS guest created, run and deleted from a separate test account. On a Mac that is not the owner's, such a guest holds only generated or published test values and throwaway accounts, and no fuzz run, corpus replay, search for a failing input, cell with hostile or damaged input or memory dump runs there: each of these runs in a guest on the owner's Mac. A cell that searches memory without a dump is kept off such a Mac as well until PRD OQ-206 is answered. Place 3, the project's Mac: only in the Standard test account, with no `sudo`, and only for a cell that needs Touch ID or the Secure Enclave and neither root nor other state outside that account's home, or for a timing part of PD-134 once the release candidate exists. A cell moves from place 1 to place 2 only where that amendment allows it, never because it failed. A blocked row does not run until maintainers rule (PRD OQ-106). No backup is required, and nothing of a spike runs in the owner's daily account.
- Is a test of spike code kept apart from the spike run (AGENTS.md section 6, PD-152)? Outside the place where its spike runs, does it run only on a standard GitHub-hosted runner, started by a workflow of this repository, never on a development machine; does it meet every condition of the ADR 0042 amendment of 2026-12-25; and is its result cited nowhere as a spike result?
- Does the run use the spike identity, never the test identity: prefix `invalid.kexat.spike`, role accounts `_kxspike`, `_kxspike-parse` and `_kxspike-courier`, install root `/Library/Application Support/KexatSpike/` (PD-99), with socket paths and keychain identifier from IMPLEMENTATION_PLAN 2.1 "Identity values", all ad hoc signed, with no Apple Development signing on a Mac that holds a production vault?
- Am I using generated throwaway secrets first, and nothing important until the earlier steps are done? On a GitHub-hosted machine, and on a Mac that is not the owner's, are only generated or published test values used, and never a real secret?
- Does the code live in the spike's own folder under `experiments/`, with nothing in a product crate or target importing it?
- Is the macOS matrix (15, 26 and 27) covered for a row that touches launchd, local sockets, keychain, Secure Enclave, sandbox, TCC or the Installer?

## Recording

- Does the entry hold the date, macOS versions and build, hardware model, keyboard, toolchain versions, exact commands and steps, raw outcome, and pass or fail? For a hosted run, does it also hold everything that "Recording" in the ADR 0042 amendment of 2026-12-28 lists? For a run in a guest, does it hold the `csrutil status` of the guest and say when the Mac was not the owner's, without naming the person? At every place, does it leave out what condition 8 there keeps out?
- Does the outcome match the row's criteria and nothing else?
- Is the report in the row's folder under `experiments/`, written from the template that the move of the spike folders into `experiments/` adds (ticket #51), free of any secret?
- Is the table that lists the spike updated, and is every UNVERIFIED fact the spike resolved re-labelled VERIFIED with the date, after a result from another person's Mac only after the repeat on the owner's Mac, inside a guest?
- Is the spike code archived, frozen in its folder beside the report?
- Is the passing gate turned into a named T2 or T3 regression case with an owner?

## After the result

- Pass: did I write any claim that depends on it only now, and did a narrowed result change SEC 11 first?
- Fail with a pre-approved fallback: did the named ADR get a dated amendment accepted through the ADR flow by the maintainers or, for an engineering matter, the CTO session (PD-112), with SA, SEC and the ADRs updated before the dependent work package starts?
- Fail with no pre-approved fallback: did I stop the dependent work and escalate (an ADR, or PRD section 21 for `F1/SP-14` and `F1/SP-16`)?
- Does the result contradict the design? Then stop and ask maintainers.
- Is every spike id I cited qualified, with no id renumbered or reused?
