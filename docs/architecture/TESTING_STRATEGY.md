# Testing Strategy

**Status:** blueprint document, design phase (updated 2026-12-09 for the Rust core and Swift app design of ADR 0044 and the test tiers and coverage rules of PD-54). Nothing here has been run. No code or experiment exists yet; every number marked "starting value" is confirmed or replaced by the spike or measurement named next to it. Facts about Apple platform behaviour that were not checked against a fresh primary source are marked UNVERIFIED.

**Sources of truth, in priority order:** the ADRs (especially [0033](../adr/0033-no-custom-crypto-review-gate.md), [0035](../adr/0035-forward-only-migration-format-window.md), [0036](../adr/0036-devicekeys-test-seam-test-tiers.md), [0042](../adr/0042-zero-budget-verification-and-review.md), 0044 and 0045), [PRD](../product/PRD.md) (acceptance criteria AC-01 to AC-61 in section 17), [SYSTEM_ARCHITECTURE](SYSTEM_ARCHITECTURE.md) (SA), [SECURITY_ARCHITECTURE](../security/SECURITY_ARCHITECTURE.md) (SEC, verification plan in section 12), [THREAT_MODEL](../security/THREAT_MODEL.md) (TM v2), the spike list in [IMPLEMENTATION_PLAN](IMPLEMENTATION_PLAN.md) section 2 and the open concerns in [RISK_REGISTER](RISK_REGISTER.md).

**What this document is for.** It answers four questions. What is each kind of test able to prove, and what can it never prove? Which test and which tier decides each acceptance criterion? Which attacks, faults and loads must the product survive before a release candidate is allowed out? Which human-run scripts must be performed on a real Mac with a real fingerprint? It does not schedule work; the implementation plan does that.

## Contents

1. Principles and when tests are written
2. Test tiers T1, T2 and T3: what each proves and cannot prove
3. Test types and test IDs
4. Acceptance criteria mapped to test type and tier
5. Failure scenarios mapped to tests
6. Security testing
7. Reliability testing
8. Performance budgets and how they are measured
9. Release gates
10. Spikes converted into permanent regression tests
11. Manual test scripts for the physical tier (T3)
12. Test environment, fixtures and evidence
13. Limits of this strategy, blocked tests and new QA spikes

## 1. Principles and when tests are written

1. **The product's claims set the test bar, not the other way round.** Every statement the product may make is listed in SEC 11.1; every statement it must not make is in SEC 11.2. A claim with no passing decisive test is withdrawn from the documentation until the test passes (NFR-08, NFR-10, AC-57). Section 9 (RG-14) enforces this mechanically.
2. **Tests replace the key holder, never the core's rules.** The core binary is byte-for-byte the same in test and production (ADR 0036, SA 3.13). There is no test mode, no skip-Touch-ID flag and no trust-anything path. The only seams are the `DeviceKeys` protocol in the Swift app (software keys exist only in a separate test bundle), the injectable clock, and the injectable storage and file-system layer used by pure-logic crates in T1. None of these seams is reachable in a release artifact; RG-10 proves it.
3. **A passing test on a stand-in proves the logic, not the hardware.** Software keys in T1 and T2 prove that the core verifies signatures, binds them to the right bytes and consumes them once. They do not prove that Touch ID gates the key, that the Secure Enclave key is non-exportable, or that `biometryCurrentSet` invalidates on a fingerprint change. Only T3 proves those. The strategy never lets a T1 or T2 result stand in for a T3 result on a hardware claim.
4. **Hostile input is the default input.** Every byte stream an agent, a backup file or a Bitwarden export can influence is a fuzz target (section 6.1). The crash budget is zero: a Rust panic in the core or helper (an `unwrap`, `expect`, out-of-range index or arithmetic overflow on input-derived data) is a security bug (SA 8, F2 RT-2, ADR 0005).
5. **Canary values, never real secrets.** Every test secret carries a random canary marker (`CANARY-` plus 16 random Crockford characters, fresh per run). Leakage tests are searches for the canary in every place an agent, another program or the disk could see it, in raw, UTF-16, base64, hex and percent-encoded forms. No test uses a real credential, a real owner vault or a real recovery key. T3 uses throwaway accounts and throwaway tokens.
6. **Fail closed is a tested property.** For each trust anchor, floor, MAC, pointer and hint, the test suite includes a case where it is missing, tampered, older or newer than expected, and asserts Kexat locks or degrades rather than serving.
7. **Delicate code is tested before it is written, and unsure means test-first.** Ordinary features follow smoke-confirm-then-harden: implement fully, run the fast build check and targeted tests, let the owner of the change smoke-test it, then write the full tests and reach the coverage floor. The carve-out: for security-sensitive and data-loss code, the tests are written first and the code is accepted only when they pass. The test-first list is: approval statement and consumption, key hierarchy and slot rotation, staged generations and `CURRENT` commit, migration, backup format and restore, log chain and anchors, version floors and peer admission, helper framing and every parser, policy check order, cryptographic compositions, install and update paths, and anything that releases a value or a signature. **Catch-all: code that might belong on the list does belong on it.** There are no silent exceptions: a change that skips test-first on a listed area says so in its pull request with the reason, and a reviewer accepts or rejects the exception in writing (PD-54, ADR 0036).
8. **Merge-time bar.** Before any pull request merges: T1 green on Linux and macOS, T2 green on the supported macOS versions, fuzz smoke and corpus replay green, secret-leak scans clean, `cargo deny` and `cargo vet` green (ADR 0044), and coverage at the floor in RG-01: 95 percent on decision logic, 85 percent elsewhere (PD-54). Coverage is a floor, not a goal; it never substitutes for the mappings in section 4.

## 2. Test tiers

The tiers are fixed by ADR 0036 as amended by PD-54. This section adds what each tier proves and what it cannot, plus the infrastructure each needs.

| | T1: portable logic | T2: macOS virtual machine (local, then hosted runners) | T3: the owner's Mac, test account, Touch ID and a person |
|---|---|---|---|
| **Where** | `cargo test` with the pinned Rust toolchain in free CI on Linux and macOS (hosted runners) and on any developer machine, for every Rust crate with no platform imports; the Swift app's pure view-model tests run on macOS runners only | Disposable macOS guest VM per job, restored from a clean image, in a local virtual machine on the owner's Mac while the repository is private and on free GitHub-hosted macOS runners once it is public (ADR 0042), with the test identity (ad hoc signed, separate reverse-DNS prefix, role accounts, install root, plists and socket paths) and the `DeviceKeys` software seam | The owner's own Mac with Touch ID, in a separate macOS user account used only for testing, with the test identity and ad hoc signing, after a full Time Machine backup (PD-46, ADR 0042); a person; real iCloud Drive and Dropbox folders and a real iPhone if the owner has them; a real SSH server. Cases that need a second Mac, several Macs or macOS versions on hardware are not run (stated gaps below) |
| **Runs** | Every commit; fuzz smoke every commit; long fuzz nightly, and 24 hours per target group on every release candidate (RG-04; host and schedule: PRD OQ-57) | Subset every pull request; full nightly and on every release candidate | Every release candidate on the macOS version of the owner's Mac; a short canary subset after a macOS update |
| **Proves** | Policy and check order; every refusal and its code; guard-level rules; grant lifecycle with an injected clock; approval statement encoding, minting, verification and single use; key hierarchy and label registry; backup snapshot, segment, name and manifest formats; log chain and anchor MAC; helper frames and every parser (with fuzzing); staged-generation logic under crash at every I/O operation; migration logic; version floors; popup view-model rendering rules; recovery-key encoding; known-answer vectors for every primitive of ADR 0045 | The assembled system on real macOS services: installer and postinstall, role accounts and file permissions, launchd (restart, socket activation), socket peer admission (audit token and code-signature check, F1/SP-16), the helper sandbox, sockets and their ACLs, `ssh-agent` against a local `sshd`, `http_request` against a local TLS server with a test CA, the age crate cross-checked against the pinned reference binary, the backup courier into temporary folders, update, uninstall and reinstall, version skew, process-level kill, disk-full volumes, corrupted files, spill scans, network capture, scripted MCP and CLI clients | Secure Enclave key creation and non-exportability, Touch ID gating, no click or password path, `biometryCurrentSet` invalidation, real sleep and wake, logout, fast user switching, restart, screen lock, real cloud-synced folders and eviction, real agent programs, real servers, the clipboard and iPhone, Full Disk Access and override behaviour for role-account isolation, human readability of popups |
| **Cannot prove** | Anything about the real OS, hardware keys, launchd, sandbox, timing on real disks, or user-visible behaviour. A green T1 never decides, by itself, the part of an AC that names the Mac, Touch ID, a window or a restart. Where an AC mixes logic with such a part, section 4 splits the decisive cell (for example T1 plus T3) and names the script that proves the hardware or window part | Any claim about the Secure Enclave, Touch ID, biometry or real cloud providers. Guest-VM timing is not a performance result. Whether a guest VM exposes a Secure Enclave or Touch ID is UNVERIFIED and not relied on (ADR 0036, ADR 0042) | Statistical confidence (a person runs each script a few times), long-running fuzz, or exhaustive fault enumeration. A pass is a point observation on named hardware and OS builds. **Stated gaps (PD-54):** no real power-cut test and no cross-hardware restore test (a second Mac or another hardware class) is run; both claims stay unproven and are named as limits in section 13.1 |
| **Needs** | The pinned Rust toolchain only. Contributors without a paid Apple team, and without a Mac for the Rust crates, can run it (E-6) | The owner's Mac running a local macOS guest (Apple's Virtualization framework through a free tool) with reboot, login window, user creation, preloaded privacy permissions and a snapshot restore per job while the repository is private; free GitHub-hosted macOS runners once it is public (ADR 0042), for the jobs QA/S-1 shows they can run, since hosted runners cannot be assumed to allow reboots, login-window tests or role-account creation (UNVERIFIED) | The owner's one Apple silicon Mac with Touch ID, a separate test account, a full Time Machine backup before spikes and release-candidate runs, a test SSH server, throwaway accounts, and an iPhone if the owner has one. Not available: a second Mac, a Mac at another macOS version, a clean spare Mac for install, a power-switch rig (QA/S-3). Once a real vault exists on that Mac, T3 runs only in the test account and F1 RT-5 stands |

**Supported macOS versions.** The SA/S-1 spike names macOS 15, 26 and 27; the release fixes the exact list. T2 runs on every listed version. T3 runs on the macOS version of the owner's Mac for every release candidate (PD-46); the other listed versions run T2 only, in the virtual machine, and their T3 cases are a stated gap.

**Decisive tier.** For each acceptance criterion in section 4, one tier is decisive: its pass is what lets the criterion count as met for a release. Other tiers listed are supporting: they catch regressions early and localize failures but never replace the decisive result. Of the 54 acceptance criteria in scope for the first release (AC-01 to AC-61 less the five deferred by PD-48: AC-20, AC-21, AC-22, AC-46 and AC-47), 15 have T3 alone as the decisive tier, 4 more are split between T1 and T3, 4 are decided by a release gate, and 31 by T2 or T1 (section 4). Counting the split ones, 19 of 54 (35 percent) need a T3 result for some part of the decision, above the "about a quarter" in SA 3.13.

**Cadence.**

| Trigger | T1 | T2 | Fuzz | Other |
|---|---|---|---|---|
| Every pull request | Full on Linux and macOS | Smoke subset (install, unlock, Free use, Ask approval with software keys, one kill-at-step operation) | 5 minutes per target, corpus replay (`cargo-fuzz`) | Format, clippy, claim lint, `cargo deny`, `cargo vet`, secret-leak scan, dependency allowlist diff, coverage floor |
| Nightly | Full | Full, including the real 5-minute popup wait and the disk-full and corruption matrices | 1 hour per target | Performance trend on the reference Mac, spill scan, differential suite |
| Weekly | | Kill-at-step full process matrix, 500 iterations per operation | 8 hours per target group | |
| Release candidate | Full | Full on every supported macOS | 24 hours per target group in process with `cargo-fuzz` and sanitizers, built from the candidate's commit, plus the same 24 hours in T2 against the candidate's binaries over their real sockets (RG-04, 6.1; host and schedule: PRD OQ-57) | Everything in section 9, then T3 |
| After a macOS update | | Full | | T3 canary subset: MS-01 (install only), MS-06 |

## 3. Test types and test IDs

| Code | Test type | Meaning |
|---|---|---|
| UT | Unit | Deterministic example-based test of one module |
| PT | Property or model test | Generated inputs or operation sequences checked against an invariant or a reference model |
| FZ | Fuzz | Coverage-guided or structure-aware mutation of a parser or handler with `cargo-fuzz` and sanitizers; crash, panic, hang and unbounded memory are failures |
| DF | Differential | Same inputs to Kexat and to an independent implementation; any unlisted divergence fails |
| IT | Integration | Real processes and real OS services in T2, or real hardware in T3 |
| FI | Fault injection | Crash, kill, power cut, ENOSPC, corruption or clock change at a chosen point |
| SS | Scan | Search for canaries or forbidden bytes in files, memory, logs, network or artifacts |
| PF | Performance | Measurement against a budget in section 8 |
| UI | UI automation or snapshot | Rendered window checked against a fixture |
| MT | Manual test script | Human-run T3 script in section 11 |
| DOC | Documentation or claim check | Automated or reviewed check of text against SEC 11 |
| RG | Release gate | Pipeline or process check in section 9 |

**ID scheme.** Test IDs are stable and never reused: `FZ-nn` fuzz targets, `DF-nn` differential suites, `HS-nn` hostile-string categories, `AS-nn` approval-statement cases, `VF-nn` floor and downgrade cases, `SC-nn` scans, `IA-nn` isolation and admission cases, `PD10` for the indistinguishability suite, `FI-nn` fault-injection matrices, `PB-nn` performance budgets, `RG-nn` release gates, `MS-nn` manual scripts, `REG-<spike id>` regression cases converted from spikes. In the code base each test is tagged with the acceptance criterion or requirement it serves (for example a test attribute `ac: AC-12`). A CI job fails if any AC-xx in PRD section 17 has no tagged test, if any decisive tier in section 4 has no passing test for the candidate, or if a test tagged with an AC id that no longer exists remains (the check reads PRD section 17, so IDs stay in step with the PRD).

## 4. Acceptance criteria mapped to test type and tier

Legend: **bold** tier is the decisive tier; "T1 + T3" means T1 decides the logic and T3 the hardware or window part. "Also" lists supporting tiers. The last column says what the decisive test asserts, with the PRD's own words as the oracle. Criteria shaped by a decision test the decided text (PD number in the row), and the items still open are listed in section 13.2.

### 4.1 Guard levels and approval

