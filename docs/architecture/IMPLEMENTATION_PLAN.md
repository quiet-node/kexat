# Implementation Plan, release one

**Status:** blueprint, design phase only, 2026-12-07. Nothing here has been built or run. **Owner:** Engineering Lead. **Approver:** CTO. **Reader:** the Build agent and the people who supervise it.

**What this document is.** The execution plan for release one. It turns the decided architecture into verification spikes, a repository layout, work packages, milestones, a security checklist and a release pipeline, so the Build agent can execute without re-deciding architecture. It decides nothing that the sources below already decide. Where the sources leave a choice open, this plan names a **decision point** (section 7.3), gives a recommended default, and tells the Build agent to stop there until the CTO rules.

**Sources, in priority order.** (1) [../CTO_WORKLOG.md](../CTO_WORKLOG.md): decisions C-1 to C-6, rulings on F1 to F5, CTO rulings on design review (final); founder escalations E-1 to E-8 proceed on the recommendation pending confirmation. (2) [../product/PRD.md](../product/PRD.md). (3) [SYSTEM_ARCHITECTURE.md](SYSTEM_ARCHITECTURE.md) (cited `SA`), [../security/SECURITY_ARCHITECTURE.md](../security/SECURITY_ARCHITECTURE.md) (cited `SEC`), [../security/THREAT_MODEL.md](../security/THREAT_MODEL.md) version 2 (cited `TM`), [../adr/](../adr/) (cited `ADR nnnn`), [../research/TECHNICAL_RESEARCH.md](../research/TECHNICAL_RESEARCH.md) (cited `TR`). (4) Reviews in [review/](review/) and decision panels in [decisions/](decisions/), as accepted by the CTO, and the closure check [DESIGN_REVIEW.md](DESIGN_REVIEW.md). If this plan and a higher source disagree, the higher source wins and this plan is corrected.

**Companion documents (owned by other tasks, cited by path only).** `docs/architecture/TESTING_STRATEGY.md` owns the per-criterion test split (OPE-04 testability table) and the platform canary suite (OPE-10). `docs/architecture/RISK_REGISTER.md` owns risk tracking. Root `AGENTS.md` owns contributor rules for agents. This plan owns the reproducible-build mapping (OPE-05) and the release runbook outline (OPE-09).

## Conventions

- Spike IDs are always qualified, exactly as the sources write them: `F1/SP-n`, `F2/S-n`, `F3/Sn`, `F4/Sn`, `F5/SP-n` (decision panels), `TM/SP-nn` (threat model section 16), `TR/SP-nn` (research catalogue section 6), `SA/S-n` (architecture Appendix C), `QA/S-n` (TESTING_STRATEGY section 13.3; not yet scheduled in this plan). `TR/SP-01` to `TR/SP-25` are the same tests as `TM/SP-01` to `TM/SP-25`. `TR/SP-26` to `TR/SP-29` are different tests from `TM/SP-26` to `TM/SP-29` (TR section 1, TM section 16). This plan adds no new spike IDs.
- A spike **row** in section 2 is named after its carrying spike. Every other ID that names the same test is listed in the row's "Aliases" cell. The alias index in section 2.6 resolves every spike ID in the sources to the row or rows that carry it; where a source test is split, each row names the part it carries.
- `<Vault>`, `<TEAMID>` (void in the first release, PD-47), `<id>` and `<vendor>` are as in SA conventions. Review findings keep their IDs; security review findings are written "review SEC-nn"; a bare `SEC-nn` is a PRD requirement. `SEC 4.4` means section 4.4 of SECURITY_ARCHITECTURE.
- Work packages are `WP-1` to `WP-12` (section 4). Milestones are `M0` to `M9` (section 7). Decision points are `DP-1` to `DP-13` (section 7.3); the CTO ruled all of them on 2026-12-07.
- "Stop and escalate" means the Build agent stops the affected work package, records the result, and waits for a CTO ruling. It never picks a fallback that the sources do not name.

---

## 1. Scope of release one

### 1.1 In scope

From PRD section 18 (MVP scope) as implemented by SA. Everything below ships in one ad hoc signed, not notarized `.pkg` with published SHA-256 checksums (ADR 0002, ADR 0043), except the browser extension, which ships through the Chrome Web Store (ADR 0026, E-8 pending).

| Area | Release one delivers | Architecture |
|---|---|---|
| Platform | One Apple silicon Mac with Touch ID, macOS 15 or later, one owner (E-1, ADR 0031) | SA 1.1, 11 |
| Processes | Core daemon `vaultd` under `_<vendor>vault`; parser helper `vault-parse` under `_<vendor>vaultp`; owner app `<Vault>.app` started by a global LaunchAgent; `vault` binary (MCP shim and CLI); `vault-nmhost`; pinned `age` binary; `vault-uninstall` | SA 3.1 to 3.11 |
| Guard levels and approval | Free, Ask, Never; default Ask; popup approved only by a fresh Touch ID signature from a Secure Enclave key over a core-minted statement; one popup at a time; 5-minute wait; cut-off after 3 popups without a yes | SA 4.4, 6.5, 6.12, 7.2, 7.3; SEC 4, 5.4 |
| Lock | Locked at every start until Touch ID; logout lock; no break-glass and no device code (PD-45); after a Touch ID outage, fingerprint change or missing keys the vault stays locked until Touch ID works or the owner restores from backup | SA 6.3, 6.16, 6.18, 7.1 |
| API keys | `http_request` blind egress with exactly one injected header at the exact recorded host (claim gated on F2/S-6) | SA 4.9, 6.4 |
| SSH | Core-served ssh-agent with bind-required signing; RSA owner-only | SA 3.8, 4.7, 6.8 |
| Website logins | MV3 extension and native host fill username, password and TOTP in Chromium browsers; labelled "agent can see this"; Ask fills pinned to the browser channel | SA 4.8, 6.9; SEC 4.7 |
| Passkeys | Out of the first release (PD-45 c): imported passkey items are stored, backed up, owner-only and unused; no passkey sign-in until passkey support ships | SA 4.8.3, 6.10 |
| Agent changes | Add, change value, generated passwords as versions; agent-typed values need Touch ID; never delete | SA 6.6, 6.7 |
| Hand-over | `vault run --env` or `--stdin` when the owner switched it on; `reveal` as labelled last resort | SA 6.11 |
| Owner window | List, log, settings, owner actions (SEC 4.4, SA 6.20), view and copy with Touch ID each time, clipboard cleared after 90 seconds | SA 3.3, 6.20 |
| Setup and import | Agent-run setup with five owner hand steps (plus one if automatic login is on), quiet phase, Bitwarden password-protected export import, guided sorting | SA 6.2; SEC 4.10 |
| Backup and recovery | age v1 hybrid recipient from the recovery key; app as courier to a cloud folder and an external drive; snapshots, log deltas, segments; restore on a new Mac; recovery key re-issue | SA 5.4, 6.13 to 6.16 |
| Log | Hash-chained audit log, fixed-length refusals, aggregation, group commit, segments | SA 5.5 |
| Install, update, uninstall | Signed `.pkg`; update notices from a core-fetched, Ed25519-signed manifest (DP-3, ADR 0041); floors and protocol ranges; forward-only migration; uninstall tool | SA 3.11, 5.7, 6.1, 6.17, 6.19 |
| Diagnostics | Opt-in local export, sent by hand; no telemetry | SA 10 (PD-41, formerly OQ-43; FR-50, FR-51) |

### 1.2 Not in release one

- The HTTP gateway (SA 3.9, 4.10, ADR 0021): contract only. No code ships. No loopback TCP listener exists on any day.
- Everything in PRD sections 19 (NG-01 to NG-24) and 20 (FUT-01 to FUT-09), including phone, cloud agents, teams, other browsers, other importers, owner fill of his own logins, git commit signing.
- Hardware-bound SSH keys (SA 12).

### 1.3 Release one is unproven until a spike passes

Per PRD 18 column three and SEC 11: Touch ID against screen-controlling agents (F1/SP-12, informs only), Ego Lite accepting the extension (F4/S5), "blind" API key use (F2/S-6 or SA/S-3 with F4/S2 published), the SSH claim (F4/S4 published), telling apart two sessions in one terminal (PD-03, F4/S3). No public text uses these claims until SEC 11.1 conditions pass and results are published (NFR-10, AC-57).

---

## 2. Phase 0 verification spikes

### 2.1 Rules for Phase 0

- **Throwaway code.** Spike code is a prototype. It lives under `spikes/` (section 3), never in `Sources/`, and is deleted or archived after the spike report is written. No production module may import it.
- **Identity.** Spikes run under a spike identity: a spike-only reverse-DNS prefix, spike role-account names, a spike install root and a spike-only keychain identifier that no production build ever uses. No Developer ID exists in the first release (PD-47, ADR 0043): every spike is ad hoc signed under that spike identity, and the rows that tested Developer ID behaviour (F1/SP-1, F1/SP-5, F3/S1, SA/S-9, TR/SP-36) run as changed in their own rows. Apple Development certificates are only used on Macs that hold no production vault (SEC 8, F1 RT-5).
- **Record per run.** macOS version and build, hardware model, keyboard (built-in Touch ID or Magic Keyboard with Touch ID), toolchain versions, exact commands, raw results. One report per row in `docs/spikes/<row-id>.md`. Each passing gate becomes a permanent T2 or T3 regression case with an owner (OPE-04 item 4, OPE-10; owned by TESTING_STRATEGY).
- **Matrix.** macOS 15, 26 and 27 for every row that touches launchd, XPC, keychain, Secure Enclave, sandbox, TCC or the Installer (SA 11).
- **Outcome.** Each row ends as **pass**, **fail with source fallback taken** (the ADR named in the row gets a dated amendment, approved by the CTO, before the dependent work package starts), or **fail, stop and escalate**.
- **Two kinds of gate.** A **P0 gate** is answered by a prototype before the dependent work package starts. A **production gate** can only be passed by the shipped code (for example 24-hour fuzzing, PD-10 timing, durability under load). Rows marked "P0 then production" have a prototype pass criterion in Phase 0 and are restated as milestone exit criteria in section 7 so no gate is lost.

### 2.2 Phase 0 entry criteria

1. **Founder authorization to run spikes.** Met by PD-42 (formerly OQ-44, founder 2026-12-07) and amended by PD-46 (2026-12-08, ADR 0042): there is no dedicated test Mac. The spikes run on the founder's own Mac, in a separate macOS user account used only for testing, with the spike identity and ad hoc signing, after a full Time Machine backup. Spikes that need no Touch ID or Secure Enclave run in the local macOS virtual machine. Generated throwaway secrets come first, then a few low-value real secrets, then important ones; once a real vault exists on that Mac, spikes run only in the test account. The worklog rule for the design lifecycle forbids experiments; Phase 0 lifts it only for the rows below. The founder approved the foundational design on 2026-12-07 (PD-44), which satisfies CON-07; product code still follows the M1 entry gates below. No spike has run. This plan keeps no separate founder list.
2. **Accounts and credentials.** No Apple account of any kind is needed (PD-47, ADR 0043): no Apple Developer Program membership, Developer ID certificate, provisioning profile or notarization credential. Spikes and release builds are ad hoc signed. A Chrome Web Store developer account with verified CRX upload enabled.
3. **Release Mac.** A dedicated Mac that runs no agents, holds the update-manifest and Store upload keys, and is used only to sign and publish (SEC 8). PD-46 does not settle whether the release Mac is separate hardware (the founder has one Mac); this text is left as written and raised to the CTO as an open point.
4. **Test hardware (PD-46).** The founder's one Apple silicon Mac with Touch ID, used through a separate test account (T3 tier, SA 3.13), on the macOS version it runs; the other macOS versions of the matrix run only in the local virtual machine, where they are T2 only because Touch ID in a virtual machine is UNVERIFIED and not relied on. A Magic Keyboard with Touch ID (F1/SP-10, F1/SP-13) is used only if the founder already owns one; the cases that need it are otherwise deferred. An external drive for copy 2 only if the founder already has one; otherwise copy 2 is a second folder or a virtual disk in the virtual machine. **Needs a second Mac, deferred to the roadmap or to a later tester:** Migration Assistant to a second Mac (F3/S2, the Migration Assistant case of F1/SP-9, MS-12), the real two-Mac restore drill (F5/SP-7, M7 exit), and a real power cut (SA/S-7, F1/SP-6, QA/S-3). Their covered parts run in the virtual machine (restore on a clean guest with software keys, hard stop of the guest).
5. **Test software and accounts.** Chrome, Brave, Edge and Ego Lite; Claude Code, Codex, LM Studio and OpenCode (in the test account only, never on the release Mac); a Bitwarden test account with the desktop app; an iCloud account and a Dropbox account for test folders; a stock OpenSSH `sshd` test server; a local TLS test server with a test CA (T2 only, never in system trust on a production Mac).
6. **Spike tooling.** A pinned Swift and Go toolchain, a script that builds `spikes/` targets under the spike identity, and an archive for results. Production CI is built in M1, not here (section 7).

### 2.3 Wave 1: architecture killers

Run first, in this order of priority. Rows that need Touch ID or the Secure Enclave run one after another on the founder's Mac in the test account; rows that need neither can run in parallel in the virtual machine and in CI. No work package that a Wave 1 row gates may start until that row resolves.

**Group A. Secure Enclave key isolation**

| Row | Aliases | Goal | Method | Pass criteria | Gates | Fallback if it fails |
|---|---|---|---|---|---|---|
| F1/SP-1 | TM/SP-03 (key use part), TR/SP-03, TR/SP-30 (profile, update and re-signing part) | Only the genuine app can use the approval and unlock keys | From unsigned, ad hoc, other-team Developer ID, the vault CLI (same team, no access-group entitlement) and a same-team Apple Development build, all as the owner, try to find, sign with, decrypt with, and load copied blobs of the keys; also under `DYLD_INSERT_LIBRARIES` | 0 items, 0 signatures, 0 decryptions in 20 attempts each; the "Developer ID app with profile succeeds" criterion is replaced by F1/SP-14 until a paid account exists (ADR 0043); keys survive a signed app update (F1 section 8, F1/SP-14) | ADR 0008, ADR 0009, WP-3 DeviceKeys, WP-10, every approval claim in SEC 11.1 | None in the sources. Failure means PD-23 cannot be met: stop and escalate (DESIGN_REVIEW 4.7) |
| F1/SP-2 | TM/SP-04, TR/SP-04, TR/SP-30 (reuse 0 part) | Biometry only: no password, no Apple Watch, `biometryCurrentSet` invalidation | `privateKeyUsage` plus `biometryCurrentSet`, fresh `LAContext`, reuse 0, empty fallback title; cancel, fallback button, typed password, Watch, 5 failures, remove every finger (F1 RT-12) | No password field, no Watch approval, no success without a match in 10 attempts each; two operations give two prompts; removing every finger invalidates the keys | ADR 0009, WP-3, AC-04, AC-43 | If `biometryCurrentSet` cannot meet it, PD-05 cannot be met: stop and escalate (F1 section 8) |
| F1/SP-3 | TR/SP-30 (unwrap part) | Slot D outer layer opens only in the Secure Enclave with a touch | Core under the spike role account wraps with the public key only; app decrypts with `eciesEncryptionCofactorX963SHA256AESGCM` | Touch ID prompt every time; cancel yields nothing; deleted key gives a distinct error | ADR 0008, WP-10 slot D, WP-3 unlock | HPKE `P256_SHA256_AES_GCM_256` base mode, info `vault/slot-D/v1` plus vault id, passing the same tests and matching an independent RFC 9180 implementation's vectors (SEC 5.1). ADR 0008 amendment |
| F1/SP-7 | TM/SP-19 (app part), TR/SP-19 (app part) | Same-user attach and injection against the app fail | As the owner: `lldb` attach, `task_for_pid`, DYLD injection against a release-signed app; root result recorded as information | All fail as the owner | WP-3 hardening, SEC TB-03 | None in the sources: stop and escalate |
| SA/S-9 | none | The app can carry keychain entitlements for every access group in the 12-month window and rotate along the chain | App with entitlements for k1 to k3 finds keys in k1, rotates to k3 with one Touch ID, deletes k1 keys only after `keys_durable`; profile listing every group in the window | As SA Appendix C; an app whose window excludes the owner's group routes to a restore from backup with a clear message | ADR 0009 amendment (OPE-03), SA 6.3 step 9, WP-3, WP-9 | None in the sources: stop and escalate. The CTO decides between a shorter window and a restore from backup on every access-group bump |
| F1/SP-14 | none (ADR 0043, PD-47) | Key confinement without a Team ID: only the genuine ad hoc signed vault app can use the approval and unlock keys | The ad hoc vault app creates the Touch ID bound Secure Enclave keys; then a second ad hoc app, an unsigned binary and the vault CLI, all as the owner, try to find, load, sign with and decrypt with them, including from copied key blobs and under `DYLD_INSERT_LIBRARIES` | 0 uses in 20 attempts each; the genuine app succeeds; the keys survive an app update | ADR 0008, ADR 0009, WP-3 DeviceKeys, WP-10, PD-23, SEC-20, every approval claim in SEC 11.1 | None pre-approved. Stop the dependent work and bring the founder a plain choice: pay for the Apple account, or ship with this guard weaker and state it in SEC 11.2 (ADR 0043). No silent fallback |
| F1/SP-15 | none (ADR 0043, PD-47) | Peer admission and hardened runtime without a Team ID: the core admits only the genuine app and helper, and library injection fails | Requirements pinned without a Team ID (for example the code directory hash recorded at install from the single package, ADR 0002); present a re-signed copy, a modified copy and a copy with `DYLD_INSERT_LIBRARIES` library injection; then update the package and present the genuine peers | 0 admissions of a non-genuine peer in 20 attempts each; library injection refused; genuine peers admitted after an update | ADR 0001 (`SpawnConstraint`), ADR 0006, ADR 0007, ADR 0015 (age pin), ADR 0041, WP-1, WP-3, WP-4, WP-5; the F3/S4 matrix is restated on the requirement it proves | None pre-approved. Stop the dependent work and bring the founder a plain choice: pay for the Apple account, or ship with this guard weaker and state it in SEC 11.2 (ADR 0043). No silent fallback |

