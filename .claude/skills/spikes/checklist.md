# Spikes checklist

Walk this list before running a spike and before recording one. Rules are in [SKILL.md](SKILL.md); citations are to [AGENTS.md](../../../AGENTS.md) and [IMPLEMENTATION_PLAN](../../../docs/architecture/IMPLEMENTATION_PLAN.md) section 2.

## Before running

- Is the spike named with its qualified id, and does it have a row in IMPLEMENTATION_PLAN section 2?
- Did I copy the pass criteria from that row exactly, with nothing widened or softened?
- Is this the right order (design-changing gates first; the risk register checked)?
- Does the row run where IMPLEMENTATION_PLAN section 2.9 places it (AGENTS.md section 4, PD-98, PD-167): on a GitHub-hosted machine only when every condition of the ADR 0042 amendment of 2026-12-28 holds, and otherwise, when it needs root or state outside the test account's home, only in a disposable macOS guest created, run and deleted from a separate test account; a Touch ID or Secure Enclave row with no root on the host in the Standard test account, with no `sudo`; a blocked row not at all until maintainers rule (PRD OQ-106)? For one trial only, a GitHub-hosted runner of a separate public scratch repository counts as a disposable machine too (PD-140). No backup is required, and nothing of a spike runs in the owner's daily account.
- Is a test of spike code kept apart from the spike run (AGENTS.md section 6, PD-152)? Outside the place where its spike runs, does it run only on a standard GitHub-hosted runner, started by a workflow of this repository, never on a development machine; does it meet every condition of the ADR 0042 amendment of 2026-12-25; and is its result cited nowhere as a spike result?
- Does the run use the spike identity, never the test identity: prefix `invalid.kexat.spike`, role accounts `_kxspike`, `_kxspike-parse` and `_kxspike-courier`, install root `/Library/Application Support/KexatSpike/` (PD-99), with socket paths and keychain identifier from IMPLEMENTATION_PLAN 2.1 "Identity values", all ad hoc signed, with no Apple Development signing on a Mac that holds a production vault?
- Am I using generated throwaway secrets first, and nothing important until the earlier steps are done?
- Does the code live in the spike's own folder under `experiments/`, with nothing in a product crate or target importing it?
- Is the macOS matrix (15, 26 and 27) covered for a row that touches launchd, local sockets, keychain, Secure Enclave, sandbox, TCC or the Installer?

## Recording

- Does the entry hold the date, macOS versions and build, hardware model, keyboard, toolchain versions, exact commands and steps, raw outcome, and pass or fail?
- Does the outcome match the row's criteria and nothing else?
- Is the report in the row's folder under `experiments/`, written from the template that the move of the spike folders into `experiments/` adds (ticket #51), free of any secret?
- Is the table that lists the spike updated, and is every UNVERIFIED fact the spike resolved re-labelled VERIFIED with the date?
- Is the spike code archived, frozen in its folder beside the report?
- Is the passing gate turned into a named T2 or T3 regression case with an owner?

## After the result

- Pass: did I write any claim that depends on it only now, and did a narrowed result change SEC 11 first?
- Fail with a pre-approved fallback: did the named ADR get a dated amendment accepted through the ADR flow by the maintainers or, for an engineering matter, the CTO session (PD-112), with SA, SEC and the ADRs updated before the dependent work package starts?
- Fail with no pre-approved fallback: did I stop the dependent work and escalate (an ADR, or PRD section 21 for `F1/SP-14` and `F1/SP-16`)?
- Does the result contradict the design? Then stop and ask maintainers.
- Is every spike id I cited qualified, with no id renumbered or reused?
