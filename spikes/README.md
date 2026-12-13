# Spikes

This directory holds Phase 0 spike code and nothing else. A spike is a short, throwaway test with written pass criteria ([AGENTS.md](../AGENTS.md) section 6). [IMPLEMENTATION_PLAN section 2](../docs/architecture/IMPLEMENTATION_PLAN.md) is the single list of spikes, with each row's pass criteria, fallback and schedule. Whether a spike has run is shown by the status of its row in the plan's spike tables (plan Conventions: every row is "not run" until its report exists). Results go in [docs/spikes/](../docs/spikes/README.md), using [the report template](../docs/spikes/TEMPLATE.md).

## Rules

Each rule below is the source's own rule, with its citation.

### Where spike code lives

- Spike code lives only under `spikes/<qualified-id>/`, for example `spikes/F1-SP-16/` (plan 2.1 "Throwaway code"; AGENTS.md section 6 "Isolate"). The hyphenated directory name and one folder per row are conventions set by this README, not by any record: a slash cannot appear in a directory name, so the slash of a qualified ID is written as a hyphen. The plan's report path `docs/spikes/<row-id>.md` has the same issue and follows the same convention. The qualified ID with its slash stays the ID of record.
- Spike code is a prototype. It never goes in `crates/` or `app/`, and no production crate, module or target may depend on it or import it (plan 2.1; AGENTS.md section 6).
- Spike code is deleted or archived after the spike report is written (plan 2.1; AGENTS.md section 6).

### Where and how a spike runs

- No backup is required before a spike (PD-98). A spike row that needs root, an installer, a role account, a LaunchDaemon, a system-wide file, a packet-filter change or any other state outside the test account's home runs only in a disposable local macOS guest (UTM with Apple's Virtualization framework), created fresh and deleted after use, with at most two guest installations at a time; it never runs on the host. Only rows that need Touch ID or the Secure Enclave and no root run on the owner's own Mac, in the separate macOS user account used only for testing, a Standard account in which no spike uses `sudo`. A row that needs both does not run until maintainers rule on it (PRD OQ-106). Each plan row is marked host, guest or blocked (plan 2.1 "Where a row runs"). Every spike uses the spike identity and ad hoc signing (PD-42 as amended by PD-46 and PD-98; plan 2.2 item 1; AGENTS.md section 4 and section 6).
- The spike identity is a spike-only reverse-DNS prefix, spike role-account names, a spike install root, spike socket paths and a spike-only keychain identifier that no production build ever uses (plan 2.1 "Identity"). PD-99 fixes the prefix `invalid.kexat.spike`, the role accounts `_kxspike`, `_kxspike-parse` and `_kxspike-courier`, and the install root `/Library/Application Support/KexatSpike/`, which exists only in a guest; the socket paths, the keychain identifier and the package receipt identifier are open (PRD OQ-103). Every spike is ad hoc signed (PD-47, ADR 0043).
- A spike never touches a production vault (AGENTS.md section 6). Apple Development certificates are used only on Macs that hold no production vault (plan 2.1; AGENTS.md section 4).
- Generated throwaway secrets only until the tests pass; then a few low-value real secrets; then important ones (PD-46 (b); ADR 0042; AGENTS.md section 4). Once a real vault exists on that Mac, spikes on the host run only in the test account (plan 2.2 item 1).
- No code, install or experiment runs on a real Mac outside an approved spike. Phase 0 allows only the rows of plan section 2 (AGENTS.md section 4; plan 2.2 item 1).
- After every host spike, the owner runs and verifies the test-account steps of the cleanup in [CLEANUP.md](CLEANUP.md) before the next spike starts; a guest is cleaned by deleting it (PD-98). This is a convention set by this directory against the risk of RISK_REGISTER R-54, not a rule of a record.

PD-98 (2026-12-13, ADR 0042 amendment of 2026-12-13) settles where spike rows run, which PD-46 (a), ADR 0042, AGENTS.md sections 4 and 6 and plan 2.2 items 1 and 4 had worded differently. Every rule in this file (spike identity, ad hoc signing, the order of secrets, never near a production vault) applies inside a guest too. The guest tool is installed for, and guests are created, run and deleted only from, the host's separate test account; nothing of a spike runs in the owner's daily account. Any administrator step is performed by the owner in person; no agent uses `sudo` or enters an administrator password.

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

- **The rest of the spike identity.** PD-99 fixes the prefix, the role accounts and the install root. The socket paths, the keychain identifier and the package receipt identifier are open (PRD OQ-103), to be answered before the first spike that uses each runs.
- **Rows that need both Touch ID or the Secure Enclave and root.** They do not run until maintainers rule on each (PRD OQ-106).
- **Timing in a guest.** Whether a timing measured in a guest can meet a timing criterion is open (PRD OQ-107); meanwhile a guest timing is recorded as a guest value and meets no timing criterion.
- **The script that builds `spikes/` targets under the spike identity.** Named as spike tooling in plan 2.2 item 6; no record fixes its name, place or content. A script under `scripts/` is a harness path (ADR 0047 item 7), so it arrives in its own pull request.
- **The archive for results and archived spike code.** Named in plan 2.2 item 6 and in AGENTS.md section 6 ("delete or archive"); no record fixes where it is.
- **The Xcode and Swift pin, Go for the age reference binary and cargo-fuzz.** Listed with the toolchain in plan 2.2 item 6; only the Rust toolchain is pinned so far (`rust-toolchain.toml`). ADR 0054 decided that fuzzing runs `cargo-fuzz` 0.13.2 on a separately pinned, dated nightly; the nightly's date, its components and the file that pins it are not set yet, and are set by the harness change that first needs them (the fuzz spikes of M0, QA/S-2 and F2/S-1, or at the latest the CI change at M1).
