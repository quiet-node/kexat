# Implementation Plan, release one

**Status:** blueprint, design phase only, 2026-12-07; updated 2026-12-09 for ADR 0044 to ADR 0046 and PD-48 to PD-58. Nothing here has been built or run. **Owner:** maintainers. **Reader:** the Build agent and the maintainers who supervise it.

**What this document is.** The execution plan for release one of Kexat. It turns the decided architecture into verification spikes, a repository layout, work packages, milestones, a security checklist and a release pipeline, so the Build agent can execute without re-deciding architecture. It decides nothing that the sources below already decide. Where the sources leave a choice open, this plan names a **decision point** (section 7.3), gives a recommended default, and tells the Build agent to stop there until maintainers rule. Section 2 is the single list of spikes: every spike ID, its pass criteria, its fallback and its gate status live there.

**Sources, in priority order.** (1) [../adr/](../adr/) (cited `ADR nnnn`); an ADR's own Status section wins over any index or summary. (2) [../product/PRD.md](../product/PRD.md), including the decisions table (PD-nn) and the open-question register in section 21. (3) [SYSTEM_ARCHITECTURE.md](SYSTEM_ARCHITECTURE.md) (cited `SA`), [../security/SECURITY_ARCHITECTURE.md](../security/SECURITY_ARCHITECTURE.md) (cited `SEC`), [../security/THREAT_MODEL.md](../security/THREAT_MODEL.md) version 2 (cited `TM`), [../research/TECHNICAL_RESEARCH.md](../research/TECHNICAL_RESEARCH.md) (cited `TR`). Open design concerns, with their IDs (for example FND-01, IND-06, OPE-05, REL-06, SEC-08), are tracked in [RISK_REGISTER.md](RISK_REGISTER.md). If this plan and a higher source disagree, the higher source wins and this plan is corrected.

**Companion documents (owned by other tasks, cited by path only).** `docs/architecture/TESTING_STRATEGY.md` owns the per-criterion test split (OPE-04 testability table), the platform canary suite (OPE-10) and the QA spike criteria (section 13.3). `docs/architecture/RISK_REGISTER.md` owns risk and concern tracking. Root `AGENTS.md` owns contributor rules for agents. This plan owns the spike list (section 2), the reproducible-build mapping (OPE-05) and the release runbook outline (OPE-09).

## Conventions

- Spike IDs are always qualified, exactly as first written: `F1/SP-n` (key custody, unlock and approval), `F2/S-n` (language and runtime), `F3/Sn` (process topology, install and update), `F4/Sn` (agent surface and protocols), `F5/SP-n` (storage, log and backup), `TM/SP-nn` (threat model section 16), `TR/SP-nn` (research catalogue section 6), `SA/S-n` (architecture Appendix C), `QA/S-n` (TESTING_STRATEGY section 13.3). `TR/SP-01` to `TR/SP-25` are the same tests as `TM/SP-01` to `TM/SP-25`. `TR/SP-26` to `TR/SP-29` are different tests from `TM/SP-26` to `TM/SP-29` (TR section 1, TM section 16). The F1 to F5 IDs are defined only in this section from now on. IDs are never renumbered or reused; the one new ID is `F1/SP-16` (ADR 0044), which replaces `F1/SP-15`.
- A spike **row** in section 2 is named after its carrying spike. Every other ID that names the same test is listed in the row's "Aliases" cell. The alias index in section 2.6 resolves every spike ID to the row or rows that carry it; where a test is split, each row names the part it carries.
- Each row has a **Type**: **Gate** (must pass before the work it gates starts), **Decides** (chooses between documented branches), **Informs** (recorded, no claim made from it), **Replaced**, **Retired**, or **Out of the first release** (kept for the roadmap, not run). No spike has run; every row's status is "not run" until its report exists in `docs/spikes/`.
- `<id>` (the reverse-DNS prefix, chosen at M0 once a domain is registered, PD-56) and `<TEAMID>` (void in the first release, PD-47) are as in SA conventions. A bare `SEC-nn` is a PRD requirement; a security concern from RISK_REGISTER is written "concern SEC-nn". `SEC 4.4` means section 4.4 of SECURITY_ARCHITECTURE.
- Names (PD-56): the core daemon is `kexatd` under the role account `_kexat`; the parser helper is `kexat-parse` under `_kexat-parse`; the command-line tool and MCP shim is `kexat`; the owner app is `Kexat.app`; the uninstall tool is `kexat-uninstall`.
- Work packages are `WP-1` to `WP-12` (section 4); WP-5 and WP-6 are out of the first release (PD-48). Milestones are `M0` to `M9` (section 7); M6 is out of the first release (PD-48). Decision points are `DP-1` to `DP-13` (section 7.3); all were ruled on 2026-12-07, and later PD rows and ADR amendments changed some of them as section 7.3 records (DP-1 is reopened for the Rust core).
- "Stop and escalate" means the Build agent stops the affected work package, records the result, and raises it to maintainers through the ADR flow (AGENTS.md section 5) or, for a decision that belongs to the owner of a PD, through PRD section 21. It never picks a fallback that the sources do not name.

---

## 1. Scope of release one

### 1.1 In scope

From PRD section 18 (MVP scope) as implemented by SA, with the architecture of ADR 0044: a Rust core (daemon, command-line tool and MCP server, ssh-agent, parser helper, all logic) and a small Swift macOS app (popup UI, Touch ID, Secure Enclave keys) that talk over a local Unix socket with peer checks; no FFI between them and no XPC (PD-50). Everything below ships in one unsigned, not notarized `.pkg` holding ad hoc signed binaries (ADR 0043) with published SHA-256 checksums (ADR 0002, ADR 0043).

| Area | Release one delivers | Architecture |
|---|---|---|
| Platform | One Apple silicon Mac with Touch ID, macOS 15 or later, one owner (ADR 0031) | SA 1.1, 11 |
| Processes | Core daemon `kexatd` under `_kexat`; parser helper `kexat-parse` under `_kexat-parse`; owner app `Kexat.app` started by a global LaunchAgent; `kexat` binary (MCP shim and CLI); `kexat-uninstall`. The pinned age reference binary is used only as a cross-check in tests (ADR 0045) | SA 3.1 to 3.11; ADR 0044 |
| Guard levels and approval | Free, Ask, Never; default Ask; popup approved only by a fresh Touch ID signature from a Secure Enclave key over a core-minted statement; popups only for Ask, once per session per secret (PD-52); one popup at a time; 5-minute wait; cut-off after 3 popups without a yes | SA 4.4, 6.5, 6.12, 7.2, 7.3; SEC 4, 5.4 |
| Lock | Locked at every start until Touch ID; Kexat locks on restart, logout, crash and update only, with no idle auto-lock (PD-52); no break-glass and no device code (PD-45); after a Touch ID outage, fingerprint change or missing keys Kexat stays locked until Touch ID works or the owner restores from backup | SA 6.3, 6.16, 6.18, 7.1 |
| API keys | `http_request` blind egress with exactly one injected header at the exact recorded host (claim gated on F2/S-6) | SA 4.9, 6.4 |
| SSH | Core-served ssh-agent with bind-required signing; RSA owner-only | SA 3.8, 4.7, 6.8 |
| Website logins | Out of the first release (PD-48, ADR 0046): no browser extension, no website fill, no signup password fill. Imported logins are stored, backed up and usable by the owner in the Kexat window | ADR 0046 |
| Passkeys | Out of the first release (PD-45 c, PD-48): imported passkey items are stored, backed up, owner-only and unused | SA 4.8.3, 6.10; ADR 0046 |
| Agent changes | Add, change value, generated passwords as versions; agent-typed values need Touch ID; never delete | SA 6.6, 6.7 |
| Hand-over | `kexat run --env` or `--stdin` when the owner switched it on; `reveal` as labelled last resort | SA 6.11 |
| Owner window | List, log, settings, owner actions (SEC 4.4, SA 6.20), view and copy with Touch ID each time, clipboard cleared after 90 seconds | SA 3.3, 6.20 |
| Setup and import | Agent-run setup with five owner hand steps (plus one if automatic login is on), quiet phase, Bitwarden password-protected export import, guided sorting. Kexat is the agent vault only; the owner keeps their existing password manager (for example Bitwarden) for daily use (PD-49) | SA 6.2; SEC 4.10 |
| Backup and recovery | age v1 hybrid recipient from the recovery key, which is mandatory; backups are automatic (the owner cannot copy a chip-locked vault by hand); app as courier to a cloud folder with a plain "make sure this folder syncs" warning; a second copy on an external drive is advised, not required; one snapshot after changes plus the last 30 daily copies, and closed log segments, with no separate hourly log-delta files; setup restore test; restore on a new Mac; recovery key re-issue (PD-53, ADR 0015 amendment) | SA 5.4, 6.13 to 6.16 |
| Log | Hash-chained audit log, fixed-length refusals, aggregation, group commit, segments | SA 5.5 |
| Install, update, uninstall | Signed `.pkg`; update notices from a core-fetched, Ed25519-signed manifest (ADR 0041); floors and protocol ranges; forward-only migration; uninstall tool | SA 3.11, 5.7, 6.1, 6.17, 6.19 |
| Diagnostics | Opt-in local export, sent by hand; no telemetry | SA 10 (PD-41, formerly OQ-43; FR-50, FR-51) |

### 1.2 Not in release one

- The browser extension, its native messaging host, website fill, signup password fill and passkeys (PD-48, ADR 0046, which supersedes ADR 0023, ADR 0026 and ADR 0040 for the first release; their designs are kept for the roadmap). FR-02 is dropped until autofill returns (PD-49).
- The HTTP gateway (SA 3.9, 4.10, ADR 0021): contract only. No code ships. No loopback TCP listener exists on any day.
- Everything in PRD sections 19 (NG-01 to NG-24) and 20 (FUT-01 to FUT-09), including phone, cloud agents, teams, other browsers, other importers, owner fill of their own logins, git commit signing.
- Hardware-bound SSH keys (SA 12).

### 1.3 Release one is unproven until a spike passes

Per PRD 18 column three and SEC 11: Touch ID against screen-controlling agents (F1/SP-12, informs only), "blind" API key use (F2/S-6 or SA/S-3 with F4/S2 published), the SSH claim (F4/S4 published), telling apart two sessions in one terminal (PD-03, F4/S3). No public text uses these claims until SEC 11.1 conditions pass and results are published (NFR-10, AC-57).

---

## 2. Phase 0 verification spikes

### 2.1 Rules for Phase 0

- **Throwaway code.** Spike code is a prototype. It lives under `spikes/` (section 3), never in `crates/` or `app/`, and is deleted or archived after the spike report is written. No production crate or module may depend on it.
- **Identity.** Spikes run under a spike identity: a spike-only reverse-DNS prefix, spike role-account names, a spike install root, spike socket paths and a spike-only keychain identifier that no production build ever uses. No Developer ID exists in the first release (PD-47, ADR 0043): every spike is ad hoc signed under that spike identity, and the rows that tested Developer ID behaviour (F1/SP-1, F1/SP-5, F3/S1, SA/S-9, TR/SP-36) run as changed in their own rows. Apple Development certificates are used only on Macs that hold no production vault (SEC 8), because a development build could otherwise use the production keys as a signing or decryption oracle.
- **Record per run.** macOS version and build, hardware model, keyboard (built-in Touch ID or Magic Keyboard with Touch ID), toolchain versions (Rust, Xcode and Swift, Go where used), exact commands, raw results. One report per row in `docs/spikes/<row-id>.md`. Each passing gate becomes a permanent T2 or T3 regression case with an owner (OPE-04 item 4, OPE-10; owned by TESTING_STRATEGY).
- **Matrix.** macOS 15, 26 and 27 for every row that touches launchd, local sockets, keychain, Secure Enclave, sandbox, TCC or the Installer (SA 11).
- **Outcome.** Each row ends as **pass**, **fail with the named fallback taken** (the ADR named in the row gets a dated amendment, accepted by maintainers through the ADR flow, before the dependent work package starts), or **fail, stop and escalate**. Pass criteria are used exactly as written here; they are never widened or softened to get a pass.
- **Two kinds of gate.** A **P0 gate** is answered by a prototype before the dependent work package starts. A **production gate** can only be passed by the shipped code (for example 24-hour fuzzing, PD-10 timing, durability under load). Rows marked "P0 then production" have a prototype pass criterion in Phase 0 and are restated as milestone exit criteria in section 7 so no gate is lost.
- **Rust re-scope (ADR 0044).** Rows first written for a Swift core over XPC are re-scoped below for the Rust core and the Swift app over a local socket. Each re-scoped row keeps its ID and keeps or tightens its original pass criteria; only the mechanism under test changes.

### 2.2 Phase 0 entry criteria

1. **Authorization to run spikes.** Met by PD-42 (formerly OQ-44) as amended by PD-46 (2026-12-08, ADR 0042): there is no dedicated test Mac. Spikes run on the owner's own Mac, in a separate macOS user account used only for testing, with the spike identity and ad hoc signing, after a full Time Machine backup. Spikes that need no Touch ID or Secure Enclave run in the local macOS virtual machine. Generated throwaway secrets come first, then a few low-value real secrets, then important ones; once a real vault exists on that Mac, spikes run only in the test account. Experiments outside an approved spike are not allowed (AGENTS.md section 4); Phase 0 allows only the rows below. The foundational design was approved on 2026-12-07 (PD-44), which satisfies CON-07; product code still follows the M1 entry gates below. No spike has run.
2. **Accounts and credentials.** No Apple account of any kind is needed (PD-47, ADR 0043): no Apple Developer Program membership, Developer ID certificate, provisioning profile or notarization credential. Spikes and release builds are ad hoc signed.
3. **Release account.** Settled by the ADR 0027 amendment of 2026-12-09: the update-manifest key lives in a separate macOS user account on the project's one Mac, used only to sign and publish, where no agent program is ever installed or run and no spike or test build runs, with FileVault on (SEC 8). It is not separate hardware: the owner account on that Mac runs agents and the test account runs root-level spikes, and a compromise of the owner account that reaches root reaches the key (TM T-072, T-112, T-116). Revisit if a second machine or a hardware key becomes available.
4. **Test hardware (PD-46, PD-54).** The owner's one Apple silicon Mac with Touch ID, used through a separate test account (T3 tier, SA 3.13), on the macOS version it runs; the other macOS versions of the matrix run only in the local virtual machine, where they are T2 only because Touch ID in a virtual machine is UNVERIFIED and not relied on. A Magic Keyboard with Touch ID (F1/SP-10, F1/SP-13) is used only if one is already owned; the cases that need it are otherwise deferred. An external drive for copy 2 only if one is already owned; otherwise copy 2 is a second folder or a virtual disk in the virtual machine. **Needs a second Mac, deferred to the roadmap or to a later tester:** Migration Assistant to a second Mac (F3/S2, the Migration Assistant case of F1/SP-9, MS-12), the real two-Mac restore drill (F5/SP-7, M7 exit), and a real power cut (SA/S-7, F1/SP-6, QA/S-3). Their covered parts run in the virtual machine (restore on a clean guest with software keys, hard stop of the guest). PD-54 states these as known gaps: no real power-cut test and no cross-hardware restore test.
5. **Test software and accounts.** Claude Code, Codex, LM Studio and OpenCode (in the test account only, never in the release account); a Bitwarden test account with the desktop app; an iCloud account and a Dropbox account for test folders; a stock OpenSSH `sshd` test server; a local TLS test server with a test CA (T2 only, never in system trust on a production Mac).
6. **Spike tooling.** A pinned Rust toolchain (`rust-toolchain.toml`), the pinned Xcode and Swift toolchain for the app, Go for the age reference binary used as a test cross-check, cargo-fuzz, a script that builds `spikes/` targets under the spike identity, and an archive for results. Production CI is built in M1, not here (section 7).

### 2.3 Wave 1: architecture killers

Run first, in this order of priority. Rows that need Touch ID or the Secure Enclave run one after another on the owner's Mac in the test account; rows that need neither can run in parallel in the virtual machine and in CI. No work package that a Wave 1 row gates may start until that row resolves.

**Group A. Secure Enclave key isolation and socket peer admission**

| Row | Type | Aliases | Goal | Method | Pass criteria | Gates | Fallback if it fails |
|---|---|---|---|---|---|---|---|
| F1/SP-1 | Gate | TM/SP-03 (key use part), TR/SP-03, TR/SP-30 (profile, update and re-signing part) | Only the genuine app can use the approval and unlock keys | From unsigned, ad hoc, other-team Developer ID, the `kexat` CLI (no access-group entitlement) and a same-team Apple Development build, all as the owner, try to find, sign with, decrypt with, and load copied blobs of the keys; also under `DYLD_INSERT_LIBRARIES` | 0 items, 0 signatures, 0 decryptions in 20 attempts each; the "Developer ID app with profile succeeds" criterion is replaced by F1/SP-14 until a paid account exists (ADR 0043); keys survive a signed app update | ADR 0008, ADR 0009, WP-3 DeviceKeys, WP-10, every approval claim in SEC 11.1 | None pre-approved. Failure means PD-23 cannot be met: stop and escalate |
| F1/SP-2 | Gate | TM/SP-04, TR/SP-04, TR/SP-30 (reuse 0 part) | Biometry only: no password, no Apple Watch, `biometryCurrentSet` invalidation | `privateKeyUsage` plus `biometryCurrentSet`, fresh `LAContext`, reuse 0, empty fallback title; cancel, fallback button, typed password, Watch, 5 failures, remove every finger | No password field, no Watch approval, no success without a match in 10 attempts each; after 5 failed matches the operation fails; two operations give two prompts; removing every finger invalidates the keys and Kexat shows "Touch ID keys missing" with no data loss | ADR 0009, WP-3, AC-04, AC-43 | If `biometryCurrentSet` cannot meet it, PD-05 cannot be met: stop and escalate |
| F1/SP-3 | Gate | TR/SP-30 (unwrap part) | Slot D outer layer opens only in the Secure Enclave with a touch | The Rust core under the spike role account wraps with the unlock public key only; the Swift app decrypts with `eciesEncryptionCofactorX963SHA256AESGCM`. The P-256 wrap in the core needs a crate outside the ADR 0045 set as listed (p256 is verify only); the crate is named by an ADR 0045 amendment before this row runs | Touch ID prompt every time; cancel yields no plaintext; a deleted key gives a distinct error | ADR 0008, ADR 0045, WP-10 slot D, WP-3 unlock | HPKE `P256_SHA256_AES_GCM_256` base mode, info `vault/slot-D/v1` plus vault id, passing the same tests and matching an independent RFC 9180 implementation's vectors (SEC 5.1); the P-256 and AES-GCM features this needs are also outside the ADR 0045 set as listed. ADR 0008 amendment |
| F1/SP-7 | Gate | TM/SP-19 (app part), TR/SP-19 (app part) | Same-user attach and injection against the app fail | As the owner: `lldb` attach, `task_for_pid`, DYLD injection against a release-signed app; root result recorded as information | All fail as the owner | WP-3 hardening, SEC TB-03, SEC 11.1 approval and delete claims | None pre-approved: stop and escalate |
| SA/S-9 | Void | none | **Void for the first release (PD-47; ADR 0009 amendment; RISK_REGISTER OPE-03, R-39): it needs Team ID keychain access groups, which do not exist without a paid Apple account, so it cannot run as written. Its key-survival and old-build parts are carried by F1/SP-14 ("the keys survive an app update"; retained older build), and the skip-release case by F3/S7. ID kept, never reused; the row below is kept for history and returns only if a Team ID does (ADR 0043 revisit).** Original goal: the app can carry keychain entitlements for every access group in the 12-month window and rotate along the chain | App with entitlements for k1 to k3 finds keys in k1, rotates to k3 with one Touch ID, deletes k1 keys only after `keys_durable`; profile listing every group in the window | As SA Appendix C; an app whose window excludes the owner's group routes to a restore from backup with a clear message | ADR 0009 amendment (OPE-03), SA 6.3 step 9, WP-3, WP-9 | None pre-approved: stop and escalate. Maintainers decide between a shorter window and a restore from backup on every access-group bump |
| F1/SP-14 | Gate | none (ADR 0043, PD-47) | Key confinement without a Team ID: only the genuine ad hoc signed Kexat app can use the approval and unlock keys | The ad hoc Kexat app creates the Touch ID bound Secure Enclave keys; then a second ad hoc app, a second ad hoc app that reuses the genuine app's bundle identifier, an unsigned binary and the `kexat` CLI, all as the owner, try to find, load, sign with and decrypt with them, including from copied key blobs and under `DYLD_INSERT_LIBRARIES`; then the genuine app is updated to a new ad hoc build and uses the keys; then a retained older genuine build (the previous genuine app, left on disk after the update, as an agent could keep a copy) tries to use the keys | 0 uses in 20 attempts each; the genuine app succeeds; the keys survive an app update; the recorded result names what lets the updated build keep the keys while each other program gets 0 uses (ADR 0009 amendment, ADR 0043 amendment of 2026-12-11); the outcome of the retained older genuine build is recorded, and if it can still use the keys, how an old build's keys are retired is settled before dependent work starts (ADR 0009 amendment, SEC 8, T-106) | ADR 0008, ADR 0009, WP-3 DeviceKeys, WP-10, PD-23, SEC-20, every approval claim in SEC 11.1 | None pre-approved. Stop the dependent work and put a plain choice to maintainers through PRD section 21: pay for the Apple account, or ship with this guard weaker and state it in SEC 11.2 (ADR 0043). No silent fallback |
| F1/SP-15 | Replaced | none (ADR 0043, PD-47) | Replaced by F1/SP-16 (ADR 0044). It tested peer admission over XPC without a Team ID; XPC is removed by ADR 0044. Its criteria are carried into F1/SP-16 | Not run | n/a | n/a | n/a. The ID is never reused |
| F1/SP-16 | Gate | none (ADR 0044; replaces F1/SP-15) | Socket peer admission (audit token): the core admits only the genuine Kexat app, and the helper where it connects, over the local Unix socket | At accept, the core reads the peer audit token (for example `LOCAL_PEERTOKEN`) and checks the code signature of the process it names against the pinned code identity without a Team ID (for example the code directory hash recorded at install from the single package, ADR 0002). Present: another process of the same user, a re-signed copy, a modified copy, a copy with `DYLD_INSERT_LIBRARIES` library injection, and PID reuse (the connecting process exits and a new process takes its PID before the check). Recorded, with no pass or fail of its own (RISK_REGISTER R-69): an unmodified copy of the genuine app bundle at an owner-writable path, started by another owner process with its own environment and arguments, connecting while the genuine app is not connected; whether the check re-validates the copy's sealed resources is recorded. Descriptor cases, in both directions (ADR 0044 amendment of 2026-12-11): a descriptor that a genuine peer passes to another process (`SCM_RIGHTS`); a descriptor that a child process inherits from a genuine peer; and a borrowed connection, where another process of the same user opens the connection and a genuine binary then uses it (the genuine binary started with the connection as an inherited descriptor, and the connecting process replacing itself with the genuine binary by `exec`), because research R1 F-14 found that the token names the last process that used the socket. On the owner socket, also a message written by a non-genuine process on a connection that was admitted for a genuine peer. Then update the package and present the genuine peers, including a retained N-1 peer: a build-N `kexat` shim still running after N+1 is installed, whose file on disk the package has replaced, a copied build-N-2 binary, and an N-1 app on the owner socket (ADR 0007 amendment of 2026-12-11, Proposed). Audit session id laundering (ADR 0030 amendment of 2026-12-11): a process of the owner started in a Remote Login (SSH) session gets a process in the console audit session to open or use a connection for it (a LaunchServices launch, a user LaunchAgent, a handed descriptor); record the audit session id the core reads in each case. Pre-admission bound (SA 4.1): fill the cap of connections waiting for admission and hold one check past its deadline; flood each socket with 16 connectors whose code signature is slow to evaluate or that send no hello, then start the genuine app; record whether the audit token gives the peer's code directory hash without parsing its signature and where the code-signature evaluation runs; measure the cost of one admission check | 0 admissions of a non-genuine peer in 20 attempts each; another process of the same user, a re-signed copy, a modified copy and PID reuse are refused; library injection refused; a passed descriptor, an inherited descriptor and a borrowed connection are refused, with at least 1,000 attempts for each of these timing-dependent cases; 0 owner-socket messages accepted from a non-genuine writer; genuine peers admitted after an update; a retained N-1 peer whose hash is in the pinned set is admitted, and a build whose hash has been removed from the set, a copied build-N-2 binary and an N-1 app on the owner socket are refused; while the cap is full or a check is past its deadline, the extra connections are closed and a genuine peer arriving after them is still admitted; under the flood of 16 slow or silent connectors the genuine app is admitted within the deadline; the audit session id read in each laundering case is recorded (an outcome to record, which ADR 0030 rests on); results recorded for each macOS version tested | ADR 0044, ADR 0001 (`SpawnConstraint`), ADR 0007, ADR 0041, WP-1, WP-3, WP-4, the app-core channel; the F3/S4 matrix is restated on the socket admission rule it proves | None pre-approved: stop the dependent work and escalate through the ADR flow (ADR 0044, ADR 0043). No silent fallback |