**Group B. Full Disk Access against the role account, and install shape**

| Row | Aliases | Goal | Method | Pass criteria | Gates | Fallback if it fails |
|---|---|---|---|---|---|---|
| F3/S3 | TM/SP-01, TR/SP-01, F1/SP-11 | A non-root owner process cannot list, read, rename or delete `data/` | Role-account 0700 directory and 0600 files; from a terminal with Full Disk Access, and separately with System and App Protection Override (macOS 27.3) | Nothing under `data/` can be listed, read, renamed or deleted | SEC 11.1 isolation claim, PD-26 statement, AC-56, WP-9 layout | No architecture fallback: C2 holds either way (F1/SP-11). Narrow the SEC 11.1 and PD-26 wording; F3 section 8 says stop and send to key custody review: stop and escalate to the CTO before WP-9 continues |
| F3/S1 | TM/SP-02, TR/SP-02 | One administrator prompt creates both role accounts and loads both daemons | Browser-downloaded, ad hoc signed, not notarized spike `.pkg`, opened once through Open Anyway (PD-47) | Exactly one admin authentication and zero System Settings toggles other than that one Open Anyway; accounts in UID 450 to 499, hidden; daemons run as their accounts after reboot; plist loaded without quarantine refusal; reinstall over itself clean; every notification and Login Items entry recorded | ADR 0001, ADR 0002, WP-9, AC-27 wording (PD-32, formerly OQ-33) | None in the sources: record the prompt count, stop and escalate (PD-32 (a) assumes one administrator approval at install and one at every update) |
| F3/S5 | TM/SP-20, TR/SP-20, TR/SP-26 | The root-owned install tree, plists and `SpawnConstraint` resist the admin owner without sudo | Rename or replace bundle and binaries; modify `bin/` and `/Library/LaunchDaemons`; root places a re-signed foreign binary at the core's path | Only refusals; nothing modifiable; `SpawnConstraint` blocks the foreign binary | ADR 0001, ADR 0002, WP-9 | None in the sources: stop and escalate |
| SA/S-5 | TM/SP-20 (app location part) | The app works from inside the root-owned install root, not `/Applications` | LaunchAgent starts the app; Secure Enclave keys work under the confinement of F1/SP-14; iCloud Drive and Dropbox writable through the app (TCC prompts recorded); notifications, menu bar item, an update notice pushed by the core | All as SA Appendix C | SA-D6, ADR 0002, WP-3, WP-9 | FND-11: keep the bundle in `/Applications` and add the F3 RT-8 root-owned launcher that checks the bundle's code signature before starting it; reopens SA-D6 (CTO) |

**Group C. Authorization header injection**

| Row | Aliases | Goal | Method | Pass criteria | Gates | Fallback if it fails |
|---|---|---|---|---|---|---|
| F2/S-6 | TM/SP-09 (`http_request` part), TR/SP-09 (`http_request` part), TR/SP-37 (`Authorization` part) | URLSession in the role-account daemon sends the injected header byte for byte and nothing else | Ephemeral configuration, system trust, under the spike role account with no user session; `Authorization: Bearer` and `Basic` over HTTP/1.1 and HTTP/2, repeated requests, after a 401, redirects refused; hostile-response corpus; non-identity `Content-Encoding`; HTTP/3 disable | Header exact on macOS 15, 26, 27; system roots only; no cookies, cache or credential storage; cross-origin redirects refused; private-address check after resolution found or its absence accepted in writing; non-identity encodings refused (SA 4.9.2, SEC 7) | ADR 0020, WP-1 egress engine choice, SEC 11.1 API key claim, AC-15, AC-17, AC-57 | SA-D3 fallback engine (SA 4.9.3), then SA/S-3 must pass. ADR 0020 amendment |
| SA/S-3 | none | Fallback engine works (runs only if F2/S-6 fails) | Network.framework TLS with dial-time pinning; serialised HTTP/1.1; `http_resp` helper decoding | Dial-time pinning with hostname validation; chunked and length-delimited decode; smuggling corpus refused; p95 overhead under 90 ms | ADR 0020, WP-1, WP-2 | None in the sources: stop and escalate (F2 section 8 allows flipping language only if a Rust stack provably works) |

**Group D. Ego Lite extension and the browser channel**

| Row | Aliases | Goal | Method | Pass criteria | Gates | Fallback if it fails |
|---|---|---|---|---|---|---|
| F4/S5 | TM/SP-10, TR/SP-10, TM/SP-11, TR/SP-11, TM/SP-24 (host launch part), TR/SP-24 (host launch part) | Ego Lite loads the MV3 extension and runs the native host; spoofed hosts and CDP reach are known | Load in Ego Lite profiles and agent task spaces; manifest location and order; managed policy; host started directly by a shell; which CDP commands reach the agent channel; agent-driven Chrome Web Store install (SA 6.2 step 11); rogue-host Ask fill case (rogue hand-run host plus killed genuine host plus honest Ask fill must fail; MV3 service-worker restart keeps the pin) | Extension loads and host runs; spoofing behaves as predicted and nothing widens beyond the guard level; rogue-host case refused (SEC 12) | E-4, ADR 0023, ADR 0040, WP-5, WP-6, AC-20, the SEC 11.1 Ask-login wording | E-4: Chrome becomes the supported agent browser (F4 section 9). If the rogue-host case fails, the broader SEC 11.1 wording stays (PD-34 (c), formerly OQ-35). If an agent cannot install from the Store, extension install becomes a hand step: decided as PD-32 (d), formerly OQ-33 (IND-09) |
| F3/S10 | TM/SP-10 (Chrome, Brave, Edge part), TM/SP-24 (host part), TR/SP-24 (host part) | The app-written user-level manifest starts the host in Chrome, Brave and Edge | Each browser; swapped manifest; hand-run host | Host starts from the app-written manifest; swapped manifest and hand-run host reach the core only for gated requests; parent reported | ADR 0023, ADR 0040, WP-5 | None in the sources: stop and escalate for the failing browser; it is dropped from the supported list only by CTO ruling |

**Group E. The `.pkg` update path**

| Row | Aliases | Goal | Method | Pass criteria | Gates | Fallback if it fails |
|---|---|---|---|---|---|---|
| F3/S6 | none | **Retired by CTO ruling DP-3** (Sparkle dropped; ID not reused). Its TM/SP-16 and TR/SP-16 aliases move to F3/S7 | Not run | n/a | n/a | n/a |
| F3/S7 | TM/SP-06 (old build part), TR/SP-06 (old build part), TM/SP-16, TR/SP-16 (re-scoped by DP-3) | Update, floors and `client_outdated` behave as designed; the signed-manifest notice path works | Install N+1 over N with the daemon running; then install N; mixed installed set; skip-release case k1 to k3 (SA 6.3 step 9); `unregister` then `register`; reboot; replay an older `.pkg` and an older signed manifest; unsigned, altered, oversize and slow manifests (TESTING_STRATEGY IA-10) | As F3 section 8 row S7; old core relocks with "install N+1 or later"; mixed set refused | ADR 0007, WP-9, WP-1 admission | If `info[CFBundleVersion]` does not reject an old command-line tool: the core reads the signed Info.plist at accept time (SA 4.1). Otherwise stop and escalate |
| TR/SP-36 | none (no carrier in SEC 12) | Changed by PD-47: nothing is notarized in the first release. The ad hoc signed `.pkg` and app are blocked at first launch and open through Open Anyway; `curl` downloads skip quarantine | Browser download, first launch, Open Anyway, `spctl`; `curl` download; checksum compared with the published one | Results recorded | AC-55 wording, install guide (no Homebrew cask, CTO ruling) | Claim only: wording changes, no architecture change |

**Group F. Parser helper sandbox**

| Row | Aliases | Goal | Method | Pass criteria | Gates | Fallback if it fails |
|---|---|---|---|---|---|---|
| SA/S-2 | F2/S-3 (run together; SA/S-2 extends it: sandbox, rlimits, Argon2 run, spawn latency) | Helper launch shape, isolation and sandbox network denial | `inetdCompatibility` with `Wait` false under the helper account; `Wait` true accept-and-spawn fallback; `getpeereid` both ways; after sandbox entry try files, sockets, network, Mach lookups, signals, spawn; if the sandbox does not deny network, the DP-9 packet-filter rule for the helper uid; Foundation JSON and CryptoKit; a 1024 MiB Argon2id run; sustained 20 spawns a second for 60 seconds and a 100-connection burst | All as SA Appendix C and F2 section 8 row S-3; spawn to first answer under 20 ms at p95 | ADR 0004, SA-D2, SA-D9, WP-2, every helper job | Launch shape: `Wait` true accept-and-spawn (SA 3.2). Network denial (CTO ruling DP-9): a packet-filter rule that blocks all network for the helper account's uid; import decryption stays in the helper. If `pf` cannot match by user either: stop and escalate (SEC 13.1) |
| TM/SP-28 | none | One helper job cannot signal, attach to, or read another helper job | From one job, against another, under both launch shapes | All attempts fail | ADR 0004, WP-2, TB-14 | None in the sources: stop and escalate |

**Group G. Other design-changing rows (DESIGN_REVIEW 4.7)**

| Row | Aliases | Goal | Method | Pass criteria | Gates | Fallback if it fails |
|---|---|---|---|---|---|---|
| SA/S-1 | F3/S14 (replaced), TM/SP-22 (logout part), TR/SP-22 (logout part), TR/SP-28 (fast user switching part) | Non-root logout predicate with the pinned session `loginwindow` | macOS 15, 26, 27: read another user's `loginwindow` path, pid and start time; logout; fast user switching; screen lock; app kill; `launchctl bootout` of the app; a copy or the real binary started with `POSIX_SPAWN_START_SUSPENDED` | As SA Appendix C; logout locks within 5 seconds; nothing else locks; the suspended copy never keeps the predicate true | SA-D1, ADR 0012, WP-1 lock states, SEC 11.1 restart claim | FND-01 minimal root session watcher `<id>.sessiond` (SA 3.1 item 6), accepted by the CTO as fallback only; founder accepted it as PD-35 (e), formerly OQ-37, to be added only if this spike fails. If the founder rejects root code: lock on app disconnect, which needs explicit founder acceptance |
| SA/S-4 | none; reviewed with F5/SP-11 | Slot L derivation. Removed from the first release (PD-45, ADR 0010 option 3): slot L does not exist | Not run | Not applicable | ADR 0010 amendment (PD-45), SA-D4 | Returns with a new ADR only if break-glass is added later |
| F5/SP-11 (design pass) | TM/SP-18 (review part), TR/SP-18 (review part) | Internal cryptography review of the design before build (ADR 0042): test vectors checked against independent implementations plus an internal adversarial review recorded in the CTO worklog | Reviewer pass receives SEC 5, SA 5.2, the statement format, the label registry, the value record, manifest, names, markers, K_val wrap, anchor MAC, slot D and the age usage (slot L removed, PD-45) | No blocking finding open | ADR 0033, WP-10, all crypto formats | No fallback: blocking findings are fixed in the design (ADR amendments) before WP-10 starts. A second internal review pass on the code is the release gate (section 2.5); no paid external review (PD-46) |

### 2.4 Wave 2: rows that decide details before their work package

These run after Wave 1, or in parallel with it in the virtual machine or CI where no Touch ID is needed, and each must resolve before the work package it gates starts. "P0 then production" rows are restated in section 7.

**Key custody and lifecycle (gate WP-3, WP-10, WP-1 lock states)**

| Row | Aliases | Goal | Method | Pass criteria | Gates | Fallback if it fails |
|---|---|---|---|---|---|---|
| F1/SP-4 | none | Biometry change detection is stable | Add and remove fingers; 3 reboots | Keys work after add and remove under the test flag; `stateHash` identical across reboots, different after each change | Fingerprints-changed notice (SA 6.16), WP-3; the IND-04 wait trigger is removed (PD-45) | Source fallback: drop the alert (F1 section 8); the vault window then shows the generic Touch ID keys message and the owner restores from backup, so no ruling is needed |
| F1/SP-6 | TR/SP-30 (rotation part) | Inner-key replay refused; rotation crash-safe | Replay captured inner ciphertext after restart; 50 forced kills or virtual machine hard stops during rotation (real power cuts deferred, see 2.2 item 4), including the three phases of SA 5.3.2 | 10 of 10 replays rejected; Touch ID unlock every time; never needs a paper secret | ADR 0008 (REL-01 amendment), WP-10, WP-11 | None in the sources: stop and escalate |
| TM/SP-26 | none (extends F1/SP-6) | Anchors and hints fail closed against tampering and page replay | As root in a harness: edit `owner.hint` and `floor.hint`; replace `vault.db` with an older copy; corrupt an anchor row; write back only the pages of one item's policy row | No approval against a stale anchor; relock on mismatch or anchor MAC failure; `held` when a newer authenticated backup is visible; nothing below the compiled-in floor (TM 16) | SEC 5.8, WP-11, WP-10 | None in the sources: stop and escalate |
| F1/SP-8 | TM/SP-03 (deletion part), TR/SP-03 (deletion part) | Keychain deletion is handled without data loss | Owner-uid process deletes or corrupts keychain files | "Touch ID keys missing" shown; never asks for a paper secret on its own; no data lost | SA 6.16 (restore as the only way to new keys, PD-45), WP-3 | None in the sources: stop and escalate |
| F1/SP-9 | TM/SP-22, TR/SP-22, TR/SP-28 (FileVault and lifecycle part) | Lifecycle: reboot, logout, update, minor OS update, 2-hour sleep, password change, Migration Assistant (the Migration Assistant case needs a second Mac and is deferred, see 2.2 item 4) | As F1 section 8 row SP-9 with F1 RT-12 cases | Locked then one Touch ID; logout drops the VMK within 5 seconds; app crash does not; screen lock and fast user switching do not affect Free; grant expired after sleep | SA 7.1, AC-41, AC-42, WP-1, WP-3 | None in the sources: stop and escalate |
| F1/SP-10 | TM/SP-22 (Touch ID unavailable part) | Touch ID unavailable states | Three scenarios (PD-45): lid closed with a non-Touch ID keyboard; 5 failed matches; no biometric hardware reported at all (PD-40 immediate refusal, no popup, not counted). An unplugged or unpaired Touch ID keyboard is not a separate scenario: it is treated as Touch ID temporarily unavailable (PD-05, PD-40). The break-glass, fourth-use, re-issue, 48-hour and auto-login break-glass parts are removed | Correct app state and correct agent refusal each; the vault stays locked until Touch ID works | SEC 4.9, ADR 0010 (amended), WP-1, WP-3, AC-43 | None in the sources: stop and escalate |
| F1/SP-13 | TM/SP-25 (agent-induced outage part) | An agent cannot induce a Touch ID outage without the admin password; after keys are invalidated or missing, the only path to new keys is a restore with the recovery key; thief path T-099 | Unpair or forget a Magic Keyboard with Touch ID, disable Touch ID for unlock, from an owner process with Accessibility or Override; then, with keys invalidated or deleted and no recovery key, try every path to new keys | Outage impossible without the admin password; no path to new keys except a restore with the recovery key | SEC 4.9, WP-3 | If an outage is possible: the vault window shows the failure reason and re-pair guidance first, and the founder is told (F1 section 8) |
| SA/S-6 | none | Whether one evaluated `LAContext` authorises both the `outer` decrypt and a signature over a fresh unlock public key | One touch, two operations | Decides only | SEC 5.3 unlock row, WP-3, WP-10 | If no: the unlock key is not rotated per unlock (SA Appendix C). No amendment needed |
| F5/SP-10 | none | CryptoKit HKDF, ChaChaPoly and Crockford match published vectors | RFC 5869 vectors (Extract plus Expand, Expand only); nonce size; Crockford vectors | All match | WP-10 | None in the sources: stop and escalate |

**Process, transport and identity (gate WP-1 transport, WP-4, WP-5, WP-7, WP-9)**

