# Spikes

This directory holds Phase 0 spike code and nothing else. A spike is a short, throwaway test with written pass criteria ([AGENTS.md](../AGENTS.md) section 6). [IMPLEMENTATION_PLAN section 2](../docs/architecture/IMPLEMENTATION_PLAN.md) is the single list of spikes, with each row's pass criteria, fallback and schedule. Whether a spike has run is shown by the status of its row in the plan's spike tables (plan Conventions: every row is "not run" until its report exists). Results go in [docs/spikes/](../docs/spikes/README.md), using [the report template](../docs/spikes/TEMPLATE.md).

## Rules

Each rule below is the source's own rule, with its citation.

### Where spike code lives

- Spike code lives only under `spikes/<qualified-id>/`, for example `spikes/F1-SP-16/` (plan 2.1 "Throwaway code"; AGENTS.md section 6 "Isolate"). The hyphenated directory name and one folder per row are conventions set by this README, not by any record: a slash cannot appear in a directory name, so the slash of a qualified ID is written as a hyphen. The plan's report path `docs/spikes/<row-id>.md` has the same issue and follows the same convention. The qualified ID with its slash stays the ID of record.
- Spike code is a prototype. It never goes in `crates/` or `app/`, and no production crate, module or target may depend on it or import it (plan 2.1; AGENTS.md section 6).
- Spike code is deleted or archived after the spike report is written (plan 2.1; AGENTS.md section 6).

### Where and how a spike runs

- A spike runs on the owner's own Mac, in the separate macOS user account used only for testing, with the spike identity and ad hoc signing, after a full Time Machine backup (PD-42 as amended by PD-46; plan 2.2 item 1; AGENTS.md section 4 and section 6).
- The spike identity is a spike-only reverse-DNS prefix, spike role-account names, a spike install root, spike socket paths and a spike-only keychain identifier that no production build ever uses (plan 2.1 "Identity"). Every spike is ad hoc signed (PD-47, ADR 0043).
- A spike never touches a production vault (AGENTS.md section 6). Apple Development certificates are used only on Macs that hold no production vault (plan 2.1; AGENTS.md section 4).
- Generated throwaway secrets only until the tests pass; then a few low-value real secrets; then important ones (PD-46 (b); ADR 0042; AGENTS.md section 4). Once a real vault exists on that Mac, spikes run only in the test account (plan 2.2 item 1).
- No code, install or experiment runs on a real Mac outside an approved spike. Phase 0 allows only the rows of plan section 2 (AGENTS.md section 4; plan 2.2 item 1).
- After every spike that changed state outside the test account, the owner runs and verifies the cleanup in [CLEANUP.md](CLEANUP.md) before the next spike starts. This is a convention set by this directory against the risk of RISK_REGISTER R-54, not a rule of a record.

Unresolved difference between records: PD-46 (a) and ADR 0042 say spikes run in the separate test account, and AGENTS.md sections 4 and 6 say the same. Plan 2.2 items 1 and 4 mention a local macOS virtual machine for rows that need no Touch ID or Secure Enclave and for the other macOS versions of the matrix. Only maintainers can settle this, through PRD section 21 (AGENTS.md section 9). Until they do, every spike row runs in the separate test account, and no spike runs in a virtual machine until maintainers rule on it through PRD section 21. If they allow it, every rule in this file (backup first, spike identity, ad hoc signing, the order of secrets, never near a production vault) applies inside the virtual machine, and it is launched only from the test account.

### Pass criteria and failure

- Pass criteria are the exact ones in plan section 2. They are never widened or softened to get a pass (AGENTS.md section 6; plan 2.1 "Outcome").
- A row ends as pass, fail with the named fallback taken, or fail, stop and escalate (plan 2.1 "Outcome"). If a spike fails, stop the dependent work and follow the named fallback only if the ADR or PD row pre-approved it; anything else is an ADR (AGENTS.md section 6, section 5). A fallback's ADR amendment must be accepted by maintainers through the ADR flow before the dependent work package starts (plan 2.1 "Outcome"; plan 2.7).
- If `F1/SP-14` or `F1/SP-16` fails, stop and raise it with maintainers through PRD section 21 (AGENTS.md section 6).
- A claim that depends on a spike is not written in any text until the spike passes. Where a result narrows a claim, change SEC 11 first (AGENTS.md section 6).

### Spike IDs

- Spike names are always qualified (`F1/SP-1`, `F2/S-6`, `SA/S-1`, `TM/SP-10`) because IDs collide across documents (AGENTS.md section 2).
- Do not renumber spikes and never reuse a retired or replaced ID. A new spike gets a new ID and a line in plan section 2 (AGENTS.md section 6).

### Third-party code

- AGENTS.md section 3 rule 5 applies to spike code: no build scripts that fetch code, no generated code from outside this repository, and third-party runtime crates only from the allowlist of ADR 0044, with any other crate needing its own ADR.
- No record says that spikes are exempt from rule 5, and no record sets a rule for dependencies inside spikes. Where a row needs a crate outside the allowlist, the row says how it is admitted: for `F1/SP-3` the crate is named by an ADR 0045 amendment before the row runs (plan section 2.3). Ask before adding any dependency to a spike.
- AGENTS.md section 3 rule 4 applies: a spike never prints or logs a secret, a key, a code or a token, and its tests use generated throwaway values.

### Reports

- One report per row, in `docs/spikes/` (plan 2.1 "Record per run"). The fields are in [the template](../docs/spikes/TEMPLATE.md).

## Not decided yet

- **The spike-only prefix.** The spike identity needs a spike-only reverse-DNS prefix that no production build ever uses (plan 2.1 "Identity"). It is distinct from the product prefix `<id>`, which the plan says is chosen at M0 once a domain is registered (plan Conventions; PD-56 records that no domain is registered). No spike runs until maintainers fix a spike-only prefix.
- **The script that builds `spikes/` targets under the spike identity.** Named as spike tooling in plan 2.2 item 6; no record fixes its name, place or content. A script under `scripts/` is a harness path (ADR 0047 item 7), so it arrives in its own pull request.
- **The archive for results and archived spike code.** Named in plan 2.2 item 6 and in AGENTS.md section 6 ("delete or archive"); no record fixes where it is.
- **The Xcode and Swift pin, Go for the age reference binary and cargo-fuzz.** Listed with the toolchain in plan 2.2 item 6; only the Rust toolchain is pinned so far (`rust-toolchain.toml`). A pinned nightly for fuzzing is decided by its own ADR (ADR 0047 item 9).