**Group B. Full Disk Access against the role account, and install shape**

| Row | Type | Aliases | Goal | Method | Pass criteria | Gates | Fallback if it fails |
|---|---|---|---|---|---|---|---|
| F3/S3 | Gate | TM/SP-01, TR/SP-01, F1/SP-11 | A non-root owner process cannot list, read, rename or delete `data/` | Role-account 0700 directory and 0600 files; from a terminal with Full Disk Access, and separately with System and App Protection Override (macOS 27.3) | Nothing under `data/` can be listed, read, renamed or deleted | SEC 11.1 isolation claim, PD-26 statement, AC-56, WP-9 layout | No architecture fallback: the ADR 0008 custody design holds either way (F1/SP-11). Narrow the SEC 11.1 and PD-26 wording, and stop and escalate before WP-9 continues |
| F3/S1 | Gate | TM/SP-02, TR/SP-02 | One administrator prompt creates both role accounts and loads both daemons | Browser-downloaded, unsigned, not notarized spike `.pkg` holding ad hoc signed binaries (ADR 0043: a `.pkg` has no true ad hoc signature, UNVERIFIED), opened once through Open Anyway (PD-47) | Exactly one admin authentication and zero System Settings toggles other than that one Open Anyway; `_kexat` and `_kexat-parse` in UID 450 to 499, hidden from the login window; daemons run as their accounts after reboot and the app runs in the owner session; plist loaded without quarantine refusal; reinstall over itself clean; every notification and Login Items entry recorded | ADR 0001, ADR 0002, WP-9, AC-27 wording (PD-32, formerly OQ-33) | None pre-approved: record the prompt count, stop and escalate (PD-32 (a) assumes one administrator approval at install and one at every update) |
| F3/S5 | Gate | TM/SP-20, TR/SP-20, TR/SP-26 | The root-owned install tree, plists and `SpawnConstraint` resist the admin owner without sudo | Rename or replace bundle and binaries; modify `bin/` and `/Library/LaunchDaemons`; root places a re-signed foreign binary at the core's path; without a Team ID, root places an ad hoc signed foreign binary that states the genuine signing identifier at the core's path while the `SpawnConstraint` pins that identifier and the code directory hash recorded at install (the launchd part of the former F1/SP-15, ADR 0001 amendment of 2026-12-09) | Only refusals by the core and failing Secure Enclave key access; nothing under `bin/` or `/Library/LaunchDaemons` modifiable; `SpawnConstraint` blocks the foreign binary, including the ad hoc signed one with the genuine identifier | ADR 0001, ADR 0002, WP-9 | None pre-approved: stop and escalate |
| SA/S-5 | Gate | TM/SP-20 (app location part) | The app works from inside the root-owned install root, not `/Applications` | LaunchAgent starts the app; Secure Enclave keys work under the confinement of F1/SP-14; iCloud Drive and Dropbox writable through the app (TCC prompts recorded); notifications, menu bar item, an update notice pushed by the core | All as SA Appendix C | SA-D6, ADR 0002, WP-3, WP-9 | FND-11: keep the bundle in `/Applications` and have the LaunchAgent run a root-owned launcher in `bin/` that checks the bundle's code signature before `exec`, with the rename case added to F3/S5; reopens SA-D6 through an ADR |

**Group C. Authorization header injection**

| Row | Type | Aliases | Goal | Method | Pass criteria | Gates | Fallback if it fails |
|---|---|---|---|---|---|---|---|
| F2/S-6 | Gate | TM/SP-09 (`http_request` part), TR/SP-09 (`http_request` part), TR/SP-37 (`Authorization` part) | The Rust core's HTTP and TLS client in the role-account daemon sends the injected header byte for byte and nothing else. Re-scoped for the Rust core (ADR 0044): it first tested URLSession | Run each candidate listed in the ADR 0020 amendment (Proposed): rustls with a RustCrypto provider, and Apple's TLS through a small FFI layer in the one reviewed FFI crate. System trust, under the spike role account with no user session; `Authorization: Bearer` and `Basic` over HTTP/1.1 and HTTP/2, repeated requests, after a 401, redirects refused; hostile-response corpus; non-identity `Content-Encoding`; HTTP/3 disable | Header exact on macOS 15, 26, 27; request to a recorded host succeeds with system roots only and no added certificate (PD-25); no cookies, cache or credential storage written; cross-origin redirects refused; a private-address check after DNS resolution is found or its absence is accepted in writing; non-identity encodings refused (SA 4.9.2, SEC 7) | ADR 0020, the HTTP and TLS client choice made at M0, WP-1 egress engine, SEC 11.1 API key claim, AC-15, AC-17, AC-57 | The first candidate that passes is chosen by the ADR 0020 amendment. If none passes: the SA-D3 fallback engine shape (SA 4.9.3), then SA/S-3 must pass. ADR 0020 amendment |
| SA/S-3 | Gate (runs only if F2/S-6 fails) | none | Fallback engine works | TLS with dial-time pinning over the TLS layer named in the ADR 0020 amendment; serialised HTTP/1.1 in the core; `http_resp` helper decoding | Dial-time pinning with hostname validation; chunked and length-delimited decode; smuggling corpus refused; p95 overhead under 90 ms | ADR 0020, WP-1, WP-2 | None pre-approved: stop and escalate |
| SA/S-10 | Gate | none (ADR 0050, Proposed) | The courier holds one job's value and reaches only the network: no vault, no core socket other than its job channel, no file beyond its own; and its per-request latency is known | Spike identity, a spike core and a spike courier under its own spike role account with one fresh courier process per request (PRD PD-69) in the launch shape ADR 0050 recommends (socket-activated) and, if launchd delays or refuses it, each named fallback in turn (a small resident starter that starts one fresh worker per job; the `Wait` true shape of SA 3.2), recording which was used. From inside the courier, with a planted test hook, try to: open files under the core's `data/` and any path outside its own; connect to the core's owner, agent and ssh-agent sockets; attach to or read the core's memory; accept a job from a process that is not the core; connect to a host other than the job's host (another public host, loopback, a private range, the metadata address). Give the courier a job for a recorded host whose DNS answer is loopback, a private range or the metadata address, and one whose answer changes from public to private between the check and the dial (rebinding). Record which system services the courier's sandbox must allow for name resolution and system trust evaluation. From a same-user process, squat the courier socket path and check the core sends it no byte. Seal the spike core while a job is in flight and check that no further job is handed out and that the in-flight job ends by its deadline at the latest; separately log out and kill the spike core while a job is in flight; after each, search the courier's memory and process list for the value. Run a test courier that ignores its closed job connection past the deadline and record what ends it, and when. Run bursts of short requests (at least 100 in 10 seconds) and record whether launchd delays or refuses per-connection courier starts. With concurrent requests above candidate caps, measure the courier start latency, the request latency against a direct request with a fresh TLS handshake, the queue wait in order of arrival, and when the busy reply is returned. Run a starvation case: one session keeps slow upstream requests at its cap while other sessions send, and record their waits and busy replies. Observe all outbound connections of the core's uid during setup, use and backup. Measure the added latency of a request through the courier against a direct request with a fresh TLS handshake. macOS 15, 26 and 27 | 0 vault file reads and 0 file opens outside the courier's own; 0 connections accepted by any core socket from the courier; 0 jobs accepted from a non-core peer and 0 bytes sent by the core to a squatted socket; a connection to a non-job host refused, with the layer that refused it recorded (courier code, sandbox or OS); a recorded host whose answer is private, or turns private between check and dial, gets 0 connections to an unchecked or private address; the core opens no outbound connection except the update-manifest fetch named in PRD OQ-67; after a Seal mid-job, no further job is handed out and the in-flight courier has ended by its deadline with the value not found; after a logout lock or a core kill mid-job, the courier process has ended and the value is not found (pending OQ-60 for the logout case). Decides only, as measurements: the courier start latency and the added request latency at the 50th and 95th percentile; whether launchd delays short-lived per-connection jobs, and so whether a named fallback is needed; the sandbox allowances for name resolution and system trust; the waits of other sessions in the starvation case; the starting value of the courier cap and the waiting limit after which a request gets the busy reply (PD-69); each for maintainers to accept or reject with the launch shape | ADR 0050, the courier launch shape, the courier cap and waiting limit (PD-69), WP-1 egress, F2/S-6 and SA/S-3 re-scoping, SEC 11.1 API key claim | None pre-approved: stop and write a new ADR (ADR 0050 revisit conditions) |

**Group D. Browser extension and the browser channel (out of the first release)**

ADR 0046 takes the extension, website fill and passkeys out of the first release. These rows are not run for release one; their criteria are kept for the roadmap. SA/S-11 is new and is not a roadmap row: it belongs to ADR 0052 (Proposed), which brings website login back into the first release, and runs before that work starts once ADR 0052 is accepted.

| Row | Type | Aliases | Goal | Method | Pass criteria | Gates | Fallback if it fails |
|---|---|---|---|---|---|---|---|
| F4/S5 | Out of the first release (ADR 0046) | TM/SP-10, TR/SP-10, TM/SP-11, TR/SP-11, TM/SP-24 (host launch part), TR/SP-24 (host launch part) | Roadmap: Ego Lite loads the MV3 extension and runs the native host; spoofed hosts and CDP reach are known | Load in Ego Lite profiles and agent task spaces; manifest location and order; managed policy; host started directly by a shell; which CDP commands reach the agent channel; agent-driven Chrome Web Store install; rogue-host Ask fill case (rogue hand-run host plus killed genuine host plus honest Ask fill must fail; MV3 service-worker restart keeps the pin) | Extension loads and host runs; spoofing behaves as predicted and nothing widens beyond the guard level; rogue-host case refused (SEC 12) | Roadmap only: ADR 0023, ADR 0040 designs | Roadmap: Chrome becomes the supported agent browser; if the rogue-host case fails, the broader SEC 11.1 wording stays (PD-34 (c)); if an agent cannot install from the Store, extension install becomes a hand step (PD-32 (d)) |
| F3/S10 | Out of the first release (ADR 0046) | TM/SP-10 (Chrome, Brave, Edge part), TM/SP-24 (host part), TR/SP-24 (host part) | Roadmap: the app-written user-level manifest starts the host in Chrome, Brave and Edge | Each browser; swapped manifest; hand-run host | Host starts from the app-written manifest; swapped manifest and hand-run host reach the core only for gated requests; parent reported | Roadmap only | Roadmap: stop and escalate for the failing browser; it is dropped from the supported list only through an ADR |
| SA/S-11 | Gate | none (ADR 0052, Proposed) | Measure and record what a controller of the agent browser can read after a Kexat website fill, instead of assuming it; and confirm that Kexat's own replies, logs and errors carry no value | Spike identity, test account, a spike extension and spike native messaging host, and a local test login page with a generated throwaway password and a test session cookie; Chrome (PRD PD-65) on macOS 15, 26 and 27. After one honest fill (with and without submit), try to obtain the password and the session from each channel and record per channel yes or no, how, and in how many of 20 attempts: (1) a page script in the main world reading the field value, listening to input events, or wrapping the form submit; (2) a second extension the agent installs; (3) the DevTools protocol attached by the agent (DOM and Runtime reads of the field, network interception of the submitted request body, cookie reads after login), including whether DevTools input events open any autofill gesture gate; (4) screen capture of the page and of a field switched to plain text; (5) keyboard and accessibility observation; (6) the browser profile files on disk after login; (7) a process of the owner's account that starts the genuine native messaging host by hand, or writes its own user-level manifest, and asks for a fill; (8) an extension other than Kexat's that claims Kexat's extension id; (9) for the decided distribution path (PRD PD-65, "Load unpacked" from the source tree), whether "Load unpacked" is available in the branded Chrome build under test, whether the extension stays loaded across browser restarts, what Chrome warns, whether an agent can load an extension of its own the same way, and which native messaging manifest Chrome uses when both the per-user and the system-wide one exist (PRD OQ-77). Scan every Kexat reply, log entry and error for the value. Connect to the host socket from a process that is not the genuine host binary, and send the core hostile host frames (over the size cap, malformed, a fill or signature with no matching agent request id) | Hard criterion: 0 occurrences of the value, in any form SA 4.9.4 lists, in Kexat's replies to the agent, its log entries and its errors. Everything else is an outcome to record, with no pass or fail of its own: for each browser, macOS version and channel, whether the password and the session were obtained, by what, and in how many attempts. Admission and input criteria: 0 connections admitted on the host socket from a process that is not the genuine host binary; every hostile host frame refused with a typed error, 0 core crashes, and 0 fills delivered without a matching single-use agent request id; the frames join the hostile-input corpus. Beyond these criteria, the spike fails only if a channel listed here is not measured or the record is not published | ADR 0052, the website login work, the SEC 11.1 website-login row and its stated limits, PRD OQ-74, OQ-77 and OQ-78 inputs | None pre-approved. If a value appears in a Kexat reply, log or error: stop, it is a defect. If a channel (7) or (8) delivers a value to a process that does not control the browser: record it, narrow the wording, and bring it to maintainers before the fill work starts (ADR 0052 revisit conditions) |

**Group E. The `.pkg` update path**

| Row | Type | Aliases | Goal | Method | Pass criteria | Gates | Fallback if it fails |
|---|---|---|---|---|---|---|---|
| F3/S6 | Retired | none | **Retired by ADR 0041** (Sparkle dropped; ID not reused). Its TM/SP-16 and TR/SP-16 aliases move to F3/S7 | Not run | n/a | n/a | n/a |
| F3/S7 | Gate | TM/SP-06 (old build part), TR/SP-06 (old build part), TM/SP-16, TR/SP-16 (re-scoped by ADR 0041) | Update, floors and `client_outdated` behave as designed; the signed-manifest notice path works | Install N+1 over N with the core running and a build-N shim running that holds an Ask grant, once with build N at or above the new peer floor and once below it; then install N; mixed installed set; skip-release case k1 to k3 (SA 6.3 step 9); `unregister` then `register`; reboot; replay an older `.pkg` and an older signed manifest; unsigned, altered, oversize and slow manifests (TESTING_STRATEGY IA-10) | Installing N+1 over N: the old core exits, the new core starts locked, the app (restarted as N+1 by postinstall) reconnects and unlock works, and the core floor becomes N+1 after unlock (SA 6.17 step 3); a still-running build-N shim at or above the peer floor (a retained N-1 peer) reconnects, registers a new session with no grant from before the update, and keeps working (ADR 0007, SA 3.5, SA 6.17 step 4); a still-running shim below the peer floor gets `client_outdated` (SA 4.12) and exits with the restart message; installing N afterwards: the core stays locked with the "install N+1 or later" refusal; a mixed installed set (only the app replaced) is refused with "reinstall"; replayed older packages and manifests, and unsigned, altered, oversize and slow manifests, are refused | ADR 0007, ADR 0041, WP-9, WP-1 admission | If `info[CFBundleVersion]` does not reject an old command-line tool: the core reads the signed Info.plist at accept time (SA 4.1). Otherwise stop and escalate |
| F3/S15 | Gate | none (ADR 0049, Proposed) | For updates, the Installer opens only the package copy that the installed core hashed against the signed manifest, and a same-user process cannot change that copy | Spike identity, unsigned spike `.pkg` (ADR 0043) and manifest: the app sends the bytes of a browser-downloaded package to the spike core over the owner socket; the core writes them into a directory owned by its role account and hashes its copy, and sets the quarantine attribute on it (ADR 0049); the app opens the Installer on that path. As the owner, a second process tries to replace, rename, truncate or relink the copy and each ancestor directory, before the open, at the administrator prompt and between Open Anyway and Install; record whether the Installer reads the file again after the prompt, and from which path; record what Gatekeeper and quarantine do with the copy (block and Open Anyway, or no block); oversize, short, broken and mismatching transfers | Every same-user change attempt fails (0 successes in 1,000 timed attempts per point); the Installer installs exactly the bytes the core hashed; no ancestor of the path is writable by the owner account; mismatching, oversize, short and broken transfers are refused with no copy kept and no Installer opened; a copy the core wrote is not opened past Gatekeeper with less owner action than the browser download (no silent skip of the Open Anyway step); results recorded with macOS versions | ADR 0049, SA 3.11, SA 6.17, SEC 9, TM T-107, T-119, WP-9, M7 | None pre-approved: the owner's hand check of the checksum stays the only check, the swap window stays open for updates (SEC 11.2), and maintainers are asked through PRD section 21; if only the Gatekeeper criterion fails, PRD OQ-66 |
| TR/SP-36 | Informs | none (no carrier in SEC 12) | Changed by PD-47: nothing is notarized in the first release. The unsigned `.pkg` (ADR 0043) and the ad hoc signed app are blocked at first launch and open through Open Anyway; `curl` downloads skip quarantine | Browser download, first launch, Open Anyway, `spctl`; `curl` download; checksum compared with the published one | Results recorded | AC-55 wording, install guide (no Homebrew cask, PD-24) | Claim only: wording changes, no architecture change |

**Group F. Parser helper sandbox**