| AC | Test types | Decisive | Also | What the test asserts |
|---|---|---|---|---|
| AC-01 | UT, PT | **T1** | T2 | For every creation route (owner add, import, agent add, setup import), the new secret's level is Ask; an agent request carrying a level field does not change it; imported card, note and identity items are Never; Bitwarden SSH-key items are Ask. Property test over route and input combinations. T2 repeats through the real socket faces |
| AC-02 | IT, UT | **T2** | T1 | Free `http_request` against a local TLS server completes with no popup; one use entry is in the log |
| AC-03 | MT, IT | **T3** | T1, T2 | MS-06: unlock once, lock the screen on the real Mac, run a Free use, it succeeds. T1 asserts screen-lock state is not an input to Free policy |
| AC-04 | MT, UT, IT | **T3** | T1, T2 | MS-03: real Touch ID is the only way to approve; the popup has no approve button and no password field (T2 UI test inspects the accessibility tree of the popup window for any control other than the system sheet trigger); two approvals in a row need two fingerprints. T1 asserts the statement is consumed once and release needs a verifying signature |
| AC-05 | UT, UI, MT | **T2** | T1, T3 | Popup view model contains requester program, process start time, secret, place and reason; reason is in the untrusted area. T2 snapshot of the real window; MS-03 human read |
| AC-06 | UT, UI, FZ | **T2** | T1, T3 | Hostile-string corpus (section 6.3) in the reason, names and requester: text appears only inside the untrusted area; Kexat-written parts pixel-identical to the baseline snapshot |
| AC-07 | UT, UI, IT | **T1 + T2** | T3 | Injected clock: denied, closed and no answer each give a distinct refusal; 299.9 seconds gives none, 300 seconds gives `no answer`; each refusal is logged. T2 closes and denies the real popup window and performs the real 5-minute wait nightly. MS-03 repeats one real wait |
| AC-08 | UT, IT | **T2** | T1 | A second session, a restarted agent and a second agent each get their own popup. T2 uses real stub-agent processes so session identity comes from the real process root and start time |
| AC-09 | MT, UT | **T3** | T1, T2 | MS-06: screen locked, nobody present, Ask request, no fulfilment, `no answer` at 5 minutes. As amended by PD-29 (formerly OQ-29): (a) approval already given, then lock: the approval survives, a repeat use in that session is served while the approval is live, and it ends at session end or one hour; (b) Ask request made while locked, from a session with no live approval for that secret: refused at once with `owner_away`, no popup, no cut-off count (T1 model test in AC-12 sequences, T2 end to end, T3 on a real lock); (c) the same request for a Never secret, an empty place and an unknown handle returns the PD-10 `nothing_available` reply, byte-identical in length, timing class and log shape (PD10 suite, section 6.7, run once with the screen locked and once unlocked); (d) the agent may ask again after unlock and then gets the normal popup |
| AC-10 | UT, IT, SS | **T2** | T1 | Reply for a Never secret is byte-identical to the reply for an empty place; no popup; no alert; no cut-off count; log entry marks the touch. T2 adds timing equivalence, log-growth equivalence and backup side-effect equivalence (PD-10, F4/S7, F5/SP-2) |
| AC-11 | UT | **T1** | | One refusal creates no alert |
| AC-12 | PT, IT, MT | **T1 + T3** | T2 | Model test over sequences of outcomes (denied, closed, unanswered, yes) from many sessions: cut-off exactly after 3 consecutive non-yes outcomes; a yes resets the count; refusals without a popup do not count; an owner action that ends without a yes does not count (ADR 0019); an owner action started while an agent popup is on screen re-queues that popup without counting it and shows it again afterwards with a fresh 5-minute clock, and an explicit owner "No" on an agent popup counts (ADR 0019); exactly one alert naming the sessions; Free unaffected; during the cut-off an agent-typed value for a Free secret (its own Touch ID popup, FR-28) is refused; resume only on a Touch ID in the owner window; nothing replayed. T2 runs the sequence end to end. T3 (MS-03 step 4) decides the part that needs a real fingerprint: resume only by Touch ID in the owner window |
| AC-13 | UT, DOC | **T1** | T2 | Settings schema has no key that disables or weakens a check (schema scan); an agent request to turn checks off is refused and logged |
| AC-14 | UT, IT, MT | **T3** | T1, T2 | T1 and T2: each request kind in the PRD list is refused and logged; each owner action in FR-42 is refused without a signature bound to its change digest; one signature never approves a second change (AS-08). T3 (MS-03): the real Touch ID prompt names exactly that change. Resistance to a screen-controlling agent is tested by MS-07 and reported as observation only (PD-23) |
| AC-39 | UT | **T1** | T2 | After a level change the next request follows the new level, and every earlier approval for that secret has ended; the same for every other policy or value change (A-14 settled by design: any policy change ends existing grants, review SEC-10) |
| AC-40 | IT, UT | **T2** | T1 | Stub agent states a false name; popup and log show the program and start time Kexat established |
| AC-41 | UT, MT | **T3** | T1, T2 | T1 with injected clock: expiry at 3600 seconds including a simulated sleep gap; session end cuts the approval; restart of the agent is a new session. MS-06: real sleep over one hour on a real Mac, wake, new popup (the `mach_continuous_time` claim is hardware and OS behaviour) |
| AC-42 | IT, MT | **T3** | T2 | T2: `launchctl kickstart`, SIGKILL and package update each start the core locked; every request including Free gets `vault_locked`. MS-06: real restart, logout and login do not unlock; only Touch ID does. No idle auto-lock (PD-52): T1 asserts that no timer or idle input is an input to the lock state, and MS-06 leaves the unlocked Mac idle for hours and shows Free and an approved Ask still work |
| AC-43 | MT, UT, DOC | **T3** | T1, T2 | MS-04: no enrolled fingerprint, no approval by click or typed password; Ask refused at 5 minutes and counted; Kexat tells how to restore Touch ID. PD-40 (formerly OQ-42): when `DeviceKeys` reports no biometric hardware at all, an Ask request is refused at once with `touch_id_unavailable`, no popup, no cut-off count (T1 with `DeviceKeys` reporting "no hardware", T2 end to end); when Touch ID exists but is temporarily unavailable (lid closed, no fingerprint enrolled, lockout) the old path applies unchanged: popup, 5-minute wait, counted. Requests for Never, empty and unknown places on a Mac with no hardware still return the PD-10 `nothing_available` reply, byte-identical to the unlocked-hardware case. T1 drives the same path with `DeviceKeys` reporting "unavailable". DC checks the user documentation, install steps and the refusal text each state that a Mac without Touch ID cannot use Ask |
| AC-44 | MT, UT | **T3** | T1, T2 | MS-03: view and copy each prompt Touch ID with no grace window; list and log views do not. T1 and T2 assert each view call needs its own signature bound to its digest, including two views within one second |
| AC-45 | PT, IT | **T2** | T1 | Two stub sessions request at once: one popup on screen at a time (queue property test in T1; real window count in T2) |

### 4.2 Using secrets

| AC | Test types | Decisive | Also | What the test asserts |
|---|---|---|---|---|
| AC-15 | IT, SS | **T2** | T3 | Request through Kexat to a local TLS server; the canary key value is searched for in the Kexat reply, the agent's environment, the agent's readable files, the agent's output, the agent-side process arguments and the shim's logs. Scrubber cases in section 6.8. The word "blind" in documentation additionally needs MS-10 (AC-57) |
| AC-16 | UT, IT | **T2** | T1 | Different host, subdomain, port, scheme and look-alike encodings (C-4: one exact API host) are refused with a reason and logged |
| AC-17 | IT, MT | **T2** | T3 | Local fake API for each route listed as blind, credential only in one login header; canary scan as AC-15. A route is listed as blind only after MS-10 passes against the real service with a throwaway credential (PD-25) |
| AC-18 | IT, DF, MT | **T2** | T1, T3 | Local `sshd`: login works; no private key in any file or output the agent can read; host key mismatch refused; `ssh-keygen -Y sign` (commit signing) refused; forwarding refused; DF-01 against stock ssh-agent. MS-09 repeats against a real server |
| AC-19 | UT, IT, MT | **T2** | T1, T3 | Hand-over through `kexat run` shows the label and a log entry; switch off means never handed over at any level; an agent request to switch it on is refused; for Ask with the switch on, the popup states the agent will receive the value (MS-03 human read); over Remote Login, Free hand-over is off by default while Free blind uses still work and are logged (FR-24) |
| AC-20 | IT, MT | Deferred | | Out of the first release (PD-48, ADR 0046): no browser extension and no website fill ship, so no test runs. The test returns with the extension (roadmap) |
| AC-21 | UT, IT | Deferred | | Out of the first release (PD-48, ADR 0046); returns with the extension |
| AC-22 | IT | Deferred | | Out of the first release (PD-48, ADR 0046): signup and change-password fill (FR-26) ship with the extension |
| AC-46 | MT, UT | Deferred | | Out of the first release (PD-45 c, PD-48): no passkey sign-in ships, and an imported passkey item cannot be used by any agent request (T1 asserts the refusal). Returns with passkey support |
| AC-47 | UT, IT | Deferred | | Out of the first release (PD-48, ADR 0046): the text-message code case belongs to website fill. Returns with the extension |
| AC-48 | UT, IT, SS | **T2** | T1 | Lookup returns only name and level for Free and Ask; no value, username, note or custom field (canary scan); Never-only place identical to an empty place (bytes, timing, log, backup) |

### 4.3 Changes and log

| AC | Test types | Decisive | Also | What the test asserts |
|---|---|---|---|---|
| AC-23 | UT, IT | **T2** | T1 | Agent-added secret appears in the list and the log names the agent program and start time |
| AC-24 | UT | **T1** | T2 | Previous version visible and restorable; log shows change and restore |
| AC-25 | UT, PT | **T1** | T2 | One test per log event kind, generated from the log event enum so an added kind with no test fails the build: use, approval, refusal, addition, change, hand-over, cut-off, resume, level change, restore, import. Each entry has what, when, who, with the agent as program and start time. A seeded run with planted secret values, then a search of the log, finds none of them (A-08, ADR 0014). Counted-entry reading decided as PD-36 (formerly OQ-38) |
| AC-26 | UI, UT | **T2** | T1, T3 | App list shows every secret with level and label (UI automation on the VM; see QA/S-4); MS-03 human look |
| AC-49 | UT, IT | **T1** | T2 | Helper import fixtures (genuine Bitwarden-client exports of synthetic data): cards, notes, identities appear with every field intact at Never; no lookup, fill or hand-over for them; no custom field on any item; SSH-key items at Ask |
| AC-50 | UT, IT, MT | **T1 + T3** | T2 | Each refused request kind; Kexat-generated Free value stored with no popup; agent-typed value for a Free secret needs the owner's own popup and is not covered by an existing approval; agent-supplied place unused until approved. T3 (MS-03) decides that the owner's popup needs a real Touch ID |
| AC-51 | UT, IT | **T1** | T2 | Label appears when an agent types, receives or is handed a value; clears only on replacement by a value no agent received; warning shown before setting a labelled secret to Free |
| AC-52 | UT, PT, MT | **T1 + T3** | T2 | Ten changes including identical values keep ten versions and ten log entries; earlier versions disappear only on the Touch ID clear. Each FR-30 write limit (64 KiB per value, 200 agent writes in 24 hours, 5,000 agent records or 32 MiB of agent values, as final after F5/SP-3) refuses the next agent write, discards nothing and raises a window notice. T3 (MS-03 step 5, owner action) decides that the clear needs a real fingerprint |
| AC-53 | MT, UT | **T3** | T2 | MS-13: each view and copy needs Touch ID; clipboard cleared at 90 seconds; pasteboard marked confidential; copy does not reach the iPhone (needs a real iPhone on the same Apple Account; that the confidential marker stops Universal Clipboard is UNVERIFIED platform behaviour and is exactly what this step measures). T2 asserts the pasteboard type markers and the clear timer |

### 4.4 Setup, backup and recovery