| Row | Aliases | Goal | Method | Pass criteria | Gates | Fallback if it fails |
|---|---|---|---|---|---|---|
| F3/S4 | F1/SP-5, F4/S3 (requirement matrix part), TM/SP-06, TR/SP-06 | One admission rule per listener refuses everything but current genuine peers | Unsigned, ad hoc, other team, copied CLI, `DYLD_INSERT_LIBRARIES`, re-signed with `get-task-allow`, older build below the floor, Apple Development build with a high `CFBundleVersion`, wrong listener, second local account, non-privileged client finding a user-domain look-alike; `SecCodeCreateWithXPCMessage` on macOS 15 | Only current genuine peers of the right class pass; app refuses a look-alike service | ADR 0006, ADR 0007, SA-D5, WP-1, WP-3, WP-4, WP-5 | Version clause: signed Info.plist read at accept (SA 4.1). Anything else: stop and escalate |
| F4/S3 | TM/SP-07, TR/SP-07 | What attribution the core sees per launch method | Terminal, `open`, `launchctl`, `nohup`, wrappers, `npx`, Node and Python hosts | Reported program and start time right for honest launches; failures shown as "unknown program" | ADR 0029, WP-1 session table, AC-05, AC-40 | F4 section 9: simplify the popup to "a vault client on this Mac" and record it |
| TR/SP-27 | none (no carrier in SEC 12) | `LOCAL_PEERTOKEN` and `LOCAL_PEERCRED` after `SCM_RIGHTS`, `fork` and `exec` handoff | Hand a connected ssh-agent socket to another process and query | Decides how ssh-agent session labels are worded | ADR 0029, WP-7 labels | Labels stay "reported"; no architecture change |
| TR/SP-29 | none (no carrier in SEC 12) | Whether `SIGUSR1` to Node agent hosts opens an inspector | Send `SIGUSR1` to running Node-based agent hosts | Decides (low) | TM wording for same-user agent attacks; no work package | Wording only |
| F3/S2 | TR/SP-28 (upgrade and Migration Assistant part) | Role accounts and daemons survive OS updates and upgrades; copied vault fails closed | Minor update; major upgrade 15 to 26 or 27 (virtual machine where the host allows); Migration Assistant to a second Mac (deferred to the roadmap or a later tester, see 2.2 item 4) | Survives; copied vault never unlocks with the old slot and falls into restore | ADR 0001, WP-9 marker table, SA 8 | None in the sources: stop and escalate |
| F3/S9 | TR/SP-37 (peer-credential socket part) | Socket node ACL, uid check and no pre-creation | Owner connects; second account refused; owner cannot unlink, rename or pre-create in `run/`; `/usr/bin/ssh` with `IdentityAgent` completes a bound login | All as F3 section 8 row S9 | WP-7, WP-9 | None in the sources: stop and escalate |
| F3/S12 | TM/SP-02 (toggle part), TM/SP-25 (login item part) | Whether switching off the daemon in Login Items needs admin, and what the vault shows | Toggle Background Items | Recorded; vault shows the state | WP-9, WP-3 status page | Recorded only; wording and guidance |
| F3/S13 | TM/SP-25 (LaunchAgent part) | App relaunch; owner control of the LaunchAgent | Kill the app; `launchctl bootout` and `disable` without admin; Ask while the app is down | Relaunch within 5 seconds; behaviour recorded; Ask expires per C-2 | SA 3.4, WP-3 | Recorded; denial of service of Ask only (SA 3.4) |
| TM/SP-25 | TR/SP-25 | Non-admin logout, restart and login-item control; readability of `/etc/pam.d/sudo_local` and of other apps' privacy grants | As TM 16 | Decides check or guidance in SEC 4.10 | WP-3 setup checks | Guidance with a button to the System Settings pane instead of a check (SEC 4.10) |
| F3/S11 | TM/SP-21, TR/SP-21 | Sandboxed agents reach the shim | Claude Code with sandbox on and off; Codex defaults | Shim reaches `<id>.agent`; required settings recorded | WP-4 setup docs | Informs only; document the settings |
| F2/S-4 | none | Hand-written MCP shim passes conformance in both eras | Tools-only stdio server, 2025-11-25 and 2026-07-28 | Applicable conformance tests pass; Claude Code (both runtimes), Codex, LM Studio work; under 1,000 lines | ADR 0018, WP-4 | Adopt the Swift SDK if it reached Tier 2 with 2026-07-28, else the shim only in Rust with `rmcp` and a minimal C XPC client (F2 section 8). Either needs an ADR 0003 amendment |
| F4/S1 | TM/SP-08, TR/SP-08 | Client matrix, blocking limits, session root stability | Claude Code, Codex, LM Studio, OpenCode; both eras; tasks; block 50 s, 90 s, 6 min; restart and exit | Every client completes `tools/list` and `tools/call`; 50-second block never killed; root (pid, start time) stable across shim restarts | ADR 0018, ADR 0019, WP-4 | F4 section 9: if a client runs MCP servers inside its sandbox or cannot reach the Mach service, stop and escalate (transport reconsidered) |
| F2/S-5 | TR/SP-37 (dependency count part) | Dependency ceiling holds | Resolve the full build with lock files only | At most the SEC 8 allowlist; zero third-party plugins or macros; licences on the allowlist; offline release build from vendored sources | ADR 0003, M0 | Re-run the F2 comparison with measured numbers: stop and escalate |

**Parsers, hygiene and egress (gate WP-1, WP-2, WP-4, WP-7)**

| Row | Aliases | Goal | Method | Pass criteria | Gates | Fallback if it fails |
|---|---|---|---|---|---|---|
| F2/S-1 (P0 then production) | TR/SP-37 (ssh-agent part), TR/SP-34 (parser part) | Swift parsers work and survive fuzzing | Prototype ssh-agent parser with `session-bind` and rules 1 to 11; Bitwarden import of PBKDF2 and Argon2id; fuzzing location established (F2 RT-10) | P0: interoperates with `/usr/bin/ssh` against stock `sshd` including ProxyJump; refuses unbound, second bind, forwarding bind, wrong host; `-strict-memory-safety` with no `unsafe` outside the audited module; a fuzzing setup for Swift exists and its location is recorded. Production: 24 hours per parser, zero crashes and hangs; parsing code under 3,000 lines | ADR 0003, ADR 0004, WP-2, WP-7 | Switch the helper to Rust, option C, not B (F2 section 8). ADR 0003 and 0004 amendments |
| F2/S-2 (P0 then production) | TM/SP-19 (memory part), TR/SP-19 (memory part) | Secrets do not survive in memory beyond documented sinks | `~Copyable` buffer with `mlock` and `memset_s`; SSH signing, header injection, scrubber, TOTP, import; dump core and helper memory as root | Canary absent except in a documented list of Foundation or URLSession sinks | SEC 6, WP-1, WP-2, WP-10 | Redesign buffer handling (F2 section 8); stop and escalate if copies remain in code we own |
| F4/S2 (http_request part P0 then production; gateway part day two) | TM/SP-09, TR/SP-09, TR/SP-31 | Egress cannot reach an unrecorded host, leak the key, or follow a redirect; header allowlist holds | Host-parse fuzzing, echo and redirect server, header allowlist and prefix cases (SEC 4.8); for TR/SP-31 the base-URL matrix (`curl`, `fetch`, Go, `gh`, git through prefix URL) is recorded for the day-two gateway and for AC-17 route listing | No host-parse variant reaches an unrecorded host; injected value absent from agent-visible bytes in known encodings; no redirect carries it; allowlist cases refused. Gateway browser attacks are day two and not run for release one | ADR 0020, SEC 4.8, WP-1, AC-15, AC-16, AC-17 | Failures are fixed in WP-1. Gateway rows are deferred with the gateway (ADR 0021) |
| TM/SP-27 | none | Whether another same-user process can read a `vault run` child's environment; whether `--stdin` avoids it | `KERN_PROCARGS2`, `ps -E` on 15, 26, 27; grandchildren; crash reports | Decides hand-over guidance and the SEC 11.1 hand-over row | ADR 0024, WP-4 `vault run` docs | Guidance prefers `--stdin` (T-102); wording only |

**Storage, log and backup (gate WP-8, WP-11, WP-12)**

| Row | Aliases | Goal | Method | Pass criteria | Gates | Fallback if it fails |
|---|---|---|---|---|---|---|
| F5/SP-1 | TM/SP-17 (build part), TR/SP-17 (build part) | SQLCipher 4.21.x builds into a Swift daemon with the right options | Vendored amalgamation, Common Crypto provider, `SQLITE_TEMP_STORE=3`, static link | `cipher_version` and `cipher_provider` correct inside the daemon; `temp_store=FILE` has no effect; no system `libsqlite3` symbols resolve; keyless file reads as random | ADR 0013, WP-11 | None in the sources: stop and escalate |
| F5/SP-2 | TM/SP-17 (spill part), TR/SP-17 (spill part) | No plaintext spill | Canary values and names; large queries, `VACUUM`, transactions bigger than the page cache, the export, `kill -9` at random points; WAL and rollback modes | Zero canary hits in `data/`, the core account's temporary directories and `/private/var/folders`; swapped page and truncated file fail to open | ADR 0013, WP-11 | SQLCipher 5.x final, or block the build (F5 section 8) |
| F5/SP-3 (P0 then production) | none | Durability, latency, size and hostile load | Thousands of kills and simulated power loss; p50, p95, p99 of one release-entry commit with `fullfsync` under 8 and 32 concurrent requests and background writes; simulated year; `cipher_memory_security` cost | No acknowledged entry lost; `integrity_check` and chain verify; budgets of SA 9.1 restated from measurement; Free resumes within one minute after disk space returns | ADR 0013, ADR 0014, ADR 0038, SA 9, WP-11, WP-12, DP-10 | Group commit is already adopted; numbers in SA 9 and ADR 0038 are restated by amendment from the measurement |
| F5/SP-4 | F3/S8, TM/SP-13, TR/SP-13 | The core cannot write cloud folders; the app courier can; descriptor passing works | iCloud Drive, Dropbox, external drive; 100 MB over XPC; TCC prompts | Core refused; app writes, reads back and restore-verifies; prompts recorded | ADR 0015, WP-8, WP-3 courier | None in the sources: stop and escalate |
| F5/SP-5 | TM/SP-14, TR/SP-14 | Upload status, eviction, remote delete propagation | `ubiquitousItemIsUploadedKey`; Dropbox through File Provider | Decides PD-18 status wording | ADR 0015, WP-8, PD-37 (formerly OQ-39) | Dropbox shown as "written, upload not confirmable" (SA 5.4) |
| F5/SP-6 | F2/S-7 (absorbed), TM/SP-18, TR/SP-18 | age hybrid end to end with the pinned binary | Recovery key to seed to `AGE-SECRET-KEY-PQ-` identity to `age1pq` recipient matches pinned vectors; 100 MB from stdin; stock age 1.4.x and the published script decrypt; `-R /dev/fd/3` and `-i -`; tampered, truncated and misaddressed files fail; header check | All pass; identity never on disk | ADR 0015, SA-D7, WP-8 | Vendored Go wrapper over `filippo.io/age` reading key material from a descriptor, same file format (SA 4.11). B-3 only if the hybrid recipient itself fails |
| TM/SP-29 | none (extends F5/SP-6) | What the age child can reach when started by a launchd daemon | Network and file reach during restore | Decides | SEC 13.1, WP-8 | The vendored wrapper speaks the helper frame protocol and runs under the helper account (SEC 13.1). ADR 0015 amendment |
| F5/SP-8 | TR/SP-34 | Bitwarden import vectors decrypt in the helper | Sample export and fresh PBKDF2 and Argon2id exports; wrong passphrase; out-of-range parameters; 1,024 MiB Argon2id; imported passkey item is kept owner-only and unused (signing is a later test, PD-45 c); TOTP, Steam, SSH, `keyValue` formats | All as F5 section 8 row SP-8, run inside the helper | WP-2 import, AC-30, AC-49 | None in the sources: stop and escalate |
| F5/SP-9 | TR/SP-35 | Time Machine exclusion and local snapshots | `tmutil isexcluded` after install, update, rewrite; real Time Machine run | Recorded | SEC 11.2 wording, WP-9 | Wording only (F5 RT-12) |

**Browser (gate WP-5, WP-6)**

| Row | Aliases | Goal | Method | Pass criteria | Gates | Fallback if it fails |
|---|---|---|---|---|---|---|
| F4/S6 | TM/SP-24 (passkey part), TR/SP-24 (passkey part) | Out of the first release (PD-45 c): passkey override, WebAuthn client checks, conditional pass-through | Main-world override with fallback in Ego Lite and Chrome; modal and conditional get; 5-minute popup with idle service worker; site timeout; F4 RT-4 vectors | Modal get signs only after Touch ID; conditional get untouched; no reply lost in a 5-minute wait; `create()` always native | ADR 0023, WP-6, WP-1 WebAuthn, AC-46 | None in the sources: stop and escalate; passkeys are not claimed until it passes |
| F4/S8 | none | Fill targets exactly one tab | Multiple tabs, windows and browsers on one site; redirects during fill; cross-origin login iframes | Exactly one tab filled or a clear refusal; no fill after an origin change | WP-6, AC-21 | None in the sources: stop and escalate |
| TR/SP-33 | none (no carrier in SEC 12) | Password generation fits real signup and change pages | 20 real pages: `passwordrules`, quirks, `.well-known/change-password`, success detection | Decides the generator rules and quirks list (SA 6.7 step 3) | WP-6, WP-1 generator, AC-22 | Quirks list extended; no architecture change |

**QA tooling (gate M1 CI, the T2 tier and the T3 rigs; joined Phase 0 by CTO ruling, 2026-12-07)**

Pass criteria are those of TESTING_STRATEGY 13.3; the rows are listed here so Phase 0 has one plan.

| Row | Aliases | Goal | Method | Pass criteria | Gates | Fallback if it fails |
|---|---|---|---|---|---|---|
| QA/S-1 | none | T2 virtual machine capability | Disposable macOS guest on Apple silicon: accounts and role accounts, package install, launch daemons, reboot, login window, logout and login, preloaded privacy permissions, clean-image restore per job | As TESTING_STRATEGY 13.3 | M1 CI, every T2 suite, ADR 0036 | The self-hosted design of TESTING_STRATEGY section 2 stands |
| QA/S-2 | none | Fuzz toolchain | Coverage-guided engine or in-process harness for Swift 6 with sanitizers on macOS and, for portable modules, Linux; against the sandboxed helper over its real pipe | As TESTING_STRATEGY 13.3 | RG-04, every helper job, Linux T1 scope | None in the sources: stop and escalate |
| QA/S-3 | none | Power-cut and benchmark rig | Switchable power at an observed file event (PD-46: virtual machine hard stop at the event; a real power rig needs a spare Mac and is deferred); benchmark client on the real faces | As TESTING_STRATEGY 13.3 | MS-19, SA/S-7 power cases, F5/SP-3 latency | None in the sources: stop and escalate |
| QA/S-4 | none | UI automation on the VM | Drive and snapshot the popup, owner window and extension in T2 under the test identity | As TESTING_STRATEGY 13.3 | AC-05, AC-06, AC-26 T2 parts | Those checks move to T3 |
| QA/S-5 | none | Canary scanner | Raw disk-image scan for a planted canary in freed blocks, swap and the unified log archive | As TESTING_STRATEGY 13.3 | SC spill scans, RG gates that rely on them | None in the sources: stop and escalate |

### 2.5 Wave 3: gates passed only by production code

These are not Phase 0 prototypes. They are listed here so the spike plan is complete; each is an exit criterion in section 7.

