# Spikes checklist

Walk this list before running a spike and before recording one. Rules are in [SKILL.md](SKILL.md); citations are to [AGENTS.md](../../../AGENTS.md) and [IMPLEMENTATION_PLAN](../../../docs/architecture/IMPLEMENTATION_PLAN.md) section 2.

## Before running

- Is the spike named with its qualified id, and does it have a row in IMPLEMENTATION_PLAN section 2?
- Did I copy the pass criteria from that row exactly, with nothing widened or softened?
- Is this the right order (design-changing gates first; the risk register checked)?
- Am I in the separate macOS test user account on the project's Mac, with a full Time Machine backup taken first? (IMPLEMENTATION_PLAN 2.2 item 1 lets a spike that needs no Touch ID or Secure Enclave run in the local virtual machine, while AGENTS.md section 4 says the test account only. If the difference matters for your spike, stop and ask maintainers.)
- Does the run use the spike identity: spike-only reverse-DNS prefix, role-account names, install root, socket paths and keychain identifier, all ad hoc signed, with no Apple Development signing on a Mac that holds a production vault?
- Am I using generated throwaway secrets first, and nothing important until the earlier steps are done?
- Does the code live under `spikes/`, with nothing in a product crate or target importing it?
- Is the macOS matrix (15, 26 and 27) covered for a row that touches launchd, local sockets, keychain, Secure Enclave, sandbox, TCC or the Installer?

## Recording

- Does the entry hold the date, macOS versions and build, hardware model, keyboard, toolchain versions, exact commands and steps, raw outcome, and pass or fail?
- Does the outcome match the row's criteria and nothing else?
- Is the report at `docs/spikes/<row-id>.md`, free of any secret?
- Is the table that lists the spike updated, and is every UNVERIFIED fact the spike resolved re-labelled VERIFIED with the date?
- Is the spike code deleted or archived?
- Is the passing gate turned into a named T2 or T3 regression case with an owner?

## After the result

- Pass: did I write any claim that depends on it only now, and did a narrowed result change SEC 11 first?
- Fail with a pre-approved fallback: did the named ADR get a dated amendment accepted by maintainers through the ADR flow, with SA, SEC and the ADRs updated before the dependent work package starts?
- Fail with no pre-approved fallback: did I stop the dependent work and escalate (an ADR, or PRD section 21 for `F1/SP-14` and `F1/SP-16`)?
- Does the result contradict the design? Then stop and ask maintainers.
- Is every spike id I cited qualified, with no id renumbered or reused?