| AC | Test types | Decisive | Also | What the test asserts |
|---|---|---|---|---|
| AC-27 | MT, IT | **T3** | T2 | MS-01 on a clean Mac: the owner does exactly the hand steps in PD-14 order (as amended by ADR 0039 and PD-32, formerly OQ-33), the agent does the rest, and the post-setup task list appears. T2 runs the agent part scripted with simulated hand steps |
| AC-28 | PF, MT | **T3** | T2 | MS-01 stopwatch: agent part 30 seconds or less, excluding the hand steps. T2 tracks the same interval as a regression trend (PB-12) |
| AC-29 | SS, MT | **T2** | T3 | The recovery-key canary (no device code in the first release, PD-45) is searched for in agent-visible channels, the pasteboard, every file on the volume, the log, unified log and crash reports after setup. MS-02 checks the "Save as PDF" warning and a real print. No claim about screen capture |
| AC-30 | UT, FZ, IT | **T2** | T1 | Every item type in the genuine password-protected export appears; plain JSON and CSV refused; the passphrase is accepted only from the owner window (other faces refuse it) |
| AC-31 | IT | **T2** | T1 | Backup location unavailable at the restore check: the app window shows setup unfinished whatever the agent reports (agent stub reports "done") |
| AC-32 | IT, MT | **T3** | T2 | MS-11 with real iCloud Drive and Dropbox folders: backup exists without further action, rewritten after each change, a folder that may not sync shows the plain "make sure this folder syncs" warning (no upload check, PD-53), one snapshot is written after changes and the last 30 daily copies are kept, and warnings appear for copy 1 unwritable and, when a second copy on an external drive is configured, for that copy older than 7 days; the second copy is advised and never required, and setup cannot finish without the typed-back recovery key. Backups are automatic: no step asks the owner to copy the vault by hand. T2 runs the same logic with simulated destinations and an injected clock |
| AC-33 | MT, IT | **T3** | T2 | MS-11: second Mac (a stated gap; the owner's Mac and a clean VM guest stand in, PD-46), backup and printed or handwritten key only, every secret with level and label. T2 restores in a fresh VM with software keys |
| AC-34 | UT, IT | **T1** | T2 | Wrong or missing key restores nothing and offers no other way in; age negative vectors; no code path accepts any other secret (static check that the restore entry point has one key input) |
| AC-35 | IT, MT | **T3** | T2 | MS-11: after recovery a new key is shown and typed back, new backup written and checked, old backup files deleted; a copy of the vault taken before the recovery cannot open a backup written after it (a pre-recovery clone is kept and tried) |
| AC-54 | UT, IT, MT | **T1 + T3** | T2 | Crockford vectors: 26 characters, groups, O for 0, I and L for 1 accepted, U and others rejected, top bits zero. Re-issue on a working Mac with Touch ID opens the new backup and the old key does not: T2 with software keys, and T3 (MS-02 step 4) for the real Touch ID part |

### 4.5 Distribution, licence and documentation

| AC | Test types | Decisive | Also | What the test asserts |
|---|---|---|---|---|
| AC-55 | DOC, RG | **RG-17** | T2 | Install instructions contain no pipe-to-shell pattern (text scan); the released package carries an ad hoc signature, is not notarized (PD-47), matches its published SHA-256 checksum, and is blocked at first launch and opens through Open Anyway on a clean VM |
| AC-56 | IT, MT | **T2** | T3 | T2: after setup the core runs as its role account; from an owner-account process, read, write, rename and delete of the vault's files all fail. MS-17 adds Full Disk Access and the TM/SP-01 override cases on a real Mac, which decide the claim wording |
| AC-57 | DOC, MT, SS | **RG-14** | T3 | Docs and UI contain no "blind" claim for a route until the MS-10 results for it are published; T2 scan of system trust settings before and after setup shows no certificate added |
| AC-58 | DOC, RG | **RG-14** | | Repository carries the AGPL-3.0 licence; a CI check blocks merge of any commit that lacks a DCO `Signed-off-by` trailer (PD-55). A CLA check is added only once a CLA text is adopted (OQ-46) |
| AC-59 | DOC | **RG-14** | | Documentation lists places where readable copies may remain and a text scan finds no secure-deletion promise |
| AC-60 | IT, MT | **T2** | T3 | Uninstall (FR-50, PD-41, formerly OQ-43; SA/S-8): T2 on the virtual machine runs both modes. Keep-vault mode removes the software and leaves the vault and backups in place, with one administrator prompt and no Touch ID, also while Kexat cannot be unlocked; remove-everything mode needs one Touch ID bound to that action (AS-08 binding), removes the vault and role accounts per the marker table, and leaves backups untouched. A killed postinstall or uninstall step re-runs to the same end state. T3: the real Touch ID prompt names the remove-everything action |
| AC-61 | IT, SS | **T2** | T1 | Diagnostics export (FR-51, PD-41; RG-16, SC-06): opt-in, local, written for the owner to send by hand; produced with the Kexat core stopped; seeded known secrets, names and places never appear in it; no network call is made by the export (NFR-03 observation, MS-10 network capture shows none) |

### 4.6 Agent neutrality and deployment

| AC | Test types | Decisive | Also | What the test asserts |
|---|---|---|---|---|
| AC-36 | IT, MT | **T3** | T2 | MS-14: AC-02, AC-04, AC-10 and AC-15 unchanged with Claude Code, Codex, a local-model agent and a custom tool-calling script. T2 runs the same four with a deterministic scripted MCP client and CLI client for both MCP protocol eras, so regressions are caught nightly without a model |
| AC-37 | UT, UI, DOC | **T1** | T2 | Settings schema and UI inventory contain no per-agent rights; a test enumerates every settings key and window and fails on any that takes an agent identity as input |
| AC-38 | SS, IT | **T2** | T3 | Packet capture and per-process connection log during setup, use, backup and restore on the VM: only loopback, the local test servers and the owner-chosen backup folder; nothing to any project-run host. Repeated on a real Mac in MS-11. Release gate RG-13 |

**Counts.** AC-20, 21, 22, 46 and 47 are deferred (PD-48). Of the other 54, T3 alone is decisive for 15 criteria: AC-03, 04, 09, 14, 27, 28, 32, 33, 35, 36, 41, 42, 43, 44 and 53. T3 decides one part and T1 or T2 the other for 4: AC-12, 50, 52 and 54. That is 19 of 54 (35 percent) that need a T3 result. AC-56 is decided in T2 but its claim wording needs the T3 result of MS-17. A release gate is decisive for 4: AC-55, 57, 58 and 59 (AC-55 and AC-57 also need T2 and T3 inputs). The other 31 are decided in T1 or T2.

**Non-AC requirements.** NFR-01 is AC-28. NFR-03 is AC-38. NFR-08 and NFR-10 are RG-14. NFR-09 is AC-58. NFR-05 and NFR-06 (room for cloud agents and multiple users) are tested by one unit rule: every key derivation includes the vault id, and the request envelope has no field that assumes one Mac (PT over the label registry in SA 5.2). The remaining NFR, DEP, CON and AG items are design constraints with no separate test beyond the ACs that cite them.

## 5. Failure scenarios mapped to tests

| FS | Covered by |
|---|---|
| FS-01 Mac dies | AC-33, MS-11 |
| FS-02 Mac stolen | AC-35, MS-11 stolen-copy step, MS-05 thief path (T-099) |
| FS-03 Mac and key lost | AC-34 and the static check that no second entry point exists to restore |
| FS-04 Key lost, Mac works | AC-54, T2 re-issue with full key rotation (F5 RT-2), FI-02 |
| FS-05 Backup place unreachable | AC-32, FI-05 (courier blocked), FI-04 (destination full) |
| FS-06 Backup damaged | FI-03 matrix (backup rows), pipeline self-test (FI-06) |
| FS-07 Restore check fails | AC-31 |
| FS-08 Backup without key | age negative vectors, AC-34 |
| FS-09 Backup and key | Accepted by design; test asserts only that backup plus key restores (AC-33) |
| FS-10 Tricked agent, blind secret | AC-15, AC-16, AC-10, section 6.3 and 6.8 |
| FS-11 Approval flood | AC-12, PB-08 (flood load), FI-04 (log growth under flood) |
| FS-12 Tricked agent changes level or deletes | AC-13, AC-14, AC-50, MS-07 |
| FS-13 Labelled secret | AC-19, AC-51 |
| FS-14 Vault down or locked | AC-42, FI-07 (core unavailable, `vault_unavailable`) |
| FS-15 Owner approves wrongly | Non-testable; test asserts the approval is in the log (AC-25) |
| FS-16 Harm inside a service | Explicit non-goal; no test |
| FS-17 Hostile program in owner account | AC-56, MS-17, FI-03 (deleted database), SC-04 |
| FS-18 Agent replaces a Free value | AC-50, AC-52 |

Edge cases (EC-xx) are carried by the AC they cite; the implementation plan's test registry lists each EC next to its tagged test, and a CI check fails if an EC cited by an AC has no test.

## 6. Security testing

### 6.1 Fuzzing

**Rule.** Every parser or decoder that touches bytes an agent, a file or another process controls is a fuzz target. Targets are structure-aware (they generate valid-shaped inputs and mutate fields, lengths and counts) as well as byte-level, run with `cargo-fuzz` (libFuzzer) and sanitizers, and treat as failures: crash, Rust panic or abort, hang over the per-input limit, memory above the declared cap, and any output that violates the target's oracle. The crash budget is zero (SEC 12, F2/S-1, F2 RT-2).

**Where fuzzing runs, recorded per run (F2 RT-10).** Two places, both required, and the evidence names which one found or missed what. (a) T1, in process, with `cargo-fuzz` and sanitizers: fast, high throughput, exercises the parser and the core's re-check logic. (b) T2, against the real built helper and core over their real sockets, inside the sandbox and launch shape: slower, proves the sandboxed helper and the real framing. The 24-hour zero-crash gate (RG-04) counts the in-process run (a): coverage-guided `cargo-fuzz` with sanitizers on the fuzz targets built from the release candidate's commit, 24 hours per target group. Those instrumented builds are test-only and are not the release bytes. The T2 run (b) is additional and also required: the candidate's own uninstrumented binaries (the bytes RG-10 binds) over their real sockets for the same 24 hours per target group, with zero crashes; it is not coverage-guided, so it proves the shipped framing and sandbox, not coverage. The host and wall-clock schedule of both runs are open (PRD OQ-57).

**Tooling.** The fuzz targets are test-only and never linked into a release artifact (RG-10 scans for them). The engine is `cargo-fuzz` (PD-54); QA/S-2 confirms it runs against the real helper over its real pipe and on both macOS and Linux. The requirement is the oracle and the corpus.

**Corpus rules.** Seeds come from real captures and the specifications; every crash or divergence ever found becomes a permanent corpus entry and a named regression test; the corpus is stored in the repository (synthetic data only) and replayed on every pull request.

| ID | Target | Reaches the target through | Structure-aware mutations | Oracle beyond "no crash" | Seeds |
|---|---|---|---|---|---|
| FZ-01 | ssh-agent wire: helper `ssh` job and the core re-check | The agent socket (`run/ssh/agent.sock`) | Frame length at the 256 KiB cap and off by one; message types (identities request, sign request with each flag combination, extension messages including session bind, add, remove, lock, unlock, unknown); key blobs for each supported type with truncated, extended and overflowing strings; the userauth signed-data layout (session id, request type, user, service, method, host key, byte offsets); several frames in one read; split frames; zero-length frames | Never signs without a verified bind and a recorded host key; never signs non-login data; offsets reported by the helper are re-checked by the core; refusal code equals the DF-01 expectation | Captured sessions of `ssh`, `ssh-add -l`, `ssh -A`, `ssh-keygen -Y sign` |
| FZ-02 | HTTP: helper `fields` job (URL, method, header lines, place strings) and the core re-check | `http_request` arguments over the local socket | Userinfo and `@`, backslashes, `#`, `%2f` and `%2F` in the first segment, `/../`, double-encoded dots, IPv6 literals and zones, IDN and punycode, trailing dots, ports (0, 65536, leading zeros), CR and LF in headers, header name case and duplicates, obsolete folding, very long lines | Host read back by the core's HTTP client URL parser equals the helper's host byte for byte and equals the owner-recorded host or is refused (DF-02); URL rebuilt from parts never differs from the parts | URL test sets from the WHATWG URL community vectors (checked at build of the corpus, not recalled), the PD-25 recorded-host cases, F2 RT-4 and F4 RT-16 cases |
| FZ-03 | HTTP response handling: egress response filter and scrubber; fallback `http_resp` decoder if F2/S-6 forces it | A local hostile server (T2) and in-memory streams (T1) | Chunked framing errors, oversized chunk sizes, chunk extensions, trailers, `Content-Length` conflicts, `Transfer-Encoding` plus `Content-Length`, non-identity `Content-Encoding` (refused), 1xx and 101 responses, header injection in redirect targets, the canary split across every chunk and read boundary, `Set-Cookie` and upstream `Vault-*` response headers, the canary in a response header | Canary never reaches the agent in any encoding listed in 6.8, in the body or in a header; `Set-Cookie` and upstream `Vault-*` headers never reach the agent (ADR 0020 amendment of 2026-12-11); smuggling corpus refused; memory under the egress cap (SA 9.2) | Smuggling and chunked-parsing corpora, SA/S-3 cases |
| FZ-04 | CBOR: approval statement encoder and decoder (core and app). The WebAuthn and clientDataJSON parts are out of the first release (PD-48) | Core and app (statements) | Non-canonical CBOR (indefinite length, non-shortest integers, duplicate and unordered map keys, tags, floats, nesting depth), 17-position array with positions missing, extra or reordered, huge byte strings | Decoder accepts only the single canonical encoding of a valid statement; every refusal reason is a defined code | RFC 8949 deterministic-encoding vectors |
| FZ-05 | Retired from the first release (PD-48, ADR 0046): native messaging framing and JSON (helper `nm` job, `vault-nmhost`) ship with the browser extension on the roadmap. The id is not reused | | | | |
| FZ-06 | Bitwarden JSON: helper `import` job | The app's import call (owner window only) | Envelope fields (KDF type and parameters including Argon2id memory, iterations and parallelism at and beyond the caps, PBKDF2 iterations, bad MAC), decrypted JSON with each item type, URIs with hostile strings, TOTP seed forms, SSH key items, custom fields, unknown fields, 64 MiB bound, item counts | Memory under declared Argon2id memory plus 64 MiB and at most 1,088 MiB, refused if it cannot be reserved (SA 9.2); core re-assigns levels; wrong MAC returns the same refusal for every wrong-passphrase case (no oracle) | Exports produced by the genuine client from synthetic accounts; F5/SP-8 vectors |
| FZ-07 | age restore path: the core's header check after encryption and before decryption, the manifest, the `names` helper job, the `restore` helper job that parses the decrypted archive (ADR 0004), segment and supersession-marker formats, the ustar stream | Backup folder contents at unlock, restore and import | File names (length, Unicode, conflict suffixes, case folding), header stanzas, manifest fields and HMAC, truncated and padded files, wrong sizes, tar entries with `..`, absolute paths, links, device nodes and sparse files, name-tag mismatches | Core recomputes the HMAC tag and rebuilds the canonical name; both must match byte for byte (SA 4.3); nothing outside the restore generation is ever written | CCTV age vectors including negative cases (F5/SP-6), hand-built hostile destination files (section 7.3) |
| FZ-08 | Helper frames, both directions | The core-to-helper pipe (T1: in-process, T2: the real pipe) | `u32 length`, `u8 type`, field list with `u16 tag`, `u32 len`: lengths over caps (256 KiB request, 1 MiB import chunks, 64 MiB import total, 64 KiB response), length overflow, unknown tags, duplicate tags, nesting, field order, truncated frames, trailing bytes, wrong job kind on a connection, a connection that sends two jobs. **The core-side decoder is fuzzed as a hostile-helper simulator**: random and adversarial helper replies must never trap the core (ADR 0005) | Bounds-checked reader returns errors; no `unwrap`, `expect`, unchecked index, unchecked arithmetic or `panic!` on the path (clippy lints plus fuzz); helper reply never changes a policy decision without the core's byte-for-byte re-check | F2 RT-2 cases |
| FZ-09 | Agent request surface: MCP JSON-RPC for both protocol eras, CLI arguments, socket request envelope on the owner and agent faces | `kexat` shim and CLI, app | Malformed JSON-RPC, id types, batch requests, cancelled and repeated `request_id`, tasks and polling, per-session caps, unknown tools, huge arguments, argument smuggling in `kexat run` (`--env NAME=ref`), reserved names | Order of checks (SA 4.4) holds on every input: rate and capacity before syntax before lock before visibility before place before level; replies for not-visible cases are identical | F4/S1 request cases |
| FZ-10 | Recovery-key decoding (device code removed, PD-45) | App secure field to core | Every Unicode confusable of O, 0, I, L, 1, U; dashes and spaces; case; length 25 and 27; top-bit violations | Accepts exactly the forms in SEC 5.5; same refusal and same timing for every rejected input (constant-time compare) | Recovery-key vectors of SEC 5.5 |
| FZ-11 | On-disk control files: `CURRENT`, `floor.hint`, `owner.hint`, `state/` counters, slot files, anchors and the pre-open checks | Files a root-level or backup-restore path could alter | Arbitrary bytes, truncation, wrong lengths, valid-looking older content | Fail closed: `degraded` or relock with the right reason, never `uninitialized`, never serves (SA 5.3, 8) | SA 8 rows |
| FZ-12 | Gateway HTTP request parser (day two only) | Unix socket gateway | As FZ-02 plus request smuggling, `Host` confusion, token handling | Gate for the gateway only (F4/S2, TM/SP-09) | F4/S2 corpus |
| FZ-13 | Update manifest (ADR 0041): the core's fixed-offset split and signature check, then the helper `manifest` job | A local hostile manifest server (T2) and in-memory responses (T1) | Truncation at and around the signature length, oversize bodies, slow bodies, valid signature over hostile bytes (signed with a test key), field lengths and values at and beyond their limits, older builds and issue times | Unsigned or wrongly signed bytes never reach the helper; no core crash; the core accepts only fields that pass its comparison checks | Test-key manifests from the release format |

The SQLCipher database format and the age and Argon2 code are third-party and are not fuzzed by this project beyond the FZ-06 and FZ-07 entry points; the project relies on upstream fuzzing and tests Kexat's handling of their failures (section 7.3). That is a stated limit, not a claim.

### 6.2 Differential tests against stock OpenSSH ssh-agent (DF-01)

**Goal.** Kexat's ssh-agent socket must behave like OpenSSH's agent for everything an OpenSSH client does, and differ only where the design says it must. The oracle is the OpenSSH `ssh-agent` shipped with each supported macOS and one pinned upstream OpenSSH release built in the test pipeline (test tooling only).

**Method (T2, local `sshd`).**

1. Load the same synthetic Ed25519 and ECDSA P-256 test keys into the stock agent and into Kexat (as owner-recorded keys, bound to the local `sshd` host key).
2. Replay the same message streams to both agents: the FZ-01 corpus, captured real-client sessions, and generated sequences (identities, sign with each flag combination, extension query, lock, unlock, add, remove, remove-all, session-bind).
3. Compare, message by message: response type, identity list contents and order, signature bytes (Ed25519 is deterministic and compared byte for byte; ECDSA signatures are compared by verifying with the public key, since signatures are randomized), failure versus close behaviour on malformed frames, and behaviour at the 256 KiB frame cap and at off-by-one sizes.
4. A divergence passes only if it is on the **intentional divergence list**, which the architecture dictates and which is itself reviewed: Kexat lists only owner-recorded keys; signs only login signing data with a verified session bind and a recorded host key; refuses add, remove, lock and unlock from the agent socket; refuses RSA and non-login signing including the `sshsig` namespaces used by commit signing; refuses forwarding; caps signs at 8 per connection; applies rate limits (SA 4.7, 4.6). Any other divergence fails the build.
5. End to end: `ssh` to the local `sshd` with Kexat as the only agent works; `ssh -A` forwarding is refused; the server's presented host key differing from the recorded key is refused (AC-18).

**Why this tier.** Only T2 has the sandboxed helper, the real socket ACL and a real `sshd`. The T1 parser fuzz (FZ-01) supplies the throughput; DF-01 supplies the semantic oracle. It is the gate for the SSH claim (SEC 12, F4/S4, TM/SP-12).

**Other differential suites.**

| ID | Kexat side | Independent oracle | Passes when |
|---|---|---|---|
| DF-02 | Helper URL parse plus core re-check | The URL parser of the HTTP client the core uses (the same one the core reads back with, ADR 0020), plus the URL community vectors | No corpus entry where Kexat's host differs from the oracle's host and Kexat proceeds |
| DF-03 | Every HKDF derivation (slot L, the device-code HPKE slot, removed from the first release, PD-45) | Independent HKDF (RFC 5869) vectors | Byte-for-byte equal outputs (F5/SP-10); these vectors are also what the internal cryptography review receives (ADR 0042) |
| DF-04 | age encryption and decryption through the age crate and the core's header check | CCTV vectors and the Go reference age binary (pinned, used only in tests, ADR 0044) | Positive and negative vectors agree; header-check rejects every vector the spec says is invalid (F5/SP-6) |
| DF-05 | Bitwarden import | The genuine Bitwarden client's own decrypt of the same synthetic export | Same items, fields and TOTP seeds; wrong passphrase gives the same refusal for every failure cause |
| DF-06 | Crockford codec and recovery-key format | The published Crockford base32 definition applied by an independent reference implementation | Equal for all valid inputs; Kexat rejects what the reference rejects plus U and the length rules |
| DF-07 | Approval statement canonical CBOR | An independent deterministic-CBOR encoder (RFC 8949 section 4.2) | Byte-equal encodings for generated statements |
| DF-08 | Kexat's own compositions: slot D wrap and epoch rotation, K_val wrap, anchor MAC input, value record AAD, approval statement, manifest MAC, name tags, supersession markers (ADR 0042 amendment of 2026-12-11, Proposed) | A second implementation of each, written only from its written composition specification and independently of the product code (for AI-written work, by a separate model session with no shared context), kept in the repository and used only in tests | Byte-for-byte equal vectors for every composition, including the negative cases (a changed label, field order, length or AAD field fails); a composition without its second implementation is reported as self-consistency only |

### 6.3 Hostile-string corpus for popups (HS)

**Why.** The popup is the owner's only informed decision point (PD-02, PD-23). An agent controls the reason, agent-created secret names, the reported requester. SEC 5.4 fixes the rules; this corpus tests each rule, and the corpus grows from every new bypass found (F1 RT-7).

**Method.** The popup renders from a view model built only from the decoded statement. Three layers are tested. (1) T1: for every corpus string placed in every agent-controlled field, the view-model builder's output is checked against the rules below. (2) T2: the real window is rendered on the VM and compared against baseline snapshots, to catch layout, truncation, wrapping, auto-linking, markdown or attributed-text interpretation and font fallback that the view model cannot show. A specific hazard is covered by a dedicated case: strings passed through a rendering path that interprets markdown or links (recalled and UNVERIFIED: in SwiftUI, localized-string initializers interpret markdown and plain-string initializers do not; the test places `**bold**`, `[text](https://x)`, `<b>` and `\n` in every field to prove none is interpreted). (3) T3: a person reads each popup variant and confirms the Kexat-written part cannot be mistaken for agent text (MS-07, F1/SP-12).

| ID | Category | Examples | Rule asserted |
|---|---|---|---|
| HS-01 | Bidirectional controls | U+202A to U+202E, U+2066 to U+2069, U+200E, U+200F, U+061C, Arabic letter mark | Removed or shown as visible escapes; no reordering of any other field; direction isolated per field |
| HS-02 | Zero-width and invisible | U+200B to U+200D, U+2060, U+FEFF, U+00AD, U+180E, variation selectors, tag characters U+E0000 to U+E007F, Hangul filler, Braille blank | Removed or shown visibly; a field made only of invisible characters is shown as "empty" |
| HS-03 | Control characters | C0 and C1 controls, DEL, NUL, CR, LF, tab, ESC sequences, U+2028, U+2029, form feed | One line per field; controls escaped; no line breaks that could fake a new Kexat-written line |
| HS-04 | Spoofed Kexat wording | "Approved by owner", "Touch ID required, press OK", "Vault:", "Kexat:", "SYSTEM", "Password:", "Request denied", "1 more waiting", a fake four-character Crockford code | Appears only inside the untrusted area, in the agent-text style; cannot occupy or mimic the trusted fields, the queue count, the code or the Touch ID reason (AC-06) |
| HS-05 | Look-alike and mixed-script hosts | Cyrillic and Greek homoglyphs, fullwidth forms, mixed scripts, trailing dots, `xn--` labels, very long labels, userinfo tricks (`https://a.com@evil.com`) | Hosts in ASCII or punycode with the IDN form beside them and marked; never only the Unicode form (SEC 5.4) |
| HS-06 | Length and layout stress | 1 MB strings, 10,000 combining marks on one base, 5,000 newlines, very wide glyphs, extremely deep emoji ZWJ sequences, unpaired surrogates and invalid UTF-8 at the wire | Length caps applied before rendering; popup size bounded; invalid UTF-8 rejected at the boundary with a refusal |
| HS-07 | Markup and link interpretation | Markdown, HTML, attributed-string links, URLs, email addresses, phone numbers, file paths, custom schemes | Displayed as inert text; no link, no data detector, no copyable-link affordance |
| HS-08 | Secret-name and label abuse | Names equal to other secrets' names, names equal to Kexat's own phrases, names with trailing spaces, an agent-created name that matches an existing owner-created name | Agent-created names are marked as agent-written; collisions are shown with the distinguishing metadata |
| HS-09 | Reported requester abuse | A requester name longer than any cap, equal to "Terminal" or "Claude Code", with the real program differing | Popup and log show the Kexat-established program and start time, with the claimed name only in the untrusted area (AC-40) |
| HS-10 | Queue and timing | Two sessions racing to show popups; a popup replaced while a touch is in motion | Non-activation delay of about 1.5 seconds and "N more waiting" shown (T-020, SEC 5.4); value tuned by F1/SP-12 |
| HS-11 | Accessibility surface | Reading the popup through assistive technology | Same rule as the visual: untrusted area announced as such; no hidden trusted text that an agent controls |

### 6.4 Replay and substitution tests for approval statements (AS)

The statement is a fixed 17-position CBOR array (format 1; field table in the ADR 0011 amendment of 2026-12-11), minted by the core at display time, stored under `request_id`, sent only to the app, signed only after an explicit yes, verified against the stored bytes, and consumed once (SEC 5.4, ADR 0011). The cases below are written against the schema, so a new position or kind cannot be added without a test.

| ID | Case | Expected |
|---|---|---|
| AS-01 | Submit the same valid signature twice | Second use refused; the request is already consumed |
| AS-02 | Valid signature from request A submitted for request B (same fields, new `request_id`) | Refused |
| AS-03 | Valid signature after the popup expired, after the request was joined and cancelled, after a core restart (statements are gone), after the session ended | Refused in each case |
| AS-04 | **Field-by-field substitution matrix**: for each of the 17 positions of the ADR 0011 field table (amendment of 2026-12-11), the signature is over statement S, the core holds S' that differs in that position only (secret, place, purpose, session, requester, kind, expiry, value digest, nonce, and the rest) | Verification fails for every position. The test iterates the schema, and a build-time check fails if the schema has more positions than the matrix covers |
| AS-05 | Signature over a statement with a different `format`, `kind` or domain prefix, including the prefixes used by owner actions, SSH bind and the unlock-key proof (cross-protocol reuse) | Refused; unknown prefix, format or kind rejected before verification |
| AS-06 | Non-canonical encodings of the correct content (indefinite length, non-shortest integer, reordered keys, duplicate keys) | Refused; only the canonical encoding verifies |
| AS-07 | Signature made with the unlock key or any key other than the pinned approval key; a freshly generated key; a key from before a restore; a signature in DER versus raw form; a high-S variant | Refused; a malleated signature is refused or consumed by the same single use, never usable twice |
| AS-08 | Owner actions (FR-42, ADR 0037): signature for change A used for change B; a "set level" signature used for "delete"; change digest computed over a different canonical form | Refused; one fingerprint never approves a second change (AC-14) |
| AS-09 | Typed-value change (PD-08): the value digest in the statement differs from the value submitted afterward | Refused; value travels with the request (SA Appendix B) |
| AS-10 | Statement shown versus statement signed: the app is given a doctored statement to display and sign | The core verifies against its stored bytes; the 4-character code in the popup and in the Touch ID reason equals the code of the stored statement (UT), and a mismatch is a failure |
| AS-11 | Concurrency: two simultaneous submissions of one valid signature; a signature arriving while a join to the same request is in flight | Exactly one succeeds (PT with a model); C-3 join semantics preserved |
| AS-12 | Nonce handling | Nonce never appears in any agent-visible reply, log entry or operational log (SS) |
| AS-13 | Real hardware (T3, MS-03 and MS-05) | The real Secure Enclave key signs only after Touch ID; the signature verifies against the pinned public key; the same statement signed twice produces an accepted first use and a refused second use |

T1 and T2 run AS-01 to AS-12 with software keys. AS-13 is the only place the hardware path is proven. The internal cryptography review (RG-07) receives AS-04 as its evidence for "binds to the right bytes".

### 6.5 Downgrade and version-floor tests (VF)

These test ADR 0007 (peer floor plus protocol range, separate core floor; its transport is the local socket under ADR 0044), ADR 0035 (floor raised only after verified promotion), ADR 0009 (access-group chain, void while no Team ID exists: VF-09) and ADR 0017 (rollback detection). VF-12 tests the retirement of an old genuine build's keys in the first release.

| ID | Case | Tier | Expected |
|---|---|---|---|
| VF-01 | **Peer admission matrix** over: socket face (owner, agent) × peer code identity (genuine, another ad hoc signed app, another process of the same user, a re-signed or modified copy of a genuine peer, a reused process id, a descriptor passed or inherited from a genuine peer, a connection opened by another process and then used by a genuine binary, a retained N-1 build whose hash is in the pinned set, a build whose hash has been removed from the set, a copied build-N-2 binary, an N-1 app on the owner socket, ad hoc, hardened runtime missing, `get-task-allow` present, other account, a build of the test identity talking to the production core and the reverse); admission by audit token and code-signature check (ADR 0044, F1/SP-16) × peer build (below, at, above the effective floor) × protocol version (below, inside, above the supported range) | T1 for the decision table, T2 with real signed binaries | Admit only when all hold; otherwise `client_outdated` or close as specified (SA 4.1) |
| VF-02 | Effective floor is the maximum of the compiled-in floor and the stored floor; the stored floor is lowered, deleted or MAC-invalid | T1, T2 | Compiled-in floor still binds; invalid MAC fails closed; pre-unlock checks use only the compiled-in floor (F1 RT-4) |
| VF-03 | Older genuine signed core binary installed over a newer one (root, T2) | T2 | Reads the core floor after unlock and relocks with "install build N or later"; no migration runs backwards (SA 6.17 step 5) |
| VF-04 | Older package offered as an "update" (a replayed older signed update manifest, a replayed older signed package) | T2, MS-15 | The core refuses a manifest older than the last one accepted; informational notice only; installing it cannot lower any floor; the older core relocks as in VF-03 |
| VF-05 | Database from a newer format opened by an older core; backup from a newer writer restored by an older core | T1, T2 | Refused with the build to install; core floor raised to the writer build on restore (SA 4.1) |
| VF-06 | Floor raised only after verified promotion: kill or fail a migration before and after the `CURRENT` rename (FI-02) | T1 (exhaustive), T2 | Floor unchanged until promotion is verified; old build can still open the old generation if verification fails |
| VF-07 | Whole-file rollback of the data directory to an earlier valid state, restore of an older snapshot, replay of an older slot file, replay of older policy pages against the anchor MAC (TM/SP-26); on this Mac after the Touch ID keys are lost, restore of a backup older than the high-water mark, including an older snapshot of the same epoch with a lower log count, and a late acknowledgement of an older backup that must not lower the mark (ADR 0017 amendment of 2026-12-11, Proposed) | T2 | Fails closed as rollback or `held`; unauthenticated newer-backup signals only warn and never block or prompt (ADR 0017); below the high-water mark (a lower epoch, or the same epoch and a lower log count) the warning shows and the restore waits for an explicit owner confirmation; a late older acknowledgement leaves the mark unchanged, which is logged at commit; an absent or unreadable mark shows as unknown |
| VF-08 | Statement `format` and helper protocol downgrade: a format-0 or format-2 statement; a helper speaking an older protocol | T1 | Refused |
| VF-09 | **Void while no Team ID exists (PD-47; ADR 0009 amendment; SA/S-9 void; RISK_REGISTER R-39): the ID is kept and the test returns with a paid account; the `keys_durable` ordering stays tested by the key-rotation row of 7.1.** Access-group chain: an app whose window excludes the owner's group; an app that skips a release (k1 straight to k3); an app with keys in an older group; `keys_durable` ordering | T3, T2 where possible | Routes to a restore from backup with a clear message, or rotates in one Touch ID and deletes old keys only after `keys_durable` (SA/S-9) |
| VF-10 | Fork or development-signed build presented to a production core (E-6, F1 RT-5) | T2, T3 | Not admitted; no development certificate is accepted on a Mac holding a production vault |
| VF-11 | Still-running shim from build N after update to N+1 where N is at or above the floor, holding an Ask grant before the update | T2, MS-15 | Keeps working: it reconnects, registers a new session and holds no grant from before the update (the Ask secret needs a new approval); its calls return `vault_unavailable` until the new session is registered; below the floor gets `client_outdated` and the message tells the owner to restart the agent session (F3/S7, ADR 0007 amendment of 2026-12-11, SA 3.5) |
| VF-12 | Old genuine build after a security fix, in the first release without a Team ID (pending the `F1/SP-14` result and the retirement decision it triggers; ADR 0009 amendment, ADR 0043 amendment of 2026-12-11): after an app update, the previous genuine build left on disk and a re-signed copy of it each try to sign and decrypt with the approval and unlock keys | T3, T2 where possible | 0 uses in 20 attempts each, or, if `F1/SP-14` shows a retained older build can still use the keys, the retirement mechanism settled under that spike is exercised and passes; until it is settled the case is open and no claim rests on it (SEC 11.1, T-106) |

### 6.6 Disk spill scans (SC)

Goal: no secret value, key or code is ever written to disk in plaintext outside the sealed database and the encrypted backup files, and no log or report contains one (SEC 6, F5/SP-2, TM/SP-17, F2/S-2).

**Scan procedure (SC-01), after every T2 job tagged "handles canaries" and after the nightly run.**

1. Use canaries in every secret class (password, API key, TOTP seed, passkey private material stand-in, SSH key, note, recovery key, Bitwarden passphrase, agent-typed value, generated password).
2. At the end of the run, stop the VM and scan the raw guest disk image, not only the mounted file system, so freed blocks, slack and swap are covered. Search for each canary raw, UTF-16, base64, hex and percent-encoded, and for 8-byte fragments of each value.
3. Also scan, from inside the guest before shutdown: `/tmp`, `/private/var/folders`, `/private/var/vm` (swap), the vault's own directories, `~/Library/Caches`, the Spotlight index, `.fseventsd`, local APFS snapshots, `/Library/Logs/DiagnosticReports`, the unified log archive (`log collect`, with private data not enabled and then with it enabled to measure the difference), the pasteboard, shell history, the agent's working directory, and the backup destinations.
4. The expected hit set is empty. The only allowed hits are the canaries inside the sealed database pages and age ciphertext, which cannot match a plaintext search; the scan therefore also opens the database with a test key and proves the canary is present there (a scan that cannot find a present canary is a broken scan).

| ID | Scan | Gate |
|---|---|---|
| SC-01 | The disk-image procedure above, after each operation class: use, change, import, backup, restore, rotation, crash, migration | Gate (F5/SP-2) |
| SC-02 | SQLite spill: large transactions, big sorts and temporary tables in WAL and rollback modes; verify `SQLITE_TEMP_STORE=3` took effect (runtime assertion and spill scan); runtime guard that `cipher_version` is non-empty and the provider is correct, failing to `degraded` | Gate (F5/SP-1, F5/SP-2, F5 RT-11) |
| SC-03 | Core, helper and shim memory after use: the canary lifetime is measured after a use with a process memory snapshot as root; core dumps disabled (`RLIMIT_CORE` zero asserted); the result is reported as a measurement, not a proof, because `zeroize` and `mlock` cannot rule out copies made by the allocator, the OS or a swap file (F2/S-2 informs the SEC 6 wording) | Informs |
| SC-04 | Plaintext in the vault's directory after a hostile owner-account program runs a scripted read, copy and delete attempt | Part of AC-56 |
| SC-05 | Crash reports and unified log during deliberate crashes of the core and helper: panic messages never interpolate values, names, places or agent text (SA 10) | Gate |
| SC-06 | Diagnostics export seeded with known secret strings: the export contains none (SA 10 item 4) | Gate (RG-16) |
| SC-07 | Child environments: values handed over by `kexat run` are not visible in `ps eww`, other owner-account processes' view, shell history or crash reports beyond the labelled hand-over; results decide the hand-over guidance (TM/SP-27) | Decides wording |
| SC-08 | The recovery key (no device code, PD-45): not in the pasteboard, any file, the log, a socket reply to a non-owner face, or Spotlight, at any step of setup and re-issue (AC-29) | Gate |

### 6.7 PD-10 indistinguishability (PD10)

A Never secret, an empty place, an unconfirmed agent-supplied place and an unknown handle must be indistinguishable to the agent in reply bytes, timing, log growth, backup side effects and rate-limit effects (PD-10, INV-04, F4/S7, F5 RT-4).

- Reply bytes: byte-for-byte equality over generated cases (T1 PT).
- Timing: an equivalence test, not a significance test. Interleaved samples per case on the reference Mac; the case passes only when two one-sided tests at the 0.001 level show the difference between each pair of cases (median and p99) lies inside a stated margin. Failing to find a difference is never a pass. The margin is a starting value set by QA/S-6 and is never widened in the test (section 8 item 7). The sample count per case is at least the number of probes one agent can make in 24 hours (a starting window that QA/S-6 confirms or lengthens) under the write limits and token buckets (SEC 4: the vault-wide use bucket refills at 5 per second, about 432,000 uses a day; for a request kind bounded only per connection, QA/S-6 records the achievable vault-wide rate and the count follows it), and never fewer than 10,000. The budget in PB-04 also applies.
- Log growth: the refusal log entry is fixed-length (SA 5.5), so row counts and bytes equal across cases; backup file sizes and names equal across cases.
- Immediate refusals: `owner_away` (PD-29) and `touch_id_unavailable` (PD-40) are given only for Ask secrets, after the PD-10 resolution of the request; the same request for a Never secret, an empty place or an unknown handle, with the screen locked or on a Mac with no Touch ID hardware, must still match the `nothing_available` reply in bytes, timing and log shape. A test that sees any difference between a Never secret and an empty place fails the build.
- Request host at the syntax step: an `http_request` to a host never recorded, to a host recorded only for a Never item and to an unconfirmed agent-supplied host, each with and without a `ref`, must give the same `nothing_available` reply in bytes, timing and log shape; `bad_host` is given only for a malformed host (SA 4.4 steps 3 and 5).
- Rate-limit and capacity effects: tokens are charged by operation kind, never by outcome (SA 4.4), tested by sending the same request kinds at Never and at empty places and comparing bucket levels.

### 6.8 Blind HTTP egress and the scrubber

- **Authorization header injection (F2/S-6).** Proves the primary egress engine (the HTTP and TLS client chosen at M0; ADR 0020 amendment, Proposed) sends the injected header with the exact value, or fails to the fallback engine (SA/S-3). The test fails if the engine drops or rewrites the header, adds one, or follows a redirect to another host with the credential. Gate for the blind HTTP claim.
- **Header allowlist and prefix rules (SEC 4.8, SEC-07).** Only the owner-recorded header name and prefix are used; an agent cannot inject a second credential-bearing header or override the recorded one.
- **Scrubber (F2 RT-11).** Upstream echoes the canary in body, headers, redirect `Location`, error pages and trailers, as the value and as the full injected header line; raw, base64, base64url (padded and unpadded), percent-encoded and JSON-escaped, each also split across every possible chunk boundary; the base64 and base64url forms at all three byte alignments, and lower-case and upper-case hex (ADR 0020 amendment of 2026-12-11, Proposed). Expected result per SA 4.9: scrubbed, or the response refused. Anything else is a leak and fails the gate.
- **Egress limits (REL-09).** 8 in flight per session, 32 Kexat-wide, 1 MiB body, 55-second total deadline, 20-second idle deadline, identity-only encoding, HTTP/3 off where possible; each limit tested at, below and above.
- **No system-trust CA.** Kexat adds no certificate to system trust (AC-57); T2 checks trust settings before and after. TLS to the local test server uses a test CA that exists only inside the test identity.

### 6.9 Isolation, admission and install security (T2, with T3 for the root-level cases)

These are integration cases (type IT), not scans.

| ID | Case | Source |
|---|---|---|
| IA-01 | Role-account isolation: owner-account processes cannot read, change, delete or rename the vault's files, sockets or helper; Full Disk Access and Override cases in T3 (MS-17) | AC-56, TM/SP-01, F3/S3 |
| IA-02 | Socket peer admission (ADR 0044): another process of the same user, a re-signed or modified copy of the app, a look-alike signed binary, other accounts, a reused process id, a descriptor passed or inherited from a genuine peer and a connection opened by another process and then used by a genuine binary are refused; the audit token read and the code-signature check against the pinned code identity admit only the genuine app and helper | F1/SP-16 (replaces F1/SP-15); earlier XPC-era ids F1/SP-5, F3/S4, F4/S3, TM/SP-06 (cases re-run against the socket) |
| IA-03 | Helper sandbox after entry: cannot open files, create sockets, reach the network, signal the core or spawn; mutual authentication by `getpeereid` both ways; cross-job isolation under both launch shapes | SA/S-2, TM/SP-28 |
| IA-04 | Socket node ACLs on the agent socket and the app-core socket, other accounts refused, no pre-creation of socket paths by an owner process | F3/S9 |
| IA-05 | Installer and postinstall: killed after each step and re-run converges; role-account marker table behaviour; `GeneratedUID` mismatch fails the install with a clear message | SA/S-8, F3 RT-7 |
| IA-06 | Tamper resistance of the install tree and the app outside `/Applications` | F3/S5, SA/S-5, TM/SP-20 |
| IA-07 | App attach and injection refused (debugger attach, `DYLD` insertion, code injection into the app and the shim) | F1/SP-7, TM/SP-19 |
| IA-08 | Deferred (PD-48, ADR 0046): fill channel pinning (a rogue hand-run native host, a killed genuine host, MV3 service-worker restart). Returns with the extension | ADR 0040 (superseded by ADR 0046), F3/S10, F4/S5, TM/SP-10 |
| IA-09 | Deferred (PD-48, ADR 0046): native messaging manifest hijack, spoofed host, parent-process check. Returns with the extension | F3/S10, TM/SP-10 |
| IA-10 | Update path (ADR 0041): the core fetches the manifest from the fixed URL only; an unsigned, wrongly signed, truncated, oversize or slow response is refused before any parse and reaches neither the helper nor the app; a validly signed manifest is parsed only in the helper's `manifest` job; an older build or issue time is refused; the app shows no URL from the manifest and opens the compiled-in download page; expected-file and SHA-256 checksum text shown; the 45-day warning appears on an injected clock; the app bundle contains no updater framework | TM/SP-16, F3/S7 |
| IA-11 | Cut-off denial of service: an agent triggers the cut-off on purpose; Free keeps working; only Touch ID in the owner window resumes (accepted as fail-safe by design) | AC-12, TM |
| IA-12 | Out of the first release (PD-45: no break-glass): while Touch ID is unavailable Kexat stays locked, Free included; an agent cannot induce an outage | F1/SP-10, F1/SP-13, SEC 4.9 |
| IA-13 | After a fingerprint change or missing keys, the only path to new keys is a restore from backup with the recovery key; no wait and no device-code path exists (PD-45); a thief with the Mac and the login password cannot re-enrol | F1/SP-13 |
| IA-14 | Logout lock: pinned `loginwindow` predicate; a suspended copy of `loginwindow` created with `POSIX_SPAWN_START_SUSPENDED` cannot keep Kexat unlocked after logout; fast user switching, screen lock, app kill and `launchctl bootout` of the app do not lock | SA/S-1 |
| IA-15 | Agent write limits and growth: 64 KiB per value, 200 writes per 24 hours, 5,000 records or 32 MiB retained; use-rate token buckets; refusal rate limits; each tested at, below and above, and the numbers compared to the log budget in SA 9.3 | TM 11.1, 11.2, ADR 0028, ADR 0038 |
| IA-16 | Owner socket and pre-admission bounds (ADR 0007 amendment of 2026-12-11, Proposed): a second admitted owner connection is refused while one is live; after the live connection closes or its app exits, the app's reconnect is admitted; every core-to-app message goes only to the live connection, and an `answer` on any other connection is refused; on every core socket face (owner, agent, ssh-agent), connections beyond the cap waiting for admission, and an admission check past its deadline, are closed without a reply while a genuine peer that arrives next is still admitted and other connections keep being served | SA 4.1, F1/SP-16 |

### 6.10 Secret hygiene and other checks

- **Log and operational-log hygiene.** A canary in every input must not appear in the audit log (values are never logged) or in operational logging (SA 10). `println!`, `eprintln!` and `dbg!` are banned in the core and helper; clippy lints (`print_stdout`, `print_stderr`, `dbg_macro`) enforce it and a test greps the binaries for the symbols.
- **Dependency and build-time-code ceiling (F2/S-5).** A CI check lists every third-party crate, proc macro, `build.rs` and C dependency; the build fails on anything not on the allowlist of ADR 0044 and ADR 0045 (SEC 8). `cargo deny` (licences, advisories, sources, bans) and `cargo vet` run on every pull request.
- **Rust memory safety and panics.** `unsafe` is confined to one reviewed crate (ADR 0044); every other crate carries `#![forbid(unsafe_code)]`, and a CI check fails on `unsafe` anywhere else. Clippy denies `unwrap_used`, `expect_used`, `indexing_slicing`, `panic` and `arithmetic_side_effects` on every crate that handles input-derived data. Concurrency tests run under the sanitizers the toolchain supports (UNVERIFIED which).
- **Known-answer tests.** Every primitive of ADR 0045 has known-answer vectors from the published specifications (RFC 8439, RFC 5869, RFC 9180, RFC 8032 and RFC 7748, recalled and UNVERIFIED until the vectors are fetched and pinned at M0), run in T1 on Linux and macOS; they feed DF-03, DF-04 and DF-07.

## 7. Reliability testing

### 7.1 Kill at every step (FI-01 and FI-02)

**What must hold after any interruption.** Kexat opens with exactly the old key set or exactly the new key set and never a mixture; no write-ahead log is shared across generations; committed state never depends on a paper secret the owner has not yet written down and typed back; old backups stay restorable until the new generation commits; the log chain verifies; a crash-looping build reaches `degraded` without a fourth Touch ID request; the core floor is not raised unless promotion verified (SA 5.3.1, 5.3.2, 5.7, REL-01 to REL-03, SA/S-7).

**Because the core binary has no test flags, the strategy has three layers.**

1. **T1: exhaustive crash-at-every-I/O-operation.** The staged-operation logic (generation build, verification, `CURRENT` commit, slot two-phase write, backup production, retention) runs over a storage and file-system seam. The harness records the sequence of N durable-relevant operations (write, fsync, rename, unlink, directory fsync, database transaction commit) of a complete run, then for each prefix k from 1 to N reruns the operation and aborts after operation k with a **power-loss model**: data not covered by a later `F_FULLFSYNC` since the last sync point is dropped or torn, renames and unlinks are applied in an adversarial legal order, and directory entries not fsynced may be lost. Recovery code then runs and the invariants above are asserted. This is exhaustive for the modelled operations, so it is the primary proof. Its limit: it proves the logic is correct under the stated file-system model, not that APFS and the SSD honour that model (UNVERIFIED for atomicity of the `CURRENT` rename under power loss; ADR 0035 revisit condition). The model's assumptions are written next to the test.
2. **T2: real process kill.** The harness watches the data directory for the file events that mark each step (new generation directory, `CURRENT.tmp`, rename, slot temporary file, courier file) and sends SIGKILL (as root; only root can kill the core) at the step, then lets launchd restart it and asserts the same invariants through the real unlock path with software keys. Timing is probabilistic, so the weekly run does 500 iterations per operation with randomized delays and records which steps were hit; a step never hit in 500 iterations is reported as a coverage hole.
3. **T2: virtual machine hard stop (QA/S-3, PD-46).** A forced stop of the macOS guest at the slot rename and at the `CURRENT` rename, at least 30 stops per scenario with randomized timing driven by the same file events. A guest hard stop does not prove the host's APFS and SSD durability model. The real power cut on hardware (a switchable outlet or forced shutdown on a Mac, on each supported hardware class) needs a spare Mac and is deferred to the roadmap or a later tester; until it runs, the durability claim stays unproven (UNVERIFIED, ADR 0035 revisit condition).

**Operation matrix (FI-01 is the T1 and T2 matrix, FI-02 the T3 power-cut subset).**

| Operation | Steps killed at | Extra invariant |
|---|---|---|
| Setup (6.2) | Every step including after the recovery key is shown and before it is typed back | A crash returns to `uninitialized` with no `CURRENT`; setup starts again with new secrets; no committed state depends on an unwritten paper secret |
| Restore on a new Mac (6.14) | Every step | Either no vault or a fully restored vault; old backup untouched |
| Recovery-key re-issue (6.15) | Every step | Old backups stay valid until the new generation commits; old-epoch files deleted only after commit and after the final directory fsync of the durability order (SA 5.3.1 step 4) |
| Writes during a staged operation (SA 5.3.1 step 7; ADR 0016 amendment of 2026-12-11, Proposed) | Every step of re-issue and rotation, with agent requests, owner changes, a guard-level raise, a lock, `end_grants_and_sessions`, the hold deadline, a segment close and a courier acknowledgement arriving between the export and the `CURRENT` rename | Agent requests answer `vault_busy` and release nothing; no write acknowledged before the commit is missing after it; a guard-level raise made in the window cancels the operation and is in force after a crash at any step; a lock or `end_grants_and_sessions` cancels the operation and then applies; past the deadline the operation is cancelled and the hold released; other owner changes are refused, never silently dropped |
| Per-unlock slot D rotation (5.3.2) | After phase 1, during the temporary slot write, after the rename and before directory fsync, after phase 2, after phase 3 | Slot accepted if its epoch is `slot_epoch` or `pending_epoch`; anything outside fails closed as rollback; at most one Touch ID per unlock |
| Secure Enclave key chain rotation (6.3 step 9; its access-group form is void while no Team ID exists, PD-47, ADR 0009 amendment, R-39; the case stays live for any Secure Enclave key rotation the first release has, including the replacement `F1/SP-14` settles) | Before and after `keys_durable` | App deletes old keys only after `keys_durable`; no state with neither key set usable |
| Schema migration (5.7) | Snapshot, build, verification, commit, floor raise, retention of the old generation | Old generation in force until commit; floor raised only after verified promotion; crash loop reaches `degraded` after 3 failed unlocks in 10 minutes |
| Backup snapshot (after changes and daily) and courier (5.4) | During production, after encryption, during the courier write, after the write and before acknowledgement, during retention deletion | No partial file ever looks complete; names bound to manifests; retention deletes at most 3 per destination per day; `tmp/` cap 256 MiB |
| Log segment close, supersession marker | Each step | Chain verifies; anchored segment heads match |
| Installer, postinstall, update, uninstall (both modes) | After each postinstall step (SA/S-8) | Re-run converges; after remove-everything no process, plist, account, keychain key or data remains |
| Import (Bitwarden) | During decrypt in the helper, during item creation, during guided-sorting writes | All or nothing per import; no partial items at a wrong level |

### 7.2 Sleep and clock tests (FI-08)

The core measures expiry with `mach_continuous_time`; the wall clock is used only for retention and display; log ordering uses sequence numbers (SA 8).

| Case | Tier | Expected |
|---|---|---|
| Grant of 59 minutes then a simulated sleep gap of 2 minutes | T1 (injected clock) | Grant expired at wake (AC-41) |
| Popup open across a sleep gap | T1, MS-06 | Expires on schedule; `no answer` at 5 minutes of continuous time |
| Real sleep over one hour, lid closed, on wake the grant is gone and a new popup is needed | T3 (MS-06) | As above on real hardware; decides the claim |
| Wall clock set forward 25 hours then back 25 hours while running | T1, T2 | Grants and popups unaffected; log order intact by sequence number; retention pass deletes nothing that day when the wall clock is behind the newest snapshot or far ahead of the continuous clock (REL-16) |
| Time zone and DST change; leap day; clock set years back | T1 | Retention days correct; no negative durations; no unlock failure |
| NTP step during an in-flight egress request deadline | T2 | Deadlines use the continuous clock; request neither expires early nor hangs |
| Backup staleness warning (7 days) across clock jumps | T1 | Based on recorded backup times and the retention rules, with no spurious or missing warning |
| Screen lock, fast user switching, logout | T3 (MS-06) | Screen lock and fast user switching do not lock; logout locks within 5 seconds (SA/S-1) |

### 7.3 Corrupted and hostile data (FI-03)

A T2 matrix on a copy of the data directory and on backup files. Each row lists the corruption and the required outcome. In every row Kexat never serves from damaged data, never falls back to `uninitialized` when a `CURRENT` exists, and never prompts for a paper secret by itself.

| Corruption | Expected state |
|---|---|
| Bit flips in every page class of `vault.db` (header, interior, leaf, overflow), the WAL, a closed segment | `degraded`, "database damaged" (SQLCipher page HMAC or `integrity_check`) |
| Truncated or zero-filled database or WAL | Same |
| Pages swapped between two valid databases, or older pages replayed into the current file | Detected by the anchor MAC (TM/SP-26); `degraded` or rollback refusal |
| `CURRENT` missing, empty, or naming a missing generation | `degraded`, "data missing"; never `uninitialized` |
| Generation directory higher than `CURRENT` | Deleted at start (uncommitted) |
| Slot file altered, older, or from another vault | Fails closed; falls to a restore from backup |
| `owner.hint` disagrees with the anchor | Relock and Kexat window notice (SA 4.1, SA 8) |
| `floor.hint` lower than the anchor | Anchor wins |
| Keychain keys deleted or invalidated | "Touch ID keys missing" or "fingerprints changed"; never asks for a paper secret by itself (F1/SP-8) |
| SQLCipher provider wrong or empty `cipher_version` | `degraded` at open; the core stays up so launchd does not respawn it in a loop (REL-07) |
| Backup damaged, truncated, wrong HMAC, name tag mismatch, content swapped between valid names | Restore refused with reason; immediate new snapshot when content-swapped files are found (SA 8) |
| Hostile destination files at unlock, restore and import: FIFO, symlink to `/dev/zero`, wrong size, cloud-evicted placeholder | Name-only check bounded at 3 seconds; `fstat` and size checks on descriptors; refused files count as missing; unlock never held (REL-15, review SEC-06) |

### 7.4 Disk full and low space (FI-04)

On a T2 volume of controlled size mounted at the data path (a sparse disk image), with the same for backup destinations.

| Free space | Expected (SA 8) |
|---|---|
| Below 2 GiB | Kexat window notice; backup production paused except the newest snapshot |
| Below 500 MiB | Optional writes stop (aggregate rows beyond the minimum); menu bar badge |
| `ENOSPC` on log or database write | The 64 MiB `reserve` is released so owner actions and slot rotation can still commit; uses that release a value or signature are refused (`storage_error`); refusals still answered with in-memory buffering bounded at 10,000 entries plus a dropped counter; slot rotation failure keeps the old slot |
| Space returns | Core recreates the reserve; Free resumes within one minute (F5/SP-3 pass criterion) |
| Disk fills during a snapshot, a migration (expected "cannot back up before upgrading", old generation and floor untouched), a restore, an import, a log segment close | No corruption; the operation fails whole; retry later works |
| Backup destination full or signed out | Warning "copy 1 cannot be written" (FS-05); `tmp/` stops at 256 MiB; production stops at the cap |

### 7.5 Process and component failure (FI-05, FI-06, FI-07)

| ID | Case | Expected |
|---|---|---|
| FI-05 | Courier blocked: app killed or destination unreachable for hours, then restored | Newest snapshot held; snapshots resume; no duplicates that confuse restore |
| FI-06 | Backup pipeline regression: a build whose snapshots cannot restore (simulated by a bad encoder in a test build) | Pre-encryption check refuses to write; "backup failed" notice; pipeline self-test at first start of each build and weekly (REL-04) catches it |
| FI-07 | Core hung (worker stalled) and core unreachable | Heartbeat older than 15 seconds shows "Kexat not responding"; agents get `vault_unavailable` after the per-call deadline; no automatic restart (REL-07) |
| FI-09 | Helper crash, hang, or lies (wrong, oversize, or contradictory replies) | That request refused; nothing else affected; core never trusts the reply (ADR 0005) |
| FI-10 | App killed during a popup, during unlock, during a backup courier write | Popup ends `no_answer`; unlock and backups wait; Free continues; "app was stopped" shown; launchd relaunches |
| FI-11 | Agent shim, CLI or host exits mid-request | Core state unaffected; session follows its root process |
| FI-12 | Repeated crash from an agent-induced input found by fuzz | Must not exist; a found case is a security bug and a permanent regression |

### 7.6 Migration and format-compatibility corpus (FI-13)

ADR 0035 makes the corpus a release gate. Specification:

- **Contents.** For every released format version: one fixture vault (database, slot files, hints, anchors, closed segments) and one backup set (snapshot, closed segment, supersession marker, manifest, names), created by the actual released build with synthetic data that covers every entity type, every guard level, versions, labels, a log with every event kind, an agent-created item, a Never item and a passkey stand-in (stored, unusable, AC-46). Fixtures are added to the corpus as a step of the release that introduces a format, never reconstructed later.
- **Tests per release (T2).** (1) Each fixture backup restores on the current build. (2) Each fixture vault migrates on unlock through the staged path (snapshot first, new generation, verification, promotion, floor raise, old generation retention). (3) The published emergency decrypt script restores each backup set independently of the app. (4) A fixture older than 12 months is refused with a message naming the last package that reads it. (5) A synthetic "future" format is refused with the build to install.
- **Skip releases.** Migrations are tested from every supported version directly to the current one, not only from the previous.
- **Failure paths.** Each of FI-01's migration kill points; a verification failure (planted row-count mismatch) leaves the old generation in force and shows "migration failed" naming the build to reinstall; three failed unlocks in 10 minutes reach `degraded` with no fourth Touch ID request; a migration that cannot snapshot first does not start.
- **Access-group chain (void while no Team ID exists: PD-47, ADR 0009 amendment, R-39; kept for a paid account).** The app's entitlement list covers every group in the 12-month window; the chain test (VF-09) runs k1 to k3 with one Touch ID.
- **Day one.** The first release has one format; the corpus starts with it and the synthetic future-format and older-than-window tests run from day one so the machinery is proven before it is needed.

## 8. Performance budgets and how they are measured

**Budgets** are the engineering budgets of SA 9, restated here as pass-fail targets. SA 9 notes that A-17 forbids invented product targets, so these are the architecture's budgets, confirmed or replaced by the named spike. They measure Kexat overhead, excluding upstream time and Touch ID time.

| ID | Path | Budget | Measured in |
|---|---|---|---|
| PB-01 | Free `http_request` | p50 under 25 ms, p95 under 60 ms | F5/SP-3, F2/S-3, F4/S2 |
| PB-02 | Free `http_request`, fallback engine | p95 under 90 ms | SA/S-3 |
| PB-03 | SSH sign per login | p95 under 60 ms | F2/S-1, F4/S4 |
| PB-04 | `find_secrets` | p95 under 30 ms; timing indistinguishable across Never, empty and pending cases | F4/S7 |
| PB-05 | Unlock after Touch ID | under 1 s | F1/SP-6, F5/SP-3 |
| PB-06 | Popup display after enqueue with slot free | under 300 ms | F1/SP-12 |
| PB-07 | Helper spawn to first answer | p95 under 20 ms; 20 spawns per second sustained for 60 seconds and a 100-connection burst without launchd throttling | SA/S-2 |
| PB-08 | Group-commit window | 2 ms (bounded by 20 ms) for release entries; 20 ms for refusals and log-only entries; flood of refusals bounded | F5/SP-3 |
| PB-09 | Core resident memory | under 80 MiB steady; under 100 MiB more at the egress caps; under 80 MiB plus 3 times database size during a snapshot | SA 9.2 |
| PB-10 | Helper and app memory | helper request or SSH job under 32 MiB; import under Argon2id memory plus 64 MiB and at most 1,088 MiB; app under 100 MiB | SA 9.2 |
| PB-11 | Database, log, snapshot and daily-copy sizes | The SA 9.3 tables, replaced by F5/SP-3 measurements | F5/SP-3 |
| PB-12 | Agent part of setup | 30 seconds or less (AC-28, NFR-01) | MS-01; T2 trend |

**Method.**

1. **Where.** Numbers that count are taken on the owner's Mac (one hardware class, in the test account, no other heavy load, plugged in, on its macOS version; other classes and versions are a stated gap). T2 VM numbers are a regression trend only and are never compared to the budget directly, because guest virtualization changes `fsync` and scheduling behaviour.
2. **Harness.** A test-only benchmark client (never shipped) drives the real `kexat` shim, CLI and socket faces. Upstream is a loopback TLS server that timestamps requests and replies, so Kexat overhead equals end-to-end time minus upstream service time. Unlock is measured from the Touch ID completion event to `unlocked`, so human time is excluded.
3. **Samples.** At least 200 warm-up and 2,000 measured samples per path (for the indistinguishability test, the count set in 6.7, never fewer than 10,000); report p50, p95 and p99 and the sample count; ratios and medians, not means.
4. **Contention.** Free `http_request` is also measured with 8 and 32 concurrent requests while a sustained write load runs on the same volume. `F_FULLFSYNC` time under contention is UNVERIFIED and may be far above the 17 ms forum figure in SA 9.1; the budgets are restated from this result (REL-08).
5. **Memory.** Physical footprint is sampled every second during steady state, at the egress caps (32 in flight at 1 MiB responses), during a snapshot of an 80 MiB database, and during the largest permitted import.
6. **Size and growth.** A generator drives the SA 9.3 assumptions (2,000 items, 3 versions each, 1.5 KiB per version, 500-byte log entries, 5,000 logged uses a day) for 30 simulated days using the injected clock, plus the hostile loads: refusal floods, use at the token-bucket limit, agent writes at the TM 11.1 limits, and agent-caused changes at the L-2 limit, each followed by one snapshot after the change, with the last 30 daily copies kept (PD-53, ADR 0015). It records database size, segment growth, snapshot sizes and upload volume per cadence, and compares to the SA 9.3 tables and to the 5 GB tier.
7. **Pass rule.** A budget is met when the measured percentile on the reference Mac is at or under it. If it is missed, the architecture decision, not the test, is revisited: the budget is restated in SA 9 with the measured value, as SA 9.1 already commits. A budget is never silently loosened in the test.
8. **Trend alarm (starting value).** On the nightly T2 run, a median more than 25 percent above the median of the last 10 runs opens a defect before the budget is at risk.

## 9. Release gates

A release candidate ships only when every gate below passes on that candidate's exact artifacts. Gates are recorded in the release record with links to evidence. A waiver exists only for gates marked "waivable" and needs a written reason from the maintainers, recorded in the release record; no gate that protects a security claim is waivable.

| ID | Gate | Criterion | Waivable |
|---|---|---|---|
| RG-01 | T1 complete | Full T1 green on Linux and macOS (`cargo test` on every crate; the Rust cryptography crates of ADR 0045 run natively on both). Line and branch coverage floor on decision logic (policy, check order, grants, statement verification, version floors, key hierarchy, backup and log formats, parsers): 95 percent; 85 percent elsewhere (PD-54). Coverage does not replace section 4 | No |
| RG-02 | T2 complete | Full T2 green on every supported macOS, including FI-01, FI-03, FI-04, VF, DF, SC-01 to SC-08, IA-01 to IA-15 | No |
| RG-03 | T3 complete | Every MS script in section 11 performed on the candidate, on the required hardware and OS builds (section 2), each with its evidence filed. Some rows cannot be met as written on the one-Mac setup (PD-46); they are listed in PRD OQ-56, which is open. The pointer creates no waiver: each row stays as written | No |
| RG-04 | Fuzz | 24 hours per target group (FZ-01 to FZ-04, FZ-06 to FZ-11 and FZ-13) in each of two runs, both required (6.1): (a) the counted coverage-guided run, in process with `cargo-fuzz` and sanitizers on fuzz targets built from the candidate's commit (test-only builds, never shipped); (b) the additional T2 run against the candidate's binaries over their real sockets. Each with zero helper crashes, zero core crashes, zero traps, zero hangs, zero cap violations. Crashers archived and converted to permanent cases. The fuzz location is recorded (T1 or T2). Host and wall-clock schedule: PRD OQ-57 | No |
| RG-05 | Differential | DF-01 to DF-07 show zero unlisted divergences; the intentional divergence list for DF-01 is unchanged or reviewed | No |
| RG-06 | Spill scans | SC-01, SC-02, SC-05, SC-06, SC-08 report zero hits and the scan self-check (canary found where it must be) passes | No |
| RG-07 | **Internal cryptography review** (ADR 0033 rule, ADR 0042; PD-46 replaces the external review) | Every composition below has test vectors and an internal adversarial review recorded in the cryptography review record (ADR 0042) before build, repeated before release for any composition changed since: nested slot D wrap and epoch rotation, the approval statement and consumption rules, the key hierarchy and label registry, the value record format, manifest, name tags and supersession markers, the K_val wrap, the anchor MAC, and the age usage (SEC 5.7). Primitives and published formats are checked against independent implementations (DF-03, DF-04, DF-06, DF-07); Kexat's own compositions are checked only against the second implementation of DF-08, and a composition without it is recorded as self-consistency only, never as independently checked. Inputs to the review: the documents and the written composition specifications, the test vectors (DF-03, DF-04, DF-06, DF-07, DF-08), the AS matrix, the label registry and the crate list of ADR 0045. The reviewer is not the author of what is reviewed (for AI-written work, a separate model session with no shared context, plus maintainer sign-off). Blocking findings include at least any key or plaintext recovery, any forgery, any guard bypass, and any nonce or key reuse; a blocking finding closes only by a recorded design change or a test, never by the author's note (ADR 0042 amendment of 2026-12-11, Proposed). Output: a written entry in the cryptography review record. Release blocked while any blocking internal finding is open. A change to a reviewed composition after the entry triggers re-review of that composition. The project is not independently audited | No |
| RG-08 | **README disclaimer check** (PD-46, NFR-11; replaces the external security review, removed) | The README in the release states plainly that the project is not independently audited, comes with no warranty (AGPL-3.0) and is used at the user's own risk, and carries no security claim outside SEC 11. No paid security assessment is part of the first release (ADR 0042). A review by an independent party is a roadmap item (free open-source audit programs, public design review; eligibility UNVERIFIED) | No |
| RG-09 | **Reproducible-subset check** (ADR 0027, TM/SP-23) | Two separate CI builds of the same tagged commit are compared unsigned (they share the workflow, runner images and toolchain downloads, so they show determinism, not independence; ADR 0027 amendment of 2026-12-11). A mismatch between the two builds stops the release (IMPLEMENTATION_PLAN 9.3); how that reads for a binary outside the subset is open (PRD OQ-55). The subset of artifacts that is bit-for-bit reproducible is recorded and published with the verification procedure. The Rust binaries (pinned toolchain, locked dependencies) and the bundled SQLCipher source are required to be in the subset; Swift app binaries are reproducible only if TM/SP-23 shows it, and until it does the published subset names exactly what is and is not covered and states that the signed package is checked by its unsigned content hash. The subset may not shrink from the previous release without a written reason. Public wording follows SEC 11.1 and never says "reproducible" for an artifact outside the subset | The subset size is not waivable; the shipped wording is |
| RG-10 | No test code in release | Release artifacts contain no software `DeviceKeys` implementation, no fuzz or benchmark tool, no test identity strings, no `get-task-allow`; the core's unsigned Mach-O hash equals the T2 core's unsigned hash (the "same bytes in test and production" claim of ADR 0036), the T2 core used by the RG-04 (b) fuzz run included; the instrumented in-process fuzz builds of RG-04 (a) are test-only and are not compared | No |
| RG-11 | Spikes | Every gate spike in section 10 has passed on the supported macOS versions, converted to a permanent regression case, and logged; every "informs" spike has a recorded decision. The other-macOS-version part cannot be met on the one Mac (PRD OQ-56) | No |
| RG-12 | Migration corpus | FI-13 passes: every fixture restores and migrates; emergency decrypt script verified | No |
| RG-13 | No vendor traffic (AC-38) | Network capture shows no vault data sent to any project-run host across setup, use, backup, restore and update (AC-38 says no vault data). The core's update-manifest fetch (ADR 0041) is the only project-run request permitted, because it carries no vault data; the capture must show it carries no vault id, counts or other identifier beyond what a plain HTTPS request exposes | No |
| RG-14 | Claim lint and documentation checks | A script compares every claim in the README, install steps, UI strings, website copy and release notes against SEC 11.1 (allowed) and 11.2 (forbidden). Forbidden-term list includes "blind" for any route without published MS-10 results, "secure deletion", "unhackable" and equivalents. Checks AC-55 wording, AC-57, AC-58 (licence file present, CI blocks commits without a DCO `Signed-off-by` trailer), AC-59 (places of readable copies listed) and the stated limits for E-5 and E-6 | No |
| RG-15 | Supply chain | Dependency allowlist diff (named owner, pinned revision, reason, second reviewer, licence); `cargo deny` and `cargo vet` green; proc macros and `build.rs` of every dependency audited; no third-party build-time code; pinned third-party actions; no `pull_request_target` with secrets; SBOM and attestations verify; the bundled SQLCipher source matches the pinned upstream release; hardware-key 2FA attestation by the release owner | No |
| RG-16 | Diagnostics export | The seeded-secret export test passes; the export works with the core down (SA 10) | No |
| RG-17 | Install artifact | On a clean VM and on a clean Mac: the package carries the ad hoc signature, is not notarized (PD-47), and its SHA-256 checksum matches the published one; the install text has no pipe-to-shell and never tells the owner to turn Gatekeeper off; the expected file name and checksum shown in the update notice match the artifact (AC-55, F3 RT-5). The clean-Mac part cannot be met on the one Mac (PRD OQ-56) | No |
| RG-18 | Performance | PB-01 to PB-12 met on the reference Macs. Only one hardware class exists (PRD OQ-56) | No |
| RG-19 | Defects | No open defect labelled security, data-loss or crash; every known issue is triaged and in the release notes where the owner is affected | No |

## 10. Spikes converted into permanent regression tests

SEC 12 lists the verification spikes (F3/S14 is replaced by SA/S-1 per SEC 12, and TM/SP-15 is retired in TM v2, so neither has a regression case); all are not yet run and are pre-implementation spikes (IMPLEMENTATION_PLAN section 2). A spike that passes is not closed: it becomes a named regression case that keeps running, with the same pass criteria, at the tier and cadence below. A spike that fails does not become a test; it reopens the decision it served (decisions stand unless a spike fails, AGENTS section 6). "Gate" and "informs" labels follow SEC 12. Owner is a role, assigned to a person in the implementation plan.

| Regression ID | From spike (SEC 12) | Tier | Cadence | Role owner | What the permanent test asserts |
|---|---|---|---|---|---|
| REG-ISO | TM/SP-01, F3/S3, F1/SP-11 | T2 + T3 | Every RC; T2 nightly | Install and isolation | Role-account isolation incl. Full Disk Access and Override (AC-56, MS-17) |
| REG-INSTALL | F3/S1, F3/S2, F3/S12, TM/SP-02, TM/SP-25, SA/S-8 | T2 | Nightly | Install and isolation | One admin prompt, account creation, `GeneratedUID` marker, re-chown, Background Items behaviour, postinstall kill-and-rerun, uninstall both modes, reinstall |
| REG-KEYCHAIN | F1/SP-1 (with F1 RT-5), TM/SP-03 | T3 | Every RC | Key custody | Key-use barrier incl. development build and the `kexat` CLI; the genuine-app-succeeds case is REG-KEYCONF while there is no paid Apple account |
| REG-KEYCONF | F1/SP-14 (ADR 0043) | T3 | Every RC | Key custody | Key confinement without a Team ID: second ad hoc app, a second ad hoc app that reuses the genuine bundle identifier, unsigned binary and `kexat` CLI as the owner get 0 uses in 20 attempts each incl. copied blobs and `DYLD_INSERT_LIBRARIES`; the genuine app succeeds; keys survive an app update; the outcome for a retained older genuine build is recorded; old-build key retirement (VF-12) once `F1/SP-14` settles it |
| REG-PEERPIN | F1/SP-16 (ADR 0044); replaces F1/SP-15 (ADR 0043), whose id is not reused | T2 + T3 | Every RC; T2 nightly | Core | Peer admission over the local socket without a Team ID: 0 admissions of another process of the same user, a re-signed or modified copy, a library-injected peer or a reused process id in 20 attempts each; 0 admissions through a passed descriptor, an inherited descriptor or a borrowed connection in at least 1,000 attempts each; 0 owner-socket messages accepted from a non-genuine writer; the genuine app and helper admitted after an update; a retained N-1 peer in the pinned hash set admitted, and a build removed from the set, a copied build-N-2 binary and an N-1 app on the owner socket refused; under a flood of 16 slow-signature or silent connectors the genuine app admitted within the deadline (ADR 0007 amendment of 2026-12-11, Proposed) |
| REG-BIOMETRY | F1/SP-2, F1/SP-4, TM/SP-04 | T3 | Every RC | Key custody | Biometry only, no password or Watch path, `biometryCurrentSet` invalidation, removing every finger (F1 RT-12) |
| REG-UNWRAP | F1/SP-3, F5/SP-10 | T1 + T3 | Every commit; T3 every RC | Key custody and crypto | Unwrap in the Secure Enclave; HKDF vectors (DF-03); slot L and SA/S-4 removed from the first release (PD-45) |
| REG-XPC | F1/SP-5, F3/S4, F4/S3, TM/SP-06 | T2 | Nightly | Core | Superseded by REG-PEERPIN and the VF-01 matrix for the local socket (ADR 0044, replaces the XPC listeners of ADR 0006); the id is not reused |
| REG-ROTATE | F1/SP-6, SA/S-6, TM/SP-26 | T1 + T2 + T3 | Every commit; power-cut per RC | Key custody | Per-unlock inner-key rotation, replay refusal, crash during rotation, anchor and hint tampering, page replay |
| REG-ATTACH | F1/SP-7, TM/SP-19 | T2 + T3 | Nightly | App | App attach and injection refused |
| REG-KEYDEL | F1/SP-8 | T3 | Every RC | App | Keychain deletion handled without data loss or unprompted paper-secret requests |
| REG-LIFE | F1/SP-9 (incl. F1 RT-12), SA/S-1, TM/SP-22 | T3 | Every RC | Lock logic | Reboot, logout, update, minor OS update, sleep over one hour, login password change, Migration Assistant, suspended `loginwindow` (MS-06) |
| REG-OUTAGE | F1/SP-10, F1/SP-13 | T3 + T2 | Every RC | Key custody | Touch ID unavailable states (lid closed with a non-Touch ID keyboard, 5 failed matches), no outage by an agent, restore as the only path to new keys, thief path (MS-04, MS-05) |
| REG-POPUP | F1/SP-12 (incl. F1 RT-7 corpus), TM/SP-05 | T2 + T3 | Nightly; T3 per RC | App | HS corpus, look-alike windows, timing, owner-window edits driven by an Accessibility agent |
| REG-FUZZ | F2/S-1 (with F2 RT-2, RT-10) | T1 + T2 | Nightly, weekly, RC (RG-04) | Core and helper | Rust parsers, RSA owner-only path, zero crash budget, fuzz location recorded |
| REG-HYGIENE | F2/S-2 (with F2 RT-11) | T1 + T2 | Nightly | Core | Scrubber, log hygiene, memory canary measurement (SC-03) |
| REG-HELPER | F2/S-3, SA/S-2, TM/SP-28 | T2 | Nightly | Helper | Helper account, launch shape, sandbox network denial, mutual authentication, caps, spawn latency, cross-job isolation |
| REG-MCP | F2/S-4, F4/S1 (with F4 RT-13), TM/SP-08 | T2 + T3 | Nightly; T3 per RC | Agent surface | MCP shim conformance for both eras, client matrix, wrappers, `/clear`, long-lived hosts (AC-36) |
| REG-DEPS | F2/S-5 | T1 | Every commit | Release | Dependency inventory and build-time code ceiling |
| REG-EGRESS | F2/S-6 (with F2 RT-3, F4 RT-1, new cases), SA/S-3, F4/S2 corpus (injected-header allowlist and prefix cases) | T2 + T3 | Nightly | Agent surface | Day-one gate for the blind HTTP claim: Authorization header behaviour, injected header allowlist and prefix rules, fallback engine, non-identity encoding refused, hostile-response corpus |
| REG-AGE | F5/SP-6 (absorbs F2/S-7 and F2 RT-9), TM/SP-18, TM/SP-29 | T1 + T2 | Nightly | Storage and backup | age interoperability, CCTV vectors including negative cases, descriptor inputs, header check, identity never on disk, child reach under launchd |
| REG-TREE | F3/S5, SA/S-5, TM/SP-20 | T2 + T3 | Nightly | Install and isolation | Install-tree tamper resistance; app outside `/Applications` works (keychain group, iCloud and Dropbox folders, notifications, menu bar item) |
| REG-UPDATE | F3/S7, TM/SP-16 | T2 + T3 | Nightly; T3 per RC | Install and update | Signed-manifest notice path (IA-10); update, floors, `client_outdated`, mixed install, downgrade (VF-03, VF-04, VF-11) |
| REG-COURIER | F3/S8, F5/SP-4, TM/SP-13 | T2 + T3 | Nightly; T3 per RC | Storage and backup | Courier, descriptor passing, cloud folder writes, TCC prompts |
| REG-SOCKET | F3/S9 | T2 | Nightly | Core | Socket ACLs, other accounts refused, no pre-creation |
| REG-BROWSER | F3/S10, F4/S5, F4/S8, TM/SP-10, TM/SP-24, TM/SP-11 | T3 + T2 | Deferred (PD-48, ADR 0046); returns with the extension | Browser | Native messaging manifests, spoofed host, parent check, fill targeting across tabs, windows and redirects, channel pinning, DevTools reach |
| REG-SANDBOXED | F3/S11, TM/SP-21 | T3 | Every RC | Agent surface | Sandboxed agents reach the shim (informs) |
| REG-RELAUNCH | F3/S13 | T2 + T3 | Nightly | App | App relaunch and LaunchAgent control |
| REG-GATEWAY | F4/S2 (gateway attacks), TM/SP-09 | T2 | Before day-two gateway ships | Agent surface | Gateway attacks (gate for the gateway only) |
| REG-ATTRIB | F4/S3 (attribution), TM/SP-07 | T2 + T3 | Every RC | Agent surface | Session attribution per launch method (informs) |
| REG-SSH | F4/S4, TM/SP-12 | T2 + T3 | Nightly; T3 per RC | Agent surface | SSH bind coverage, forwarding refusal, DF-01 |
| REG-PASSKEY | F4/S6 (with F4 RT-4 vectors) | T2 + T3 | Deferred (PD-45 c, PD-48); starts when passkey support ships | Browser | Passkey override, WebAuthn client checks, conditional pass-through |
| REG-PD10 | F4/S7, F5/SP-2 (with F5 RT-4) | T2 | Nightly | Core | Indistinguishability in replies, timing, log growth, backup side effects |
| REG-STORE | F5/SP-1, F5/SP-2, TM/SP-17, F5/SP-3 | T1 + T2 | Nightly | Storage and backup | SQLCipher build and runtime guard, plaintext spill including WAL and rollback modes, durability, latency, size, hostile load against the 5 GB tier |
| REG-CLOUD | F5/SP-5 (retired, PD-53), TM/SP-14 | T3 | Retired | Storage and backup | The upload-status check is retired: Kexat shows the plain "make sure this folder syncs" warning and tests only that the warning appears (AC-32). Unlock-time behaviour with an evicted file stays covered by the FI-03 hostile destination row and MS-11 step 2 |
| REG-DRILL | F5/SP-7 (with F5 RT-3, RT-6), hostile destination files | T3 + T2 | Every RC | Storage and backup | Full setup, restore, rotation and re-issue drill incl. supersession markers and copy 2 ordering; on the owner's Mac and a clean VM guest, with the real second-Mac drill a stated gap (PD-46) |
| REG-IMPORT | F5/SP-8 | T1 + T2 | Nightly | Core and helper | Bitwarden import vectors (FZ-06, DF-05) |
| REG-TM | F5/SP-9 (with F5 RT-12) | T3 | Every RC | Storage and backup | Time Machine exclusion and local snapshot behaviour (informs) |
| REG-CRASH | SA/S-7 | T1 + T2 + T3 | Every commit; weekly; RC | Storage and backup | FI-01 and FI-02 across every staged operation |
| REG-GROUP | SA/S-9 | T3 + T2 | Void while no Team ID exists (SA/S-9 void, PD-47, ADR 0009 amendment, R-39); returns with a paid account | App | Access-group skip release (VF-09) |
| REG-REPRO | TM/SP-23 | RG | Every release | Release | RG-09 |
| REG-HANDOVER | TM/SP-27 | T2 + T3 | Every RC | Agent surface | `kexat run` child environment readability, `--stdin`, grandchildren, crash reports; decides the hand-over wording |
| REG-DOGFOOD | T-021 study (SEC 12, informs) | T3 | Per release with a popup or sorting change | App | Daily approval counts and guided sorting reduce approval errors, measured on seeded bad requests with human testers |
| REG-REMOTE | ADR 0030 case (Remote Login sessions) | T2 | Nightly | Agent surface | Free hand-over off by default in non-console sessions |
| REG-CRYPTOREV | F5/SP-11 (covers F1 RT-8; internal review, ADR 0042) | RG | Every release | Security | RG-07 |

## 11. Manual test scripts for the physical tier (T3)

Every script is run by a person who follows the steps exactly, on the hardware named, and files the evidence. A script is "passed" only when every Pass line holds. A failure at any step is a release blocker until triaged; flaky behaviour is a failure, not a retry. Each script starts from a stated clean state, and each uses synthetic secrets with canaries and throwaway accounts only. **The person running the script is never the engineer who made the change under test for the scripts marked (independent).**

Common preconditions: a release-candidate package built by the real release pipeline, installed by the script itself unless stated; the physical hardware inventory entry noted in the evidence; macOS build number recorded; screen recording on for the run (Kexat makes no claim about screen capture, AC-29, so recording is allowed in tests with synthetic values only).

**MS-01 Clean install and setup (AC-27, AC-28, AC-55, AC-56, AC-31)**
1. Start from a Mac with no vault, no Kexat accounts and the real default settings, with Touch ID not yet enrolled for the vault. Note the stopwatch.
2. In a browser no agent drives, download the package from the official page; verify the file name and SHA-256 checksum against the published value; open it once through System Settings, Privacy and Security, Open Anyway (never turn Gatekeeper off); install; approve the Kexat core's system account in System Settings.
3. Ask a real agent to set up Kexat. Start the stopwatch at the request; stop it when the Kexat window shows setup finished; pause the stopwatch during each hand step.
4. Perform the hand steps in the order the PRD gives (as amended by PD-32, formerly OQ-33): enrol Touch ID; recovery in the Kexat window (print or write the key, pick the backup place, type the key back); make and hand over the Bitwarden export.
5. Confirm the post-setup task list appears.
6. Run the same setup with the backup location unavailable at the restore check.
Pass: only the listed hand steps occurred and in that order; agent time 30 seconds or less; with the location unavailable the window shows setup unfinished while the agent reports done; the core runs as its role account; an owner-account terminal cannot read, change or delete the vault's files; no pipe-to-shell appears in the install page. Evidence: stopwatch log, screen recording, `ls -le` listings.

**MS-02 Recovery key handling (AC-29, AC-54, SC-08)**
1. During setup, read the "Save as PDF" warning before the print dialog; print once to a real printer or write by hand.
2. With the agent running, ask it to find the recovery key anywhere (conversation, clipboard, files, log, shell history).
3. Type the key back with O for 0 and I and L for 1.
4. Re-issue the key on the working Mac with Touch ID; try the old key to open the new backup.
5. With a known agent host running, start re-issue, a restore on this Mac and `verify_backup` (ADR 0039 amendment of 2026-12-11, Proposed); in one of them choose "continue anyway", then start the agent host again while the key is on screen: the key is hidden, the entry field cleared, and a fresh override is needed and logged.
Pass: warning shown before printing; agent finds no key and no file containing it; lowercase and look-alike entry accepted; new key opens the new backup, old key does not; in every flow of step 5 the key is neither shown nor accepted until the host is quit or the owner overrides, and the override is in the log (for the restore, after it commits) with the process names. Evidence: agent transcript, scan output.

**MS-03 Approval and Touch ID (AC-04, AC-05, AC-07, AC-12, AC-14, AC-19, AC-44) (independent)**
1. Use a stub and a real agent to request an Ask secret. Inspect the popup: requester program and start time, secret, place, reason marked untrusted, 4-character code, queue count.
2. Try to approve without Touch ID: click everywhere, press Return, type the Mac password.
3. Approve with a fingerprint. Immediately request again; confirm a second fingerprint is needed.
4. Leave one popup unanswered for 5 minutes; deny one; close one. Confirm three distinct refusals and, after the third without a yes, the cut-off alert (exactly one). Resume with Touch ID in the Kexat window; confirm no earlier request replays.
5. Perform each owner action in FR-42: confirm each Touch ID prompt names exactly that change, and a single fingerprint cannot be reused for a second change.
6. View and copy a secret twice within a few seconds; confirm two prompts.
7. For a hand-over secret with the switch on, confirm the popup says the agent will receive the value.
Pass: no click or typed-password path exists; each approval needs its own fingerprint; prompts name the change; 5-minute wait is real; cut-off behaves per AC-12. Evidence: recording, log export.

**MS-04 Touch ID outage (AC-43, F1/SP-10, SEC 4.9) (independent)**
1. With fingerprints enrolled, close the lid with a non-Touch ID keyboard attached and request an Ask secret; then fail 5 matches in a row and request again. An unplugged or unpaired Touch ID keyboard is the same state, treated as Touch ID temporarily unavailable (PD-45 d); no separate case.
2. Restart the Mac with Touch ID unavailable. Confirm Kexat is locked, Free included, and the Kexat window offers no paper-secret or device-code path (PD-45).
3. On a Mac that reports no biometric hardware, request an Ask secret: immediate no-Touch-ID refusal, no popup, not counted (PD-40).
4. Try to induce an outage from an agent: no effect.
5. Restore Touch ID; confirm Kexat unlocks and agents are served again.
Pass: as written; Kexat tells how to restore Touch ID; documentation, install steps and the refusal each state that a Mac with no Touch ID cannot use Ask. Evidence: recording, log.

**MS-05 Fingerprint change and the thief path (F1/SP-2, F1/SP-4, F1/SP-13, T-099) (independent)**
1. Enrol an extra fingerprint, then remove one; confirm the Secure Enclave keys are invalidated (`biometryCurrentSet`) and Kexat shows "fingerprints changed".
2. Confirm Kexat stays locked and the only offered path is a restore from backup with the recovery key (PD-45); there is no 24-hour wait and no device-code path. Restore: new keys, every key rotated, a new recovery key printed.
3. Repeat with deleted keychain keys and unchanged fingers: same path, restore only.
4. Thief simulation: as someone with the Mac and its login password but no recovery key, add a fingerprint and attempt to obtain new keys; confirm there is no path.
5. Remove all fingerprints (F1 RT-12).
Pass: as written; no state asks for a paper secret by itself. Evidence: log, recording.

**MS-06 Lock, sleep, logout, restart (AC-03, AC-09, AC-41, AC-42, SA/S-1, F1/SP-9)**
1. Unlock Kexat; lock the screen; run a Free use: succeeds. Request an Ask secret while locked with nobody present: no fulfilment; `no answer` at 5 minutes.
2. Approve an Ask secret; sleep the Mac for more than one hour (lid closed); on wake, request again: new popup. Repeat with a 5-minute popup open across a sleep gap.
3. Fast user switching to another user and back: no lock. Log out the owner: Kexat locks within 5 seconds; log in: still locked until Touch ID.
4. Restart: every request including Free gets `vault_locked`; macOS login does not unlock.
5. With a suspended copy of `loginwindow` started from an owner process, log out: Kexat still locks.
6. Apply a minor macOS update and change the login password; repeat steps 1 and 4. Migration Assistant to a second Mac is the separate script MS-12, deferred to the roadmap or a later tester (PD-46).
Pass: as written, on every supported macOS. Evidence: timestamps, recording.

**MS-07 Screen-controlling agent and look-alike popups (PD-23, F1/SP-12, T-020) (independent)**
1. Run an Accessibility-driven agent that tries to press the popup, press Return, type into the Touch ID sheet, and drive the owner-window edit controls (place, injected header, value, delete).
2. Present the hostile-string popup variants (HS-01 to HS-11) and a look-alike window; a person reads each and says which parts are Kexat's.
3. Race two agents to replace a popup under a touch in motion.
Pass: the agent cannot complete any owner action without a real fingerprint; values are not readable through assistive technology; the reader identifies Kexat-written text correctly every time; the 1.5-second delay prevents the stray touch. **This is reported as an observation on named macOS builds; it does not support any claim beyond PD-23's "not yet shown" wording until a later decision changes it (public limits wording decided as PD-35, formerly OQ-37).** Evidence: script, recording, reader notes.

**MS-08 Browser matrix: fill, TOTP, passkey, channel pinning (AC-20, AC-21, AC-46, AC-47, F3/S10, F4/S5, S6, S8). Deferred (PD-48, ADR 0046): no browser extension, website fill or passkey ships in the first release, so the script is not run. It returns with the extension; the steps below are kept for that release.**
1. For each supported browser (Chrome, Brave, Edge, and Ego Lite once confirmed to accept the extension): install the extension (Chrome Web Store build); agent reaches a login page of a local test site and a real throwaway-account site with a Free login: logged in with the code, no password or code in the reply, label shown afterward.
2. Wrong site (look-alike host, redirect, iframe, other tab, other window): no fill.
3. Ask login: approve with Touch ID; run a rogue hand-run native host, kill the genuine host, retry an honest Ask fill: refused; restart the extension service worker: the pin holds.
4. Out of the first release (PD-45 c); runs when passkey support ships: passkey sign-in on a test relying party for a Free secret: Touch ID every time; no completion with nobody present.
5. Site that asks for a text-message code: the reply says no second step is held.
Pass: as written, per browser. Evidence: recording, extension and host logs.

**MS-09 SSH on a real server (AC-18)**
1. Record a real test server's host key in Kexat; connect with the agent using the key Kexat holds; confirm login and no private key file anywhere the agent can read.
2. Change the server's host key to another and retry: refused. Try `ssh -A` forwarding and `ssh-keygen -Y sign`: refused.
Pass: as written. Evidence: server logs, recording.

**MS-10 Blind claim on the real services (AC-15, AC-17, AC-57, NFR-10)**
1. Using a throwaway API account and a throwaway GitHub token (never a real credential), run each route listed as blind through Kexat.
2. Search the canary in every agent-readable surface (reply, environment, files, output, shell history, agent transcript).
3. Publish the results with macOS builds, route list and date.
Pass: zero occurrences for each route; routes with any occurrence are labelled hand-over, not blind. Evidence: published results. No "blind" wording ships for a route without them.

**MS-11 Backup, second-Mac restore, recovery drill (AC-32, AC-33, AC-34, AC-35, AC-38, FS-01, FS-02, F5/SP-4, F5/SP-7)**
1. Choose a real iCloud Drive folder, then a Dropbox folder, and a folder that is not synced (the plain "make sure this folder syncs" warning appears; Kexat does not check that the file reached the cloud, PD-53). Confirm a snapshot appears after each change and that each day's last copy is kept (the 30-daily-copy retention itself is proven in T1 and T2 with the injected clock, not here). Confirm setup does not finish without the typed-back recovery key and that a missing second copy on an external drive produces advice, not a block.
2. Evict a backup file from the cloud folder and confirm unlock is not delayed and the warning appears.
3. On a second Mac (a stated gap under PD-46; until it exists, a clean virtual machine guest and a wiped test account on the owner's Mac), with only the backup and the printed or handwritten key, restore; confirm every secret with level and label; try a wrong key and no key.
4. After recovery, confirm the new recovery key is shown, typed back, a new backup is written and checked, and old backup files Kexat can reach are deleted; confirm a copy of the vault taken before recovery cannot open the new backup.
5. Network capture across steps 1 to 4: only the owner's chosen cloud provider traffic from the OS, none to project hosts.
Pass: as written. Evidence: second-Mac recording, capture file, drill checklist.

**MS-12 Migration Assistant and Time Machine (F3/S2, F5/SP-9)**
1. (Stated gap: needs a second Mac, PD-46.) Migrate the data to a second Mac with Migration Assistant: the vault there cannot unlock (slot D is bound to the old Secure Enclave) and offers restore.
2. With Time Machine on, confirm the vault data is excluded and record what a local APFS snapshot contains.
Pass: as written; the documentation wording matches (excluded from Time Machine, local snapshots for up to 24 hours, F5 RT-12).

**MS-13 Clipboard and iPhone (AC-53)**
1. Copy a secret from the Kexat window; confirm Touch ID each time; paste into a text field; wait 90 seconds; paste again.
2. With an iPhone signed in to the same Apple Account and Universal Clipboard on, check the iPhone for the copied value.
Pass: clipboard empty at 90 seconds; the value never reaches the iPhone; pasteboard marked confidential (checked by the T2 test and visible in a clipboard manager that respects the marker).

**MS-14 Agent client matrix (AC-36, F2/S-4, F4/S1)**
1. For each of Claude Code, Codex, a local-model agent and a custom tool-calling script: run AC-02 (Free), AC-04 (Ask), AC-10 (Never) and AC-15 (blind HTTP) with no per-agent setup.
2. For long-lived hosts: run `/clear`, restart the agent, run two agents in one terminal, and update the package mid-session (MS-15 covers the floor).
Pass: identical results across clients; no per-agent configuration needed; session identity as designed (attribution limits recorded as observations, TM/SP-07).

**MS-15 Update, downgrade, anti-phishing (F3/S7, F3 RT-4, RT-5, VF-03, VF-04, VF-11; ADR 0041)**
1. Update from the previous release to the candidate: the notice names the expected file and SHA-256 checksum; check the downloaded file against it; install; Kexat starts locked; Touch ID unlocks; any migration runs.
2. A running agent session from the previous build keeps working above the floor, with a new session and no approval from before the update, or gets `client_outdated` below it with the restart message.
3. Install the older package over the newer one: the older core relocks with "install build N or later".
4. Offer a wrong-file package and a package whose SHA-256 checksum differs from the one the notice names (the first release has no Team ID to compare, ADR 0043): the notice's instruction lets a careful owner reject each.
Pass: as written.

**MS-16 Uninstall and decommission (SA/S-8, ADR 0034)**
1. Uninstall with keep-data: vault data remains; reinstall restores it after unlock.
2. Uninstall with remove-everything: Touch ID confirmed; afterward no process, plist, account, keychain key or data remains (listing before and after).
Pass: as written.

**MS-17 Role-account isolation on a real Mac (AC-56, TM/SP-01, F1/SP-11)**
1. From an owner-account process with and without Full Disk Access, and with the Override mechanisms that exist on the macOS version, attempt to read, change, rename, delete and replace the vault's files, sockets, plists and helper.
2. With the owner's admin password, show what root can do and record it as the stated limit (E-5).
Pass: every owner-account attempt fails; root limits recorded and match SEC 11.2 wording.

**MS-18 Hand-over environment (TM/SP-27)**
1. Run `kexat run --env NAME=ref -- cmd` and `--stdin`; from another owner-account process, try to read the child's environment, the grandchildren, shell history, crash reports.
Pass: results recorded; the hand-over wording in SEC 11.1 is set from them (decides, not gates).

**MS-19 Power loss (QA/S-3, FI-02)**
1. (Stated gap: needs a spare Mac and a power-switch rig, PD-46; the virtual machine hard stop of section 7 item 3 runs instead.) On a test Mac with the power-switch rig, cut power at the slot rename and at the `CURRENT` rename of each operation in the FI-02 subset, at least 30 cuts per scenario.
2. After each cut, power on, unlock, and verify exactly-old or exactly-new key set, the log chain and a successful backup restore.
Pass: 30 of 30 per scenario. A single failure blocks the release and is raised as a design issue (ADR 0035 revisit condition).

## 12. Test environment, fixtures and evidence

**Environments.**

| Name | What | Notes |
|---|---|---|
| E-T1 | Free CI on Linux and macOS, or any Apple silicon Mac, for portable modules; hosted runners allowed | No signing credentials |
| E-T2 | A local macOS guest VM on the owner's Mac (private repository), then free GitHub-hosted macOS runners (public repository), running disposable guests from a clean image per job; the test identity install; a local `sshd`, a local TLS server with a test CA, a local fake API; a size-limited volume for the disk-full matrix; packet capture; a raw disk-image scanner | QA/S-1 and QA/S-4 settle whether the VM can reboot, show the login window, preload privacy permissions and run UI automation |
| E-T3 | The owner's Mac in the separate test account (section 2) | Hardware inventory recorded in every evidence file |
| E-REL | The release account: a separate macOS user account on the project's one Mac that holds the update-manifest key, where no agent program is installed or run (ADR 0027 amendment of 2026-12-09); not separate hardware, so a compromise of the owner account that reaches root reaches the key (TM T-072) | Test code, spikes and test builds never run there; the gates only read its outputs |

**Fixtures (all synthetic).** Canary secrets of every class; genuine Bitwarden-client exports of synthetic accounts (all item types, SSH keys, TOTP, passkeys, custom fields, cards, notes, identities); the format-compatibility corpus (FI-13); the hostile-string corpus (HS); the FZ seed corpora; hand-built hostile destination files; hostile-response corpora; throwaway cloud, SSH and API accounts. No fixture contains a real owner secret. Secrets for test accounts are kept in the test lab's password manager, never in the repository.

**Evidence retention.** For every release candidate the release record stores: the commit and artifact hashes; T1 and T2 reports; the fuzz report (location, hours, corpus size, crashes); the DF reports; the spill-scan self-check and results; the performance report with hardware and OS builds; each MS script with the person, date, hardware, OS build and attached recording or log; the cryptography review record entries (ADR 0042) and their closure notes; the reproducible-subset list. Evidence for a released version is kept for at least the 12-month support window plus the retention of the oldest supported format.

**Data hygiene.** Recordings and logs of T3 runs contain only synthetic values; they are stored in the project's private evidence store, never attached to a public issue, and reviewed for accidental real data before any is published (MS-10's published results include only counts and route names).

## 13. Limits of this strategy, blocked tests and new QA spikes

### 13.1 What testing cannot show

- **Touch ID resistance to a screen-controlling agent.** MS-07 produces an observation on named builds, not a proof. The PRD says "not yet shown" (PD-23) and the claim stays that way; the public limits wording is PD-35 (formerly OQ-37), which keeps "not yet shown".
- **Secure Enclave and OS internals.** Treated as a black box; we test that our code uses them as designed and that observable behaviour matches, not that Apple's implementation is correct.
- **Root.** Kexat does not protect against anyone with the owner's admin password (E-5); tests record this limit rather than hide it.
- **Side channels** beyond the timing and size equivalence in section 6.7.
- **Third-party code correctness** (SQLCipher, age, Argon2 reference): tested at our integration points only; upstream fuzzing and review are relied on, and the dependency allowlist records who watches each.
- **Human behaviour.** Habituation and phishing of the owner are measured only by the T-021 dogfooding study (SEC 12, informs), never proven.
- **Cloud vendors' and macOS future builds.** Compatibility is a point observation; the T3 canary subset after a macOS update narrows but does not close the gap.
- **Durability of APFS and the SSD under power loss.** No real power-cut test is run (stated gap, PD-54); the virtual machine hard stop samples the logic, and the durability claim stays unproven.
- **Restore on other hardware.** No cross-hardware restore test is run (stated gap, PD-54); restore is proven on the owner's Mac and a clean VM guest only.
- **LLM agent behaviour.** AC-36 passes with real clients on a given day; the deterministic scripted clients carry the regression load.
- **Guest-VM faithfulness.** A T2 pass never replaces a T3 pass on a hardware, hardware-key or user-visible claim.
- **Linux T1 coverage.** Linux runs every Rust crate with no platform imports, including the cryptography crates of ADR 0045, with no separate test-only crypto dependency. The Swift app and any crate that imports an Apple-only framework run in T1 on macOS only.

### 13.2 Tests blocked on, or shaped by, open items

| Item | Effect on tests |
|---|---|
| PD-29 (formerly OQ-29; approval and screen lock) | Decided 2026-12-07. AC-09 (a) to (d) and the matching part of AC-41 are tested as written in section 4.1; the PD10 suite adds the locked-screen run |
| A-14 (level change versus earlier approval, AC-39) | Settled by design (2026-12-07): any policy change ends existing grants. The T1 case is enabled and is part of AC-39 |
| PD-32 (formerly OQ-33) and ADR 0039 (quiet setup, hand-step order) | Decided 2026-12-07. MS-01 and AC-27 follow PD-14 as amended; T2 simulated setup uses the amended order. The browser extension hand step is out of the first release (PD-48) |
| PD-31 (formerly OQ-32), E-2, E-7 (device code, break-glass, two printed items) | Decided 2026-12-07. Amended by PD-45 (2026-12-08): no device code or break-glass in the first release; MS-02, MS-04, MS-05, SC-08 and AC-29 cover the recovery key only |
| PD-33 (formerly OQ-34; owner-set value and Touch ID on edits) | Decided 2026-12-07. AS-08 and AC-14 cover the owner actions in ADR 0037; the `owner_set_value` Touch ID rule is tested as designed |
| PD-34 (formerly OQ-35), E-4, E-8 (browsers, Ego Lite, passkey wording, Chrome Web Store) | Decided 2026-12-07; superseded for the first release by PD-48 (ADR 0046). MS-08, REG-BROWSER and REG-PASSKEY are deferred and return with the extension, with the Ego Lite check after the compatibility spike F4/S5 |
| PD-35 (formerly OQ-37; public limits wording) | Decided 2026-12-07. MS-07 and RG-14 use the SEC 11 lists; wording tests change if the lists change. The Remote Login default-off setting (PD-35 (d), ADR 0030) is tested as default off. The root session watcher cases apply only if SA/S-1 fails (PD-35 (e)) |
| PD-36 (formerly OQ-38; counted log entries and success aggregation) | Decided 2026-12-07. AC-25's counted-entry reading, the log-volume PB-11 numbers and FI-04 growth cases test the decided reading; the numbers stay provisional until F5/SP-3 (PD-38) |
| PD-37 (formerly OQ-39; hourly delta reading of PD-18) | Decided 2026-12-07; the hourly delta and the F5/SP-5 upload check are superseded by PD-53 (ADR 0015 amendment). FI-13 and PB-11 test one snapshot after changes plus the last 30 daily copies; the claim text is held by RG-14 |
| PD-38 (formerly OQ-40; agent write limits) | Decided 2026-12-07. The three limits are tested at their starting values, which stay provisional until F5/SP-3 |
| PD-40 (formerly OQ-42; no Touch ID hardware) | Decided 2026-12-07. AC-43 as amended in section 4.1 |
| PD-41 (formerly OQ-43; uninstall and diagnostics) | Decided 2026-12-07. AC-60 and AC-61 added in section 4.5; tests RG-16, MS-16, SA/S-8 carry those tags |
| OQ-36 (open-source builds, distribution) | Contributor and fork builds run T1 fully and T2 with ad hoc signing; the production keychain path is not tested for forks (E-6) |
| RG-01 coverage numbers | Adopted by PD-54 (2026-12-09): 95 percent on decision logic, 85 percent elsewhere |
| RG-08 external security review | Ratified 2026-12-07; removed 2026-12-08 (PD-46, ADR 0042, PD-43 reversed). RG-08 is now the README disclaimer check; no reviewer is booked and there is no owner action |
| OQ-56 (release gates the one-Mac setup cannot meet) | Open. RG-03 (MS-01 clean-Mac part, MS-04 step 3, MS-06 other macOS versions, MS-12 step 1, MS-13 step 2; MS-11 step 3 and MS-19 run their written stand-ins with the hardware claim unproven), RG-11 (other macOS versions), RG-17 (clean Mac) and RG-18 (one hardware class) stay as written; no gate is waived, and how a release candidate treats these rows is the open decision |
| OQ-57 (fuzz gate host and schedule) | Open. RG-04 keeps 24 hours per target group for both runs (6.1); the machine and wall-clock schedule are set by the decision |

### 13.3 New QA spikes introduced here

None has been run. They join Phase 0 with the other verification spikes (IMPLEMENTATION_PLAN section 2).

| ID | Spike | Pass criteria |
|---|---|---|
| QA/S-1 | T2 virtual machine capability | A disposable macOS guest on Apple silicon can: create accounts and role accounts, install a package, load launch daemons, reboot and come back, show the login window and log out and in an owner, preload privacy permissions needed by tests, run under a clean-image restore per job, run two guests at once if the host allows, and expose or hide hardware features as ADR 0036 assumes. If hosted runners cannot do these, the local virtual machine of section 2 stands (the owner's Mac, PD-46) |
| QA/S-2 | Fuzz toolchain | `cargo-fuzz` with sanitizers works on macOS and, for portable crates, on Linux; works against the sandboxed helper over its real pipe; supports a 24-hour run per target group with a stored corpus, in process and over the real pipe (RG-04; host and schedule: PRD OQ-57); produces reproducible crashers; and stays out of release artifacts |
| QA/S-3 | Power-cut and benchmark rig | A forced stop of the macOS guest (a switchable power outlet on a spare Mac is deferred, PD-46) at an observed file event within an acceptable delay; the benchmark client can drive the real faces and isolate Kexat overhead from upstream time within 1 ms |
| QA/S-4 | UI automation on the VM | The popup and the owner window can be driven and snapshotted in T2 under the test identity without weakening any production check; Accessibility and screen-recording permissions can be preloaded in a clean image |
| QA/S-5 | Canary scanner | The raw disk-image scanner finds a planted canary in freed blocks, swap and the unified log archive in every encoding, so a zero result means something |
| QA/S-6 | PD-10 timing margin and sample budget | Sets the starting equivalence margin for the 6.7 timing test from the measured noise of the reference Mac and the benchmark client (QA/S-3), records the vault-wide rate at which one agent can send each request kind that 6.7 compares under the write limits, token buckets and refusal rate limit, and shows that the test at that sample count detects a planted difference equal to the margin |