| Row | Aliases | Goal | Method | Pass criteria | Gates | Fallback if it fails | Milestone |
|---|---|---|---|---|---|---|---|
| F4/S7 | none | PD-10 indistinguishability on every face | For each face, compare replies, timing, log growth and backup side effects for no secret, Never secret, unconfirmed agent-supplied place, unknown handle and Never handle; `create_secret` on new, covered and Never-covered places; refusal-row budget hit (F5/SP-2 indistinguishability test, F5 RT-4) | Byte-identical replies apart from `Date`; timing not separable from noise over 10,000 samples per case; identical log row lengths, counts and backup scheduling | SEC 11.1 Never claim, INV-04, AC-10, AC-48 | None in the sources: fix the product; if the property cannot be reached, stop and escalate | M4 exit |
| F4/S4 | TM/SP-12, TR/SP-12 | SSH bind coverage and fail-closed behaviour | `/usr/bin/ssh`, Homebrew ssh, Apple Git over SSH, VS Code Remote-SSH, one libssh2 and one Go tool; ProxyJump; `ForwardAgent yes`; locked-vault binds; differential test against stock `ssh-agent` with `ssh-add -h`; parser fuzzing | OpenSSH clients log in to recorded hosts and are refused elsewhere; non-binding clients fail closed with a reason in `vault why`; forwarding refused; no case where the vault signs and the oracle refuses; no crash or acceptance of malformed data | SEC 11.1 SSH claim, ADR 0022, AC-18 | F4 section 9: if a needed client does not bind, revise the SSH rules or add an owner-set labelled exception, through an ADR 0022 amendment. Until it passes, the SSH claim is not made | M5 exit |
| SA/S-7 | none | Crash-safe commits | Fault injection kills the core at every step of setup, restore, recovery-key re-issue, migration and the three phases of slot rotation; hard stop of the macOS virtual machine at the slot rename (a real power cut is deferred, see 2.2 item 4) | Vault opens with exactly the old or exactly the new key set; no WAL shared across generations; a crash-looping migration reaches `degraded` without a fourth Touch ID request (SA Appendix C) | ADR 0035, ADR 0008 and ADR 0016 amendments, WP-11 | None in the sources: fix the product; stop and escalate if a staged operation cannot be made atomic | M3 exit (extended at M7) |
| SA/S-8 | none | Install, uninstall and reinstall converge | On the T2 virtual machine: install, setup, uninstall in each mode, install again; postinstall killed after each step and re-run; every row of the role-account marker table | Re-run converges; marker rows behave as SA 3.11 states; after remove everything no process, plist, account, keychain key or data remains | ADR 0001, ADR 0034, WP-9 | None in the sources: fix the product; stop and escalate | M2 exit (final at M7) |
| F5/SP-7 | none | Full setup, restore, rotation and re-issue on a second Mac (PD-46: run restore on a clean guest in the virtual machine with software keys; the real second-Mac case is deferred to the roadmap or a later tester) | Setup verifies backup 1 with the typed key; restore on a clean Mac; re-issue; supersession markers; copy 2 ordering; hostile destination files (FIFO, symlink to `/dev/zero`, wrong size) at unlock, restore and import | Identical values after restore; every payload resealed; new backup restores; old-epoch files deleted; log chain continuous; an older database keeps agents refused until the owner chooses; hostile files refused without holding unlock (F5 section 8, SEC 12) | ADR 0015, ADR 0017, AC-33, AC-34, AC-35 | None in the sources: fix the product; stop and escalate | M7 exit |
| F1/SP-12 | TM/SP-05, TR/SP-05 | Informs: what screen control and look-alike windows can do | Synthetic clicks (Accessibility, Override), reading window text, capture exclusion, Touch ID sheet naming, hostile popup text corpus, non-activation delay and queue count with two competing agents, owner-window edits driven by an Accessibility agent | Results recorded and published internally; no claim is made from them | User documentation, SEC 11.2 wording | None: informs only | M4 exit |
| TM/SP-23 | TR/SP-23 | Reproducible unsigned builds and attestations | Same tag built twice on clean pinned images; compare unsigned binaries, the age binary and the extension against the store package; CDHash procedure of 9.5 | Unsigned outputs equal; attestations verify; CDHash procedure works | ADR 0027, SEC 8, release gate | OPE-05: publish the verifiable subset and do not call the product reproducible as a whole | M8 exit |
| F5/SP-11 (code pass) | TM/SP-18 (review part), TR/SP-18 (review part) | Internal cryptography review of the implemented crypto modules (ADR 0042) | The internal review pass receives the WP-10 modules, the vectors and the format document as built, with results recorded in the CTO worklog | No blocking internal finding open (ADR 0033 rule, ADR 0042) | Release gate | Close every blocking finding before release; the reviewed modules are then frozen (9.2 item 9) | M8 exit |

Not a spike but a release gate with the same weight: AC-38 network observation (no vault data to any project server), M8 exit.

### 2.6 Alias index

Every spike ID in the sources resolves to the row or rows that carry it; where a source test is split, each row names the part it carries. "Retired", "replaced" and "absorbed" entries are kept visible.

| Source | ID | Row |
|---|---|---|
| F1 panel | F1/SP-1 | F1/SP-1 |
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
| | F1/SP-15 | F1/SP-15 (Wave 1, ADR 0043) |
| F2 panel | F2/S-1 | F2/S-1 |
| | F2/S-2 | F2/S-2 |
| | F2/S-3 | SA/S-2 (run together; SA/S-2 extends it) |
| | F2/S-4 | F2/S-4 |
| | F2/S-5 | F2/S-5 |
| | F2/S-6 | F2/S-6 |
| | F2/S-7 | F5/SP-6 (absorbed; F5 ruling chose the Go reference binary) |
| F3 panel | F3/S1 | F3/S1 |
| | F3/S2 | F3/S2 |
| | F3/S3 | F3/S3 |
| | F3/S4 | F3/S4 |
| | F3/S5 | F3/S5 |
| | F3/S6 | Retired (DP-3); aliases moved to F3/S7 |
| | F3/S7 | F3/S7 |
| | F3/S8 | F5/SP-4 |
| | F3/S9 | F3/S9 |
| | F3/S10 | F3/S10 |
| | F3/S11 | F3/S11 |
| | F3/S12 | F3/S12 |
| | F3/S13 | F3/S13 |
| | F3/S14 | SA/S-1 (replaced, SEC 12) |
| F4 panel | F4/S1 | F4/S1 |
| | F4/S2 | F4/S2 |
| | F4/S3 | F3/S4 (requirement matrix) and F4/S3 (attribution) |
| | F4/S4 | F4/S4 (Wave 3) |
| | F4/S5 | F4/S5 |
| | F4/S6 | F4/S6 |
| | F4/S7 | F4/S7 (Wave 3) |
| | F4/S8 | F4/S8 |
| F5 panel | F5/SP-1 | F5/SP-1 |
| | F5/SP-2 | F5/SP-2 |
| | F5/SP-3 | F5/SP-3 |
| | F5/SP-4 | F5/SP-4 |
| | F5/SP-5 | F5/SP-5 |
| | F5/SP-6 | F5/SP-6 |
| | F5/SP-7 | F5/SP-7 (Wave 3) |
| | F5/SP-8 | F5/SP-8 |
| | F5/SP-9 | F5/SP-9 |
| | F5/SP-10 | F5/SP-10 |
| | F5/SP-11 | F5/SP-11 (design pass, Wave 1; code pass, Wave 3) |
| SA Appendix C | SA/S-1 | SA/S-1 |
| | SA/S-2 | SA/S-2 |
| | SA/S-3 | SA/S-3 |
| | SA/S-4 | SA/S-4 |
| | SA/S-5 | SA/S-5 |
| | SA/S-6 | SA/S-6 |
| | SA/S-7 | SA/S-7 (Wave 3) |
| | SA/S-8 | SA/S-8 (Wave 3) |
| | SA/S-9 | SA/S-9 |
| TM section 16 (TR/SP-01 to TR/SP-25 are the same tests) | TM/SP-01, TR/SP-01 | F3/S3 |
| | TM/SP-02, TR/SP-02 | F3/S1 (toggle part F3/S12) |
| | TM/SP-03, TR/SP-03 | F1/SP-1 (deletion part F1/SP-8) |
| | TM/SP-04, TR/SP-04 | F1/SP-2 |
| | TM/SP-05, TR/SP-05 | F1/SP-12 |
| | TM/SP-06, TR/SP-06 | F3/S4 (old build part F3/S7) |
| | TM/SP-07, TR/SP-07 | F4/S3 |
| | TM/SP-08, TR/SP-08 | F4/S1 |
| | TM/SP-09, TR/SP-09 | F4/S2 (`http_request` engine part F2/S-6) |
| | TM/SP-10, TR/SP-10 | F4/S5 (Chrome, Brave, Edge part F3/S10) |
| | TM/SP-11, TR/SP-11 | F4/S5 |
| | TM/SP-12, TR/SP-12 | F4/S4 |
| | TM/SP-13, TR/SP-13 | F5/SP-4 |
| | TM/SP-14, TR/SP-14 | F5/SP-5 |
| | TM/SP-15, TR/SP-15 | Retired (TM 16): tested custody option C1; nothing depends on it; not run |
| | TM/SP-16, TR/SP-16 | F3/S7 (re-scoped by DP-3; F3/S6 retired) |
| | TM/SP-17, TR/SP-17 | F5/SP-1 and F5/SP-2 |
| | TM/SP-18, TR/SP-18 | F5/SP-6 (review part F5/SP-11) |
| | TM/SP-19, TR/SP-19 | F1/SP-7 (app) and F2/S-2 (memory) |
| | TM/SP-20, TR/SP-20 | F3/S5 (app location part SA/S-5) |
| | TM/SP-21, TR/SP-21 | F3/S11 |
| | TM/SP-22, TR/SP-22 | F1/SP-9 (with F1/SP-10 and SA/S-1) |
| | TM/SP-23, TR/SP-23 | TM/SP-23 (Wave 3) |
| | TM/SP-24, TR/SP-24 | F3/S10 and F4/S5 (host part), F4/S6 (passkey part) |
| | TM/SP-25, TR/SP-25 | TM/SP-25 (with F3/S12, F3/S13, F1/SP-13) |
| TM section 16 only | TM/SP-26 | TM/SP-26 |
| | TM/SP-27 | TM/SP-27 |
| | TM/SP-28 | TM/SP-28 |
| | TM/SP-29 | TM/SP-29 |
| TR section 6 only | TR/SP-26 | F3/S5 |
| | TR/SP-27 | TR/SP-27 |
| | TR/SP-28 | F3/S2 (with F1/SP-9 and SA/S-1) |
| | TR/SP-29 | TR/SP-29 |
| | TR/SP-30 | F1/SP-1, F1/SP-2, F1/SP-3, F1/SP-6 |
| | TR/SP-31 | F4/S2 |
| | TR/SP-32 | Not scheduled: conditional on reopening `webAuthenticationProxy` (TR 6); runs only if the CTO reopens passkey origin design |
| | TR/SP-33 | TR/SP-33 |
| | TR/SP-34 | F5/SP-8 (parser part F2/S-1) |
| | TR/SP-35 | F5/SP-9 |
| | TR/SP-36 | TR/SP-36 |
| | TR/SP-37 | F2/S-1, F2/S-5, F2/S-6, F3/S9 |

### 2.7 Phase 0 exit criteria

- Every Wave 1 and Wave 2 row is pass, or fail with its source fallback taken and the ADR amended and approved, or escalated and ruled on by the CTO.
- F1/SP-14 and F1/SP-15 (PD-47) are pass, or the founder has chosen between paying for the Apple account and a stated weaker guard, recorded in a new PD and ADR; there is no silent fallback.
- Every fallback taken is reflected in SA, SEC and the ADRs before the dependent work package starts. The Build agent never builds against a fallback that is not yet in the documents.
- Spike reports are in `docs/spikes/`, and each passing gate has a named T2 or T3 regression case in TESTING_STRATEGY.

---

## 3. Repository structure

### 3.1 Layout

One monorepo, one release train (ADR 0002). Swift Package Manager builds every Swift module and every command-line executable. An Xcode project exists only for the `.app` bundle, because the bundle needs its entitlements and asset catalog (no provisioning profile without a paid account, PD-47). Build scripts drive both and do all signing outside the build tools.

```text
/
  LICENSE                      AGPL-3.0 text (PD-28, AC-58)
  CLA.md, CONTRIBUTING.md      CLA in force before the repository is public or takes an outside contribution
  SECURITY.md, README.md       Disclosure policy; claims copied only from SEC 11 (IND-01)
  AGENTS.md                    Contributor rules for agents (separate deliverable); its commit rule (sign-off, title only) is project policy (CTO ruling, 2026-12-07)
  Package.swift                SwiftPM manifest: all Swift modules, executables and test targets
  Package.resolved             Must list no third-party package (ADR 0003)
  Sources/                     Production Swift modules (3.2)
  Executables/                 Thin main.swift per executable (3.3)
  App/                         Xcode project for <Vault>.app: SwiftUI views, entitlements, Info.plist
  Extension/                   MV3 browser extension source and manifest (WP-6)
  third_party/
    sqlcipher/                 Committed amalgamation from the signed 4.21.x tag, plus regen script and pinned tag hash
    argon2/                    Argon2 reference implementation (C), pinned revision
    age/                       age source at a pinned tag with vendor/ (Go modules), built with -mod=vendor, cgo off
    ALLOWLIST.md               One entry per code base: owner, revision, reason, second reviewer, licence (SEC 8)
  Tests/                       T1 unit and property tests per module
  TestSupport/                 DeviceKeysSoftware and test-identity fixtures; never linked into a release target
  IntegrationTests/            T2 suites run in the macOS CI virtual machine under the test identity
  Fuzz/                        One harness per parser; each records where it runs (SEC 7, F2 RT-10)
  Fixtures/compat/             One fixture vault and one backup set per released format version (SA 5.7 item 10)
  Vectors/                     Published test vectors: HKDF labels, statement encoding, slot D, value record, manifest, names, age CCTV, Bitwarden, Crockford, WebAuthn, TOTP
  Packaging/                   Distribution XML, preinstall and postinstall, plist templates, designated requirements, entitlements per binary, uninstall tool resources
  scripts/                     build, reproduce, compare-unsigned, sign (release Mac only), checksums, sign-manifest, sbom, check-deps, check-linkage, check-allowlist, check-symbols, check-banned-apis, regen-sqlcipher, expiry-calendar
  spikes/                      Phase 0 prototypes only (2.1); never imported by Sources/
  .github/workflows/           CI definitions (section 9)
  docs/                        Existing design documents; docs/format/ (published format document and label registry); docs/spikes/ (spike reports); docs/runbooks/ (release runbook, 9.6)
```

### 3.2 Swift modules

"Pure" means: no import of XPC, Security, LocalAuthentication, CryptoKit, Network, SystemConfiguration or AppKit, so the module builds and runs its T1 tests on Linux as well as macOS (SA 3.13 item 5, E-6). Pure modules keep Foundation use to value types where possible, so fuzzed code equals shipped code (SEC 7).

| Module | Kind | Contents | Architecture |
|---|---|---|---|
| `VaultTypes` | Pure | Identifiers, guard levels, envelope types, the refusal and status vocabulary with exact messages and exit codes, limit constants, the clock protocol | SA 4.5, 4.12, 3.13 item 3 |
| `VaultWire` | Pure | `BoundedReader` (non-trapping, overflow-checked), helper frame codec, Crockford base32 codec, fixed-width field encodings | SA 4.3; ADR 0005; SEC 5.5 |
| `VaultStatement` | Pure | Approval statement format 1: deterministic CBOR encoder (core) and fixed-template decoder for rendering (app) | SEC 5.4; F1 6.4; ADR 0011 |
| `VaultPolicy` | Pure | Check order steps 2 to 7 as decisions, grants, request lifecycle, popup queue, cut-off, token buckets, write limits, session table rules, lock state machine | SA 4.4, 7.1 to 7.4; SEC 4 |
| `VaultParsers` | Pure | Parsers that run only in the helper: `fields`, `ssh`, `nm`, `webauthn`, `names`, `http_resp`, export envelope | SA 4.3; ADR 0004 |
| `VaultSSHRules` | Pure | ssh-agent message semantics and sign-time rules 1 to 11 as byte comparisons over helper output | SA 4.7; F4 6.7.2; ADR 0022 |
| `VaultSecretBuffer` | Platform (Darwin, Glibc) | The one audited `unsafe` module: `~Copyable` buffer, `mlock`, `memset_s`; also the `sandbox_init` call used by the helper | SEC 6; F2 6.1 |
| `VaultCrypto` | macOS | HKDF label registry, value seal, slot D inner layer, anchor MAC, operation digest, name tags, K_val wrap, log entry hash, password generator, TOTP | SEC 5; SA 5.2; ADR 0016 |
| `VaultWebAuthn` | macOS | Later, not in the first release (PD-45 c). WebAuthn client checks, `clientDataJSON`, authenticator data, ES256 assertion | SA 4.8.3; ADR 0023 |
| `VaultImport` | macOS | Bitwarden decryption (PBKDF2, Argon2id, HKDF-Expand, HMAC then AES-256-CBC) and item mapping; helper only | SA 4.3 `import`; SEC 5.1 |
| `VaultStore` | macOS | SQLCipher wrapper, runtime guard, schema, migrations, generation directories, `CURRENT` commit, writer queue with group commit, read pool, disk reserve | SA 5.3, 5.7; ADR 0013, 0035 |
| `VaultLog` | macOS | Hash chain, fixed-length refusal rows, pending-aggregate rows, refusal-row budget, segments, locked-period buffer, chain verification | SA 5.5; ADR 0014, 0038 |
| `VaultBackup` | macOS | ustar writer, manifest, delta and segment files, names, retention, deletion guards, pre-encryption check, pipeline self-test, age child runner, rollback detection | SA 5.4, 5.6, 4.11; ADR 0015, 0017 |
| `VaultEgress` | macOS | Request construction from parts, header drop list, injection allowlist, scrubber, URLSession engine, Network.framework fallback engine if taken | SA 4.9; SEC 4.8; ADR 0020 |
| `VaultXPCProtocol` | macOS | Message definitions per listener as plist types with fixed caps, `proto` constants and ranges | SA 4.1, 4.2, 4.5, 4.8.1 |
| `VaultXPCServer` | macOS | Mach listeners, one requirement per listener set before resume, peer admission (SA-D5), owner-uid check, per-connection serial queues | SA 4.1; ADR 0006, 0007 |
| `VaultXPCClient` | macOS | Privileged connection with the core's requirement pinned, per-call deadlines, `vault_unavailable` mapping | SA 4.1; ADR 0006 |
| `VaultPlatform` | macOS | Pinned `loginwindow` predicate, console-user notifications, `getpeereid`, socket node ACL, `statvfs`, process facts for attribution, helper socket connect, `posix_spawn` of the age child | SA 3.1, 3.8, 7.4; ADR 0012, 0029 |
| `VaultCore` | macOS | The core actor and handlers for every listener and socket, egress, ssh-agent server, fill relay, owner actions, setup, unlock, rotation, status ring | SA 3.1, 6, 7 |
| `DeviceKeys` | macOS | The `DeviceKeys` protocol only | SA 3.3, 3.13; ADR 0036 |
| `DeviceKeysSecureEnclave` | macOS | Secure Enclave and LocalAuthentication implementation; release app only | SA 3.3; ADR 0009 |
| `DeviceKeysSoftware` | macOS, `TestSupport/` | Software key implementation for the test identity; test bundles only | SA 3.13; ADR 0036 |
| `MCPServer` | Pure | Hand-written MCP stdio server, both protocol eras, tools-only | SA 4.5; ADR 0018 |
| `CSQLCipher` | C | Vendored SQLCipher with `SQLITE_TEMP_STORE=3`, Common Crypto provider, static | ADR 0013 |
| `CArgon2` | C | Vendored Argon2 reference | SEC 5.1 |