| Row | Type | Aliases | Goal | Method | Pass criteria | Gates | Fallback if it fails |
|---|---|---|---|---|---|---|---|
| SA/S-2 | Gate | F2/S-3 (run together; SA/S-2 extends it: sandbox, rlimits, Argon2 run, spawn latency) | Helper launch shape, isolation and sandbox network denial for the Rust helper `kexat-parse` | `inetdCompatibility` with `Wait` false under the helper account; `Wait` true accept-and-spawn fallback; `getpeereid` both ways; sandbox entry through the one reviewed FFI crate plus zero rlimits; after sandbox entry try files, sockets, network, service lookups, signals, spawn; if the sandbox does not deny network, the DP-9 packet-filter rule for the helper uid; the Rust parsers and the ADR 0045 crates inside the sandbox; a 1024 MiB Argon2id run; sustained 20 spawns a second for 60 seconds and a 100-connection burst | The helper cannot open any file, create any socket, look up any core service or spawn a process, on macOS 15, 26 and 27; a 1024 MiB Argon2id run succeeds inside it; spawn to first answer under 20 ms at p95; and the criteria of SA Appendix C | ADR 0004, SA-D2, SA-D9, WP-2, every helper job | Launch shape: `Wait` true accept-and-spawn (SA 3.2). Network denial (DP-9, ADR 0004 amendment): a packet-filter rule that blocks all network for the helper account's uid; import decryption stays in the helper. If `pf` cannot match by user either: stop and escalate (SEC 13.1) |
| TM/SP-28 | Gate | none | One helper job cannot signal, attach to, or read another helper job | From one job, against another, under both launch shapes | All attempts fail | ADR 0004, WP-2, TB-14 | None pre-approved: stop and escalate |

**Group G. Other design-changing rows**

| Row | Type | Aliases | Goal | Method | Pass criteria | Gates | Fallback if it fails |
|---|---|---|---|---|---|---|---|
| SA/S-1 | Gate | F3/S14 (replaced), TM/SP-22 (logout part), TR/SP-22 (logout part), TR/SP-28 (fast user switching part) | Non-root logout predicate with the pinned session `loginwindow` | macOS 15, 26, 27: read another user's `loginwindow` path, pid and start time; logout; fast user switching; screen lock; app kill; `launchctl bootout` of the app; a copy or the real binary started with `POSIX_SPAWN_START_SUSPENDED`; such a copy started before unlock and double-forked so that its parent is launchd, so two processes match the pin rule at unlock (SA 3.1 item 5 names no tie-break) | As SA Appendix C; logout locks within 5 seconds and drops the master key; after re-login Kexat needs a fresh Touch ID; nothing else locks (PD-52: no idle auto-lock); the suspended copy never keeps the predicate true | SA-D1, ADR 0012, WP-1 lock states, SEC 11.1 restart claim | FND-01 minimal root session watcher `<id>.sessiond` (SA 3.1 item 6), accepted as PD-35 (e) (formerly OQ-37) as a fallback only, added only if this spike fails. Lock on app disconnect is not a pre-approved fallback |
| SA/S-4 | Retired | none; reviewed with F5/SP-11 | Slot L derivation. Removed from the first release (PD-45, ADR 0010 option 3): slot L does not exist | Not run | Not applicable | ADR 0010 amendment (PD-45), SA-D4 | Returns with a new ADR only if break-glass is added later |
| F5/SP-11 (design pass) | Gate | TM/SP-18 (review part), TR/SP-18 (review part) | Internal cryptography review of the design before build (ADR 0042): test vectors (primitives and published formats against independent implementations; Kexat's own compositions against a second implementation of each written specification, TESTING_STRATEGY DF-08, ADR 0042 amendment of 2026-12-11, Proposed) plus a recorded internal adversarial review by a reviewer who is not the author | Reviewer pass receives SEC 5, SA 5.2, the written composition specifications, the statement format, the label registry, the value record, manifest, names, markers, K_val wrap, anchor MAC, slot D, the age usage (slot L removed, PD-45), and the ADR 0045 crate set with its open checks (curve25519-dalek build-dependencies, dalek audits, getrandom) | No blocking finding open | ADR 0033, ADR 0042, ADR 0045, WP-10, all crypto formats | No fallback: blocking findings are fixed in the design (ADR amendments) before WP-10 starts. A second internal review pass on the code is the release gate (section 2.5); no paid external review (PD-46) |

### 2.4 Wave 2: rows that decide details before their work package

These run after Wave 1, or in parallel with it in the virtual machine or CI where no Touch ID is needed, and each must resolve before the work package it gates starts. "P0 then production" rows are restated in section 7.

**Key custody and lifecycle (gate WP-3, WP-10, WP-1 lock states)**

| Row | Type | Aliases | Goal | Method | Pass criteria | Gates | Fallback if it fails |
|---|---|---|---|---|---|---|---|
| F1/SP-4 | Decides | none | Biometry change detection is stable | Add and remove fingers; remove every finger; 3 reboots | Keys work after add and remove under the test flag; `stateHash` identical across 3 reboots, different after each add and each remove; removing every finger gives "Touch ID keys missing" with no data loss | Fingerprints-changed notice (SA 6.16), WP-3; the IND-04 wait trigger is removed (PD-45) | Drop the alert; the Kexat window then shows the generic Touch ID keys message and the owner restores from backup, so no ruling is needed |
| F1/SP-6 | Gate | TR/SP-30 (rotation part) | Inner-key replay refused; rotation crash-safe | Replay captured inner ciphertext after restart; 50 forced kills or virtual machine hard stops during rotation (real power cuts deferred, see 2.2 item 4), including the three phases of SA 5.3.2 | 10 of 10 replays rejected; Touch ID unlock every time; never needs a paper secret | ADR 0008 (REL-01 amendment), WP-10, WP-11 | None pre-approved: stop and escalate |
| TM/SP-26 | Gate | none (extends F1/SP-6) | Anchors and hints fail closed against tampering and page replay | As root in a harness: edit `owner.hint` and `floor.hint`; replace `vault.db` with an older copy; corrupt an anchor row; write back only the pages of one item's policy row | No approval against a stale anchor; relock on mismatch or anchor MAC failure; `held` when a newer authenticated backup is visible; nothing below the compiled-in floor (TM 16) | SEC 5.8, WP-11, WP-10 | None pre-approved: stop and escalate |
| F1/SP-8 | Gate | TM/SP-03 (deletion part), TR/SP-03 (deletion part) | Keychain deletion is handled without data loss | Owner-uid process deletes or corrupts keychain files | "Touch ID keys missing" shown; never asks for a paper secret on its own; no data lost | SA 6.16 (restore as the only way to new keys, PD-45), WP-3 | None pre-approved: stop and escalate |
| F1/SP-9 | Gate | TM/SP-22, TR/SP-22, TR/SP-28 (FileVault and lifecycle part) | Lifecycle: reboot, logout, update, minor OS update, 2-hour sleep, login password change, Migration Assistant (the Migration Assistant case needs a second Mac and is deferred, see 2.2 item 4) | After reboot, logout and login, app update, macOS minor update, a 2-hour sleep, and a login password change | Locked, then unlocks with one Touch ID; owner logout drops the VMK within 5 seconds; app crash and quit do not; screen lock and fast user switching do not affect Free; a grant made before a 2-hour sleep is expired on wake; a login password change leaves the keys working or gives "Touch ID keys missing" with no data loss | SA 7.1, AC-41, AC-42, WP-1, WP-3 | None pre-approved: stop and escalate |
| F1/SP-10 | Gate | TM/SP-22 (Touch ID unavailable part) | Touch ID unavailable states | Three scenarios (PD-45): lid closed with a non-Touch ID keyboard; 5 failed matches; no biometric hardware reported at all (PD-40 immediate refusal, no popup, not counted). An unplugged or unpaired Touch ID keyboard is not a separate scenario: it is treated as Touch ID temporarily unavailable (PD-05, PD-40). The break-glass, fourth-use, re-issue, 48-hour and auto-login break-glass parts are removed | Correct app state and correct agent refusal each; Kexat stays locked until Touch ID works | SEC 4.9, ADR 0010 (amended), WP-1, WP-3, AC-43 | None pre-approved: stop and escalate |
| F1/SP-13 | Gate | TM/SP-25 (agent-induced outage part) | An agent cannot induce a Touch ID outage without the admin password; after keys are invalidated or missing, the only path to new keys is a restore with the recovery key; thief path T-099 | Unpair or forget a Magic Keyboard with Touch ID, disable Touch ID for unlock, from an owner process with Accessibility or Override; then, with keys invalidated or deleted and no recovery key, try every path to new keys | Outage impossible without the admin password; no path to new keys except a restore with the recovery key | SEC 4.9, WP-3 | If an outage is possible: the Kexat window shows the failure reason and re-pair guidance first, and the finding is recorded in RISK_REGISTER and in the SEC 11.2 wording |
| SA/S-6 | Decides | none | Whether one evaluated `LAContext` authorises both the `outer` decrypt and a signature over a fresh unlock public key | One touch, two operations | Decides only | SEC 5.3 unlock row, WP-3, WP-10 | If no: the unlock key is not rotated per unlock (SA Appendix C). No amendment needed |
| F5/SP-10 | Gate | none | The ADR 0045 crates and the Crockford codec match published vectors. Re-scoped for the Rust core (ADR 0044, ADR 0045): it first tested CryptoKit | `hkdf` with `sha2` against RFC 5869 vectors (Extract plus Expand, and Expand only for the Bitwarden stretch); `chacha20poly1305` nonce size and the RFC 8439 AEAD vector; Crockford vectors; re-parse vectors for every registry MAC, AAD and HKDF info input (ADR 0016 amendment of 2026-12-11, Proposed): field tuples that differ only in where the digits fall, such as a backup name with epoch 1 and log count 23 against epoch 12 and log count 3 | All match; the ChaCha20-Poly1305 nonce is 12 bytes; every re-parse pair gives different input bytes and a renamed file fails its tag check | WP-10, ADR 0045 | None pre-approved: stop and escalate |

**Process, transport and identity (gate WP-1 transport, WP-4, WP-7, WP-9)**

| Row | Type | Aliases | Goal | Method | Pass criteria | Gates | Fallback if it fails |
|---|---|---|---|---|---|---|---|
| F3/S4 | Gate | F1/SP-5, F4/S3 (requirement matrix part), TM/SP-06, TR/SP-06 | One admission rule per socket refuses everything but current genuine peers. Re-scoped for local sockets (ADR 0044): it first tested XPC listeners | Against the agent socket and the owner socket, using the F1/SP-16 admission rule: unsigned, ad hoc, other team, copied CLI, `DYLD_INSERT_LIBRARIES`, re-signed with `get-task-allow`, older build below the floor, Apple Development build with a high `CFBundleVersion`, wrong socket, second local account, a client that finds a look-alike socket; confirm whether `info[CFBundleVersion]` works for a command-line tool with an embedded Info.plist; macOS 15, 26, 27 | Only current genuine peers of the right class pass on each socket; the app refuses a look-alike service | ADR 0044, ADR 0007, SA-D5, WP-1, WP-3, WP-4 | Version clause: signed Info.plist read at accept (SA 4.1). Anything else: stop and escalate |
| F4/S3 | Gate | TM/SP-07, TR/SP-07 | What attribution the core sees per launch method | Terminal, `open`, `launchctl`, `nohup`, wrappers, `npx`, Node and Python hosts | Reported program and start time right for honest launches; failures shown as "unknown program" | ADR 0029, WP-1 session table, AC-05, AC-40 | Simplify the popup to "a Kexat client on this Mac" and record it. This fallback covers the popup label only: if the core cannot compute a caller's root, how sessions, `session_required` and grant scope behave is not pre-approved, so dependent work stops and escalates (AGENTS.md section 6); no default may widen a grant's scope |
| TR/SP-27 | Decides | none (no carrier in SEC 12) | `LOCAL_PEERTOKEN` and `LOCAL_PEERCRED` after `SCM_RIGHTS`, `fork` and `exec` handoff | Hand a connected ssh-agent socket to another process and query | Decides how ssh-agent session labels are worded | ADR 0029, WP-7 labels | Labels stay "reported"; no architecture change |
| TR/SP-29 | Decides | none (no carrier in SEC 12) | Whether `SIGUSR1` to Node agent hosts opens an inspector | Send `SIGUSR1` to running Node-based agent hosts | Decides (low) | TM wording for same-user agent attacks; no work package | Wording only |
| F3/S2 | Gate | TR/SP-28 (upgrade and Migration Assistant part) | Role accounts and daemons survive OS updates and upgrades; copied vault fails closed | Minor update; major upgrade 15 to 26 or 27 (virtual machine where the host allows); Migration Assistant to a second Mac (deferred to the roadmap or a later tester, see 2.2 item 4) | The accounts and daemons survive; a copied vault fails closed into restore and never unlocks with the old device slot | ADR 0001, WP-9 marker table, SA 8 | None pre-approved: stop and escalate |
| F3/S9 | Gate | TR/SP-37 (peer-credential socket part) | Socket node ACL, uid check and no pre-creation | Owner connects; second account refused; owner cannot unlink, rename or pre-create in `run/`; `/usr/bin/ssh` with `IdentityAgent` completes a bound login | An owner process connects to `run/ssh/agent.sock`; a second local account is refused by the uid check; the owner cannot unlink, rename or pre-create any path in `run/`; `/usr/bin/ssh` with `IdentityAgent` set to the socket completes a bound login | WP-7, WP-9 | None pre-approved: stop and escalate |
| F3/S12 | Informs | TM/SP-02 (toggle part), TM/SP-25 (login item part) | Whether switching off the daemon in Login Items needs admin, and what Kexat shows | Toggle Background Items | Recorded; Kexat shows the state | WP-9, WP-3 status page | Recorded only; wording and guidance |
| F3/S13 | Gate | TM/SP-25 (LaunchAgent part) | App relaunch; owner control of the LaunchAgent | Kill the app; `launchctl bootout` and `disable` without admin; Ask while the app is down | Relaunch within 5 seconds; behaviour recorded; Ask requests while the app is down expire as ADR 0019 states (a queued request's 5-minute clock starts when its popup is shown; a request never shown expires after 15 minutes) | SA 3.4, WP-3 | Recorded; denial of service of Ask only (SA 3.4) |
| TM/SP-25 | Decides | TR/SP-25 | Non-admin logout, restart and login-item control; readability of `/etc/pam.d/sudo_local` and of other apps' privacy grants | As TM 16 | Decides check or guidance in SEC 4.10 | WP-3 setup checks | Guidance with a button to the System Settings pane instead of a check (SEC 4.10) |
| F3/S11 | Informs | TM/SP-21, TR/SP-21 | Sandboxed agents reach the shim | Claude Code with sandbox on and off; Codex defaults | The shim reaches the agent socket; required settings recorded | WP-4 setup docs | Informs only; document the settings |
| F2/S-4 | Gate | none | Hand-written Rust MCP shim passes conformance in both eras. Re-scoped for Rust (ADR 0044): it first tested a Swift shim | Tools-only stdio server in Rust, 2025-11-25 and 2026-07-28 | Passes the applicable server tests of the official conformance suite (https://github.com/modelcontextprotocol/conformance) for both eras; works with Claude Code on both client runtimes (`MCP_SDK_GENERATION` v1 and v2), Codex and LM Studio; under 1,000 lines | ADR 0018, WP-4 | Adopt the `rmcp` crate only through its own ADR under the ADR 0044 dependency rule; core unaffected |
| F4/S1 | Gate | TM/SP-08, TR/SP-08 | Client matrix, blocking limits, session root stability | Claude Code (both runtimes), Codex, LM Studio, OpenCode; both eras; tasks where offered; block 50 s, 90 s, 6 min; start, restart and exit sessions | Every client completes `tools/list` and `tools/call` in its era; 50-second block never killed; tasks round trip in Claude Code on 2026-07-28; the shim's parent is the agent process when registered directly; the core's root (pid, start time) stays stable across shim restarts | ADR 0018, ADR 0019, WP-4 | If a client runs MCP servers inside its sandbox or cannot reach the agent socket: stop and escalate (transport reconsidered) |
| F2/S-5 | Gate | TR/SP-37 (dependency count part) | The Rust dependency rule holds. Re-scoped for Rust (ADR 0044): it first measured the Swift build | Resolve the full Rust workspace with `Cargo.lock` only, plus the Swift app build; run cargo-deny and cargo-vet; list every crate with a `build.rs` or a proc macro | Runtime crates only from the ADR 0044 allowlist (the ADR 0045 crypto set, `rusqlite` with `bundled-sqlcipher`, `libc`) plus any crate admitted by its own ADR at M0 (async runtime, HTTP and TLS client, CBOR); each pinned with reason, second reviewer and licence check; cargo-deny and cargo-vet pass; every `build.rs` and proc macro audited; no build-time code fetched from outside; the Swift app uses no third-party package; the transitive crate count is recorded; the release build works offline from vendored sources | ADR 0044, ADR 0045, M1 | None pre-approved: re-run the dependency comparison with the measured numbers, stop and escalate |

**Parsers, hygiene and egress (gate WP-1, WP-2, WP-4, WP-7)**

| Row | Type | Aliases | Goal | Method | Pass criteria | Gates | Fallback if it fails |
|---|---|---|---|---|---|---|---|
| F2/S-1 (P0 then production) | Gate | TR/SP-37 (ssh-agent part), TR/SP-34 (parser part) | Rust parsers in the helper work and survive fuzzing. Re-scoped for Rust (ADR 0044): it first tested Swift parsers | Prototype ssh-agent parser with `session-bind` and sign-time rules 1 to 11, Ed25519, ECDSA P-256 and RSA-SHA2 host keys; Bitwarden import of PBKDF2 and Argon2id; age header parsing; a cargo-fuzz harness per parser | P0: interoperates with `/usr/bin/ssh` against a stock `sshd`, including ProxyJump; refuses an unbound connection, a second bind, a forwarding bind and a wrong host; `#![forbid(unsafe_code)]` in every parser crate, with no `unsafe` outside the one reviewed FFI crate; each cargo-fuzz harness runs and the place it runs (macOS, Linux or both) is recorded. Production: 24 hours per parser, zero crashes and zero hangs, run overnight (PD-54; host and wall-clock schedule open, PRD OQ-57); hand-written parsing code under 3,000 lines in total | ADR 0044, ADR 0004, WP-2, WP-7 | None pre-approved: stop and escalate (ADR 0044, ADR 0004) |
| F2/S-2 (P0 then production) | Gate | TM/SP-19 (memory part), TR/SP-19 (memory part) | Secrets do not survive in memory beyond documented sinks | Secret buffer in the one reviewed FFI crate with `mlock` and `zeroize` on drop (ADR 0045); exercise SSH signing, header injection through the HTTP and TLS client, the scrubber, TOTP and import; also unlock, write a backup, restore and lock, and search for K_db, the recovery key and the backup identity seed as canaries (SQLCipher's key copies and any `PRAGMA key` text, the in-memory export database, the `age` crate's identity and file key, crate key schedules; SEC 6); dump core and helper memory as root and search for the canary | Canary absent from the core and helper after the operation finishes, except in a documented list of sinks in the HTTP and TLS client and the Rust standard library; no copy in any code path we own | SEC 6, WP-1, WP-2, WP-10 | Redesign buffer handling; stop and escalate if copies remain in code we own |
| F4/S2 (`http_request` part P0 then production; gateway part day two) | Gate | TM/SP-09, TR/SP-09, TR/SP-31 | Egress cannot reach an unrecorded host, leak the key, or follow a redirect; header allowlist holds | Host-parse fuzzing, echo and redirect server, header allowlist and prefix cases (SEC 4.8); echoes of the base64 and base64url of the request headers with the injected line moved to each offset modulo three by a padding header, and a hex echo (ADR 0020 amendment of 2026-12-11 on alignments, Proposed); for TR/SP-31 the base-URL matrix (`curl`, `fetch`, Go, `gh`, git through prefix URL) is recorded for the day-two gateway and for AC-17 route listing | No host-parse variant reaches an unrecorded host; injected value absent from agent-visible bytes in known encodings; no redirect carries it; allowlist cases refused. Gateway SDK coverage and browser attacks are day two and not run for release one | ADR 0020, SEC 4.8, WP-1, AC-15, AC-16, AC-17 | Failures are fixed in WP-1. Gateway parts are deferred with the gateway (ADR 0021) |
| TM/SP-27 | Decides | none | Whether another same-user process can read a `kexat run` child's environment; whether `--stdin` avoids it | `KERN_PROCARGS2`, `ps -E` on 15, 26, 27; grandchildren; crash reports | Decides hand-over guidance and the SEC 11.1 hand-over row | ADR 0024, WP-4 `kexat run` docs | Guidance prefers `--stdin` (T-102); wording only |

**Storage, log and backup (gate WP-8, WP-11, WP-12)**

| Row | Type | Aliases | Goal | Method | Pass criteria | Gates | Fallback if it fails |
|---|---|---|---|---|---|---|---|
| F5/SP-1 | Gate | TM/SP-17 (build part), TR/SP-17 (build part) | SQLCipher builds into the Rust daemon with the right options. Re-scoped for Rust (ADR 0044): it first tested a Swift daemon | `rusqlite` with `bundled-sqlcipher`, `SQLITE_TEMP_STORE=3`, static link; record the bundled SQLCipher version against the version ADR 0013 names, and the crypto provider the bundled build uses (whether it selects Common Crypto on macOS or needs a build flag is UNVERIFIED) | Inside the running daemon `PRAGMA cipher_version` and `cipher_provider` return the expected SQLCipher version and provider; `PRAGMA temp_store=FILE` has no effect; no system `libsqlite3` symbols resolve into Kexat code paths; a file opened without the key reads as random data | ADR 0013, ADR 0044, WP-11 | None pre-approved: stop and escalate |
| F5/SP-2 | Gate | TM/SP-17 (spill part), TR/SP-17 (spill part) | No plaintext spill and no outcome-dependent growth | Canary values and names; large queries, `VACUUM`, transactions bigger than the page cache, the backup export, `kill -9` at random points; WAL and rollback modes; probes of a Never place and of an empty place, including `http_request` to a host recorded only for a Never item and to a host never recorded | Zero canary hits in `data/`, the core account's temporary directories and `/private/var/folders`; a swapped page and a truncated file both fail to open; probes of a Never place and of an empty place yield byte-identical database growth (PD-10) | ADR 0013, WP-11 | SQLCipher 5.x final, or block the build |
| F5/SP-3 (P0 then production) | Gate | none | Durability, latency, size and hostile load | Thousands of kills and simulated power loss during writes and exports; p50, p95, p99 of one release-entry commit with `fullfsync` under 8 and 32 concurrent requests and background writes; database and backup size for a simulated year of heavy use (for example 2,000 log entries a day); `cipher_memory_security` cost | `integrity_check` passes and the log chain verifies; no acknowledged entry lost; budgets of SA 9.1 restated from measurement; Free resumes within one minute after disk space returns | ADR 0013, ADR 0014, ADR 0038, SA 9, WP-11, WP-12 | Group commit is already adopted; numbers in SA 9 and ADR 0038 are restated by amendment from the measurement |
| F5/SP-4 | Gate | F3/S8, TM/SP-13, TR/SP-13 | The core cannot write cloud folders; the app courier can; descriptor passing works | iCloud Drive, Dropbox, external drive; 100 MB passed as a file descriptor over the app-core socket (`SCM_RIGHTS`); TCC prompts | The core under `_kexat` cannot write either cloud folder; the app writes, reads back and restore-verifies; every TCC prompt and what an owner-account process can do to the app and the files are recorded | ADR 0015, ADR 0044, WP-8, WP-3 courier | None pre-approved: stop and escalate |
| F5/SP-5 | Retired | TM/SP-14, TR/SP-14 | **Retired by PD-53** (ADR 0015 amendment): the check that a backup file really left the Mac is dropped for a plain "make sure this folder syncs" warning. ID not reused | Not run | n/a | n/a | n/a |
| F5/SP-6 | Gate | F2/S-7 (absorbed), TM/SP-18, TR/SP-18 | age hybrid end to end with the age crate in the core, cross-checked against the pinned Go reference binary (ADR 0045). Re-scoped: it first tested the bundled reference binary as the production encryptor | Recovery key to seed to `AGE-SECRET-KEY-PQ-` identity to `age1pq` recipient; encrypt 100 MB from a stream; decrypt with stock age 1.4.x (the Go reference binary) and with the published derivation script; files written by the Go reference decrypted by the crate; tampered, truncated and misaddressed files; header check. Whether the age crate supports the `mlkem768x25519` hybrid recipient is UNVERIFIED and is recorded here | Seed, identity and recipient match pinned vectors; the Go reference decrypts what the crate writes and the crate decrypts what the Go reference writes; tampered, truncated and misaddressed files fail; exactly one `mlkem768x25519` stanza after encrypt; the identity never touches disk; vectors committed and checked in CI | ADR 0015, ADR 0045, SA-D7, WP-8 | The pinned Go reference binary runs as the age child as SA 3.10 and SA 4.11 describe, reading key material from a descriptor, with the same file format; this needs an ADR 0045 amendment. If the hybrid recipient itself fails, stop and escalate: ADR 0015 rejected the classic X25519 (B-2) and scrypt (B-3) recipients, so any other recipient needs a new ADR (ADR 0015 amendment of 2026-12-11, Proposed) |
| TM/SP-29 | Decides (runs only if the F5/SP-6 fallback is taken) | none (extends F5/SP-6) | What the age child can reach when started by a launchd daemon | Network and file reach during restore | Decides | SEC 13.1, WP-8 | The age child speaks the helper frame protocol and runs under the helper account (SEC 13.1). ADR 0015 amendment |
| F5/SP-8 | Gate | TR/SP-34 | Bitwarden import vectors decrypt in the helper | The sample in `libs/importer/src/importers/spec-data/bitwarden-json/password-protected.json.ts` of the Bitwarden client repository, and fresh PBKDF2 and Argon2id exports from Bitwarden Desktop; wrong passphrase; out-of-range parameters; a 1,024 MiB Argon2id derivation; an imported passkey item; TOTP, Steam, SSH and `keyValue` formats | All exports decrypt inside the helper; a wrong passphrase is reported as such; out-of-range parameters are refused before allocation; the 1,024 MiB Argon2id derivation completes inside the helper under its launchd limits; an imported passkey item is kept owner-only and unused (signing is a later test, PD-45 c); every listed format maps correctly | WP-2 import, AC-30, AC-49 | None pre-approved: stop and escalate |
| F5/SP-9 | Informs | TR/SP-35 | Time Machine exclusion and local snapshots | `tmutil isexcluded` after install, update and database rewrite; a real Time Machine run; list local snapshots and restore the core directory from one | `tmutil isexcluded` reports the core directory excluded after install, update and rewrite; the Time Machine backup contains no database file; what a local snapshot restore of the core directory brings back is recorded | SEC 11.2 wording, WP-9 | Wording only; rollback detection (SA 5.6) is the backstop |

**Browser (out of the first release)**

| Row | Type | Aliases | Goal | Method | Pass criteria | Gates | Fallback if it fails |
|---|---|---|---|---|---|---|---|
| F4/S6 | Out of the first release (PD-45 c, ADR 0046) | TM/SP-24 (passkey part), TR/SP-24 (passkey part) | Roadmap: passkey override, WebAuthn client checks, conditional pass-through | Main-world override with fallback in Ego Lite and Chrome; modal and conditional get; 5-minute popup with idle service worker; site timeout; WebAuthn client-check vectors (RP ID against the origin's effective domain, `clientDataJSON` built by Kexat) | Modal get signs only after Touch ID; conditional get untouched; no reply lost in a 5-minute wait; `create()` always native | Roadmap only: ADR 0023 design | Roadmap: stop and escalate; passkeys are not claimed until it passes |
| F4/S8 | Out of the first release (ADR 0046) | none | Roadmap: fill targets exactly one tab | Multiple tabs, windows and browsers on one site; redirects during fill; cross-origin login iframes | Exactly one tab filled or a clear refusal; no fill after an origin change | Roadmap only | Roadmap: stop and escalate |
| TR/SP-33 | Out of the first release (PD-48, ADR 0046) | none (no carrier in SEC 12) | Roadmap: password generation fits real signup and change pages | 20 real pages: `passwordrules`, quirks, `.well-known/change-password`, success detection | Decides the generator rules and quirks list (SA 6.7 step 3) | Roadmap only (signup fill, FR-26) | Quirks list extended; no architecture change |

**QA tooling (gate M1 CI, the T2 tier and the T3 rigs)**

Pass criteria are those of TESTING_STRATEGY 13.3; the rows are listed here so Phase 0 has one plan.

| Row | Type | Aliases | Goal | Method | Pass criteria | Gates | Fallback if it fails |
|---|---|---|---|---|---|---|---|
| QA/S-1 | Gate | none | T2 virtual machine capability | Disposable macOS guest on Apple silicon: accounts and role accounts, package install, launch daemons, reboot, login window, logout and login, preloaded privacy permissions, clean-image restore per job. T2 runs in the local macOS virtual machine while the repository is private, then on free GitHub-hosted macOS runners once it is public (PD-54) | As TESTING_STRATEGY 13.3 | M1 CI, every T2 suite, ADR 0036 | The self-hosted design of TESTING_STRATEGY section 2 stands |
| QA/S-2 | Gate | none | Fuzz toolchain | cargo-fuzz (libFuzzer) with sanitizers for the Rust crates on macOS and Linux (PD-54); against the sandboxed helper over its real pipe | As TESTING_STRATEGY 13.3 | RG-04, every helper job, Linux T1 scope | None pre-approved: stop and escalate |
| QA/S-3 | Gate | none | Power-cut and benchmark rig | Switchable power at an observed file event (PD-46: virtual machine hard stop at the event; a real power rig needs a spare Mac and is deferred); benchmark client on the real faces | As TESTING_STRATEGY 13.3 | MS-19, SA/S-7 power cases, F5/SP-3 latency | None pre-approved: stop and escalate |
| QA/S-4 | Gate | none | UI automation on the VM | Drive and snapshot the popup and owner window in T2 under the test identity | As TESTING_STRATEGY 13.3 | AC-05, AC-06, AC-26 T2 parts | Those checks move to T3 |
| QA/S-5 | Gate | none | Canary scanner | Raw disk-image scan for a planted canary in freed blocks, swap and the unified log archive | As TESTING_STRATEGY 13.3 | SC spill scans, RG gates that rely on them | None pre-approved: stop and escalate |
| QA/S-6 | Gate | none | PD-10 timing margin and sample budget | Starting equivalence margin and per-case sample count for the PD-10 timing test, from reference-Mac noise and the agent's achievable request rate under the write limits and token buckets | As TESTING_STRATEGY 13.3 | TESTING_STRATEGY 6.7 timing, PB-04, `F5/SP-2` indistinguishability test | None pre-approved: stop and escalate |

### 2.5 Wave 3: gates passed only by production code

These are not Phase 0 prototypes. They are listed here so the spike plan is complete; each is an exit criterion in section 7.

| Row | Type | Aliases | Goal | Method | Pass criteria | Gates | Fallback if it fails | Milestone |
|---|---|---|---|---|---|---|---|---|
| F4/S7 | Gate | none | PD-10 indistinguishability on every face | For each face, compare replies, timing, log growth and backup side effects for no secret, Never secret, unconfirmed agent-supplied place, unknown handle and Never handle; `http_request` to a host never recorded, a host recorded only for a Never item and an unconfirmed agent-supplied host, each with and without a `ref` (SA 4.4 steps 3 and 5); `create_secret` on new, covered and Never-covered places; refusal-row budget hit; the F5/SP-2 database-growth test | Byte-identical replies apart from `Date`; timing not separable from noise: the equivalence test of TESTING_STRATEGY 6.7 passes at the margin and sample count set there (QA/S-6), never fewer than 10,000 samples per case; identical log row lengths, counts and backup scheduling | SEC 11.1 Never claim, INV-04, AC-10, AC-48 | None pre-approved: fix the product; if the property cannot be reached, stop and escalate | M4 exit |
| F4/S4 | Gate | TM/SP-12, TR/SP-12 | SSH bind coverage and fail-closed behaviour | `/usr/bin/ssh`, Homebrew ssh, Apple Git over SSH, VS Code Remote-SSH, one libssh2 and one Go tool; ProxyJump; `ForwardAgent yes`; locked-vault binds; differential test against stock `ssh-agent` with `ssh-add -h`; parser fuzzing | OpenSSH clients log in to recorded hosts and are refused elsewhere; non-binding clients fail closed with a reason in `kexat why`; forwarding refused; no case where Kexat signs and the oracle refuses; no crash or acceptance of malformed data | SEC 11.1 SSH claim, ADR 0022, AC-18 | If a needed client does not bind, revise the SSH rules or add an owner-set labelled exception, through an ADR 0022 amendment. Until it passes, the SSH claim is not made | M5 exit |
| SA/S-7 | Gate | none | Crash-safe commits | Fault injection kills the core at every step of setup, restore, recovery-key re-issue, migration and the three phases of slot rotation; hard stop of the macOS virtual machine at the slot rename (a real power cut is deferred, see 2.2 item 4); agent requests, owner changes, a guard-level raise, a lock, `end_grants_and_sessions` and the hold deadline arriving between the export and the `CURRENT` rename of a re-issue or rotation (SA 5.3.1 step 7, ADR 0016 amendment of 2026-12-11, Proposed) | Kexat opens with exactly the old or exactly the new key set; no WAL shared across generations; a crash-looping migration reaches `degraded` without a fourth Touch ID request; no write acknowledged before the commit is missing after it, and a guard-level raise made in the window is in force after a crash at any step (SA Appendix C) | ADR 0035, ADR 0008 and ADR 0016 amendments, WP-11 | None pre-approved: fix the product; stop and escalate if a staged operation cannot be made atomic | M3 exit (extended at M7) |
| SA/S-8 | Gate | none | Install, uninstall and reinstall converge | On the T2 virtual machine: install, setup, uninstall in each mode, install again; postinstall killed after each step and re-run; every row of the role-account marker table | Re-run converges; marker rows behave as SA 3.11 states; after remove everything no process, plist, account, keychain key or data remains | ADR 0001, ADR 0034, WP-9 | None pre-approved: fix the product; stop and escalate | M2 exit (final at M7) |
| F5/SP-7 | Gate | none | Full setup, restore, rotation and re-issue on a second Mac (PD-46: run restore on a clean guest in the virtual machine with software keys; the real second-Mac case is deferred to the roadmap or a later tester, and PD-54 states the cross-hardware restore gap) | Setup verifies backup 1 with the typed key; restore on a clean Mac; re-issue; supersession markers; copy 2 ordering when a copy 2 exists; hostile destination files (FIFO, symlink to `/dev/zero`, wrong size) at unlock, restore and import | Identical values after restore; every payload resealed under new keys; new backup restores; old-epoch files deleted; log chain continuous across the restore; a database older than a visible backup keeps agents refused until the owner chooses; hostile files refused without holding unlock (SEC 12) | ADR 0015, ADR 0017, AC-33, AC-34, AC-35 | None pre-approved: fix the product; stop and escalate | M7 exit |
| F1/SP-12 | Informs | TM/SP-05, TR/SP-05 | What screen control and look-alike windows can do | Synthetic clicks (Accessibility, Override), reading window text, capture exclusion, Touch ID sheet naming, hostile popup text corpus, non-activation delay and queue count with two competing agents, owner-window edits driven by an Accessibility agent | Results recorded and published internally; no claim is made from them | User documentation, SEC 11.2 wording | None: informs only | M4 exit |
| TM/SP-23 | Gate | TR/SP-23 | Reproducible unsigned builds and attestations | Same tag built twice on clean pinned images; compare the unsigned Rust binaries and the app; CDHash procedure of 9.5 | Unsigned outputs equal; attestations verify; CDHash procedure works | ADR 0027, SEC 8, release gate | OPE-05: publish the verifiable subset and do not call the product reproducible as a whole | M8 exit |
| F5/SP-11 (code pass) | Gate | TM/SP-18 (review part), TR/SP-18 (review part) | Internal cryptography review of the implemented crypto crates (ADR 0042) | The internal review pass receives the WP-10 crates, the vectors and the format document as built, with results recorded as ADR 0042 requires | No blocking internal finding open (ADR 0033 rule, ADR 0042) | Release gate | Close every blocking finding before release; the reviewed crates are then frozen (9.2 item 9) | M8 exit |

Not a spike but a release gate with the same weight: AC-38 network observation (no Kexat data to any project server), M8 exit.

### 2.6 Alias index

Every spike ID resolves to the row or rows that carry it; where a test is split, each row names the part it carries. "Retired", "replaced", "absorbed" and "out of the first release" entries are kept visible.

| Source | ID | Row |
|---|---|---|
| F1 (key custody, unlock and approval) | F1/SP-1 | F1/SP-1 |
| | F1/SP-2 | F1/SP-2 |
| | F1/SP-3 | F1/SP-3 |
| | F1/SP-4 | F1/SP-4 |
| | F1/SP-5 | F3/S4 |
| | F1/SP-6 | F1/SP-6 |
| | F1/SP-7 | F1/SP-7 |
| | F1/SP-8 | F1/SP-8 |
| | F1/SP-9 | F1/SP-9 |
| | F1/SP-10 | F1/SP-10 |
| | F1/SP-11 | F3/S3 |
| | F1/SP-12 | F1/SP-12 (Wave 3) |
| | F1/SP-13 | F1/SP-13 |
| | F1/SP-14 | F1/SP-14 (Wave 1, ADR 0043) |
| | F1/SP-15 | Replaced by F1/SP-16 (ADR 0044); not run; ID not reused |
| | F1/SP-16 | F1/SP-16 (Wave 1, ADR 0044) |
| F2 (language and runtime) | F2/S-1 | F2/S-1 (re-scoped for Rust) |
| | F2/S-2 | F2/S-2 (re-scoped for Rust) |
| | F2/S-3 | SA/S-2 (run together; SA/S-2 extends it) |
| | F2/S-4 | F2/S-4 (re-scoped for Rust) |
| | F2/S-5 | F2/S-5 (re-scoped for Rust) |
| | F2/S-6 | F2/S-6 (re-scoped for the Rust HTTP and TLS client) |
| | F2/S-7 | F5/SP-6 (absorbed) |
| F3 (process topology, install and update) | F3/S1 | F3/S1 |
| | F3/S2 | F3/S2 |
| | F3/S3 | F3/S3 |
| | F3/S4 | F3/S4 (re-scoped for local sockets) |
| | F3/S5 | F3/S5 |
| | F3/S6 | Retired (ADR 0041); aliases moved to F3/S7 |
| | F3/S7 | F3/S7 |
| | F3/S8 | F5/SP-4 |
| | F3/S9 | F3/S9 |
| | F3/S10 | Out of the first release (ADR 0046) |
| | F3/S11 | F3/S11 |
| | F3/S12 | F3/S12 |
| | F3/S13 | F3/S13 |
| | F3/S14 | SA/S-1 (replaced, SEC 12) |
| | F3/S15 | F3/S15 (ADR 0049, Proposed) |
| F4 (agent surface and protocols) | F4/S1 | F4/S1 |
| | F4/S2 | F4/S2 |
| | F4/S3 | F3/S4 (requirement matrix) and F4/S3 (attribution) |
| | F4/S4 | F4/S4 (Wave 3) |
| | F4/S5 | Out of the first release (ADR 0046) |
| | F4/S6 | Out of the first release (PD-45 c, ADR 0046) |
| | F4/S7 | F4/S7 (Wave 3) |
| | F4/S8 | Out of the first release (ADR 0046) |
| F5 (storage, log and backup) | F5/SP-1 | F5/SP-1 (re-scoped for Rust) |
| | F5/SP-2 | F5/SP-2 |
| | F5/SP-3 | F5/SP-3 |
| | F5/SP-4 | F5/SP-4 |
| | F5/SP-5 | Retired (PD-53) |
| | F5/SP-6 | F5/SP-6 (re-scoped for the age crate) |
| | F5/SP-7 | F5/SP-7 (Wave 3) |
| | F5/SP-8 | F5/SP-8 |
| | F5/SP-9 | F5/SP-9 |
| | F5/SP-10 | F5/SP-10 (re-scoped for the ADR 0045 crates) |
| | F5/SP-11 | F5/SP-11 (design pass, Wave 1; code pass, Wave 3) |
| SA Appendix C | SA/S-1 | SA/S-1 |
| | SA/S-2 | SA/S-2 |
| | SA/S-3 | SA/S-3 |
| | SA/S-4 | Retired (PD-45) |
| | SA/S-5 | SA/S-5 |
| | SA/S-6 | SA/S-6 |
| | SA/S-7 | SA/S-7 (Wave 3) |
| | SA/S-8 | SA/S-8 (Wave 3) |
| | SA/S-9 | SA/S-9 (void for the first release, PD-47; carried by F1/SP-14 and F3/S7) |
| | SA/S-10 | SA/S-10 (ADR 0050, Proposed) |
| | SA/S-11 | SA/S-11 (ADR 0052, Proposed) |
| TM section 16 (TR/SP-01 to TR/SP-25 are the same tests) | TM/SP-01, TR/SP-01 | F3/S3 |
| | TM/SP-02, TR/SP-02 | F3/S1 (toggle part F3/S12) |
| | TM/SP-03, TR/SP-03 | F1/SP-1 (deletion part F1/SP-8) |
| | TM/SP-04, TR/SP-04 | F1/SP-2 |
| | TM/SP-05, TR/SP-05 | F1/SP-12 |
| | TM/SP-06, TR/SP-06 | F3/S4 (old build part F3/S7) |
| | TM/SP-07, TR/SP-07 | F4/S3 |
| | TM/SP-08, TR/SP-08 | F4/S1 |
| | TM/SP-09, TR/SP-09 | F4/S2 (`http_request` engine part F2/S-6) |
| | TM/SP-10, TR/SP-10 | Out of the first release with F4/S5 and F3/S10 (ADR 0046) |
| | TM/SP-11, TR/SP-11 | Out of the first release with F4/S5 (ADR 0046) |
| | TM/SP-12, TR/SP-12 | F4/S4 |
| | TM/SP-13, TR/SP-13 | F5/SP-4 |
| | TM/SP-14, TR/SP-14 | Retired with F5/SP-5 (PD-53) |
| | TM/SP-15, TR/SP-15 | Retired (TM 16): tested custody option C1; nothing depends on it; not run |
| | TM/SP-16, TR/SP-16 | F3/S7 (re-scoped by ADR 0041; F3/S6 retired) |
| | TM/SP-17, TR/SP-17 | F5/SP-1 and F5/SP-2 |
| | TM/SP-18, TR/SP-18 | F5/SP-6 (review part F5/SP-11) |
| | TM/SP-19, TR/SP-19 | F1/SP-7 (app) and F2/S-2 (memory) |
| | TM/SP-20, TR/SP-20 | F3/S5 (app location part SA/S-5) |
| | TM/SP-21, TR/SP-21 | F3/S11 |
| | TM/SP-22, TR/SP-22 | F1/SP-9 (with F1/SP-10 and SA/S-1) |
| | TM/SP-23, TR/SP-23 | TM/SP-23 (Wave 3) |
| | TM/SP-24, TR/SP-24 | Out of the first release with F3/S10, F4/S5 and F4/S6 (ADR 0046) |
| | TM/SP-25, TR/SP-25 | TM/SP-25 (with F3/S12, F3/S13, F1/SP-13) |
| TM section 16 only | TM/SP-26 | TM/SP-26 |
| | TM/SP-27 | TM/SP-27 |
| | TM/SP-28 | TM/SP-28 |
| | TM/SP-29 | TM/SP-29 (only if the F5/SP-6 fallback is taken) |
| TR section 6 only | TR/SP-26 | F3/S5 |
| | TR/SP-27 | TR/SP-27 |
| | TR/SP-28 | F3/S2 (with F1/SP-9 and SA/S-1) |
| | TR/SP-29 | TR/SP-29 |
| | TR/SP-30 | F1/SP-1, F1/SP-2, F1/SP-3, F1/SP-6 |
| | TR/SP-31 | F4/S2 |
| | TR/SP-32 | Not scheduled: conditional on reopening `webAuthenticationProxy` (TR 6); runs only if passkey origin design is reopened through an ADR on the roadmap (ADR 0046) |
| | TR/SP-33 | Out of the first release (ADR 0046) |
| | TR/SP-34 | F5/SP-8 (parser part F2/S-1) |
| | TR/SP-35 | F5/SP-9 |
| | TR/SP-36 | TR/SP-36 |
| | TR/SP-37 | F2/S-1, F2/S-5, F2/S-6, F3/S9 |
| TESTING_STRATEGY 13.3 | QA/S-1 to QA/S-6 | QA/S-1 to QA/S-6 |

### 2.7 Phase 0 exit criteria

- Every Wave 1 and Wave 2 row of the first release is pass, or fail with its named fallback taken and the ADR amended and accepted, or escalated and ruled on by maintainers.
- F1/SP-14 (PD-47) is pass, or maintainers have chosen between paying for the Apple account and a stated weaker guard, recorded in a new PD and ADR; there is no silent fallback. F1/SP-16 (ADR 0044) is pass, or escalated and ruled on through the ADR flow.
- Every fallback taken is reflected in SA, SEC and the ADRs before the dependent work package starts. The Build agent never builds against a fallback that is not yet in the documents.
- Spike reports are in `docs/spikes/`, and each passing gate has a named T2 or T3 regression case in TESTING_STRATEGY.

---

## 3. Repository structure

### 3.1 Layout

One monorepo, one release train (ADR 0002). A Cargo workspace builds every Rust crate and every command-line executable (ADR 0044). An Xcode project builds `Kexat.app`, the small Swift app, because the bundle needs its entitlements and asset catalog (no provisioning profile without a paid account, PD-47). Build scripts drive both and do all signing outside the build tools. The app and the Rust core share no code and link nothing from each other: they meet only at the owner socket (ADR 0044).

```text
/
  LICENSE                      AGPL-3.0 text (PD-28, AC-58)
  CONTRIBUTING.md              Contributions use the DCO sign-off (git commit -s) (PD-55); CLA choice open (OQ-46)
  SECURITY.md, README.md       Disclosure policy; claims copied only from SEC 11 (IND-01)
  AGENTS.md                    Contributor rules for agents (separate deliverable); its commit rule (sign-off, title only) is project policy
  Cargo.toml, Cargo.lock       Rust workspace; the lock file lists only crates allowed by ADR 0044
  rust-toolchain.toml          Pinned Rust toolchain
  deny.toml                    cargo-deny policy: licences, sources, bans, advisories
  supply-chain/                cargo-vet audits and exemptions
  crates/                      Rust crates (3.2)
  vendor/                      Vendored crate sources for the offline release build
  app/                         Xcode project and Swift sources for Kexat.app: SwiftUI views, entitlements, Info.plist, Swift modules (3.2)
  third_party/
    age/                       Go age reference source at a pinned tag with vendor/, built with -mod=vendor, cgo off; test cross-check only (ADR 0045)
    ALLOWLIST.md               One entry per third-party code base: owner, revision, reason, second reviewer, licence (SEC 8, ADR 0044)
  tests/                       T2 suites run in the macOS CI virtual machine under the test identity
  fuzz/                        One cargo-fuzz target per parser; each records where it runs (SEC 7)
  Fixtures/compat/             One fixture vault and one backup set per released format version (SA 5.7 item 10)
  Vectors/                     Published test vectors: HKDF labels, statement encoding, slot D, value record, manifest, names, age, Bitwarden, Crockford, TOTP
  Packaging/                   Distribution XML, preinstall and postinstall, plist templates, designated requirements, entitlements per binary, uninstall tool resources
  scripts/                     build, reproduce, compare-unsigned, sign (release account only), checksums, sign-manifest, sbom, check-deps, check-linkage, check-allowlist, check-symbols, check-banned-apis, check-sqlcipher-source, expiry-calendar
  spikes/                      Phase 0 prototypes only (2.1); never depended on by crates/ or app/
  .github/workflows/           CI definitions (section 9)
  docs/                        Design documents; docs/format/ (published format document and label registry); docs/spikes/ (spike reports); docs/runbooks/ (release runbook, 9.6)
```

### 3.2 Rust crates and Swift modules

"Pure" means: no platform FFI and no macOS-only dependency, so the crate builds and runs its T1 tests on Linux as well as macOS (SA 3.13 item 5). Pure crates take bytes in and give typed values out, so fuzzed code equals shipped code (SEC 7). Every crate except `kexat-sys` sets `#![forbid(unsafe_code)]`.

**Rust crates (core, helper, CLI)**

| Crate | Kind | Contents | Architecture |
|---|---|---|---|
| `kexat-types` | Pure | Identifiers, guard levels, envelope types, the refusal and status vocabulary with exact messages and exit codes, limit constants, the clock trait | SA 4.5, 4.12, 3.13 item 3 |
| `kexat-wire` | Pure | Bounded reader (non-panicking, checked arithmetic), helper frame codec, socket frame codec, Crockford base32 codec, fixed-width field encodings | SA 4.3; ADR 0005; SEC 5.5 |
| `kexat-statement` | Pure | Approval statement format 1: deterministic CBOR encoder (core). The CBOR library needs its own ADR at M0 (ADR 0044). The app's Swift decoder is a separate implementation checked against the same vectors | SEC 5.4; ADR 0011 |
| `kexat-policy` | Pure | Check order steps 2 to 7 as decisions, grants, request lifecycle, popup queue, cut-off, token buckets, write limits, session table rules, lock state machine | SA 4.4, 7.1 to 7.4; SEC 4 |
| `kexat-parsers` | Pure | Parsers that run only in the helper: `fields`, `ssh`, `names`, `restore`, `manifest`, `http_resp` (fallback only), export envelope. `nm` and `webauthn` are out of the first release (PD-48) | SA 4.3; ADR 0004 |
| `kexat-ssh-rules` | Pure | ssh-agent message semantics and sign-time rules 1 to 11 as byte comparisons over helper output | SA 4.7; ADR 0022 |
| `kexat-crypto` | Pure | HKDF label registry, value seal, slot D inner layer, anchor MAC, operation digest, name tags, K_val wrap, log entry hash, password generator, TOTP, built only on the ADR 0045 crates | SEC 5; SA 5.2; ADR 0016, ADR 0045 |
| `kexat-import` | Pure | Bitwarden decryption (PBKDF2, Argon2id, HKDF-Expand, HMAC then AES-256-CBC) and item mapping; helper only | SA 4.3 `import`; SEC 5.1 |
| `kexat-sys` | Platform (macOS, Linux) | The one reviewed `unsafe` and FFI crate: the secret buffer (`zeroize` on drop plus `mlock`), sandbox entry, rlimits, audit-token read, code-signature check, `getpeereid`, socket node ACL, `statvfs`, `clonefile`, process facts for attribution, the pinned `loginwindow` predicate primitives, and the TLS FFI layer if the ADR 0020 amendment chooses Apple's TLS. Each exposes a safe interface | SEC 6; SA 3.1, 3.8, 7.4; ADR 0044 |
| `kexat-store` | Platform | SQLCipher through `rusqlite` with `bundled-sqlcipher`, runtime guard, schema, migrations, generation directories, `CURRENT` commit, writer queue with group commit, read pool, disk reserve | SA 5.3, 5.7; ADR 0013, 0035 |
| `kexat-log` | Platform | Hash chain, fixed-length refusal rows, pending-aggregate rows, refusal-row budget, segments, locked-period buffer, chain verification | SA 5.5; ADR 0014, 0038 |
| `kexat-backup` | Platform | ustar writer, manifest, segment files, names, retention (one snapshot after changes plus the last 30 daily copies, PD-53), deletion guards, pre-encryption check, pipeline self-test, age encryption with the age crate, rollback detection | SA 5.4, 5.6, 4.11; ADR 0015, 0017, 0045 |
| `kexat-egress` | Platform | Request construction from parts, header drop list, injection allowlist, scrubber, the HTTP and TLS client chosen by the ADR 0020 amendment (Proposed, decided at M0), the SA-D3 fallback engine if taken | SA 4.9; SEC 4.8; ADR 0020 |
| `kexat-ipc` | Pure | Message definitions per socket with fixed caps, `proto` constants and ranges | SA 4.1, 4.2, 4.5; ADR 0044 |
| `kexat-ipc-server` | Platform | Socket listeners, one admission rule per socket set before the first accept, peer admission by audit token and code signature (F1/SP-16, SA-D5), owner-uid check, per-connection tasks on the async runtime chosen by its own ADR at M0 | SA 4.1; ADR 0044, 0007 |
| `kexat-ipc-client` | Platform | Client connection to the agent socket with the core's identity pinned, per-call deadlines, `vault_unavailable` mapping | SA 4.1; ADR 0044 |
| `kexat-core` | Platform | The core and handlers for every socket, egress, ssh-agent server, owner actions, setup, unlock, rotation, status ring, logout lock built on the `kexat-sys` primitives | SA 3.1, 6, 7 |
| `kexat-mcp` | Pure | Hand-written MCP stdio server, both protocol eras, tools-only | SA 4.5; ADR 0018 |

**Swift modules (app only)**

| Module | Kind | Contents | Architecture |
|---|---|---|---|
| `AppChannel` | macOS | Owner socket client with the core's identity pinned, per-call deadlines, `vault_unavailable` mapping, frame codec matching `kexat-ipc` | SA 4.1, 4.2; ADR 0044 |
| `AppStatement` | macOS | Fixed-template decoder of approval statement format 1 for rendering, checked against the `Vectors/` statement vectors | SEC 5.4; ADR 0011 |
| `AppSecretBuffer` | macOS | `~Copyable` buffer with `mlock` and `memset_s` for view and copy; the one Swift `unsafe` site (see M1 entry) | SEC 6 |
| `DeviceKeys` | macOS | The `DeviceKeys` protocol only | SA 3.3, 3.13; ADR 0036 |
| `DeviceKeysSecureEnclave` | macOS | Secure Enclave and LocalAuthentication implementation; release app only | SA 3.3; ADR 0009 |
| `DeviceKeysSoftware` | macOS, test only | Software key implementation for the test identity; test bundles only | SA 3.13; ADR 0036 |

**Linux note.** Linux T1 covers every pure crate. That includes `kexat-crypto` and `kexat-import`, because the ADR 0045 crates are Rust code with no platform dependency (F2/S-5 confirms this for the resolved set), so DP-12's test-only crypto stand-in is no longer needed. Platform crates run T1 on macOS; the Swift modules run their tests on macOS.

### 3.3 Executables and what each links

| Executable | Process (SA) | Links | Must never link |
|---|---|---|---|
| `kexatd` | Core daemon (3.1) | `kexat-core` and its dependencies, SQLCipher through `rusqlite` | `kexat-mcp`, `kexat-import`, `kexat-parsers`, Argon2 |
| `kexat-parse` | Parser helper (3.2) | `kexat-parsers`, `kexat-import`, `kexat-wire`, `kexat-types`, `kexat-sys` | `kexat-store`, SQLCipher, `kexat-crypto`, `kexat-policy`, `kexat-ipc-server`, `kexat-core` |
| `kexat` | MCP shim and CLI (3.5) | `kexat-mcp`, `kexat-ipc-client`, `kexat-ipc`, `kexat-types`, `kexat-sys` | `kexat-store`, SQLCipher, `kexat-crypto`, `kexat-policy`, `kexat-log`, `kexat-backup`, `kexat-parsers` |
| `kexat-uninstall` | Uninstall tool (6.19) | `kexat-types`, the Rust standard library | Everything else |
| `Kexat.app` | Owner app (3.3) | `AppChannel`, `AppStatement`, `AppSecretBuffer`, `DeviceKeys`, `DeviceKeysSecureEnclave` (no Sparkle, ADR 0041) | Any Rust crate (no FFI between app and core, ADR 0044), any third-party package, `DeviceKeysSoftware` |
| `age` (Go reference) | Not shipped: test cross-check only (ADR 0045). Ships as the age child only if the F5/SP-6 fallback is taken (SA 3.10) | Go source in `third_party/age` with vendored modules | Anything else |

### 3.4 Dependency rules

1. Pure crates depend only on other pure crates, the Rust standard library and allowlisted crates with no platform code.
2. `kexat-core` is depended on only by `kexatd`. No crate depends on an executable.
3. SQLCipher links only into `kexatd`. Argon2 links only into `kexat-parse`.
4. `DeviceKeysSoftware` links only into test bundles. CI fails if any of its symbols appears in a release artifact (SA 3.13 item 1).
5. Agent-runnable binaries (`kexat`) and the app hold no vault keys and link no storage, policy or key-hierarchy code.
6. The only Rust `unsafe` and FFI code is in `kexat-sys`; every other crate sets `#![forbid(unsafe_code)]` (SEC 6, AGENTS.md section 7.1). The only Swift `unsafe` code is in `AppSecretBuffer`. A further `unsafe` site needs an ADR.
7. Rust runtime crates come only from the ADR 0044 allowlist (the ADR 0045 crypto set, `rusqlite` with `bundled-sqlcipher`, `libc`), each pinned, with reason, second reviewer and licence check; any other crate (async runtime, HTTP and TLS client, CBOR, and any primitive ADR 0045 does not list) needs its own ADR. Proc macros and `build.rs` of every dependency are audited; no build-time code is fetched from outside the repository; cargo-deny and cargo-vet run in CI. The Swift app uses no third-party package.
8. These rules are checked by `scripts/check-deps` (`cargo metadata` graph), cargo-deny, cargo-vet, and `scripts/check-linkage` and `scripts/check-symbols` (built artifacts) on every pull request.

### 3.5 Build scripts and outputs

- `scripts/build` builds every target for arm64 with the pinned Rust toolchain, the pinned Xcode, SDK and Swift versions, `cargo build --locked --offline` from `vendor/`, path remapping (`--remap-path-prefix`, `-file-prefix-map`), `SOURCE_DATE_EPOCH`, and no embedded timestamps (OPE-05). Command-line executables embed an Info.plist section with `CFBundleIdentifier` and `CFBundleVersion`, so the requirement's version clause can be evaluated (SA 4.1; F3/S4 decides whether it works for tools).
- `scripts/package` assembles the payload tree with the owners and modes of SA 11 and builds an unsigned `.pkg` component and distribution.
- `scripts/sign`, `scripts/checksums` and `scripts/sign-manifest` run only on the release Mac (section 9).
- Two identities are built from one source tree: production (`<id>`, ad hoc signed, PD-47) and test (`<test-id>`, different role accounts, install root, plists, socket paths; ad hoc signed). The identity is a build setting; no runtime "test mode" exists (SA 3.13).

---

## 4. Component work packages

Twelve work packages, of which WP-5 and WP-6 are out of the first release (PD-48). Four of them are crates inside the core process, not separate processes: **ssh-agent (WP-7)**, **crypto (WP-10)**, **storage and migrations (WP-11)** and **log (WP-12)**. They are separate packages so they can be built and reviewed in parallel, but they run inside `kexatd`. WP-1, WP-2, WP-4, WP-7 to WP-12 are Rust; WP-3 is the Swift app (ADR 0044). Acceptance criteria tied to a decided PD are built to the decided PD text; a criterion tied to a still-open item (an open question in PRD section 21) is built to SA as written, and the answer may change the criterion text, not the build.

### WP-1 Core (`kexatd`)

- **Responsibilities.** The only enforcement point: the lock state machine (locks on restart, logout, crash and update only, PD-52), check order, grants, popup queue and request lifecycle, cut-off, sessions and attribution, statement minting and signature verification, egress engine for `http_request`, TOTP, owner actions, setup and unlock orchestration, logout lock, floors and anchors, degraded state and liveness, helper pool, status ring, socket listeners and peer admission. Never shows UI or prompts.
- **Implements.** SA 3.1, 3.13 item 3 (clock seam), 4.1, 4.2 (core side), 4.4, 4.5 (core side), 4.9, 4.12, 6.2 to 6.8, 6.11, 6.12, 6.16, 6.18, 6.20, 7.1 to 7.4, 8, 10.
- **Data entities.** Vault, trust anchors, item, item version, place of use, session, approval record, cut-off state, agent write counters; memory-only grants, popup queue, statement store (SA 5.1).
- **Security requirements.** SEC 1 (INV-01 to INV-08), SEC 3, SEC 4.1 to 4.6, 4.8, 4.9, SEC 5.4, SEC 6, SEC 7, SEC 10. Non-panicking input everywhere on agent-reachable paths (ADR 0005). No `println!`, `eprintln!` or `dbg!`; operational logging only through the one logging interface of SA 10, with secrets never formatted.
- **Acceptance criteria.** AC-01, AC-02, AC-03, AC-04 (core part), AC-05, AC-06, AC-07, AC-08, AC-09 (as amended by PD-29, formerly OQ-29: approval survives a screen lock; Ask request while locked with no live approval is refused at once with `owner_away`), AC-10, AC-11, AC-12, AC-13, AC-14 (refusal part), AC-15, AC-16, AC-17, AC-19 (core part), AC-36, AC-37, AC-39 (A-14 settled by design), AC-40, AC-41, AC-42, AC-43 (PD-40, formerly OQ-42: immediate `touch_id_unavailable` refusal when the Mac reports no biometric hardware), AC-45, AC-48, AC-50, AC-51, AC-57. AC-20, AC-21, AC-22, AC-46 and AC-47 are out of the first release (PD-45 c, PD-48).
- **Depends on.** WP-10, WP-11, WP-12, WP-2 (helper jobs). Spikes: SA/S-1, F1/SP-16, F3/S4, F4/S3, F2/S-6 (or SA/S-3), F4/S2, F2/S-2, F1/SP-9, F1/SP-10, TM/SP-26. Decision points: DP-1 (IND-06), DP-2 (IND-07), DP-5 (SA 6.20 count), DP-6 (ADR 0028 numbers). ADRs owed at M0: async runtime, HTTP and TLS client (ADR 0020 amendment), CBOR (ADR 0044).

### WP-2 Parser helper (`kexat-parse`)

- **Responsibilities.** Parse every agent-reachable byte stream in a sandboxed, socket-activated process under its own role account, one process per job, and return flat length-prefixed results. Jobs: `fields`, `ssh`, `import`, `names`, `restore` (DP-1), `manifest` (DP-3), and `http_resp` only if the SA-D3 fallback is taken. `nm` and `webauthn` are out of the first release (PD-48).
- **Implements.** SA 3.2 (launch shape SA-D2, granularity SA-D9, caps, timeouts), 4.3.
- **Data entities.** None stored.
- **Security requirements.** SEC 7 (sandbox, zero rlimits, uid separation, mutual `getpeereid` checks, fuzzing with zero crash budget and recorded fuzz location), SEC 6 (import plaintext handling), TB-05, TB-14.
- **Acceptance criteria.** AC-15 (field parsing for egress), AC-18 (ssh message parsing), AC-30, AC-49 (import job).
- **Depends on.** WP-1 for the core side of the helper protocol; it links no WP-10 or WP-11 code (3.3). Spikes: SA/S-2, TM/SP-28, F2/S-1, F5/SP-8. Decision points: DP-1 (whether the per-session `fields` job stays), DP-9 (FND-02 fallback), DP-13 (helper protocol version placement). The import primitives (PBKDF2, Argon2id, HMAC, AES-256-CBC) need crates admitted under ADR 0044 and ADR 0045 before the `import` job starts. Definition of done includes the fuzz location of each parser.

### WP-3 App (`Kexat.app`, Swift)

- **Responsibilities.** Owner-session work: the two Secure Enclave keys behind `DeviceKeys`, unlock, popups rendered only from statement bytes, the Kexat window (list, log, settings, owner actions, view and copy, status page, habituation counts, guided sorting), setup and restore screens including the quiet phase and environment checks, backup courier with the "make sure this folder syncs" warning (PD-53), destination listing and hourly re-list, informational update notices, uninstall screen, diagnostics export. Talks to the core only over the owner socket (ADR 0044).
- **Implements.** SA 3.3, 3.4, 3.13 (seam), 4.2 (app side), 5.6 (hostile destination files), 6.2, 6.3 steps 2 to 4 and 9, 6.5 steps 4 and 5, 6.13 step 4, 6.14 to 6.17, 6.19 steps 1 and 3, 6.20, 10.
- **Data entities.** Secure Enclave key references, confined as spike F1/SP-14 establishes (no Team ID access group, PD-47); nothing else of security value.
- **Security requirements.** SEC 3 (access-group limits), SEC 4.4 (owner actions, one Touch ID per change, digest code shown), SEC 4.10 (quiet setup, owner-setup checks), SEC 5.4 (popup text rules, non-activation delay, queue count), SEC 6 (app hygiene, concealed pasteboard, 90-second clear, views hidden from assistive technology), SEC 7 (hardening, no scripted entry points, `O_NOFOLLOW` and `fstat` checks).
- **Acceptance criteria.** AC-04 (Touch ID only, no click button), AC-05, AC-06 (rendering), AC-12 (alert and resume), AC-14 (owner window part), AC-24 (restore version), AC-26, AC-27 (PD-32, formerly OQ-33; build to SA 6.2), AC-29, AC-31, AC-43 (owner guidance), AC-44, AC-53.
- **Depends on.** WP-1 owner socket, WP-8 courier contract. Spikes: F1/SP-1, F1/SP-14, F1/SP-16, F1/SP-2, F1/SP-3, F1/SP-7, F1/SP-4, F1/SP-8, F1/SP-13, SA/S-5, SA/S-6, SA/S-9 (void for the first release, PD-47; carried by F1/SP-14 and F3/S7), F3/S13, F5/SP-4, TM/SP-25. Decision points: DP-2, DP-3 (both ruled).

### WP-4 CLI and MCP shim (`kexat`)

- **Responsibilities.** One signed Rust binary. `kexat mcp` is the hand-written MCP stdio server (both eras, tools-only, no elicitation, logs to stderr). Every other subcommand is the CLI. Converts inputs to the common envelope; holds no secrets except a handed-over value in flight; returns `vault_unavailable` on deadline or connection failure; `client_outdated` handling; `kexat run` child injection; `kexat doctor` diagnostics export without the core.
- **Implements.** SA 3.5, 4.1 (client side, deadlines), 4.5 (tools and merged contract), 4.6 (CLI), 4.12 (codes and exit codes), 6.11, 10 (diagnostics export).
- **Data entities.** None.
- **Security requirements.** SEC 3 (identity is a filter, not a principal), SEC 6 (CLI wipes handed-over value before waiting), SEC 7 rules for all Kexat binaries (no writes to caller-chosen paths, no archive extraction, no updater), values never in argv.
- **Acceptance criteria.** AC-02, AC-15, AC-19 (`kexat run` and `reveal` labelling), AC-23, AC-28, AC-36, AC-61 (diagnostics export works with the core stopped and carries no secret; FR-51, PD-41).
- **Depends on.** WP-1 agent socket. Spikes: F2/S-4, F4/S1, F3/S11, TM/SP-27, F3/S4.

### WP-5 Native host

- **Out of the first release** (PD-48, ADR 0046). The native messaging host is not built; its design (SA 3.6) is kept for the roadmap.

### WP-6 Extension (MV3)

- **Out of the first release** (PD-48, ADR 0046). The browser extension, website fill, signup password fill and passkey override are not built; their designs (SA 3.7, 4.8, 6.9, 6.10) are kept for the roadmap.

### WP-7 ssh-agent (crate in the core)

- **Responsibilities.** Serve `run/ssh/agent.sock` with the node ACL and `getpeereid` check; `REQUEST_IDENTITIES`, `SIGN_REQUEST`, `EXTENSION` (`session-bind@openssh.com`, `query`); everything else `SSH_AGENT_FAILURE`; bind-required signing with sign-time rules 1 to 11; one bind per connection, poison on failure; same handling while locked; RSA never agent-usable; at most 8 signs per connection; per-connection helper job released after 60 seconds idle; "SSH busy" notice; reasons for `kexat why`.
- **Implements.** SA 3.8, 4.7, 6.8.
- **Data entities.** Item (SSH key kind, owner-only flag), item version (sealed private key), place of use (SSH host plus recorded host key and trust source).
- **Security requirements.** SEC 3 (SSH server row), SEC 4.6 (sign limits), SEC 5.1 (Ed25519 with the ADR 0045 crates; ECDSA P-256, P-384 and P-521 signing needs crates that ADR 0045 does not list, admitted by an ADR 0045 amendment before WP-7 starts; no SHA-1 RSA), SEC 11.1 SSH claim wording.
- **Acceptance criteria.** AC-18.
- **Depends on.** WP-1, WP-2 `ssh` job, WP-10, WP-11. Spikes: F3/S9, F2/S-1, TR/SP-27; production gate F4/S4.

### WP-8 Backup and age

- **Responsibilities.** Snapshot and segment files: one snapshot after changes plus the last 30 daily copies, with no separate hourly log-delta files (PD-53, ADR 0015 amendment); manifest and HMAC; padding; names and tags; supersession markers; pre-encryption check; pipeline self-test; setup restore test; optional owner restore drill; age encryption and decryption with the age crate in the core, cross-checked in tests against the pinned Go reference binary (ADR 0045), and the post-encrypt header check; courier queue bound; retention and deletion guards; rollback detection at unlock with the 3-second name check; restore on a new Mac; recovery-key re-issue as full rotation; the published emergency decrypt script.
- **Implements.** SA 3.10, 4.11, 5.4, 5.6, 6.13, 6.14, 6.15, as amended by PD-53.
- **Data entities.** Backup record, log segment (ciphertext hash), Vault (recipient, K_auth, wrapped K_val, K_name current and retired, backup places).
- **Security requirements.** SEC 2 TB-07, TB-12; SEC 5.1 (age, HMAC), SEC 5.2, 5.3 (what re-issue and restore rotate); SEC 7 (hostile destination files, age decrypt path fuzzed with hostile files); SEC 11 backup claims and their limits.
- **Acceptance criteria.** AC-31, AC-32, AC-33, AC-34, AC-35.
- **Depends on.** WP-10, WP-11, WP-12, WP-3 courier, WP-2 `names` job. Spikes: F5/SP-4, F5/SP-6, TM/SP-29 (only with the F5/SP-6 fallback), F5/SP-11; production gate F5/SP-7.

### WP-9 Installer and update

- **Responsibilities.** The `.pkg`: distribution, preinstall `bootout`, idempotent postinstall with the role-account marker table, install tree with owners and modes, three plists, `SpawnConstraint`, LaunchAgent start rule; `kexat-uninstall` with exactly two modes; update notices from the core-fetched, Ed25519-signed manifest (fetch, signature check before any parse, `manifest` helper job, high-water mark, notice) with the anti-phishing text (ADR 0041); peer floor and core floor constants per release; protocol range policy; access-group chain entitlements; release notes listing tested macOS versions.
- **Implements.** SA 3.4, 3.11, 4.1 floors, 6.1, 6.17, 6.19, 11.
- **Data entities.** `.accounts` marker; `floor.hint` and `owner.hint` written by the core but read by postinstall rules.
- **Security requirements.** SEC 8 (supply chain), SEC 9 (update security), SEC 7 (rules for all Kexat binaries), SEC 11.2 ("one administrator approval" never unqualified).
- **Acceptance criteria.** AC-27 (install hand steps; PD-32, formerly OQ-33), AC-38 (network observation includes the core's manifest fetch), AC-55, AC-56, AC-58 (as amended by PD-55), AC-60 (uninstall, both modes; FR-50, PD-41).
- **Depends on.** All binaries exist. Spikes: F3/S1, F3/S2, F3/S3, F3/S5, F3/S7, F3/S12, F3/S15 (ADR 0049, Proposed), SA/S-5, SA/S-9 (void for the first release, PD-47; carried by F1/SP-14 and F3/S7), TR/SP-36, F5/SP-9; production gate SA/S-8. Decision point: DP-3 (IND-08 and FND-08).

### WP-10 Crypto (crate in the core; statement vectors shared with the app)

- **Responsibilities.** The HKDF label registry and every derivation of SA 5.2; slot D (inner ChaCha20-Poly1305 with per-unlock K_e, outer sealed to the unlock public key); value seal with AAD; anchor MAC; operation digest; name tags; K_val wrap; log entry hash; statement encoding; constant-time comparisons with `subtle`; Crockford codec; password generation by rejection sampling; TOTP; published vectors and the format document. Built only on the ADR 0045 crates; any primitive ADR 0045 does not list needs an ADR 0045 amendment first.
- **Implements.** SA 5.2, 5.3.2 (two-phase slot rotation), 6.3 steps 5 and 6, 6.16; SEC 5.1 to 5.8.
- **Data entities.** Vault (key epoch), trust anchors (anchor MAC), item version (sealed payload).
- **Security requirements.** SEC 5 in full; SEC 6 (secret buffer); ADR 0033 (no custom cryptography), ADR 0042 (internal review replaces the external review gate) and ADR 0045. Reviewed crates are frozen by path and hash after the review (OPE-09); any change needs a recorded delta review.
- **Acceptance criteria.** AC-04 (signature verification), AC-34, AC-35 (rotation), AC-42 (no key until Touch ID), AC-54.
- **Depends on.** Nothing above it. Spikes: F1/SP-3, F1/SP-6, SA/S-6, F5/SP-10, F5/SP-11 (both passes), F2/S-2.

### WP-11 Storage and migrations (crate in the core)

- **Responsibilities.** SQLCipher build through `rusqlite` with `bundled-sqlcipher` and runtime guard; schema for every entity; append-only versions and tombstones; generation directories with the atomic `CURRENT` commit; staged multi-step operations; start-up rule; per-unlock two-phase slot write with `pending_epoch`; forward-only migration with snapshot first, verified commit and floor last; crash-loop counter in `state/`; disk reserve; compatibility corpus; Time Machine exclusion; the documentation of residual copies (AC-59).
- **Implements.** SA 5.1, 5.3, 5.3.1, 5.3.2, 5.7, 8 (storage rows), 9.
- **Data entities.** All persisted entities of SA 5.1 (section 6).
- **Security requirements.** SEC 5.1 (SQLCipher settings, value seal), SEC 5.8 (anchor MAC written in the same transaction as each policy change), SEC 10 (never logged), SEC 11.2 ("secure deletion" never claimed).
- **Acceptance criteria.** AC-24, AC-49 (Never fields intact), AC-52, AC-59. AC-22 is out of the first release (FR-26 deferred, PD-48).
- **Depends on.** WP-10. Spikes: F5/SP-1, F5/SP-2, F5/SP-3, F1/SP-6, TM/SP-26, F3/S3; production gate SA/S-7. Decision point: DP-4 (REL-17 local verified copy).

### WP-12 Log (crate in the core)

- **Responsibilities.** Hash-chained entries with fixed-width outcome fields; fixed-length refusals; refusal aggregation and success aggregation through pending-aggregate rows outside the chain; vault-wide refusal-row budget; group commit with log-before-act per request and the 5-second `storage_error` bound; segments closing monthly or at 64 MiB; locked-period buffer; verification at segment close and at unlock; size notices; `clear_log_archive`; habituation counts for the status page.
- **Implements.** SA 5.5, 4.4 step 8, 10.
- **Data entities.** Log entry, log segment, pending-aggregate rows (section 6).
- **Security requirements.** SEC 10 (what is and is never logged; indistinguishability; limits stated), SEC 4.6 (refusal budget).
- **Acceptance criteria.** AC-07 (log part), AC-10 (log part), AC-23, AC-25, AC-52 (log part).
- **Depends on.** WP-11, WP-10. Spikes: F5/SP-3; production gate F4/S7 with the F5/SP-2 database-growth test. Decision points: DP-6 (numbers), and the PD-36 reading (formerly OQ-38; aggregation) built as SA describes; numbers stay provisional until F5/SP-3 (PD-38).

---

## 5. Interface contracts summary

The normative text lives in SA and SEC. This table points to it and states the versioning rule. A Build agent that needs a field, a message or a code reads the cited section; it never invents one.

| Contract | Normative section | Producer and consumer | Versioning rule |
|---|---|---|---|
| Socket peer admission | SA 4.1 (SA-D5) as amended by ADR 0044, ADR 0007 | Core sockets; app, `kexat` | Code identity from the peer audit token (F1/SP-16) plus peer floor plus `proto` range per socket. Each socket supports the current and the previous `proto` (OPE-11). A bump ships first in a release that accepts both. Peer floor rises only on a security fix in a client binary. |
| Owner socket | SA 4.2 as amended by ADR 0044 | Core (Rust) and app (Swift) | `proto` as above. Frame encoding as SA 4.2 defines, with fixed caps, implemented twice (`kexat-ipc`, `AppChannel`) and checked against one set of vectors. New messages are added; existing message fields are never repurposed. |
| Agent envelope on the agent socket | SA 4.5 (envelope), 4.4 (check order) | `kexat` and core | Envelope field `v` plus socket `proto`. `principal` reserved. |
| MCP tools | SA 4.5 (merged tool contract) | `kexat mcp` and MCP clients | Both MCP protocol eras (pre 2026-07-28 and 2026-07-28). Tool additions and new optional inputs are allowed in a minor release; removing or renaming a tool or input, or changing a result shape, needs an ADR 0018 amendment and a `proto` bump. |
| CLI | SA 4.6 | `kexat` and shells | Command names, flags, JSON envelope on stdout and exit codes are stable. Same change rule as MCP tools. |
| Refusal and status vocabulary | SA 4.12 | Core, `kexat`, app | Codes, exact messages and exit codes are normative and identical across faces. Changing a message or code needs an SA amendment; adding a code needs SA and the PD-10 check (a new code must not distinguish Never from empty). |
| Helper frames | SA 4.3, ADR 0004 | Core and `kexat-parse` | Both ship in one `.pkg` and preinstall stops both daemons, so core and helper must match exactly; the version tag is carried in the `job` frame (DP-13) and a mismatch is refused as a helper failure. Unknown tags are refused. Caps fixed by SA 4.3. |
| Native messaging and extension | SA 4.8.1 | Out of the first release (ADR 0046) | Roadmap only. |
| ssh-agent | SA 4.7, RFC 9987, OpenSSH `session-bind@openssh.com` | `ssh` clients and core | External protocol; no Kexat versioning. Message set fixed by SA 4.7; anything else `SSH_AGENT_FAILURE`. |
| Blind HTTP egress | SA 4.9.1 to 4.9.4; SEC 4.8 | Core and upstream hosts | Not a versioned interface; limits are starting values (section 11). |
| age encryption | SA 4.11, ADR 0015, ADR 0045 | Core (age crate); Go reference binary in tests | Crate pinned by version and checksum in `Cargo.lock`; output cross-checked against the pinned Go reference per release. If the F5/SP-6 fallback is taken, the age child shape of SA 4.11 applies. |
| Approval statement | SEC 5.4, ADR 0011 | Core (Rust) encodes; app (Swift) decodes for display and signs | `format` integer (currently 1). Both implementations pass the same vectors. A new format is a new ADR plus internal cryptography review (ADR 0042); the app rejects unknown prefix, format or kind. |
| Backup and file formats | SA 5.4 (snapshot, segment, marker, names) as amended by PD-53, 5.7 | Core, restore on any later build | Every format carries a version. Forward-only; a build reads every format released in the previous 12 months (SA 5.7 item 8). Compatibility corpus in CI. |
| HKDF label registry | SA 5.2, SEC 5.1, ADR 0016 | Core, published format document | Labels end in `/v1`. A new derivation adds a label; an existing label never changes meaning. |
| Gateway (day two) | SA 4.10, ADR 0021 | Not built in release one | Contract only. |

---

## 6. Data model and migrations

### 6.1 Entities

From SA 5.1. One SQLCipher database per committed generation, plus closed log segment databases in the same generation (SA 5.3). All identifiers are 128-bit random values from the system CSPRNG (`getrandom`, ADR 0045). Every derivation from MK and every AAD includes the vault id (NFR-06, SEC 5.5).

| Entity | Key fields | Constraints |
|---|---|---|
| Vault | vault id, schema version, key epoch, owner uid, backup recipient, K_auth, wrapped K_val, current and retired K_name, backup places, agent write limits L-1 to L-3, Remote Login setting | Exactly one row. Key epoch only increases. |
| Trust anchors | approval public key and `key_id`, unlock public key, access-group version, owner uid, peer floor, core floor, slot epoch, `pending_epoch`, biometry domain-state hash, policy digest, sequence and hash of the latest policy-change log entry, verified heads of closed segments, anchor MAC | Exactly one row. Written only in the same transaction as a policy change and its log entry (SEC 5.8). Verified after every unlock before any approval or slot write; any mismatch fails closed. |
| Item | item id, type, name, guard level, hand-over switch, current version id, created by, status, fill match mode (unused until fill returns, PD-48), extra hosts, injection header and prefix, owner-only flag | Guard level is one of Free, Ask, Never; default Ask for every new item (AC-01) except imported cards, notes and identities (Never, AC-49). Status is active, pending owner confirmation, or deleted. A deleted item is a tombstone: no payloads, invisible to agents (SA 6.20). Injection header and prefix pass SEC 4.8 at write time. RSA SSH keys carry owner-only and are never listed to agents. |
| Item version | version id, item id, number, created at, origin, state, creating session, sealed payload, agent-exposed flag and the log entry that set it | Unique (item id, number). Append-only: rows are never deleted; the only updates are state transitions (current, pending generated, not confirmed, cleared) and clearing the payload to empty on `clear_versions` or `delete_item`. Enforced by triggers. Sealed payload format byte `0x01`, AAD per SEC 5.1. |
| Place of use | place id, item id, kind, exact host or host list, SSH host plus recorded host key and trust source, status, approving log entry | Hosts stored as lowercase ASCII or punycode, exact (PD-25: one exact API host chosen by the owner, no subdomains). Status is owner-set, agent-supplied pending, imported not yet confirmed, or approved. Unapproved places are invisible at check step 5. |
| Session | session id, reported program identity, root pid and start time, parent chain summary, audit session id, console flag, started, ended | Labels only (PD-03). |
| Approval record | approval id, request id, session, item, kind, statement hash, signature, given at, grant end | Append-only. Live grants are memory only. |
| Cut-off state | consecutive no-yes count, active flag, sessions that asked | One row. |
| Log entry | sequence, time, actor, event type, fixed-width outcome fields, aggregation count with first and last times, approval reference, agent text (capped, untrusted), previous hash, entry hash | Insert-only (trigger). Sequence strictly increasing. Refusal rows have identical length whatever the outcome (SA 5.5). Never contains a value. |
| Pending aggregate | window key, count, first and last times | Outside the chain. Sealed into the chain when its window closes, at start and on restore (SA 5.5). |
| Log segment | segment id, first and last sequence, head hash, state, ciphertext SHA-256 of its backup file | Closed segments are read-only files `log-<n>.db`. |
| Backup record | file name, kind, epoch, log count, ciphertext SHA-256, size, written at, per-destination acknowledgements, restore-tested at | Drives warnings, retention and the content-swap check. |
| Agent write counters | rolling 24-hour count, retained agent-originated records and bytes | Checked at step 2 for write operations (L-1 to L-3). |

Memory only, never persisted: grants, popup queue, statement store, helper jobs, gateway tokens (day two).

Outside the database (SA 5.3): `CURRENT`, `slot_d.bin`, `floor.hint`, `owner.hint` in the generation; `tmp/`, `state/` and `reserve` outside it. Slot L does not exist (PD-45).

### 6.2 Format versions

Each is a constant in code with its own version number: database schema, backup manifest, segment format, name format, statement `format`, helper protocol, each socket's `proto`. The format document in `docs/format/` lists the current value of each and the history.

### 6.3 Migration strategy

Normative: SA 5.7 and ADR 0035. In short, for the Build agent:

1. Migrations are forward-only, numbered functions from schema N to N+1. A build never writes an older format. A bad release is fixed by a higher build.
2. A migration runs after unlock, after the old generation's anchors verify, before `unlocked`. Agents get `vault_locked` meanwhile.
3. Snapshot first through the normal backup path. If the snapshot cannot be produced, the migration does not start and the core enters `degraded` ("cannot back up before upgrading").
4. The migrated database is built in a new generation by `sqlcipher_export` plus the migration steps; closed segments are cloned with `clonefile`. Verify `integrity_check`, row counts per entity, the canary, the log head and the anchor MAC, then commit with the `CURRENT` rename.
5. Raise the core floor only after the commit. Keep the pre-migration generation until the first post-migration snapshot passes its pre-encryption check and is acknowledged.
6. A failed verification deletes the new generation and enters `degraded` ("migration failed", naming the build to reinstall). Three unlock attempts in 10 minutes that end with the core exiting give `degraded` ("this build cannot open your vault") and no further Touch ID requests.
7. Restore of an older format builds the restored generation in its own format and then runs steps 4 to 6.
8. Every migration ships with a fixture in `Fixtures/compat/` for the format it reads; the corpus restore and migrate run in T2 for every release and is a release gate.
9. The move to SQLCipher 5.x final is a migration of this kind (`sqlcipher_export` into a new generation).

---

## 7. Milestones

### 7.1 Sequence

| Milestone | Scope | Entry criteria | Exit criteria |
|---|---|---|---|
| **M0 Phase 0 spikes** | Wave 1 and Wave 2 rows of the first release (section 2); the ADRs owed from them: async runtime, HTTP and TLS client (ADR 0020 amendment), CBOR library (ADR 0044) | Section 2.2 | Section 2.7 |
| **M1 Foundations** | Repository layout (section 3); CI with T1 on macOS and Linux and the T2 macOS virtual machine; Cargo workspace with vendored crates, cargo-deny and cargo-vet; SQLCipher through `rusqlite` with the source check; the Go age reference for test cross-checks; ALLOWLIST; dependency, linkage, symbol and banned-API checks; LICENSE and the DCO sign-off check (PD-55); production and test identities as build settings; `kexat-types`, `kexat-wire`, `kexat-sys`, `kexat-statement`, `kexat-crypto` with vectors; the app's `AppStatement` against the same vectors; format document skeleton | Foundational design approved under CON-07 (met: PD-44, 2026-12-07); DP-7 closed; every Wave 1 row resolved, including F1/SP-14 (ADR 0043: pass, or maintainers have chosen between paying and a stated weaker guard and SEC 11.2 says so) and F1/SP-16 (ADR 0044); the async runtime, HTTP and TLS client and CBOR ADRs accepted; the slot D crate (P-256 key agreement and AES-GCM, a gap ADR 0045 lists as not covered) named by an ADR 0045 amendment or a new ADR before F1/SP-3 runs (RISK_REGISTER R-44); the second `unsafe` site (`AppSecretBuffer` in the Swift app) recorded in an ADR; F5/SP-11 design pass (internal cryptography review, ADR 0042) with no blocking finding; F5/SP-10 passed; F2/S-5 passed | CI green; two separate CI builds of the skeleton compare equal unsigned; every vector in `Vectors/` passes in both the Rust and the Swift implementation where both exist; dependency rules (3.4) enforced on pull requests |
| **M2 Install, transport and helper** | WP-9 package, postinstall, marker table, plists, `SpawnConstraint`, uninstall tool skeleton; WP-1 sockets, admission, deadlines, `uninitialized`, `locked` and `degraded` states, status ring; WP-2 launch shape, frames, sandbox, `fields` and `names` jobs; WP-4 and WP-3 minimal clients (`hello`, `status_request`, `kexat session` returning `vault_locked`) | M1 exit; Wave 2 rows for transport and helper resolved (F3/S4, F3/S9, F3/S2, SA/S-2, TM/SP-28, F2/S-1 P0); DP-13 ruled | T2: install, uninstall in both modes, reinstall, postinstall fault injection (SA/S-8 first pass); F3/S4 matrix and F1/SP-16 cases as T2 regressions; helper frame decoder fuzzed with zero crashes; no TCP listener anywhere |
| **M3 Keys, storage, log, setup and unlock** | WP-10 complete; WP-11 schema, generations, staged operations, two-phase slot rotation; WP-12 chain, refusal rows, group commit, segments; WP-3 `DeviceKeys`, setup screens for hand steps 3 and 4, quiet phase, environment checks, unlock; WP-8 snapshot, age encryption and courier sufficient for the setup restore test; WP-1 unlock, anchors and anchor MAC, logout lock | M2 exit; Wave 2 key and storage rows resolved (F1/SP-4, F1/SP-6, TM/SP-26, F1/SP-8, F1/SP-9, F1/SP-10, F1/SP-13, SA/S-6, F5/SP-1, F5/SP-2, F5/SP-3 P0, F5/SP-4, F5/SP-6, and TM/SP-29 if the F5/SP-6 fallback is taken) | On T3: setup through SA 6.2 step 9 with a verified restore test; unlock lifecycle cases of F1/SP-9 and F1/SP-10 pass on the product; SA/S-7 for setup and slot rotation; TM/SP-26 as a T2 regression; AC-29, AC-31, AC-42, AC-54, AC-56 pass |
| **M4 Agent surface and approvals** | WP-1 full check order, grants, request lifecycle, popup queue, cut-off, use-rate buckets, write limits, `http_request`, `create_secret`, `set_value`, `confirm_change`, `reveal`, `kexat run`; WP-4 MCP and CLI complete; WP-3 popups, owner actions of SEC 4.4 and SA 6.20, view and copy, status page; WP-12 aggregation and refusal budget | M3 exit; F2/S-6 (or SA/S-3) resolved; F4/S1, F2/S-4, F4/S3, TM/SP-27, F4/S2 `http_request` corpus ready; DP-1, DP-2, DP-5, DP-6 ruled | F4/S7 passes on the product (production gate); F4/S2 `http_request` corpus passes; F2/S-2 passes on the product; F1/SP-12 report published internally (no claim); AC-01 to AC-17, AC-19, AC-23 to AC-26, AC-36, AC-37, AC-39 to AC-45, AC-48, AC-50 to AC-53, AC-57 pass in their tier |
| **M5 SSH** | WP-7 and the `ssh` helper job | M4 exit (grants and check order); F3/S9, TR/SP-27 resolved; the ECDSA signing crates admitted (ADR 0045 amendment) | F4/S4 passes on the product (production gate, including the differential test and fuzzing); AC-18 passes |
| **M6 Browser** | **Out of the first release** (PD-48, ADR 0046). No browser work is built; the milestone ID is kept and not reused | n/a | n/a |
| **M7 Import, recovery, update and lifecycle** | WP-2 `import` job and setup step 10; guided sorting; WP-8 segments, retention, deletion guards, rollback detection, content-swap check, restore on a new Mac and on this Mac after a fingerprint change or missing keys, recovery-key re-issue, optional restore drill, emergency decrypt script; WP-9 signed-manifest update notices, floors, access-group chain, migration framework with the compatibility corpus; uninstall complete; diagnostics export | M4 exit; F5/SP-8, F3/S7 resolved; F3/S15 resolved, or maintainers have ruled through PRD section 21 that the hand check stays the only check (ADR 0049); SA/S-9 is void for the first release (PD-47), and its key-survival and old-build parts are resolved in F1/SP-14 at M1 entry; the import crates admitted (ADR 0044, ADR 0045); DP-3, DP-4 ruled | F5/SP-7 drill passes on the owner's Mac and a clean virtual machine guest (the real two-Mac drill is deferred, 2.2 item 4); SA/S-7 for every staged operation; SA/S-8 final; F3/S7 cases as T2 regressions; compatibility corpus green; diagnostics export secret-seeding test passes; AC-27, AC-30, AC-32 to AC-35, AC-49, AC-55, AC-58 (repository part) pass |
| **M8 Hardening and release candidate** | 24-hour fuzzing of every parser and the core request handler, run overnight (PD-54; host and wall-clock schedule open, PRD OQ-57); internal cryptography review of the code (ADR 0042); reproducible build verification; full T3 matrix on the owner's Mac in the test account, plus the T2 matrix on macOS 15, 26 and 27 in the virtual machine or hosted runners (cases that need a second Mac or a real power cut deferred to the roadmap or a later tester, PD-54); network observation; documentation (claims from SEC 11 only, residual copies list for AC-59, Touch ID guidance for AC-43, install guide with the Open Anyway steps and the published SHA-256 checksums, never telling the owner to turn Gatekeeper off, PD-47); F1/SP-14 and F1/SP-16 restated as regression cases on the product; release runbook dry run | M5 and M7 exits | F2/S-1 production gate (24 hours per parser, zero crashes and hangs); F5/SP-11 code pass (internal review) with no blocking finding; TM/SP-23 passes or the verifiable subset is stated (OPE-05); AC-38 passes; every item in section 8 checked; AC-59 passes; coverage at 95 percent for decision logic and 85 percent elsewhere (PD-54); every AC in PRD section 17 of the first release passes in its tier or is marked pending with its still-open item (an open question in PRD section 21) |
| **M9 Release one** | Public repository, unsigned `.pkg` holding ad hoc signed binaries (not notarized, PD-47, ADR 0043), published spike results, published SHA-256 checksums, attestations and build-from-source steps | M8 exit; public text rulings PD-34 and PD-35 (formerly OQ-35, OQ-37) applied; the product name Kexat applied (PD-56); DCO sign-off enforced and the CLA question (OQ-46) answered before any outside contribution is accepted (PD-55; stricter than AC-58 as written, see OQ-46) | Release published through the pipeline of section 9; claims match SEC 11.1 exactly |

### 7.2 What can run in parallel

- M0 rows that need Touch ID run one after another on the owner's Mac in the test account; rows in different groups that need neither run in parallel in the virtual machine and in CI. Wave 2 rows can start as soon as the Wave 1 rows they depend on resolve.
- M1 can start as soon as its entry criteria hold, while Wave 2 rows continue.
- Inside M3, WP-10, WP-11 and WP-12 proceed in parallel after the `kexat-store` writer queue interface is fixed; WP-3 setup screens proceed against the test identity and `DeviceKeysSoftware`.
- The Swift app (WP-3) and the Rust core proceed in parallel against the owner socket contract (SA 4.2) and its shared vectors.
- M5 and M7 run in parallel after M4.
- M8 fuzzing starts per parser as soon as that parser is feature complete; it does not wait for M7.

### 7.3 Decision points (the Build agent stops here)

Maintainers own every row. DP-1 to DP-13 were ruled on 2026-12-07; the rulings are final unless a spike fails or a later PD or ADR amendment changes them, and the documents named in each row carry them. DP-1 is reopened for the Rust core by the ADR 0004 amendment of 2026-12-09 (IND-06).

| ID | Question | Source | Blocks | Status and ruling |
|---|---|---|---|---|
| DP-1 | Scope of the parsing rule: platform or library parsers on agent-shaped bytes in the core versus the per-session `fields` helper job | IND-06 | Finishing WP-2 `fields` and WP-1 egress (M4 entry) | **Ruled 2026-12-07 (ADR 0004 amendment); reopened for the Rust core by the ADR 0004 amendment of 2026-12-09 (IND-06, open), decided at M0 with the HTTP and TLS client ADR.** As ruled for the Swift design, the core could use Apple system code for TLS and HTTP framing and XPC typed decoding; under ADR 0044 there is no XPC and no Apple HTTP client in the core, and whether a vetted third-party Rust parser (the HTTP and TLS client, the `kexat-wire` socket frame decoder, the `age` crate on restore input) may run in the core on agent- or upstream-shaped bytes is open; until it is decided nothing moves into the core by default. Non-panicking byte-substring scrubbing in the core stands. Every hand-written parser of agent- or upstream-supplied structured data (JSON bodies, CBOR, SSH wire, Bitwarden export, update manifest, restore input) runs in the helper. The 2026-12-07 ruling accepted bugs in Apple's library parsers as a residual; whether that acceptance carries over to any parser in the Rust core, the code-signature evaluation of peer admission included, is part of IND-06 (ADR 0004 amendment of 2026-12-11). The `fields` job stays; `restore` and `manifest` jobs are added (SA 3.2, 4.3). The core's HTTP and TLS client is open (ADR 0020 amendment, Proposed), and XPC typed decoding is replaced by the `kexat-wire` socket frame decoder, whose place in this scope is part of IND-06. The code-signature evaluation of peer admission (SA 4.1) is added to the open part of this scope (ADR 0004 amendment of 2026-12-11) |
| DP-2 | May an owner action withdraw an on-screen agent popup without counting it | IND-07 | WP-1 popup queue and WP-3 popup UI (M4 entry) | **Resolved (ADR 0019 amendment).** No owner withdraw. An owner-started action pre-empts the queue; an agent popup on screen is re-queued, not ended. An explicit owner "No" counts toward the cut-off (PD-07) (SA 7.2, 7.3) |
| DP-3 | Signed manifest as primary update notice instead of Sparkle, and whether the app or the core fetches it | IND-08, FND-08 | WP-9 update notices (M7 entry) | **Resolved (ADR 0041, which supersedes ADR 0025).** Sparkle dropped entirely. The core fetches a small Ed25519-signed manifest from one fixed URL, verifies the signature over the raw bytes before anything parses it, has the helper parse it, and pushes the notice to the app. F3/S6 is retired (SA 3.11, 6.17; SEC 9) |
| DP-4 | A local verified database copy, and its interaction with `clear_versions`, `delete_item`, "cleared" and K_db rotation | REL-17 | WP-11 finalisation (M7 entry) | **Resolved.** No extra local verified copy; generation directories plus backups suffice. Not built. Ruled 2026-12-07, before PD-45 (a restore with the recovery key is the only path back from damage to the current generation, SA 6.16) and PD-53 (up to about a day of log can be lost, SA 5.4); not re-examined since. The pre-migration generation is kept until the first post-migration snapshot is acknowledged (SA 5.3.1 step 5); a re-issue deletes the old generation at once, so damage to the current generation has no local fallback and needs a restore with the recovery key (SA 6.16) |
| DP-5 | An owner action that ends without a yes does not count toward the cut-off | SA 6.20 step 3 | WP-1 cut-off (M4 entry) | **Resolved (ADR 0019 amendment).** Confirmed: not counted; the cut-off guards against agent-driven fatigue (SA 6.20) |
| DP-6 | Agent write limit numbers L-1 to L-3 and use-rate bucket numbers | ADR 0028, ADR 0038, F5/SP-3 | Final constants (M4 exit) | **Resolved.** ADR 0028 and ADR 0038 numbers are provisional constants (TM 11.1, SA 4.4); final values after F5/SP-3 (ADR 0028 Accepted with provisional constants) |
| DP-7 | Records for the integrator and research-consolidation findings, or a statement that the reviews supersede them | Design closure check | M1 entry | **Resolved.** FND-01 to FND-12 and the research-consolidation findings (X-1 onward) are recorded with severities and status in RISK_REGISTER |
| DP-8 | Ask website-login wording after TM/SP-10: narrower SEC 11.1 limit or the broader PD-34 (c) wording | SEC 11, PRD 21 | Any public text about website logins | **Ruled 2026-12-07 (PD-34, ADR 0040 amendment); moot for the first release** because website fill is out (PD-48, ADR 0046). The ruling applies when fill returns: public wording stays broad until TM/SP-10 passes and an independent review confirms it |
| DP-9 | FND-02 fallback (a): move Bitwarden decryption into the core if no mechanism denies the helper network access | SEC 13.1, FND-02 | WP-2 `import` (M7 entry), only if SA/S-2 fails on network denial | **Resolved (ADR 0004 amendment).** If the helper sandbox cannot deny network, add a packet-filter rule that blocks all network for the helper's role-account uid. Import decryption stays in the helper (SA 3.2, SEC 7, 13.1) |
| DP-10 | Agent-caused snapshot cadence: lower cap, or deltas for agent-caused changes between snapshots | REL-06 residual, SA 9.3 | WP-8 finalisation (M7 entry) | **Ruled 2026-12-07 (ADR 0015 amendment), then changed by PD-53 (2026-12-09, ADR 0015 amendment):** one snapshot after owner changes plus the last 30 daily copies, with no separate hourly log-delta files; agent-caused changes go out as encrypted change deltas within 60 seconds with a full snapshot at most once a day, as ruled here. The cadence is the one stated once in the ADR 0015 amendment of 2026-12-11 (SA 5.4 follows it); final numbers after F5/SP-3 |
| DP-11 | Extension toolchain under the no-third-party-build-code rule and reproducible builds | Not decided by any source | WP-6 start | **Ruled 2026-12-07 (ADR 0026 amendment); moot for the first release** because the extension is out (PD-48, ADR 0046). The ruling applies when the extension returns: plain JavaScript, no npm, no bundler, deterministic packaging |
| DP-12 | Whether a test-only crypto dependency may be added so crypto-touching modules also run T1 on Linux | SA 3.13 item 4, SEC 8 allowlist | Linux T1 scope (M1) | **Superseded by ADR 0044 and ADR 0045.** The 2026-12-07 ruling allowed swift-crypto as a test-only dependency. The Rust crypto crates are portable, so `kexat-crypto` runs T1 on Linux with the shipped crates and no stand-in is needed |
| DP-13 | Where the helper protocol version required by SA 5.7 is carried, given that SA 4.3 defines `job{kind, limits}` without it | SA 4.3, SA 5.7 | WP-2 frame codec (M2 entry) | **Ruled 2026-12-07:** a protocol version tag in the `job` frame; core and helper require an exact match and refuse a mismatch as a helper failure. |

Also ruled on 2026-12-07: QA/S-1 to QA/S-5 join Phase 0 (section 2.4); A-14 is settled by design (any policy change ends existing grants, so AC-39 needs no pending branch); the AGENTS.md commit rule (sign-off, title only) is project policy; there is no Homebrew cask (PD-24). Release gate RG-01 (coverage floors of 95 percent on decision logic and 85 percent elsewhere) is restated by PD-54 (ADR 0036 amendment) with the test tiers, the test-first list and its catch-all, and the 24-hour fuzzing gate.

RG-08 (external security review) is removed and PD-43 is reversed by PD-46 (2026-12-08, ADR 0042): no paid cryptography reviewer and no paid security assessor are booked. In place of RG-08, the release checks that the README carries the "not independently audited, no warranty, use at your own risk" statement (PRD NFR-11). Free audit programs and a public design review are on the roadmap after the first release works (eligibility UNVERIFIED).

Tests owed for the decisions of 2026-12-07 (section 17 coverage, tiers in TESTING_STRATEGY 13): the new requirements FR-50 and FR-51 with AC-60 and AC-61 (PD-41), and the refusal changes of PD-29 (`owner_away`: screen locked, no live approval for that secret, Ask only, no popup, not counted, Never and unknown secrets unchanged as `nothing_available`) and PD-40 (`touch_id_unavailable` at once when the Mac reports no biometric hardware, no popup, not counted; temporary Touch ID unavailability keeps the popup, 5-minute wait and count). Each refusal test also asserts the PD-10 fixed-length, constant-shape reply rule is unchanged. No spike has run; these are build-time tests.

Open questions stay in the single register, PRD section 21 (IND-03). This plan keeps no separate list.

---

## 8. Security implementation checklist

Every box is checked, with a pointer to the test or review that proves it, before M8 exits. Items are grouped by area; the reference names the normative text.

**Processes and privilege**

- [ ] Core runs as `_kexat`, helper as `_kexat-parse`, UIDs 450 to 499, hidden, no shell, no password; no root code ships except the installer scripts and `kexat-uninstall` (plus `<id>.sessiond` only if SA/S-1 fails, PD-35 (e)). SA 3.1, 3.2, 3.11.
- [ ] Every executable: ad hoc signature (no Developer ID, PD-47), hardened runtime, secure timestamp where ad hoc signing allows it (UNVERIFIED), no `get-task-allow`, no DYLD or library-validation exceptions, arm64 only, same `CFBundleVersion` per release. SA 11.
- [ ] `SpawnConstraint` on `kexatd` and `kexat-parse`; plists, `bin/`, `helper/` and the app bundle root-owned with the SA 11 modes. SA 3.1, 3.2, 11.
- [ ] No Kexat component listens on TCP. SA 2, ADR 0021.
- [ ] Helper enters the sandbox and sets `RLIMIT_NOFILE`, `RLIMIT_FSIZE`, `RLIMIT_NPROC`, `RLIMIT_CORE` to zero before reading any byte; mutual `getpeereid` checks before any byte is sent. SA 3.2, SEC 7.
- [ ] ssh-agent socket mode 0600 plus ACL for the owner uid; `getpeereid` equals the owner at accept; owner cannot unlink or pre-create anything in `run/`. SA 3.8, F3/S9.

**Transport and peer identity**

- [ ] One admission rule per socket, set before the first accept: the peer audit token read at accept, the code signature of that peer checked against the pinned code identity without a Team ID (F1/SP-16), identifier, version clause (or signed Info.plist read at accept). SA 4.1, ADR 0044.
- [ ] Hardened runtime and no `get-task-allow` checked at admission; `euid` equals the enrolled owner; `owner.hint` used only before unlock and compared with the anchor after. SA 4.1.
- [ ] Clients (the app and `kexat`) pin the core's identity before sending. SA 4.1, ADR 0044.
- [ ] Protocol range per socket: current and previous; `client_outdated` outside it. SA 4.1.
- [ ] Per-call deadlines; shim and CLI emit `vault_unavailable` themselves. SA 4.1, 4.12.

**Input handling**

- [ ] No `unwrap`, `expect`, `panic!`, `unreachable!`, unchecked indexing or slicing, unchecked arithmetic or narrowing `as` casts on any path that touches agent-reachable bytes in the core and the helper; enforced by workspace Clippy lints (for example `unwrap_used`, `expect_used`, `panic`, `indexing_slicing`, `arithmetic_side_effects`, `cast_possible_truncation`) and review. ADR 0005.
- [ ] Every decode in the core uses the bounded reader of `kexat-wire` with checked arithmetic. SA 4.3.
- [ ] Parsing of agent-reachable streams happens in the helper, within the scope ruled at DP-1; the core re-checks helper output by byte comparison only, never with a second parser. SA 4.3.
- [ ] Each parser and the core request handler, including the helper-reply decoder, are fuzzed with cargo-fuzz with a zero crash budget; each harness records where it runs. SEC 7, PD-54.
- [ ] Files from destinations and owner-chosen files are opened with `O_NOFOLLOW | O_NONBLOCK`, `S_ISREG` checked, size equal to the recorded size; the core re-checks `fstat` and reads at most the recorded size under a timeout. SA 5.6, SEC 7.

**Authorization and policy**

- [ ] The check order is identical on every face and nothing before step 5 depends on vault contents. SA 4.4, SEC 4.3.
- [ ] Never, empty, unconfirmed place, unknown handle and Never handle give identical bytes, timing and side effects, including log length and backup scheduling. INV-04, F4/S7, SA 5.5.
- [ ] No agent face offers a signature, an owner action, a policy change, a delete, a log edit, a cut-off resume or a setting change. SEC 4.5, INV-03.
- [ ] Grants are memory only, scoped to (session, secret, purpose), last no longer than SEC 4.2 allows (one popup per session per secret for Ask, PD-52), and end on any lock, at session end, and on any policy or value change of that secret. SEC 4.2.
- [ ] The hand-over switch is re-read at check step 7 on every hand-over. SA 4.4.
- [ ] Log before act per request with group commit; `storage_error` if the batch has not committed in 5 seconds; nothing released before its own fsync. SA 5.5.
- [ ] Rate and growth limits of SEC 4.6, charged by operation kind, never by outcome.
- [ ] Injected header allowlist and prefix rules checked when the place is recorded and at every injection. SEC 4.8.
- [ ] No device code, no break-glass and no 24-hour wait (PD-45): after a Touch ID outage, fingerprint change or missing keys Kexat stays locked, Free included, until Touch ID works or the owner restores from backup with the recovery key; no `unlocked_breakglass` state exists. SEC 4.9.
- [ ] Kexat locks on restart, logout, crash and update; there is no idle auto-lock (PD-52). Logout lock uses the pinned session `loginwindow`; app disconnect never locks. SEC 4.9, SA 3.1.
- [ ] Website fill and its channel pinning (ADR 0040) are out of the first release (PD-48, ADR 0046); no fill path exists in the release binaries.

**Approvals and Touch ID**

- [ ] Statements are minted at display time, stored under `request_id`, sent only to the app, verified against the stored bytes and the pinned key, consumed once by `request_id` (never by signature hash). Signatures accepted only on the owner socket. SEC 5.4, INV-02.
- [ ] Popup text rules: fixed template per `format` and `kind`, trusted fields first, agent text separate, control and bidi characters escaped, length caps, ASCII or punycode hosts, 4-character code in popup and Touch ID reason, the Touch ID sheet as the only yes, 1.5-second non-activation delay, queue count. SEC 5.4.
- [ ] Keys use `biometryCurrentSet` plus `privateKeyUsage`; fresh `LAContext`, reuse 0, empty fallback title for every operation. SEC 3, 5.2.
- [ ] Owner actions of SEC 4.4 each need one Touch ID over a statement naming exactly that change, with the change digest for `set_place`, `set_injection`, `owner_set_value` and `restore_version`. SEC 4.4, SA 6.20.

**Cryptography**

- [ ] Only the algorithms of SEC 5.1 and the crates of ADR 0045; no custom primitives; every derivation from the label registry with published vectors. SEC 5.1, 5.6, ADR 0033, ADR 0045.
- [ ] Constant-time comparison with `subtle` for MACs, tags and tokens; Crockford decoding exactly as SEC 5.5.
- [ ] Anchor MAC written in the same transaction as every policy change and checked at every unlock, failing closed. SEC 5.8.
- [ ] Per-unlock slot D rotation is two-phase with `pending_epoch`; the app deletes old keys only after `keys_durable`. SA 5.3.2.
- [ ] The Rust statement encoder and the Swift statement decoder pass the same published vectors. SEC 5.4, ADR 0011.
- [ ] Internal cryptography review (ADR 0042) passed on the design (before WP-10) and on the code (M8), results recorded as ADR 0042 requires; reviewed crates frozen by path and hash. SEC 5.7, OPE-09.

**Storage and backup**

- [ ] SQLCipher through `rusqlite` with `bundled-sqlcipher`, `SQLITE_TEMP_STORE=3`, the crypto provider F5/SP-1 records, static link, the SA 5.3 pragmas, runtime guard at every open entering `degraded` on failure. SA 5.3.
- [ ] Generation directories with `CURRENT` as the single commit point; uncommitted generations deleted at start; never fall back to `uninitialized` when `CURRENT` names a missing generation. SA 5.3, 5.3.1.
- [ ] Backup export uses `ATTACH ':memory:'`, never a file path. SA 5.4.
- [ ] age encryption with the age crate: key material only in secret buffers, never on disk or in argv; exactly one `mlkem768x25519` stanza after encrypt; output cross-checked against the pinned Go reference in tests; manifest HMAC verified before parsing anything after decrypt. If the F5/SP-6 fallback is taken: the age child is checked by code signature and pinned SHA-256 before every exec and takes key material by descriptor or stdin only. SA 3.10, 4.11, ADR 0045.
- [ ] Backup names parsed in the helper and verified in the core by recomputing the tag and rebuilding the name. SA 4.3 `names`.
- [ ] The recovery key is mandatory and backups are automatic; the setup restore test runs before setup completes (PD-53).

**Memory hygiene**

- [ ] Secret values in the core and helper only in the secret buffer of `kexat-sys` (`zeroize` on drop plus `mlock`); never in `String`, plain `Vec<u8>` fields, `Debug` or `Display` output, error values or panic messages; unsealed only at use and wiped after; VMK and subkeys wiped on lock, logout and exit; `RLIMIT_CORE` zero for core and helper. SEC 6, SA 10.
- [ ] App: values only in `AppSecretBuffer`; concealed pasteboard type, local only, cleared after 90 seconds; revealed values, RK and passphrase views not accessible to assistive technology and excluded from window sharing where honoured. SEC 6.
- [ ] CLI: values never in argv; handed-over value wiped before waiting on the child. SEC 6, SA 4.6.

**Egress and SSH**

- [ ] Outbound requests built from parts; drop list; method allowlist; `Accept-Encoding: identity`; non-identity responses refused; HTTP/3 off where possible; redirects never followed; no connection shared across sessions or secrets; scrubbing of all SA 4.9.4 forms across chunks. SA 4.9, SEC 7.
- [ ] SSH sign-time rules 1 to 11; one bind per connection, poison on failure; RSA never agent-usable; no SHA-1 RSA; 256 KiB frame cap; at most 8 signs per connection. SA 4.7.

**Setup, logging and claims**

- [ ] Quiet phase before RK or the passphrase is shown, and before RK is shown or typed in re-issue, both restores and `verify_backup` (ADR 0039 amendment of 2026-12-11, Proposed); override logged with the processes still running; RK never on the clipboard or in a file; "Save as PDF" warning; export moved to the Trash after import. SEC 4.10, SA 6.2.
- [ ] Nothing on the SEC 10 never-logged list reaches the audit log, the operational log, crash reports or the diagnostics export; a release test seeds known secrets and fails on any hit; CI runs secret-leak scans on every change (PD-54). SEC 10, SA 10.
- [ ] Every product screen, document and public statement uses only SEC 11.1 claims with their stated limits, and none of SEC 11.2. SEC 11, AC-57.

**Supply chain**

- [ ] Rust runtime crates limited to the ADR 0044 allowlist, pinned in `Cargo.lock`, each with reason, second reviewer and licence check; cargo-deny and cargo-vet pass; every `build.rs` and proc macro audited; no build-time code fetched from outside; the Swift app uses no third-party package; licence allowlist enforced (NFR-09). SEC 8, ADR 0044.
- [ ] CI controls of SEC 8: no `pull_request_target` with secrets, actions pinned by commit SHA, protected release environment with required reviewers, hardware-key 2FA, same-day offboarding.
- [ ] Signing keys offline or on the release Mac only; Apple Development certificates never on a Mac that runs a production vault. SEC 8.
- [ ] Peer floor raised on every security fix in a client binary; access-group version bumped on every security fix in the app. SEC 8.

---

## 9. Release pipeline and signing setup

Normative controls: SEC 8 and 9, ADR 0027, ADR 0033, ADR 0041, ADR 0044. This section is the operational shape; OPE-05 and OPE-09 are owned here.

### 9.1 Environments

| Environment | Holds | Never holds |
|---|---|---|
| CI (T1 on Linux and macOS, pinned images; PD-54) | Source, vendored code, test identity, T1 jobs, unsigned release builds | Any signing key or update-manifest Ed25519 key |
| T2 macOS virtual machine (local while the repository is private, then free GitHub-hosted macOS runners once public; PD-54) | Test-identity installs, ad hoc signed | Production identity |
| T3 test account on the owner's Mac (Touch ID; separate macOS user account, ad hoc test identity, full Time Machine backup first, a person present; PD-46, PD-54) | Test identity and release candidates | Signing keys; Apple Development signing; any production vault, including the owner's own once a real vault exists |
| Release account (a separate macOS user account on the project's one Mac, no agents, ADR 0027 amendment of 2026-12-09) | Update-manifest Ed25519 key or access to its offline store | Agents, spikes, test builds, browsers used for general browsing, development checkouts |

### 9.2 Checks on every pull request

1. Build both identities; `cargo fmt --check`; Clippy with the workspace lints of section 8 as errors; T1 on Linux and macOS; the Swift app tests; the T2 suites marked fast.
2. `check-deps`, `check-linkage`, `check-symbols`: the dependency rules of 3.4, including that no `DeviceKeysSoftware` symbol and no test-identity identifier appears in any release-identity artifact (SA 3.13 item 1).
3. `check-banned-apis`: no `println!`, `eprintln!` or `dbg!` in core and helper; no `unsafe` outside `kexat-sys` and `AppSecretBuffer`.
4. cargo-deny and cargo-vet; `check-allowlist`: `Cargo.lock` lists only allowed crates; vendored trees match their pinned revisions; licence allowlist.
5. `check-sqlcipher-source`: the SQLCipher source bundled by the pinned `rusqlite` matches the signed SQLCipher tag byte for byte (SEC 8).
6. Coverage at 95 percent for decision logic and 85 percent elsewhere, with no silent exceptions (PD-54); fuzz smoke run of every harness; compatibility corpus on release branches.
7. Diagnostics export secret-seeding test (SA 10) and the secret-leak scan (PD-54).
8. Expiry calendar job: fails 90 days before any signing key or credential expires; none comes from Apple in the first release (PD-47, OPE-09).
9. Crypto freeze: fails if a crate frozen after the internal review changed without a recorded delta review (OPE-09).
10. DCO sign-off present on every commit (PD-55).

### 9.3 Release build

1. A release is cut only from a signed git tag; never from a tarball with generated files (SEC 8).
2. Two separate CI builds of the tag on identically configured, pinned images (Rust toolchain, Xcode and SDK build number, Swift), with path remapping (`--remap-path-prefix`, `-file-prefix-map`), fixed `SOURCE_DATE_EPOCH` and no embedded timestamps (OPE-05).
3. Compare the unsigned outputs of both builds. A mismatch stops the release. 9.5, TESTING_STRATEGY RG-09, OPE-05 and the `TM/SP-23` fallback allow a release that names a verifiable subset; whether a binary outside that subset may differ between these two builds is open (PRD OQ-55), and until it is answered this step applies as written. The two builds share the workflow definition, the runner images and the toolchain downloads, so a match shows determinism and catches a single tampered runner, not a compromised workflow, image, toolchain download or publishing account (TM T-072, ADR 0027 amendment of 2026-12-11).
4. Produce, per artifact, the normalized unsigned hash, an SBOM and a GitHub artifact attestation (SLSA Build L2; L3 when the isolated workflows exist) (ADR 0027).
5. The unsigned artifacts and their hashes move to the release account. The release account verifies the hashes before signing.

### 9.4 Signing and publication (release account)

1. Sign every executable ad hoc with its designated identifier, entitlements and hardened runtime (secure timestamp where ad hoc signing allows it, UNVERIFIED); there is no provisioning profile or keychain access group without a Team ID (PD-47, F1/SP-14).
2. Assemble the `.pkg` with no Apple installer identity (ADR 0043); how it carries an ad hoc signature is part of F3/S1.
3. No notarization (PD-47). Compute the SHA-256 checksum of the `.pkg` and of each binary, and verify first-launch behaviour with `spctl` (TR/SP-36 records it).
4. Sign the update manifest with the Ed25519 key in the release account (ADR 0041; "offline" means that account, ADR 0027 amendment of 2026-12-09). The notice text names the expected file name, size and SHA-256 checksum (SA 3.11, ADR 0041 amendment).
5. Removed: no browser extension ships in the first release, so there is no Chrome Web Store upload (PD-48, ADR 0046).
6. Publish: the `.pkg`, its SHA-256 checksum, build-from-source steps, per-binary CDHash and normalized unsigned hash, SBOMs, attestations, the verification procedure, the tested macOS versions, and the spike results that the release's claims rest on (NFR-10).

### 9.5 Reproducible-build mapping (OPE-05)

- For every shipped binary the release publishes the normalized unsigned hash and the CDHash of the signed binary.
- The verification procedure: rebuild from the tag with the pinned image, re-sign the reproduced binary with the same identifier, flags, entitlements and requirements, and compare its CDHash with `codesign -d -vvv` on the installed file. That the CDHash does not depend on the CMS signature and timestamp is UNVERIFIED and is confirmed in TM/SP-23.
- If byte equality cannot be reached for some binaries, the release names the verifiable subset (for example the Rust binaries without the app) and does not use the word "reproducible" for the product as a whole (OPE-05, SEC 11.2 rule against unproven claims).

### 9.6 Release runbook (outline; full text in `docs/runbooks/release.md`, written at M8)

1. **Accounts.** No Apple account (PD-47). GitHub organization (for example `kexat-dev`, PD-56) with protected release environment. Hardware-key 2FA everywhere.
2. **Key inventory and rotation.** Update-manifest Ed25519 key (no Apple credentials exist in the first release, PD-47). For each key: where it lives, who can use it, expiry, rotation procedure, loss procedure (OPE-09).
3. **Per-release decisions.** Raise the peer floor if a client binary carries a security fix; bump the access-group version if the app carries one (void without a Team ID, PD-47); bump a socket `proto` only in a release that accepts both versions; list formats dropped from the 12-month window and say so in the notice.
4. **Normal release steps.** 9.3 then 9.4, with the compatibility corpus green and the security checklist (section 8) unchanged or re-verified for changed areas.
5. **Emergency release.** A named fast path with a target time that keeps two builds and offline signing; the notice is marked critical.
6. **Single points of failure** recorded in RISK_REGISTER: the update-manifest key and the release account on the project's one Mac (OPE-09, R-66, R-67).

---

## 10. Definition of done

### 10.1 For every change

- Builds for both identities; T1 passes; T2 passes where SA 3.13 places the behaviour; section 3.4 rules and 9.2 checks pass.
- **Test-first** for security-sensitive code, which is all of WP-1, WP-2, WP-7, WP-10, WP-11 and WP-12 and the owner-action, popup, unlock and setup parts of WP-3, plus anything on the PD-54 test-first list; when it is unclear whether code is on the list, it is treated as test-first (PD-54). The failing test, vector or fuzz harness exists before the code. Other code follows smoke-confirm-then-harden: it may be implemented first, smoke-confirmed by the owner of the change, then tested to the coverage floors before merge (PD-54).
- Reviewed under the review process of PD-57 (review panel by change kind, at most 3 rounds, findings with file and line plus a concrete failure; written down in ADR 0047 at M0); WP-10 changes and any change to a contract in section 5 also by a security reviewer.
- No new contract, field, code, message, label, format version or limit value that the sources do not define (section 11).
- Documentation updated in the same change where behaviour is visible to the owner or an agent; no claim text outside SEC 11.

### 10.2 Per milestone

In addition to the exit criteria of 7.1:

| Milestone | Done also means |
|---|---|
| M0 | One report per row in `docs/spikes/`; every fallback taken is in SA, SEC and the ADRs; each passing gate has a named regression owner in TESTING_STRATEGY |
| M1 | Format document and label registry published in `docs/format/` with vectors; ALLOWLIST complete with reviewers; DCO sign-off check in CI (PD-55) |
| M2 | T2 install matrix runs nightly on macOS 15, 26, 27 images; helper fuzz harnesses committed with their recorded locations |
| M3 | Setup and unlock work in the T3 test account on the owner's macOS version, and T2 passes on all three macOS versions in the virtual machine; SA/S-7 fault-injection suite committed as a T2 regression |
| M4 | MCP conformance and the F4/S1 client matrix are T2 or T3 regressions; F4/S7 committed as a recurring test |
| M5 | F4/S4 client list published internally with the SSH claim wording draft from SEC 11.1 |
| M6 | Out of the first release (PD-48) |
| M7 | Compatibility corpus holds every format version released so far; emergency decrypt script tested against it |
| M8 | Release runbook complete and dry-run once; RISK_REGISTER reviewed; the platform canary suite of TESTING_STRATEGY scheduled against each macOS point release |
| M9 | Published artifacts verify by the 9.5 procedure from a clean Mac; public claims diffed against SEC 11.1 |

---

## 11. What the Build agent must not change without an ADR

The Build agent proposes an ADR amendment (or a new ADR) and waits for maintainers to accept it before changing any item below. SA, SEC and the ADR are updated before the code.

1. **Every accepted, proposed or pending decision in ADR 0001 to ADR 0046** (a superseded ADR is read through the ADR that supersedes it): ADR 0001, ADR 0002, ADR 0003, ADR 0004, ADR 0005, ADR 0006, ADR 0007, ADR 0008, ADR 0009, ADR 0010, ADR 0011, ADR 0012, ADR 0013, ADR 0014, ADR 0015, ADR 0016, ADR 0017, ADR 0018, ADR 0019, ADR 0020, ADR 0021, ADR 0022, ADR 0023, ADR 0024, ADR 0025, ADR 0026, ADR 0027, ADR 0028, ADR 0029, ADR 0030, ADR 0031, ADR 0032, ADR 0033, ADR 0034, ADR 0035, ADR 0036, ADR 0037, ADR 0038, ADR 0039, ADR 0040, ADR 0041, ADR 0042, ADR 0043, ADR 0044, ADR 0045, ADR 0046.
2. **Every architecture sub-decision:** SA-D1, SA-D2, SA-D3, SA-D4, SA-D5, SA-D6, SA-D7, SA-D8, SA-D9, SA-D10, SA-D11, SA-D12, SA-D13, SA-D14, SA-D15, SA-D16, SA-D17, SA-D18.
3. **Process topology and identities:** the processes and accounts of SA 3, the socket names and paths, the role-account names and UID range, the install tree, owners and modes of SA 11, the plists and their keys, and the Rust core and Swift app split with no FFI between them (ADR 0044).
4. **Normative contracts:** SA 4.1 admission rule, SA 4.2 owner socket messages, SA 4.3 helper frames and jobs, SA 4.4 check order, SA 4.5 tools and the merged tool contract, SA 4.6 CLI, SA 4.7 SSH message set, SA 4.9 egress construction, SA 4.11 age usage, SA 4.12 codes, exact messages and exit codes.
5. **Formats:** the approval statement format (SEC 5.4), the HKDF label registry (SA 5.2), the value record and AAD (SEC 5.1), the anchor MAC coverage (SEC 5.8), slot D layout (SA 5.3), backup snapshot, segment, marker and name formats (SA 5.4), the log entry encoding (SA 5.5).
6. **Cryptography:** any algorithm, crate or composition in SEC 5.1 and ADR 0045, and anything on the ADR 0033 review list (internal review, ADR 0042).
7. **Third-party code:** the ADR 0044 allowlist and dependency rule (the ADR 0045 crypto set, `rusqlite` with `bundled-sqlcipher`, `libc`; the Go age reference for tests) and the rule of no third-party build-time code fetched from outside.
8. **State machines:** lock states (SA 7.1), request lifecycle (SA 7.2), popup queue rules (SA 7.3), grant lifetime rules (SEC 4.2).
9. **Owner actions:** the kinds of SEC 4.4 and SA 6.20, which need Touch ID, and what each statement binds.
10. **Claims:** SEC 11 is the only source of claims; adding or widening a claim needs a SEC 11 change accepted by maintainers, with the spike result that supports it.
11. **Limits:** every number in SEC 4.6, SA 3.2 caps, SA 4.9.1 egress limits and SA 5.4 cadence and retention is a starting value. It changes only from a recorded spike measurement, through an amendment to ADR 0028 or ADR 0038 (or the ADR that owns it).
12. **Fallbacks:** taking any fallback named in section 2 is itself an ADR amendment; choosing a fallback the sources do not name is never allowed.

The Build agent may decide alone: internal structure inside a crate or module, private type and function names, test organisation, performance work that changes no contract or limit, and UI layout inside the SEC 5.4 popup rules and the SA 3.3 hardening rules.