**Linux note.** Linux T1 covers the pure modules, which take crypto through function parameters or protocols supplied by callers, and, by CTO ruling DP-12, `VaultCrypto` and the modules that import it, built against swift-crypto as a test-only dependency (an ALLOWLIST entry marked test-only). swift-crypto is never linked into a release target; `scripts/check-linkage` fails the build if it is.

### 3.3 Executables and what each links

| Executable | Process (SA) | Links | Must never link |
|---|---|---|---|
| `vaultd` | Core daemon (3.1) | `VaultCore` and its dependencies, `CSQLCipher` | `DeviceKeys*`, `MCPServer`, `VaultImport`, `CArgon2`, `VaultParsers`, swift-crypto |
| `vault-parse` | Parser helper (3.2) | `VaultParsers`, `VaultImport`, `VaultWire`, `VaultTypes`, `VaultSecretBuffer`, `CArgon2` | `VaultStore`, `CSQLCipher`, `VaultCrypto`, `VaultPolicy`, `VaultXPC*`, `VaultCore` |
| `vault` | MCP shim and CLI (3.5) | `MCPServer`, `VaultXPCClient`, `VaultXPCProtocol`, `VaultTypes`, `VaultSecretBuffer` | `VaultStore`, `CSQLCipher`, `VaultCrypto`, `VaultPolicy`, `VaultLog`, `VaultBackup`, `VaultParsers`, `DeviceKeys*` |
| `vault-nmhost` | Native host (3.6) | `VaultXPCClient`, `VaultXPCProtocol`, `VaultWire` (length framing only) | Any JSON parsing, and everything `vault` must never link |
| `vault-uninstall` | Uninstall tool (6.19) | `VaultTypes`, Foundation | Everything else |
| `<Vault>.app` | Owner app (3.3) | `VaultXPCClient`, `VaultXPCProtocol`, `VaultStatement`, `VaultTypes`, `VaultSecretBuffer`, `DeviceKeys`, `DeviceKeysSecureEnclave` (no Sparkle, DP-3) | `VaultStore`, `CSQLCipher`, `VaultCrypto`, `VaultPolicy`, `VaultParsers`, `VaultImport`, `CArgon2`, `DeviceKeysSoftware` |
| `age` | age reference binary (3.10) | Go source in `third_party/age` with vendored modules | Anything in Swift |

### 3.4 Dependency rules

1. Pure modules depend only on other pure modules and the Swift standard library (plus Foundation value types where unavoidable).
2. `VaultCore` is depended on only by `vaultd`. No module depends on an executable.
3. `CArgon2` links only into `vault-parse`. `CSQLCipher` links only into `vaultd`. swift-crypto links only into test bundles (DP-12).
4. `DeviceKeysSoftware` links only into test bundles. CI fails if any of its symbols appears in a release artifact (SA 3.13 item 1).
5. Agent-runnable binaries (`vault`, `vault-nmhost`) and the app hold no vault keys and link no storage, policy or key-hierarchy code.
6. The only `unsafe` code is in `VaultSecretBuffer` (SEC 6). `-strict-memory-safety` is on for every module linked into `vaultd` and `vault-parse`.
7. No third-party SwiftPM package, plugin or macro (ADR 0003). New third-party code needs an ALLOWLIST entry and an ADR 0003 amendment.
8. These rules are checked by `scripts/check-deps` (manifest graph) and `scripts/check-linkage` and `scripts/check-symbols` (built artifacts) on every pull request.

### 3.5 Build scripts and outputs

- `scripts/build` builds every target for arm64 with the pinned Xcode, SDK, Swift and Go versions, path remapping, `SOURCE_DATE_EPOCH`, and no embedded timestamps (OPE-05). Command-line executables embed an Info.plist section with `CFBundleIdentifier` and `CFBundleVersion`, so the requirement's version clause can be evaluated (SA 4.1; F3/S4 decides whether it works for tools).
- `scripts/package` assembles the payload tree with the owners and modes of SA 11 and builds an unsigned `.pkg` component and distribution.
- `scripts/sign`, `scripts/checksums` and `scripts/sign-manifest` run only on the release Mac (section 9).
- Two identities are built from one source tree: production (`<id>`, ad hoc signed, PD-47) and test (`<test-id>`, different role accounts, install root, plists, Mach services; ad hoc signed). The identity is a build setting; no runtime "test mode" exists (SA 3.13).

---

## 4. Component work packages

Twelve work packages. Four of them are modules inside the core process, not separate processes: **ssh-agent (WP-7)**, **crypto (WP-10)**, **storage and migrations (WP-11)** and **log (WP-12)**. They are separate packages so they can be built and reviewed in parallel, but they run inside `vaultd`. Acceptance criteria whose founder item is decided are built to the decided PD text; a criterion tied to a still-open item (OQ-13, OQ-30, OQ-36) is built to SA as written, and the answer may change the criterion text, not the build.

### WP-1 Core (`vaultd`)

- **Responsibilities.** The only enforcement point: the lock state machine, check order, grants, popup queue and request lifecycle, cut-off, sessions and attribution, statement minting and signature verification, egress engine for `http_request`, fill relay, TOTP, WebAuthn client (later, PD-45 c), owner actions, setup and unlock orchestration, logout lock, floors and anchors, degraded state and liveness, helper pool, status ring. Never shows UI or prompts.
- **Implements.** SA 3.1, 3.13 item 3 (clock seam), 4.1, 4.2 (core side), 4.4, 4.5 (core side), 4.8.1 to 4.8.3, 4.9, 4.12, 6.2 to 6.12, 6.16, 6.18, 6.20, 7.1 to 7.4, 8, 10.
- **Data entities.** Vault, trust anchors, item, item version, place of use, session, approval record, cut-off state, agent write counters; memory-only grants, popup queue, statement store (SA 5.1).
- **Security requirements.** SEC 1 (INV-01 to INV-08), SEC 3, SEC 4.1 to 4.9, SEC 5.4, SEC 6, SEC 7, SEC 10. Non-trapping input everywhere on agent-reachable paths (ADR 0005). No `print` or `NSLog`; `Logger` with private interpolation only (SA 10).
- **Acceptance criteria.** AC-01, AC-02, AC-03, AC-04 (core part), AC-05, AC-06, AC-07, AC-08, AC-09 (as amended by PD-29, formerly OQ-29: approval survives a screen lock; Ask request while locked with no live approval is refused at once with `owner_away`), AC-10, AC-11, AC-12, AC-13, AC-14 (refusal part), AC-15, AC-16, AC-17, AC-19 (core part), AC-21 (core part), AC-36, AC-37, AC-39 (A-14 settled by design), AC-40, AC-41, AC-42, AC-43 (PD-40, formerly OQ-42: immediate `touch_id_unavailable` refusal when the Mac reports no biometric hardware), AC-45, AC-46 (core part), AC-48, AC-50, AC-51, AC-57.
- **Depends on.** WP-10, WP-11, WP-12, WP-2 (helper jobs). Spikes: SA/S-1, F1/SP-15, F3/S4, F4/S3, F2/S-6 (or SA/S-3), F4/S2, F2/S-2, F1/SP-9, F1/SP-10, TM/SP-26. Decision points: DP-1 (IND-06), DP-2 (IND-07), DP-5 (SA 6.20 count), DP-6 (ADR 0028 numbers), DP-8 (Ask-login wording).

### WP-2 Parser helper (`vault-parse`)

- **Responsibilities.** Parse every agent-reachable byte stream in a sandboxed, socket-activated process under its own role account, one process per job, and return flat length-prefixed results. Jobs: `fields`, `ssh`, `nm`, `webauthn`, `import`, `names`, `restore` (DP-1), `manifest` (DP-3), and `http_resp` only if the SA-D3 fallback is taken.
- **Implements.** SA 3.2 (launch shape SA-D2, granularity SA-D9, caps, timeouts), 4.3.
- **Data entities.** None stored.
- **Security requirements.** SEC 7 (sandbox, zero rlimits, uid separation, mutual `getpeereid` checks, fuzzing with zero crash budget and recorded fuzz location), SEC 6 (import plaintext handling), TB-05, TB-14.
- **Acceptance criteria.** AC-15 (field parsing for egress), AC-18 (ssh message parsing), AC-30, AC-49 (import job).
- **Depends on.** WP-1 for the core side of the helper protocol; it links no WP-10 or WP-11 code (3.3). Spikes: SA/S-2, TM/SP-28, F2/S-1, F5/SP-8. Decision points: DP-1 (whether the per-session `fields` job stays), DP-9 (FND-02 fallback), DP-13 (helper protocol version placement). Definition of done includes the fuzz location of each parser and the reason (F2 RT-10: macOS fuzzing tooling for Swift is unconfirmed; a Linux run does not exercise Apple's Foundation).

### WP-3 App (`<Vault>.app`)

- **Responsibilities.** Owner-session work: the two Secure Enclave keys behind `DeviceKeys`, unlock, popups rendered only from statement bytes, the vault window (list, log, settings, owner actions, view and copy, status page, habituation counts, guided sorting), setup and restore screens including the quiet phase and environment checks, backup courier, destination listing and hourly re-list, user-level native messaging manifests, informational update notices, uninstall screen, diagnostics export.
- **Implements.** SA 3.3, 3.4, 3.13 (seam), 4.2 (app side), 5.6 (hostile destination files), 6.2, 6.3 steps 2 to 4 and 9, 6.5 steps 4 and 5, 6.13 step 4, 6.14 to 6.17, 6.19 steps 1 and 3, 6.20, 10.
- **Data entities.** Secure Enclave key references, confined as spike F1/SP-14 establishes (no Team ID access group, PD-47); nothing else of security value.
- **Security requirements.** SEC 3 (access-group limits), SEC 4.4 (owner actions, one Touch ID per change, digest code shown), SEC 4.10 (quiet setup, owner-setup checks), SEC 5.4 (popup text rules, non-activation delay, queue count), SEC 6 (app hygiene, concealed pasteboard, 90-second clear, views hidden from assistive technology), SEC 7 (hardening, no scripted entry points, `O_NOFOLLOW` and `fstat` checks).
- **Acceptance criteria.** AC-04 (Touch ID only, no click button), AC-05, AC-06 (rendering), AC-12 (alert and resume), AC-14 (owner window part), AC-24 (restore version), AC-26, AC-27 (PD-32, formerly OQ-33; build to SA 6.2), AC-29, AC-31, AC-43 (owner guidance), AC-44, AC-53.
- **Depends on.** WP-1 owner channel, WP-8 courier contract. Spikes: F1/SP-1, F1/SP-14, F1/SP-15, F1/SP-2, F1/SP-3, F1/SP-7, F1/SP-4, F1/SP-8, F1/SP-13, SA/S-5, SA/S-6, SA/S-9, F3/S13, F5/SP-4, F5/SP-5, TM/SP-25. Decision points: DP-2, DP-3 (both ruled).

### WP-4 CLI and MCP shim (`vault`)

- **Responsibilities.** One signed binary. `vault mcp` is the hand-written MCP stdio server (both eras, tools-only, no elicitation, logs to stderr). Every other subcommand is the CLI. Converts inputs to the common envelope; holds no secrets except a handed-over value in flight; returns `vault_unavailable` on deadline or connection failure; `client_outdated` handling; `vault run` child injection; `vault doctor` diagnostics export without the core.
- **Implements.** SA 3.5, 4.1 (client side, deadlines), 4.5 (tools and merged contract), 4.6 (CLI), 4.12 (codes and exit codes), 6.11, 10 (diagnostics export).
- **Data entities.** None.
- **Security requirements.** SEC 3 (identity is a filter, not a principal), SEC 6 (CLI wipes handed-over value before waiting), SEC 7 rules for all vault binaries (no writes to caller-chosen paths, no archive extraction, no updater), values never in argv.
- **Acceptance criteria.** AC-02, AC-15, AC-19 (`vault run` and `reveal` labelling), AC-23, AC-28, AC-36, AC-61 (diagnostics export works with the core stopped and carries no secret; FR-51, PD-41).
- **Depends on.** WP-1 agent listener. Spikes: F2/S-4, F4/S1, F3/S11, TM/SP-27, F3/S4.

### WP-5 Native host (`vault-nmhost`)

- **Responsibilities.** Relay Chromium native messaging frames (4-byte length prefix) to and from `<id>.fill`. Frames only; never parses JSON. Reports nothing about itself beyond what the core reads from the kernel.
- **Implements.** SA 3.6, 4.1, 4.8.1.
- **Data entities.** None.
- **Security requirements.** SEC 3 (host proves nothing about the browser), SEC 4.7 (channel pinning is the core's job), SEC 7.
- **Acceptance criteria.** AC-20 (relay), AC-46 (relay).
- **Depends on.** WP-1 fill listener. Spikes: F3/S10, F4/S5.

### WP-6 Extension (MV3)

- **Responsibilities.** Locate the target tab, fill in the isolated world, re-check origin immediately before writing, submit if asked, report roles and outcomes; main-world override of `navigator.credentials.get` for modal requests with native fallback; `create()` and conditional get always native; `proto` and `client_outdated` handling; async port messages so the service worker survives a 5-minute popup. Stores nothing secret. Installed only in the agent's browser profile.
- **Implements.** SA 3.7, 4.8 (F4 6.8.1 to 6.8.4 as changed by SA), 6.7, 6.9, 6.10.
- **Data entities.** None.
- **Security requirements.** SEC 2 TB-11, TB-13; SEC 8 (reproducible build, verified CRX upload, offline upload key, pinned extension ID by manifest `key`, test builds with their own ID).
- **Acceptance criteria.** AC-20, AC-21, AC-22, AC-46 (override path), AC-47.
- **Depends on.** WP-5, WP-1. Spikes: F4/S5, F4/S6, F4/S8, TR/SP-33. Decision point: DP-11 (extension toolchain).

### WP-7 ssh-agent (module in the core)

- **Responsibilities.** Serve `run/ssh/agent.sock` with the node ACL and `getpeereid` check; `REQUEST_IDENTITIES`, `SIGN_REQUEST`, `EXTENSION` (`session-bind@openssh.com`, `query`); everything else `SSH_AGENT_FAILURE`; bind-required signing with sign-time rules 1 to 11; one bind per connection, poison on failure; same handling while locked; RSA never agent-usable; at most 8 signs per connection; per-connection helper job released after 60 seconds idle; "SSH busy" notice; reasons for `vault why`.
- **Implements.** SA 3.8, 4.7, 6.8; F4 6.7.
- **Data entities.** Item (SSH key kind, owner-only flag), item version (sealed private key), place of use (SSH host plus recorded host key and trust source).
- **Security requirements.** SEC 3 (SSH server row), SEC 4.6 (sign limits), SEC 5.1 (Ed25519, ECDSA P-256, P-384, P-521 via CryptoKit; no SHA-1 RSA), SEC 11.1 SSH claim wording.
- **Acceptance criteria.** AC-18.
- **Depends on.** WP-1, WP-2 `ssh` job, WP-10, WP-11. Spikes: F3/S9, F2/S-1, TR/SP-27; production gate F4/S4.

### WP-8 Backup and age

- **Responsibilities.** Snapshot, log-delta, change-delta (agent-caused changes within 60 seconds, snapshots at most daily, DP-10) and segment files; manifest and HMAC; padding; names and tags; supersession markers; pre-encryption check; pipeline self-test; optional owner restore drill; age child encrypt and decrypt with descriptor inputs and the post-encrypt header check; courier queue bound; retention and deletion guards; rollback detection at unlock with the 3-second name check; restore on a new Mac; recovery-key re-issue as full rotation; the published emergency decrypt script; building the pinned `age` binary from vendored source.
- **Implements.** SA 3.10, 4.11, 5.4, 5.6, 6.13, 6.14, 6.15.
- **Data entities.** Backup record, log segment (ciphertext hash), Vault (recipient, K_auth, wrapped K_val, K_name current and retired, backup places).
- **Security requirements.** SEC 2 TB-07, TB-12; SEC 5.1 (age, HMAC), SEC 5.2, 5.3 (what re-issue and restore rotate); SEC 7 (hostile destination files, age decrypt path fuzzed with hostile files); SEC 11 backup claims and their limits.
- **Acceptance criteria.** AC-31, AC-32, AC-33, AC-34, AC-35.
- **Depends on.** WP-10, WP-11, WP-12, WP-3 courier, WP-2 `names` job. Spikes: F5/SP-4, F5/SP-5, F5/SP-6, TM/SP-29, F5/SP-11; production gate F5/SP-7. Decision point: DP-10 (agent-caused snapshot cadence).

### WP-9 Installer and update

- **Responsibilities.** The `.pkg`: distribution, preinstall `bootout`, idempotent postinstall with the role-account marker table, install tree with owners and modes, three plists, `SpawnConstraint`, LaunchAgent start rule; `vault-uninstall` with exactly two modes; update notices from the core-fetched, Ed25519-signed manifest (fetch, signature check before any parse, `manifest` helper job, high-water mark, notice) with the anti-phishing text (DP-3, ADR 0041); peer floor and core floor constants per release; protocol range policy; access-group chain entitlements; release notes listing tested macOS versions.
- **Implements.** SA 3.4, 3.11, 4.1 floors, 6.1, 6.17, 6.19, 11.
- **Data entities.** `.accounts` marker; `floor.hint` and `owner.hint` written by the core but read by postinstall rules.
- **Security requirements.** SEC 8 (supply chain), SEC 9 (update security), SEC 7 (rules for all vault binaries), SEC 11.2 ("one administrator approval" never unqualified).
- **Acceptance criteria.** AC-27 (install hand steps; PD-32, formerly OQ-33), AC-38 (network observation includes the core's manifest fetch), AC-55, AC-56, AC-58, AC-60 (uninstall, both modes; FR-50, PD-41).
- **Depends on.** All binaries exist. Spikes: F3/S1, F3/S2, F3/S3, F3/S5, F3/S7, F3/S12, SA/S-5, SA/S-9, TR/SP-36, F5/SP-9; production gate SA/S-8. Decision point: DP-3 (IND-08 and FND-08).

### WP-10 Crypto (module in the core, plus `VaultStatement` shared with the app)

- **Responsibilities.** The HKDF label registry and every derivation of SA 5.2; slot D (inner ChaCha20-Poly1305 with per-unlock K_e, outer sealed to the unlock public key); value seal with AAD; anchor MAC; operation digest; name tags; K_val wrap; log entry hash; statement encoding; constant-time comparisons; Crockford codec; password generation by rejection sampling; TOTP; published vectors and the format document.
- **Implements.** SA 5.2, 5.3.2 (two-phase slot rotation), 6.3 steps 5 and 6, 6.16; SEC 5.1 to 5.8.
- **Data entities.** Vault (key epoch), trust anchors (anchor MAC), item version (sealed payload).
- **Security requirements.** SEC 5 in full; SEC 6 (secret buffer); ADR 0033 (no custom cryptography) and ADR 0042 (internal review replaces the external review gate). Reviewed modules are frozen by path and hash after the review (OPE-09); any change needs a recorded delta review.
- **Acceptance criteria.** AC-04 (signature verification), AC-34, AC-35 (rotation), AC-42 (no key until Touch ID), AC-54.
- **Depends on.** Nothing above it. Spikes: F1/SP-3, F1/SP-6, SA/S-6, F5/SP-10, F5/SP-11 (both passes), F2/S-2.

### WP-11 Storage and migrations (module in the core)

- **Responsibilities.** SQLCipher build and runtime guard; schema for every entity; append-only versions and tombstones; generation directories with the atomic `CURRENT` commit; staged multi-step operations; start-up rule; per-unlock two-phase slot write with `pending_epoch`; forward-only migration with snapshot first, verified commit and floor last; crash-loop counter in `state/`; disk reserve; compatibility corpus; Time Machine exclusion; the documentation of residual copies (AC-59).
- **Implements.** SA 5.1, 5.3, 5.3.1, 5.3.2, 5.7, 8 (storage rows), 9.
- **Data entities.** All persisted entities of SA 5.1 (section 6).
- **Security requirements.** SEC 5.1 (SQLCipher settings, value seal), SEC 5.8 (anchor MAC written in the same transaction as each policy change), SEC 10 (never logged), SEC 11.2 ("secure deletion" never claimed).
- **Acceptance criteria.** AC-22 (pending versions kept), AC-24, AC-49 (Never fields intact), AC-52, AC-59.
- **Depends on.** WP-10. Spikes: F5/SP-1, F5/SP-2, F5/SP-3, F1/SP-6, TM/SP-26, F3/S3; production gate SA/S-7. Decision point: DP-4 (REL-17 local verified copy).

### WP-12 Log (module in the core)

- **Responsibilities.** Hash-chained entries with fixed-width outcome fields; fixed-length refusals; refusal aggregation and success aggregation through pending-aggregate rows outside the chain; vault-wide refusal-row budget; group commit with log-before-act per request and the 5-second `storage_error` bound; segments closing monthly or at 64 MiB; locked-period buffer; verification at segment close and at unlock; size notices; `clear_log_archive`; habituation counts for the status page.
- **Implements.** SA 5.5, 4.4 step 8, 10.
- **Data entities.** Log entry, log segment, pending-aggregate rows (section 6).
- **Security requirements.** SEC 10 (what is and is never logged; indistinguishability; limits stated), SEC 4.6 (refusal budget).
- **Acceptance criteria.** AC-07 (log part), AC-10 (log part), AC-23, AC-25, AC-52 (log part).
- **Depends on.** WP-11, WP-10. Spikes: F5/SP-3; production gate F4/S7 with the F5 RT-4 side-effect test. Decision points: DP-6 (numbers), and founder reading PD-36 (formerly OQ-38; aggregation) built as SA describes; numbers stay provisional until F5/SP-3 (PD-38).

---

## 5. Interface contracts summary

The normative text lives in SA and SEC. This table points to it and states the versioning rule. A Build agent that needs a field, a message or a code reads the cited section; it never invents one.

| Contract | Normative section | Producer and consumer | Versioning rule |
|---|---|---|---|
| XPC peer admission | SA 4.1 (SA-D5), ADR 0006, ADR 0007 | Core listeners; app, `vault`, `vault-nmhost` | Code identity plus peer floor plus `proto` range per listener. Each listener supports the current and the previous `proto` (OPE-11). A bump ships first in a release that accepts both. Peer floor rises only on a security fix in a client binary. |
| Owner channel `<id>.owner` | SA 4.2 | Core and app | `proto` as above. Plist types only, no custom `NSSecureCoding`, fixed caps. New messages are added; existing message fields are never repurposed. |
| Agent envelope on `<id>.agent` | SA 4.5 (envelope), 4.4 (check order) | `vault` and core | Envelope field `v` plus listener `proto`. `principal` reserved. |
| MCP tools | SA 4.5 (merged tool contract, supersedes F4 6.4.2) | `vault mcp` and MCP clients | Both MCP protocol eras (pre 2026-07-28 and 2026-07-28). Tool additions and new optional inputs are allowed in a minor release; removing or renaming a tool or input, or changing a result shape, needs an ADR 0018 amendment and a `proto` bump. |
| CLI | SA 4.6 (supersedes F4 6.10) | `vault` and shells | Command names, flags, JSON envelope on stdout and exit codes are stable. Same change rule as MCP tools. |
| Refusal and status vocabulary | SA 4.12 (supersedes F4 6.9) | Core, `vault` | Codes, exact messages and exit codes are normative and identical across faces. Changing a message or code needs an SA amendment; adding a code needs SA and the PD-10 check (a new code must not distinguish Never from empty). |
| Helper frames | SA 4.3, ADR 0004 | Core and `vault-parse` | SA 5.7 requires the helper protocol to carry a version. Both ship in one `.pkg` and preinstall stops both daemons, so core and helper must match exactly and a mismatch is refused as a helper failure. SA 4.3 defines `job{kind, limits}` with no version field, so where the version is carried is DP-13. Unknown tags are refused. Caps fixed by SA 4.3. |
| Native messaging and extension | SA 4.8.1 (`proto`, OPE-08), F4 6.8.1 and 6.8.2 messages | Extension, `vault-nmhost`, core | Extension `proto` with the same current-plus-previous range and `client_outdated`. Extension ID pinned by manifest `key` for official builds. Store review lead time is part of the release runbook (9.6). |
| ssh-agent | SA 4.7, RFC 9987, OpenSSH `session-bind@openssh.com`; F4 6.7 rules | `ssh` clients and core | External protocol; no vault versioning. Message set fixed by SA 4.7; anything else `SSH_AGENT_FAILURE`. |
| Blind HTTP egress | SA 4.9.1 to 4.9.4; SEC 4.8 | Core and upstream hosts | Not a versioned interface; limits are starting values (section 11). |
| age child | SA 4.11, ADR 0015 | Core and pinned `age` | Binary pinned by SHA-256 and code signature per release; argument and descriptor shape fixed by SA 4.11 or by the wrapper if F5/SP-6 forces it. |
| Approval statement | SEC 5.4, F1 6.4, ADR 0011 | Core encodes, app decodes for display and signs | `format` integer (currently 1). A new format is a new ADR plus internal cryptography review (ADR 0042); the app rejects unknown prefix, format or kind. |
| Backup and file formats | SA 5.4 (snapshot, delta, segment, marker, names), 5.7 | Core, age, restore on any later build | Every format carries a version. Forward-only; a build reads every format released in the previous 12 months (SA 5.7 item 8). Compatibility corpus in CI. |
| HKDF label registry | SA 5.2, SEC 5.1, ADR 0016 | Core, published format document | Labels end in `/v1`. A new derivation adds a label; an existing label never changes meaning. |
| Gateway (day two) | SA 4.10, ADR 0021 | Not built in release one | Contract only. |

---

## 6. Data model and migrations

### 6.1 Entities

From SA 5.1. One SQLCipher database per committed generation, plus closed log segment databases in the same generation (SA 5.3). All identifiers are 128-bit random values from the system CSPRNG. Every derivation from MK and every AAD includes the vault id (NFR-06, SEC 5.5).

| Entity | Key fields | Constraints |
|---|---|---|
| Vault | vault id, schema version, key epoch, owner uid, backup recipient, K_auth, wrapped K_val, current and retired K_name, backup places, agent write limits L-1 to L-3, Remote Login setting | Exactly one row. Key epoch only increases. |
| Trust anchors | approval public key and `key_id`, unlock public key, access-group version, owner uid, peer floor, core floor, slot epoch, `pending_epoch`, biometry domain-state hash, policy digest, sequence and hash of the latest policy-change log entry, verified heads of closed segments, anchor MAC | Exactly one row. Written only in the same transaction as a policy change and its log entry (SEC 5.8). Verified after every unlock before any approval or slot write; any mismatch fails closed. |
| Item | item id, type, name, guard level, hand-over switch, current version id, created by, status, fill match mode, extra hosts, injection header and prefix, owner-only flag | Guard level is one of Free, Ask, Never; default Ask for every new item (AC-01) except imported cards, notes and identities (Never, AC-49). Status is active, pending owner confirmation, or deleted. A deleted item is a tombstone: no payloads, invisible to agents (SA 6.20). Injection header and prefix pass SEC 4.8 at write time. RSA SSH keys carry owner-only and are never listed to agents. |
| Item version | version id, item id, number, created at, origin, state, creating session, sealed payload, agent-exposed flag and the log entry that set it | Unique (item id, number). Append-only: rows are never deleted; the only updates are state transitions (current, pending generated, not confirmed, cleared) and clearing the payload to empty on `clear_versions` or `delete_item`. Enforced by triggers. Sealed payload format byte `0x01`, AAD per SEC 5.1. |
| Place of use | place id, item id, kind, exact host or host list, SSH host plus recorded host key and trust source, status, approving log entry | Hosts stored as lowercase ASCII or punycode, exact (C-4). Status is owner-set, agent-supplied pending, imported not yet confirmed, or approved. Unapproved places are invisible at check step 5. |
| Session | session id, reported program identity, root pid and start time, parent chain summary, audit session id, console flag, started, ended | Labels only (PD-03). |
| Approval record | approval id, request id, session, item, kind, statement hash, signature, given at, grant end | Append-only. Live grants are memory only. |
| Cut-off state | consecutive no-yes count, active flag, sessions that asked | One row. |
| Log entry | sequence, time, actor, event type, fixed-width outcome fields, aggregation count with first and last times, approval reference, agent text (capped, untrusted), previous hash, entry hash | Insert-only (trigger). Sequence strictly increasing. Refusal rows have identical length whatever the outcome (SA 5.5). Never contains a value. |
| Pending aggregate | window key, count, first and last times | Outside the chain. Sealed into the chain when its window closes, at start and on restore (SA 5.5). |
| Log segment | segment id, first and last sequence, head hash, state, ciphertext SHA-256 of its backup file | Closed segments are read-only files `log-<n>.db`. |
| Backup record | file name, kind, epoch, log count, ciphertext SHA-256, size, written at, per-destination acknowledgements, upload status, restore-tested at | Drives warnings, retention and the content-swap check. |
| Agent write counters | rolling 24-hour count, retained agent-originated records and bytes | Checked at step 2 for write operations (L-1 to L-3). |

Memory only, never persisted: grants, popup queue, statement store, helper jobs, gateway tokens (day two).

Outside the database (SA 5.3): `CURRENT`, `slot_d.bin`, `slot_l.bin`, `floor.hint`, `owner.hint` in the generation; `tmp/`, `state/` and `reserve` outside it.

### 6.2 Format versions

Each is a constant in code with its own version number: database schema, backup manifest, delta format, segment format, name format, statement `format`, helper protocol, each listener's `proto`, the extension `proto`. The format document in `docs/format/` lists the current value of each and the history.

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
| **M0 Phase 0 spikes** | Wave 1 and Wave 2 rows (section 2) | Section 2.2 | Section 2.7 |
| **M1 Foundations** | Repository layout (section 3); CI with T1 on macOS and Linux and the T2 macOS virtual machine; vendored SQLCipher with byte-for-byte regeneration check, Argon2, age with vendored modules; ALLOWLIST; dependency, linkage, symbol and banned-API checks; LICENSE and CLA; production and test identities as build settings; `VaultTypes`, `VaultWire`, `VaultSecretBuffer`, `VaultStatement`, `VaultCrypto` with vectors; format document skeleton | Founder approval of the foundational design under CON-07 (met: PD-44, 2026-12-07); DP-7 closed; every Wave 1 row resolved, including F1/SP-14 and F1/SP-15 (ADR 0043: pass, or the founder has chosen between paying and a stated weaker guard and SEC 11.2 says so); F5/SP-11 design pass (internal cryptography review, ADR 0042) with no blocking finding; F5/SP-10 passed | CI green; two independent builds of the skeleton compare equal unsigned; every vector in `Vectors/` passes; dependency rules (3.4) enforced on pull requests |
| **M2 Install, transport and helper** | WP-9 package, postinstall, marker table, plists, `SpawnConstraint`, uninstall tool skeleton; WP-1 listeners, admission, deadlines, `uninitialized`, `locked` and `degraded` states, status ring; WP-2 launch shape, frames, sandbox, `fields` and `names` jobs; WP-4 and WP-3 minimal clients (`hello`, `status_request`, `vault session` returning `vault_locked`) | M1 exit; Wave 2 rows for transport and helper resolved (F3/S4, F3/S9, F3/S2, SA/S-2, TM/SP-28, F2/S-1 P0); DP-13 ruled | T2: install, uninstall in both modes, reinstall, postinstall fault injection (SA/S-8 first pass); F3/S4 matrix as a T2 regression; helper frame decoder fuzzed with zero crashes; no TCP listener anywhere |
| **M3 Keys, storage, log, setup and unlock** | WP-10 complete; WP-11 schema, generations, staged operations, two-phase slot rotation; WP-12 chain, refusal rows, group commit, segments; WP-3 `DeviceKeys`, setup screens for hand steps 3 and 4, quiet phase, environment checks, unlock; WP-8 snapshot, age child and courier sufficient for the setup restore check; WP-1 unlock, anchors and anchor MAC, logout lock | M2 exit; Wave 2 key and storage rows resolved (F1/SP-4, F1/SP-6, TM/SP-26, F1/SP-8, F1/SP-9, F1/SP-10, F1/SP-13, SA/S-6, F5/SP-1, F5/SP-2, F5/SP-3 P0, F5/SP-4, F5/SP-6, TM/SP-29) | On T3: setup through SA 6.2 step 9 with a verified restore check; unlock lifecycle cases of F1/SP-9 and F1/SP-10 pass on the product; SA/S-7 for setup and slot rotation; TM/SP-26 as a T2 regression; AC-29, AC-31, AC-42, AC-54, AC-56 pass |
| **M4 Agent surface and approvals** | WP-1 full check order, grants, request lifecycle, popup queue, cut-off, use-rate buckets, write limits, `http_request`, `create_secret`, `set_value`, `confirm_change`, `reveal`, `vault run`; WP-4 MCP and CLI complete; WP-3 popups, owner actions of SEC 4.4 and SA 6.20, view and copy, status page; WP-12 aggregation and refusal budget | M3 exit; F2/S-6 (or SA/S-3) resolved; F4/S1, F2/S-4, F4/S3, TM/SP-27, F4/S2 `http_request` corpus ready; DP-1, DP-2, DP-5, DP-6 ruled | F4/S7 passes on the product (production gate); F4/S2 `http_request` corpus passes; F2/S-2 passes on the product; F1/SP-12 report published internally (no claim); AC-01 to AC-17, AC-19, AC-23 to AC-26, AC-36, AC-37, AC-39 to AC-45, AC-48, AC-50 to AC-53, AC-57 pass in their tier |
| **M5 SSH** | WP-7 and the `ssh` helper job | M4 exit (grants and check order); F3/S9, TR/SP-27 resolved | F4/S4 passes on the product (production gate, including the differential test and fuzzing); AC-18 passes |
| **M6 Browser** | WP-5, WP-6, WP-1 fill, TOTP, channel pinning (WebAuthn client later, PD-45 c), signup and change-password flows | M4 exit; F4/S5 and F3/S10 resolved (Ego Lite or the Chrome fallback); F4/S8, TR/SP-33 resolved (F4/S6 and AC-46 are out of the first release, PD-45 c); DP-11 ruled | Rogue-host Ask fill case as a T3 regression; F4/S8 passes on the product; AC-20, AC-21, AC-22, AC-47 pass in each supported browser |
| **M7 Import, recovery, update and lifecycle** | WP-2 `import` job and setup step 10; guided sorting; WP-8 deltas, segments, retention, deletion guards, rollback detection, content-swap check, restore on a new Mac and on this Mac after a fingerprint change or missing keys, recovery-key re-issue, optional restore drill, emergency decrypt script; WP-9 signed-manifest update notices, floors, access-group chain, migration framework with the compatibility corpus; uninstall complete; diagnostics export | M4 exit; F5/SP-5, F5/SP-8, F3/S7, SA/S-9 resolved; DP-3, DP-4, DP-10 ruled | F5/SP-7 drill passes on the founder's Mac and a clean virtual machine guest (the real two-Mac drill is deferred, 2.2 item 4); SA/S-7 for every staged operation; SA/S-8 final; F3/S7 cases as T2 regressions; compatibility corpus green; diagnostics export secret-seeding test passes; AC-27, AC-30, AC-32 to AC-35, AC-49, AC-55, AC-58 (repository part) pass |
| **M8 Hardening and release candidate** | 24-hour fuzzing of every parser and the core request handler; internal cryptography review of the code (ADR 0042); reproducible build verification; full T3 matrix on the founder's Mac in the test account, plus the T2 matrix on macOS 15, 26 and 27 in the virtual machine or hosted runners (cases that need a second Mac or a real power cut deferred to the roadmap or a later tester); network observation; documentation (claims from SEC 11 only, residual copies list for AC-59, Touch ID guidance for AC-43, install guide with the Open Anyway steps and the published SHA-256 checksums, never telling the owner to turn Gatekeeper off, PD-47); F1/SP-14 and F1/SP-15 restated as regression cases on the product; release runbook dry run; Chrome Web Store listing (pending E-8) | M5, M6 and M7 exits | F2/S-1 production gate (24 hours per parser, zero crashes and hangs); F5/SP-11 code pass (internal review) with no blocking finding; TM/SP-23 passes or the verifiable subset is stated (OPE-05); AC-38 passes; every item in section 8 checked; AC-59 passes; every AC in PRD section 17 passes in its tier or is marked pending with its still-open founder item (OQ-13, OQ-30 or OQ-36) |
| **M9 Release one** | Public repository, ad hoc signed `.pkg` (not notarized, PD-47), published spike results, published SHA-256 checksums, attestations and build-from-source steps | M8 exit; public text rulings PD-34 and PD-35 (formerly OQ-35, OQ-37) applied; the product name (OQ-13); lawyer check of AGPL and CLA (OQ-30); DP-8 ruled; CLA in force (AC-58) | Release published through the pipeline of section 9; claims match SEC 11.1 exactly |

### 7.2 What can run in parallel

- M0 rows that need Touch ID run one after another on the founder's Mac in the test account; rows in different groups that need neither run in parallel in the virtual machine and in CI. Wave 2 rows can start as soon as the Wave 1 rows they depend on resolve.
- M1 can start as soon as its entry criteria hold, while Wave 2 rows continue.
- Inside M3, WP-10, WP-11 and WP-12 proceed in parallel after the `VaultStore` writer queue interface is fixed; WP-3 setup screens proceed against the test identity and `DeviceKeysSoftware`.
- M5, M6 and M7 run in parallel after M4. M6 additionally waits for the F4/S5 outcome.
- WP-6 extension work can start at M4 against the native messaging contract of SA 4.8 and a test host, provided DP-11 is ruled.
- M8 fuzzing starts per parser as soon as that parser is feature complete; it does not wait for M7.

### 7.3 Decision points (the Build agent stops here)

From DESIGN_REVIEW 4.2 and from gaps found while writing this plan. Owner is the CTO for every row. The CTO ruled DP-1 to DP-12 on 2026-12-07 ([CTO_WORKLOG](../CTO_WORKLOG.md), "CTO rulings on blueprint decision points"); those rulings are final unless a spike fails, and the documents named in each row carry them. DP-13 was ruled the same day: a version tag in the `job` frame, exact match.

| ID | Question | Source | Blocks | Status and ruling |
|---|---|---|---|---|
| DP-1 | Scope of the F2 parsing rule: Apple framework parsers on agent-shaped bytes in the core (URLSession, Foundation URL read-back) versus the per-session `fields` helper job | IND-06 | Finishing WP-2 `fields` and WP-1 egress (M4 entry) | **Resolved.** The core may use Apple system code for TLS, HTTP framing (URLSession or Network.framework) and XPC typed decoding, and may run non-trapping byte-substring scrubbing. Every hand-written parser of agent- or upstream-supplied structured data (JSON bodies, CBOR, SSH wire, Bitwarden export, update manifest, age restore input) runs in the helper. Bugs in Apple's parsers are an accepted residual. The `fields` job stays; `restore` and `manifest` jobs are added (SA 3.2, 4.3; ADR 0004 amendment) |
| DP-2 | May an owner action withdraw an on-screen agent popup without counting it | IND-07 | WP-1 popup queue and WP-3 popup UI (M4 entry) | **Resolved.** No owner withdraw. An owner-started action pre-empts the queue; an agent popup on screen is re-queued, not ended. An explicit owner "No" counts toward the cut-off (PD-07) (SA 7.2, 7.3; ADR 0019 amendment) |
| DP-3 | Signed manifest as primary update notice instead of Sparkle, and whether the app or the core fetches it | IND-08, FND-08 | WP-9 update notices (M7 entry) | **Resolved.** Sparkle dropped entirely. The core fetches a small Ed25519-signed manifest from one fixed URL, verifies the signature over the raw bytes before anything parses it, has the helper parse it, and pushes the notice to the app. F3/S6 is retired (SA 3.11, 6.17; SEC 9; ADR 0041 supersedes ADR 0025) |
| DP-4 | A local verified database copy, and its interaction with `clear_versions`, `delete_item`, "cleared" and K_db rotation | REL-17 | WP-11 finalisation (M7 entry) | **Resolved.** No extra local verified copy; generation directories plus backups suffice. Not built |
| DP-5 | An owner action that ends without a yes does not count toward the cut-off | SA 6.20 step 3 | WP-1 cut-off (M4 entry) | **Resolved.** Confirmed: not counted; the cut-off guards against agent-driven fatigue (SA 6.20; ADR 0019 amendment) |
| DP-6 | Agent write limit numbers L-1 to L-3 and use-rate bucket numbers | ADR 0028, ADR 0038, F5/SP-3 | Final constants (M4 exit) | **Resolved.** ADR 0028 and ADR 0038 numbers are provisional constants (TM 11.1, SA 4.4); final values after F5/SP-3 (ADR 0028 now Accepted with provisional constants) |
| DP-7 | Records for FND-03, FND-10 to FND-12 and X-2 to X-4, or a statement that the four reviews supersede them | DESIGN_REVIEW 5 condition | M1 entry | **Resolved.** FND-01 to FND-12 (integrator output) and the research-consolidation findings (X-1 onward) are recorded with severities and status in DESIGN_REVIEW 2.4; the DESIGN_REVIEW condition is closed |
| DP-8 | Ask website-login wording after TM/SP-10: narrower SEC 11.1 limit or the broader PD-34 (c) wording (formerly OQ-35); SEC 11 and PRD 21 must agree | DESIGN_REVIEW 4.2 | Any public text (M9 entry) | **Resolved.** Public wording stays broad ("any program in your account can obtain it while an approval is live") until TM/SP-10 passes and an independent review confirms it (roadmap, ADR 0042); only then narrow (SEC 11.1, PD-34, ADR 0040 amendment) |
| DP-9 | FND-02 fallback (a): move Bitwarden decryption into the core if no mechanism denies the helper network access | SEC 13.1, FND-02 | WP-2 `import` (M7 entry), only if SA/S-2 fails on network denial | **Resolved.** If the helper sandbox cannot deny network, add a packet-filter rule that blocks all network for the helper's role-account uid. Import decryption stays in the helper (SA 3.2, SEC 7, 13.1; ADR 0004 amendment) |
| DP-10 | Agent-caused snapshot cadence: lower cap, or deltas for agent-caused changes between snapshots | DESIGN_REVIEW 4.2, REL-06 residual, SA 9.3 | WP-8 finalisation (M7 entry) | **Resolved.** Agent-caused item changes are captured in encrypted delta files within 60 seconds; full snapshots at most daily and on owner changes. Final cadence after F5/SP-3 (SA 5.4, 9.3; ADR 0015, 0028, 0038 amendments) |
| DP-11 | Extension toolchain under ADR 0003 (no third-party build-time code) and ADR 0026 (reproducible builds) | Not decided by any source | WP-6 start | **Resolved.** Plain JavaScript, no npm, no bundler, deterministic packaging (ADR 0026 amendment) |
| DP-12 | Whether swift-crypto may be added as a test-only dependency so crypto-touching modules also run T1 on Linux | SA 3.13 item 4, SEC 8 allowlist | Linux T1 scope (M1) | **Resolved.** Yes, as a test-only dependency for Linux tier 1 tests, never linked into a shipped binary (SEC 8; ADR 0003 amendment) |
| DP-13 | Where the helper protocol version required by SA 5.7 is carried, given that SA 4.3 defines `job{kind, limits}` without it | SA 4.3, SA 5.7 | WP-2 frame codec (M2 entry) | **Ruled 2026-12-07:** a protocol version tag in the `job` frame; core and helper require an exact match and refuse a mismatch as a helper failure. |

Also ruled on 2026-12-07: release gates RG-01 (coverage floors 95 percent on decision logic, 85 percent elsewhere) is ratified (RG-08, the external security review, was ratified then and removed by PD-46 on 2026-12-08); QA/S-1 to QA/S-5 join Phase 0 (section 2.4); A-14 is settled by design (any policy change ends existing grants, so AC-39 needs no pending branch); the AGENTS.md commit rule (sign-off, title only) is project policy; there is no Homebrew cask (PD-24).

RG-08 (external security review) is removed and PD-43 is reversed by PD-46 (2026-12-08, ADR 0042): no paid cryptography reviewer and no paid security assessor are booked, and there is no founder action to book them. In place of RG-08, the release checks that the README carries the "not independently audited, no warranty, use at your own risk" statement (PRD NFR-11). Free audit programs and a public design review are on the roadmap after the first release works (eligibility UNVERIFIED).

Tests owed for the founder answers of 2026-12-07 (section 17 coverage, tiers in TESTING_STRATEGY 13): the new requirements FR-50 and FR-51 with AC-60 and AC-61 (PD-41), and the refusal changes of PD-29 (`owner_away`: screen locked, no live approval for that secret, Ask only, no popup, not counted, Never and unknown secrets unchanged as `nothing_available`) and PD-40 (`touch_id_unavailable` at once when the Mac reports no biometric hardware, no popup, not counted; temporary Touch ID unavailability keeps the popup, 5-minute wait and count). Each refusal test also asserts the PD-10 fixed-length, constant-shape reply rule is unchanged. No spike has run; these are build-time tests.

Founder items stay in the single register, PRD section 21 (IND-03). This plan adds no founder list. Items it raises for that register are returned to the CTO with this plan.

---

## 8. Security implementation checklist

Every box is checked, with a pointer to the test or review that proves it, before M8 exits. Items are grouped by area; the reference names the normative text.

**Processes and privilege**

- [ ] Core runs as `_<vendor>vault`, helper as `_<vendor>vaultp`, UIDs 450 to 499, hidden, no shell, no password; no root code ships except the installer scripts and `vault-uninstall` (plus `<id>.sessiond` only if SA/S-1 fails and the founder accepts it). SA 3.1, 3.2, 3.11.
- [ ] Every executable: ad hoc signature (no Developer ID, PD-47), hardened runtime, secure timestamp where ad hoc signing allows it (UNVERIFIED), no `get-task-allow`, no DYLD or library-validation exceptions, arm64 only, same `CFBundleVersion` per release. SA 11.
- [ ] `SpawnConstraint` on `vaultd` and `vault-parse`; plists, `bin/`, `helper/` and the app bundle root-owned with the SA 11 modes. SA 3.1, 3.2, 11.
- [ ] No vault component listens on TCP. SA 2, ADR 0021.
- [ ] Helper enters the sandbox and sets `RLIMIT_NOFILE`, `RLIMIT_FSIZE`, `RLIMIT_NPROC`, `RLIMIT_CORE` to zero before reading any byte; mutual `getpeereid` checks before any byte is sent. SA 3.2, SEC 7.
- [ ] ssh-agent socket mode 0600 plus ACL for the owner uid; `getpeereid` equals the owner at accept; owner cannot unlink or pre-create anything in `run/`. SA 3.8, F3/S9.

**Transport and peer identity**

- [ ] One code-signing requirement per listener, set once before `resume()`: requirement pinned without a Team ID (F1/SP-15), identifier, version clause (or signed Info.plist read at accept). SA 4.1.
- [ ] Hardened runtime and no `get-task-allow` checked at admission; `euid` equals the enrolled owner; `owner.hint` used only before unlock and compared with the anchor after. SA 4.1.
- [ ] Clients connect with the privileged option and pin the core's requirement. SA 4.1.
- [ ] Protocol range per listener and for the extension: current and previous; `client_outdated` outside it. SA 4.1, 4.8.1.
- [ ] Per-call deadlines; shim and CLI emit `vault_unavailable` themselves. SA 4.1, 4.12.

**Input handling**

- [ ] No `!`, `try!`, unchecked subscripts, `fatalError` or `precondition` on any path that touches agent-reachable bytes in the core; enforced by a lint rule and review. ADR 0005.
- [ ] Every decode in the core uses `BoundedReader` with overflow-reporting arithmetic. SA 4.3.
- [ ] Parsing of agent-reachable streams happens in the helper, within the scope ruled at DP-1; the core re-checks helper output by byte comparison only, never with a second parser. SA 4.3, F2 ruling.
- [ ] Each parser and the core request handler, including the helper-reply decoder, are fuzzed with a zero crash budget; each harness records where it runs. SEC 7.
- [ ] Files from destinations and owner-chosen files are opened with `O_NOFOLLOW | O_NONBLOCK`, `S_ISREG` checked, size equal to the recorded size; the core re-checks `fstat` and reads at most the recorded size under a timeout. SA 5.6, SEC 7.

**Authorization and policy**

- [ ] The check order is identical on every face and nothing before step 5 depends on vault contents. SA 4.4, SEC 4.3.
- [ ] Never, empty, unconfirmed place, unknown handle and Never handle give identical bytes, timing and side effects, including log length and backup scheduling. INV-04, F4/S7, SA 5.5.
- [ ] No agent face offers a signature, an owner action, a policy change, a delete, a log edit, a cut-off resume or a setting change. SEC 4.5, INV-03.
- [ ] Grants are memory only, scoped to (session, secret, purpose), expire on the continuous clock at 3,600 seconds or session end, and end on any lock and any policy or value change of that secret. SEC 4.2.
- [ ] The hand-over switch is re-read at check step 7 on every hand-over. SA 4.4.
- [ ] Log before act per request with group commit; `storage_error` if the batch has not committed in 5 seconds; nothing released before its own fsync. SA 5.5.
- [ ] Rate and growth limits of SEC 4.6, charged by operation kind, never by outcome.
- [ ] Ask website fills go only to the browser channels pinned at grant time; refusals log the refused channel's reported parent. SEC 4.7, SA-D18.
- [ ] Injected header allowlist and prefix rules checked when the place is recorded and at every injection. SEC 4.8.
- [ ] No device code, no break-glass and no 24-hour wait (PD-45): after a Touch ID outage, fingerprint change or missing keys the vault stays locked, Free included, until Touch ID works or the owner restores from backup with the recovery key; no `unlocked_breakglass` state exists. SEC 4.9.
- [ ] Logout lock uses the pinned session `loginwindow`; app disconnect never locks. SEC 4.9, SA 3.1.

**Approvals and Touch ID**

- [ ] Statements are minted at display time, stored under `request_id`, sent only to the app, verified against the stored bytes and the pinned key, consumed once by `request_id` (never by signature hash). Signatures accepted only on `<id>.owner`. SEC 5.4, INV-02.
- [ ] Popup text rules: fixed template per `format` and `kind`, trusted fields first, agent text separate, control and bidi characters escaped, length caps, ASCII or punycode hosts, 4-character code in popup and Touch ID reason, the Touch ID sheet as the only yes, 1.5-second non-activation delay, queue count. SEC 5.4.
- [ ] Keys use `biometryCurrentSet` plus `privateKeyUsage`; fresh `LAContext`, reuse 0, empty fallback title for every operation. SEC 3, 5.2.
- [ ] Owner actions of SEC 4.4 each need one Touch ID over a statement naming exactly that change, with the change digest for `set_place`, `set_injection`, `owner_set_value` and `restore_version`. SEC 4.4, SA 6.20.

**Cryptography**

- [ ] Only the algorithms and libraries of SEC 5.1; no custom primitives; every derivation from the label registry with published vectors. SEC 5.1, 5.6, ADR 0033.
- [ ] Constant-time comparison for MACs, tags and tokens; Crockford decoding exactly as SEC 5.5.
- [ ] Anchor MAC written in the same transaction as every policy change and checked at every unlock, failing closed. SEC 5.8.
- [ ] Per-unlock slot D rotation is two-phase with `pending_epoch`; the app deletes old keys only after `keys_durable`. SA 5.3.2.
- [ ] Internal cryptography review (ADR 0042) passed on the design (before WP-10) and on the code (M8), results recorded in the CTO worklog; reviewed modules frozen by path and hash. SEC 5.7, OPE-09.

**Storage and backup**

- [ ] SQLCipher 4.21.x with `SQLITE_TEMP_STORE=3`, Common Crypto provider, static link, the SA 5.3 pragmas, runtime guard at every open entering `degraded` on failure. SA 5.3.
- [ ] Generation directories with `CURRENT` as the single commit point; uncommitted generations deleted at start; never fall back to `uninitialized` when `CURRENT` names a missing generation. SA 5.3, 5.3.1.
- [ ] Backup export uses `ATTACH ':memory:'`, never a file path. SA 5.4.
- [ ] age binary checked by code signature and pinned SHA-256 before every exec; key material by descriptor or stdin only, never argv or disk; exactly one `mlkem768x25519` stanza after encrypt; manifest HMAC verified before parsing anything after decrypt. SA 3.10, 4.11.
- [ ] Backup names parsed in the helper and verified in the core by recomputing the tag and rebuilding the name. SA 4.3 `names`.

**Memory hygiene**

- [ ] Secret values only in `VaultSecretBuffer`; unsealed only at use and wiped after; VMK and subkeys wiped on lock, logout and exit; `RLIMIT_CORE` zero for core and helper; panic and precondition messages never interpolate values, names, places or agent text. SEC 6, SA 10.
- [ ] App: concealed pasteboard type, local only, cleared after 90 seconds; revealed values, RK and passphrase views not accessible to assistive technology and excluded from window sharing where honoured. SEC 6.
- [ ] CLI: values never in argv; handed-over value wiped before waiting on the child. SEC 6, SA 4.6.

**Egress, SSH and browser**

- [ ] Outbound requests built from parts; drop list; method allowlist; `Accept-Encoding: identity`; non-identity responses refused; HTTP/3 off where possible; redirects never followed; no connection shared across sessions or secrets; scrubbing of all SA 4.9.4 forms across chunks. SA 4.9, SEC 7.
- [ ] SSH sign-time rules 1 to 11; one bind per connection, poison on failure; RSA never agent-usable; no SHA-1 RSA; 256 KiB frame cap; at most 8 signs per connection. SA 4.7, F4 6.7.2.
- [ ] Fill matches the exact recorded host by default; every fill reply carries the label; passkey sign-in out of the first release (PD-45 c); when it ships: refused unless the reported parent is a signed, supported browser; WebAuthn client checks with vectors; UP and UV only after Touch ID. SA 4.8.2, 4.8.3.

**Setup, logging and claims**

- [ ] Quiet phase before RK or the passphrase is shown; override logged with the processes still running; RK never on the clipboard or in a file; "Save as PDF" warning; export moved to the Trash after import. SEC 4.10, SA 6.2.
- [ ] Nothing on the SEC 10 never-logged list reaches the audit log, the operational log, crash reports or the diagnostics export; a release test seeds known secrets and fails on any hit. SEC 10, SA 10.
- [ ] Every product screen, document and public statement uses only SEC 11.1 claims with their stated limits, and none of SEC 11.2. SEC 11, AC-57.

**Supply chain**

- [ ] Third-party code limited to the SEC 8 allowlist; no third-party SwiftPM plugins or macros; licence allowlist enforced (NFR-09). SEC 8, ADR 0003.
- [ ] CI controls of SEC 8: no `pull_request_target` with secrets, actions pinned by commit SHA, protected release environment with required reviewers, hardware-key 2FA, same-day offboarding.
- [ ] Signing keys offline or on the release Mac only; Apple Development certificates never on a Mac that runs a production vault. SEC 8.
- [ ] Peer floor raised on every security fix in a client binary; access-group version bumped on every security fix in the app. SEC 8.

---

## 9. Release pipeline and signing setup

Normative controls: SEC 8 and 9, ADR 0025, ADR 0026, ADR 0027, ADR 0033. This section is the operational shape; OPE-05 and OPE-09 are owned here.

### 9.1 Environments

| Environment | Holds | Never holds |
|---|---|---|
| CI (hosted, macOS and Linux runners on pinned images) | Source, vendored code, test identity, T1 and T2 jobs, unsigned release builds | Any signing key, notarization credential, update-manifest Ed25519 key, Store upload key |
| T2 macOS virtual machine | Test-identity installs, ad hoc signed | Production identity |
| T3 test account on the founder's Mac (Touch ID; separate macOS user account, ad hoc test identity, full Time Machine backup first, PD-46) | Test identity and release candidates | Signing keys; Apple Development signing (F1 RT-5); the production vault of any person, including the founder's own once a real vault exists |
| Release Mac (dedicated, no agents) | update-manifest Ed25519 key or access to its offline store, Store verified-upload key | Agents, browsers used for general browsing, development checkouts |

### 9.2 Checks on every pull request

1. Build both identities; T1 on macOS and Linux (Linux scope per DP-12); the T2 suites marked fast.
2. `check-deps`, `check-linkage`, `check-symbols`: the dependency rules of 3.4, including that no `DeviceKeysSoftware` symbol and no test-identity identifier appears in any release-identity artifact (SA 3.13 item 1).
3. `check-banned-apis`: no `print` or `NSLog` in core and helper; no force unwraps, `try!` or `fatalError` on input paths (lint); no `unsafe` outside `VaultSecretBuffer`.
4. `check-allowlist`: `Package.resolved` lists no third-party package; vendored trees match their pinned revisions; licence allowlist.
5. SQLCipher amalgamation regenerated from the signed tag and compared byte for byte (SEC 8).
6. Fuzz smoke run of every harness; compatibility corpus on release branches.
7. Diagnostics export secret-seeding test (SA 10).
8. Expiry calendar job: fails 90 days before any signing certificate or credential expires; none comes from Apple in the first release (PD-47, OPE-09).
9. Crypto freeze: fails if a module frozen after the internal review changed without a recorded delta review (OPE-09).

### 9.3 Release build

1. A release is cut only from a signed git tag; never from a tarball with generated files (SEC 8).
2. Two independent CI builds of the tag on identically configured, pinned images (Xcode and SDK build number, Swift, Go), with path remapping (`-file-prefix-map`, `-trimpath`), fixed `SOURCE_DATE_EPOCH` and no embedded timestamps (OPE-05).
3. Compare the unsigned outputs of both builds. A mismatch stops the release.
4. Produce, per artifact, the normalized unsigned hash, an SBOM and a GitHub artifact attestation (SLSA Build L2; L3 when the isolated workflows exist). The age binary and the extension are built in the same pipeline and compared the same way (ADR 0027, ADR 0026).
5. The unsigned artifacts and their hashes move to the release Mac. The release Mac verifies the hashes before signing.

### 9.4 Signing and publication (release Mac)

1. Sign every executable ad hoc with its designated identifier, entitlements and hardened runtime (secure timestamp where ad hoc signing allows it, UNVERIFIED); there is no provisioning profile or keychain access group without a Team ID (PD-47, F1/SP-14); sign `age`.
2. Assemble the `.pkg` with no Apple installer identity (ADR 0043); how it carries an ad hoc signature is part of F3/S1.
3. No notarization (PD-47). Compute the SHA-256 checksum of the `.pkg` and of each binary, and verify first-launch behaviour with `spctl` (TR/SP-36 records it).
4. Sign the update manifest with the offline Ed25519 key (DP-3, ADR 0041). The notice text names the expected file name, size and SHA-256 checksum (SA 3.11, ADR 0041 amendment).
5. Upload the extension to the Chrome Web Store as a verified CRX with the offline upload key (ADR 0026, pending E-8).
6. Publish: the `.pkg`, its SHA-256 checksum, build-from-source steps, per-binary CDHash and normalized unsigned hash, SBOMs, attestations, the verification procedure, the tested macOS versions, and the spike results that the release's claims rest on (NFR-10).

### 9.5 Reproducible-build mapping (OPE-05)

- For every shipped binary the release publishes the normalized unsigned hash and the CDHash of the signed binary.
- The verification procedure: rebuild from the tag with the pinned image, re-sign the reproduced binary with the same identifier, flags, entitlements and requirements, and compare its CDHash with `codesign -d -vvv` on the installed file. That the CDHash does not depend on the CMS signature and timestamp is UNVERIFIED and is confirmed in TM/SP-23.
- If byte equality cannot be reached for some binaries, the release names the verifiable subset (for example age, the SQLCipher amalgamation, the extension) and does not use the word "reproducible" for the product as a whole (OPE-05, SEC 11.2 rule against unproven claims).

### 9.6 Release runbook (outline; full text in `docs/runbooks/release.md`, written at M8)

1. **Accounts.** No Apple account (PD-47). GitHub organization with protected release environment; Chrome Web Store publisher account with verified uploads. Hardware-key 2FA everywhere.
2. **Key inventory and rotation.** Update-manifest Ed25519 key, Store upload key (no Apple credentials exist in the first release, PD-47). For each: where it lives, who can use it, expiry, rotation procedure, loss procedure (OPE-09).
3. **Per-release decisions.** Raise the peer floor if a client binary carries a security fix; bump the access-group version if the app carries one (void without a Team ID, PD-47); bump a listener `proto` only in a release that accepts both versions; list formats dropped from the 12-month window and say so in the notice.
4. **Normal release steps.** 9.3 then 9.4, with the compatibility corpus green and the security checklist (section 8) unchanged or re-verified for changed areas.
5. **Emergency release.** A named fast path with a target time that keeps two builds and offline signing; includes Store review lead time for the extension; the notice is marked critical.
6. **Single points of failure** recorded in RISK_REGISTER: the update-manifest key, the Store publisher account, the release Mac.

---

## 10. Definition of done

### 10.1 For every change

- Builds for both identities; T1 passes; T2 passes where SA 3.13 places the behaviour; section 3.4 rules and 9.2 checks pass.
- **Test-first** for security-sensitive code, which is all of WP-1, WP-2, WP-7, WP-10, WP-11 and WP-12 and the owner-action, popup, unlock and setup parts of WP-3: the failing test, vector or fuzz harness exists before the code. Other code may be implemented first and tested before merge.
- Reviewed by a second person; WP-10 changes and any change to a contract in section 5 also by the named security reviewer.
- No new contract, field, code, message, label, format version or limit value that the sources do not define (section 11).
- Documentation updated in the same change where behaviour is visible to the owner or an agent; no claim text outside SEC 11.

### 10.2 Per milestone

In addition to the exit criteria of 7.1:

| Milestone | Done also means |
|---|---|
| M0 | One report per row in `docs/spikes/`; every fallback taken is in SA, SEC and the ADRs; each passing gate has a named regression owner in TESTING_STRATEGY |
| M1 | Format document and label registry published in `docs/format/` with vectors; ALLOWLIST complete with reviewers; CLA text ready |
| M2 | T2 install matrix runs nightly on macOS 15, 26, 27 images; helper fuzz harnesses committed with their recorded locations |
| M3 | Setup and unlock work in the T3 test account on the founder's macOS version, and T2 passes on all three macOS versions in the virtual machine; SA/S-7 fault-injection suite committed as a T2 regression |
| M4 | MCP conformance and the F4/S1 client matrix are T2 or T3 regressions; F4/S7 committed as a recurring test |
| M5 | F4/S4 client list published internally with the SSH claim wording draft from SEC 11.1 |
| M6 | Supported browser list fixed (Ego Lite or the Chrome fallback) and recorded in the install guide |
| M7 | Compatibility corpus holds every format version released so far; emergency decrypt script tested against it |
| M8 | Release runbook complete and dry-run once; RISK_REGISTER reviewed; the platform canary suite of TESTING_STRATEGY scheduled against each macOS point release |
| M9 | Published artifacts verify by the 9.5 procedure from a clean Mac; public claims diffed against SEC 11.1 |

---

## 11. What the Build agent must not change without an ADR

The Build agent proposes an ADR amendment (or a new ADR) and waits for CTO approval before changing any item below. SA, SEC and the ADR are updated before the code.

1. **Every accepted, proposed or pending-founder decision in ADR 0001 to ADR 0040:** ADR 0001, ADR 0002, ADR 0003, ADR 0004, ADR 0005, ADR 0006, ADR 0007, ADR 0008, ADR 0009, ADR 0010, ADR 0011, ADR 0012, ADR 0013, ADR 0014, ADR 0015, ADR 0016, ADR 0017, ADR 0018, ADR 0019, ADR 0020, ADR 0021, ADR 0022, ADR 0023, ADR 0024, ADR 0025, ADR 0026, ADR 0027, ADR 0028, ADR 0029, ADR 0030, ADR 0031, ADR 0032, ADR 0033, ADR 0034, ADR 0035, ADR 0036, ADR 0037, ADR 0038, ADR 0039, ADR 0040.
2. **Every architecture sub-decision:** SA-D1, SA-D2, SA-D3, SA-D4, SA-D5, SA-D6, SA-D7, SA-D8, SA-D9, SA-D10, SA-D11, SA-D12, SA-D13, SA-D14, SA-D15, SA-D16, SA-D17, SA-D18.
3. **Process topology and identities:** the processes and accounts of SA 3, the three Mach service names, socket paths, the role-account names and UID range, the install tree, owners and modes of SA 11, the plists and their keys.
4. **Normative contracts:** SA 4.1 admission rule, SA 4.2 owner channel messages, SA 4.3 helper frames and jobs, SA 4.4 check order, SA 4.5 tools and the merged tool contract, SA 4.6 CLI, SA 4.7 SSH message set, SA 4.8 native messaging and fill rules, SA 4.9 egress construction, SA 4.11 age child protocol, SA 4.12 codes, exact messages and exit codes.
5. **Formats:** the approval statement format (SEC 5.4, F1 6.4), the HKDF label registry (SA 5.2), the value record and AAD (SEC 5.1), the anchor MAC coverage (SEC 5.8), slot D layout (SA 5.3), backup snapshot, delta, segment, marker and name formats (SA 5.4), the log entry encoding (SA 5.5).
6. **Cryptography:** any algorithm, library or composition in SEC 5.1, and anything on the ADR 0033 review list (internal review, ADR 0042).
7. **Third-party code:** the SEC 8 allowlist (SQLCipher, Argon2 reference, age; swift-crypto test-only) and the rule of no third-party build-time code (ADR 0003).
8. **State machines:** lock states (SA 7.1), request lifecycle (SA 7.2), popup queue rules (SA 7.3), grant lifetime rules (SEC 4.2).
9. **Owner actions:** the kinds of SEC 4.4 and SA 6.20, which need Touch ID, and what each statement binds.
10. **Claims:** SEC 11 is the only source of claims; adding or widening a claim needs a SEC 11 change approved by the CTO, with the spike result that supports it.
11. **Limits:** every number in SEC 4.6, SA 3.2 caps, SA 4.9.1 egress limits and SA 5.4 cadence and retention is a starting value. It changes only from a recorded spike measurement, through an amendment to ADR 0028 or ADR 0038 (or the ADR that owns it).
12. **Fallbacks:** taking any source fallback named in section 2 is itself an ADR amendment; choosing a fallback the sources do not name is never allowed.

The Build agent may decide alone: internal structure inside a module, private type and function names, test organisation, performance work that changes no contract or limit, and UI layout inside the SEC 5.4 popup rules and the SA 3.3 hardening rules.
