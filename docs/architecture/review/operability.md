# Operability review: install, update, migration, release, test and support

**Reviewer role:** Infrastructure, Release and DevOps Architect plus QA and Verification Architect. **Date:** 2026-12-07. **Scope:** SYSTEM_ARCHITECTURE.md, SECURITY_ARCHITECTURE.md, THREAT_MODEL.md v2, ADRs 0001 to 0033, against PRD.md. Design phase only; nothing was run. Web checks are labelled; anything unconfirmed is UNVERIFIED.

Severity scale: High = a lifecycle path with no design or a likely owner-visible failure that blocks release readiness; Medium = a gap that will cost significant rework or support load if left to implementation; Low = tidy-up.

## Findings

### OPE-01 (High): No uninstall or decommission design anywhere

**Evidence.** A search of SYSTEM_ARCHITECTURE, SECURITY_ARCHITECTURE, the ADRs and the PRD finds no uninstall flow, requirement or acceptance criterion. Section 6 has install (6.1), update (6.17) and restore (6.14) only. The install leaves root-owned LaunchDaemons and a LaunchAgent (3.1, 3.4, 11), two hidden role accounts (3.11), a 0700 core-owned `data/` the owner cannot delete by design (PD-26, DEP-11, AC-56), Secure Enclave keys in the owner's keychain (3.3), per-browser native messaging manifests the app writes and "repairs at launch" (3.6), MCP client registrations (6.2 step 10), and an extension (3.7). macOS `.pkg` has no native uninstall.

**Failure.** The owner cannot remove the product without root. Deleting the app does nothing, because the daemons are root-owned and `KeepAlive`. An owner who drags files to the Trash hits permission errors, or kills the daemon and sees it return. The app's repair-at-launch rewrites the manifests if anything half-removes it. Leftover role accounts with stale `GeneratedUID` markers then break the next install (F3 RT-7 fails with "clear message", see OPE-06). Owners also have no documented way to destroy a vault they no longer want (data protection and the "secure deletion" stance of FR-47 / AC-59).

**Fix.** Add a flow 6.19 and an ADR "Uninstall and data disposal":
1. A root-owned `bin/vault-uninstall` (shipped in the `.pkg`) run by the owner with `sudo` or through a small signed uninstall `.pkg`, one admin prompt. No agent-reachable argument; no flags that name paths.
2. Two modes chosen by the owner: remove software and keep `data/` (re-install later finds it, locked), or remove everything (data, `.accounts`, both role accounts, plists, `pkgutil --forget`). The destructive mode is confirmed in the vault window with Touch ID first and states plainly that cloud backups remain and stay readable with the recovery key.
3. The app (not root) removes the Secure Enclave keys, native messaging manifests and MCP registrations before the uninstall step, with a checklist of what it could not remove.
4. Add AC-60 "after uninstall no vault process, plist, account or keychain key remains, and a clean re-install succeeds" and a CI VM test that runs install, uninstall, install.

### OPE-02 (High): No schema or format migration design; version skew across data, backups and rollback

**Evidence.** Schema version appears in the Vault entity (5.1) and the backup manifest (5.4) but no section says who migrates, when, or how it fails. The core floor is set to the running build at every unlock (4.1) and an older core relocks, so after the first unlock on a new build there is no downgrade (6.17 step 5, SECURITY 9: "fixed forward"). Backups are retained 30 days (5.4), and restore must open any of them (6.14). The published emergency decrypt script (5.4) must keep working for years.

**Failure.**
- A migration bug in release N+1 runs at first unlock, after the floor is raised. The database is damaged or the core crashes in a loop. Every owner is locked out of Free (all agents fail) and cannot roll back. The only path is "restore from backup" (8), whose snapshots predate the migration and may be one hour old.
- A new Mac installs the newest package and restores a snapshot written by N-3: the restore must forward-migrate a plain SQLite export plus log segments plus old HMAC and manifest formats. Nothing defines whether the core supports all prior formats or only N-1.
- A new Mac cannot install an older package to read a newer backup (floor raises to the writer build), which is fine, but then every restore requires the newest package even if the owner only has the one downloaded from a stale page.

**Fix.** Write an ADR "Schema and format migration":
1. Migrations are forward-only, run by the core after unlock, inside one transaction on a copy: take a verified snapshot to `staging/` before the first migration step (reuse 5.3.1), promote only after `integrity_check` and a post-migration canary read pass. Raise the core floor only after the migration commits and a post-migration backup is written and acknowledged.
2. State the support window: the core opens and restores every format version released in the last 12 months (longer than the 30-day retention plus the copy 2 staleness window) and refuses older ones with a message naming the last package that can read them.
3. Keep a format compatibility corpus: one fixture vault and one backup per released format version, committed or published, restored in CI on every release (also proves the emergency decrypt script, 5.4). Make this a release gate.
4. Add a "migration failed" state (distinct from "database damaged") that keeps the pre-migration snapshot and tells the owner the exact build to reinstall.

### OPE-03 (High): Access-group rotation breaks for owners who skip a security release

**Evidence.** ADR 0009 and 6.3 step 8: each security release of the app bumps the keychain access group `k<N>`, and "each release's app carries entitlements for both the current and the previous group". The rotation is signed by the old approval key. Updates are manual, need an admin password, and the product expects owners to lag (ADR 0002 "owners lag on critical releases"; Sparkle warns only after 45 days, 3.11).

**Failure.** An owner on k1 who skips one security release and installs k3 holds keys in a group the new app has no entitlement for. The app cannot read the old approval key, so it cannot sign `rotate_device_keys`. The flow falls into re-enrolment with the device code (6.16), which also forces a device-code re-issue before any owner action. A skipped-release upgrade is the normal case for an adminstrative-prompt update channel, so the "rare, owner-initiated" assumption behind ADR 0010 fails.

**Fix.** Either carry entitlements for all groups still within the support window (profile lists them; no cost to the app) and rotate through the chain k1 to k2 to k3 in one unlock, or keep a stored `rotate_device_keys` path that accepts a signature from any group at or above a "minimum rotatable group" floor. Add this skip-version upgrade (k1 to k3) as an explicit case in F3/S7 and F1/SP-6. If neither is adopted, state that skipping a security release forces re-enrolment so the update notice can say so.

### OPE-04 (High): Test strategy cannot cover Touch ID, Secure Enclave and OS-security behaviour in CI, and no seam or identity separation is specified

**Evidence.** SECURITY section 12 lists about 35 "Gate" rows. Most need real hardware, a human fingerprint, a second Mac, sleep, logout or a reboot (F1/SP-1 to SP-13, SA/S-1, F5/SP-7). Appendix C spikes are describe-only. Hosted macOS arm64 runners are virtual machines; GitHub documents that nested virtualization is unsupported and runners have no static hardware ID ([GitHub runner reference](https://docs.github.com/en/actions/reference/runners/github-hosted-runners)); whether a VM exposes a Secure Enclave or Touch ID is UNVERIFIED but should be assumed absent. The design pins a fixed Team ID, role account names, Mach service names and install path (3.1, 4.1, 11), and F1 RT-5 forbids Development-signed builds on a Mac that holds a production vault.

**Failure.** Without a stated seam, teams either (a) build a "test mode" flag in the production core that accepts software keys, which is the exact downgrade attack the core is built to refuse, or (b) leave AC-04, AC-12, AC-42, AC-44 and AC-46 as manual-only. Developers cannot run a dev build next to their own real vault because names and paths collide. Forks and contributors without a paid team (E-6) cannot run anything.

**Fix.**
1. **Seam, not flag.** The core only verifies a P-256 signature from a pinned public key and an unlock layer sealed to a public key (4.2, 5.2). Put key operations in the app behind a small `DeviceKeys` protocol with a Secure Enclave implementation and a software implementation that exists only in a separately named test bundle. The core binary is identical in test and production; only the enrolled public keys differ. Never compile a "trust anything" path into the production core.
2. **Separate test identity.** Build a parallel identity: different `<id>`, role account names, install root, plists and Team ID or ad hoc signing, so a test install can sit beside a production install and never share a Mach service. Record this as an ADR; make sure the production peer requirement cannot match the test build.
3. **Three test tiers.** (T1) Pure Swift modules (policy, check order, statement encoding, key hierarchy, backup format, log chain, helper protocol, parsers) under `swift test` on any Mac and on Linux; this is where fuzzing and the 24-hour zero-crash gate run (F2/S-1). (T2) macOS CI VM with the test identity: installer, postinstall, accounts, launchd, XPC admission, sockets, ssh-agent against a local `sshd`, `http_request` against a local TLS server (the owner may record a private host, so a test CA in the VM trust store is enough), backup courier into a temp folder, update and uninstall, version skew. (T3) A dedicated physical Mac (or two) with Touch ID and a person: SE, `biometryCurrentSet`, sleep, logout, Migration Assistant, second-Mac restore, browser matrix. Run T3 per release candidate with a checklist; automate the non-fingerprint parts with `pmset` and `launchctl`.
4. **Convert spikes into permanent tests.** Each spike that passes becomes a T2 or T3 regression case with an owner, so "Gate" is not a one-time event (see OPE-10).

**Testability of acceptance criteria.** Honest classification (A = automatable in T1/T2, H = needs hardware and a human at T3, M = manual or judgement):

| Criteria | Class | Note |
|---|---|---|
| AC-01, 02, 06, 10, 11, 13, 14 (refusal part), 15, 16, 21, 23 to 26, 48, 49, 50 (non-signature part), 52, 57 (certificate part) | A | Core logic and egress with the test identity |
| AC-17 (GitHub), AC-36 (Claude Code, Codex, local model, custom script) | A with live-service secrets | Needs test accounts and pinned agent versions; flaky vendor dependency, run nightly not per commit |
| AC-18 | A | Local `sshd`; differential test against stock `ssh-agent` (F4/S4) |
| AC-04, 05, 08 (signature), 12, 14 (Touch ID), 44, 46, 53 | H | Real Touch ID per approval; the signature path is A with the software `DeviceKeys` |
| AC-03, 09, 41, 42 | H | Real screen lock, sleep over one hour and reboot; one hour is a real wait unless the core clock is injectable (it uses `mach_continuous_time`, 8), so add a clock seam for T1 and keep one real run at T3 |
| AC-19 to 22, 47 | H | Browser and extension matrix; Ego Lite unproven (E-4) |
| AC-27, 28 | M | Human steps; AC-28's 30-second agent clock is automatable in T2 once the hand steps are scripted out |
| AC-29, 30, 31, 32, 54 | A for formats and flow; H for print dialog | Recovery key and backup tests in T2 |
| AC-33, 34, 35 | H | Second Mac, real Touch ID enrolment |
| AC-38 | A with allowlist | Packet capture across setup, use, backup, restore; the Sparkle appcast fetch and Chrome Web Store traffic are expected, so the test needs an explicit allowlist and a check that the appcast request carries no query data |
| AC-43 | H | Touch ID unavailable state needs real hardware |
| AC-53 | H | Universal Clipboard to an iPhone cannot be automated |
| AC-55, 56, 58, 59 | A | Pkg signature and notarization check, file permission test as the owner uid, licence check, doc lint |

Tell the blueprint explicitly: about a quarter of the acceptance criteria are hardware-and-human gated and cannot be proven by CI.

### OPE-05 (Medium): Reproducible build claim has no verifiable mapping from published hash to the installed binary

**Evidence.** SECURITY 8 and ADR 0027: two independent CI builds "compared unsigned", "unsigned hashes and the verification procedure published". ADR 0027 itself says "signed ones are compared by their unsigned hashes" and "Swift reproducibility is unproven (TM/SP-23)".

**Failure.** An owner or auditor holds the signed, notarized `.pkg`. The signed Mach-O differs from the unsigned one (signature blob, linkedit size, entitlements, embedded profile in the app). There is no stated way to prove the installed file derives from the published hash, so the claim is unverifiable in practice. Toolchain drift (Xcode, SDK, Swift version, build path, `LC_UUID`, debug info paths) will break byte equality between "independent" builders unless pinned.

**Fix.** In the pipeline spec: pin Xcode and SDK build number and the Go toolchain; build with path remapping (`-file-prefix-map`, `-trimpath`), a fixed `SOURCE_DATE_EPOCH`, no embedded timestamps; build in a clean, identically configured VM image. Publish, per binary, the CDHash and the normalized unsigned hash, and give a procedure that re-signs the reproduced binary with the same identifier, flags, entitlements and requirements and compares CDHash with `codesign -d -vvv` on the installed file (that the CDHash is independent of the CMS signature and timestamp is UNVERIFIED; confirm in TM/SP-23). If equality cannot be reached, ship the "verifiable subset" now (age, SQLCipher amalgamation, extension, Go binaries) and say plainly which binaries are not reproducible; do not use the word "reproducible" for the product as a whole until all are.

### OPE-06 (Medium): Installer script robustness is under-specified

**Evidence.** 3.11 and 6.1 describe a postinstall only. `.accounts` marker rule: "keeps an account only if its GeneratedUID matches, otherwise fails" (3.11). Disaster rows 8 (Migration Assistant, role-account clash).

**Failure.**
- No preinstall. The payload replaces `bin/vaultd`, `bin/vault-parse` and the app bundle while the old processes run; the old core keeps serving, then is `bootout`ed only at postinstall. Behaviour of replacing a running signed binary in place is UNVERIFIED; if the installer overwrites rather than replaces the inode, code-signature page checks can kill the process mid-write, producing a mixed state.
- A postinstall that fails midway (account created, plists missing) leaves the payload laid down; the Installer does not roll back. Nothing says the script must be idempotent or that the next install repairs.
- The marker state table is incomplete. Marker present but account absent (typical after Migration Assistant or an erase-install that kept `/Library`) is not defined: create a new account and rewrite the marker, or fail? "Marker absent but account present" (a manual clash) is the failure case; "both present, mismatch" is another. UID selection in 450 to 499 has no collision rule beyond "chosen"; whether other software uses that range is UNVERIFIED.
- Multiple console users or none (SSH or MDM install): "kick the owner's LaunchAgent" needs a rule for which uid, or none.

**Fix.** Add a preinstall that `bootout`s both daemons before payload. Specify a four-by-two state table (marker present or absent, account present or absent, `GeneratedUID` match or not) with the exact action. Require the postinstall to be idempotent, ordered, and safe to re-run, with a fault-injection test that kills it after each step then re-installs. Choose UIDs by "first free in range, recorded in the marker". If no console user, skip the kick and let the agent start at next login.

### OPE-07 (Medium): Support diagnostics fail exactly when they are needed

**Evidence.** 10: the diagnostics bundle is "written by the app" and holds "state, counters, the operational log of the last 24 hours". The app reads core state over XPC; `data/` is core-owned 0700. `RLIMIT_CORE` is zero. The PRD has no diagnostics requirement (zero matches).

**Failure.** The main support cases are: core will not start, core crash-loops, helper socket missing, daemon disabled in Login Items, app not running, role account clash, owner uid mismatch. In those the app has no XPC peer and the bundle is empty. Reading the unified log for a system daemon from the owner account is not available without privilege (`OSLogStore` system scope; exact requirement UNVERIFIED), so the "operational log" source is undefined. There is no field crash signal, because the product sends no telemetry (NFR-03): the "zero core crash" goal (8) is enforceable in fuzzing only, and a field trap shows up only if the owner sends a report.

**Fix.** (a) A `vault doctor` mode in the CLI and app that works without the core: pkg receipt (`pkgutil --pkg-info`), installed file owners, modes and `codesign --verify` results, plist presence, `launchctl print` results where unprivileged (UNVERIFIED), role account presence and marker state, build numbers, macOS version, Login Items state where readable. No secret can appear because it reads none. (b) The core keeps a bounded in-memory ring buffer of redacted operational events (codes, durations, counts) served on `<id>.owner` even while locked. (c) The bundle includes core and helper crash `.ips` files from `/Library/Logs/DiagnosticReports` that the owner can read, with a rule that panic and precondition messages never interpolate values (Swift crash reports print the message). (d) Keep and archive dSYMs per build UUID. (e) Add a PRD requirement for diagnostics and an acceptance test that greps a seeded run for planted secret strings.

### OPE-08 (Medium): The extension is a second release train with no skew policy

**Evidence.** ADR 0023, 0026, 3.7: the extension ships through the Chrome Web Store, independent of the `.pkg`. The peer rules (4.1) cover shim, host and app; the extension speaks to the host (`<id>.fill`) but has no `proto` range.

**Failure.** Store review and rollout are outside our control (days), so a new extension can reach owners before, or long after, the package. Extension N+1 against host N, or the reverse, has no defined behaviour; the Store has no rollback, only a higher version; a Store takedown or rejection of a security fix leaves a known-vulnerable extension live. A development or fork build has a different extension ID, which breaks the native messaging `allowed_origins` unless handled.

**Fix.** Give the extension-to-host link the same `proto` range and `client_outdated` behaviour as the other listeners, with the extension showing "update the vault" in its UI. Define an N-1 and N+1 compatibility window both ways. Include Store review lead time in the security-fix runbook (OPE-09). Pin the extension ID with a manifest `key` for all official builds and give test builds their own ID and manifest.

### OPE-09 (Medium): Release infrastructure single points of failure and no emergency runbook

**Evidence.** SECURITY 8 and ADR 0027: offline keys, a dedicated release Mac, two CI builds, reviewers, hardware 2FA. ADR 0027 consequences: "key hygiene and rotation procedures are blueprint items". Every peer and the core pin the Team ID and the Developer ID chain (4.1, 3.1).

**Failure.** The Apple Developer account is the root of identity for every install. Loss, lock or lapse of it stops new notarized releases that existing cores accept (the Team ID cannot be changed without breaking admission). There is no written plan for: Developer ID certificate expiry or revocation (profile must reference the new certificate; one Apple Developer Forums thread reports this exact trap, [thread 706427](https://developer.apple.com/forums/thread/706427)), notary credential loss, Sparkle EdDSA key loss (rotation possible only through the code-signed app, UNVERIFIED), Store upload key loss, and the 45-day staleness warning design. The emergency path (reviewers, two builds, offline signing, notarization, Store review, owner admin prompt) has no stated target time. The external cryptography review is a release gate (ADR 0033), but nothing stops code in the reviewed modules changing after the review.

**Fix.** Add a release runbook: an organization account with a second admin and an escrowed, tested recovery path; a calendar of expiry dates (certificates, provisioning profiles, notary key) checked in CI as a failing job 90 days ahead; a key loss and rotation procedure per key; an emergency release timetable with a named fast path that keeps the two-build and offline-signing controls. Freeze the reviewed crypto modules by path and hash: CI fails a release if they changed since the review without a recorded delta review.

### OPE-10 (Medium): Security rests on many unverified OS behaviours with no drift monitoring

**Evidence.** The design depends on behaviour marked UNVERIFIED or spike-gated: non-root `proc_pidpath` for another user's `loginwindow` (3.1, SA/S-1), `SpawnConstraint` on a third-party daemon, `inetdCompatibility` (the man page says it "should be avoided", 3.2), socket node ACLs, Background Items behaviour, `SecCodeCreateWithXPCMessage` on macOS 15, `launchctl bootout` by the owner (F3/S13), whether Touch ID keys survive minor updates. The matrix is macOS 15, 26 and 27 (11). Restricted entitlements (keychain access group) need an embedded provisioning profile, and an expired or mismatched profile can block launch (see the forum material cited in OPE-09; behaviour for current macOS UNVERIFIED).

**Failure.** The spikes run once. A point release or beta changes one behaviour and a protection silently becomes weaker or the vault fails to start for all owners on that macOS version, with no field signal (no telemetry).

**Fix.** Make the spike set a recurring "platform canary" suite (T2 plus T3 above) run against each public macOS point release, release candidate and beta. At runtime the core and app self-test the assumptions they rely on (for example, that the ACL exists, the peer requirement still rejects a look-alike, the logout predicate sees the owner's `loginwindow`) and fail closed with a named reason. Publish a "tested macOS versions" list in each release and record provisioning profile and certificate expiry in the OPE-09 calendar.

### OPE-11 (Medium): Peer compatibility range and rollout policy are undefined

**Evidence.** 4.1: the core supports a protocol range per listener; the peer floor rises only on security fixes. 6.17 step 4: older peers "keep working". No section says how far back the range reaches, and how a non-security regression is handled given there is no downgrade (OPE-02).

**Failure.** Each release author chooses the range ad hoc; either old shims break on every update (agents must restart, MCP clients may not restart servers, F3 RT-2), or the core carries unbounded compatibility code. A functional regression in a release has no mitigation beyond a new package, and every fix costs the owner an admin password and a Touch ID unlock.

**Fix.** Policy: the core supports the current and previous protocol versions for each listener; a protocol bump requires a deprecation release first. T2 runs a mixed install matrix (N-1 shim, host and app against the N core, and the reverse) every release. Use the Sparkle appcast phased rollout for non-security releases (phased rollout support in Sparkle is UNVERIFIED for informational items) so a regression is caught before it reaches everyone.

### OPE-12 (Medium): Contributors and forks cannot run or test the platform layer

**Evidence.** E-6: forks need their own Apple Developer team; keychain group, `SpawnConstraint` and XPC requirements pin the official Team ID and Developer ID chain (3.1, 4.1). Section 12 says platform code stays behind narrow seams. No contribution or CI plan for external pull requests exists (CI rules forbid secrets on `pull_request_target`, SECURITY 8).

**Failure.** An outside contributor cannot run the product, and an external PR cannot be tested on anything that needs the signed identity, so review depends on maintainer hardware.

**Fix.** Put the Section 12 seams into the repository layout now: SwiftPM modules for pure logic with no platform imports (testable on Linux and on any Mac), a thin platform layer, and the OPE-04 test identity buildable with ad hoc signing for local development. Document which tests run on a fork without an Apple account and which run only on maintainer CI.

### OPE-13 (Low): Cross-document drift that breaks testability and traceability

- PRD AC-27 still lists "approving the vault core's system account in System Settings" as a hand step, whereas the design replaces it with the Installer admin password (6.2 step 2, pending E-7). AC-27 as written will fail the shipped flow. Update the PRD or mark AC-27 pending.
- ADR README: ADRs 0032 and 0033 are not in SYSTEM_ARCHITECTURE section 14 (the README says so itself); add them.
- AC-38 needs an allowlist for the appcast fetch (see OPE-04).
- Add ADRs for OPE-01 (uninstall), OPE-02 (migration), OPE-04 (test identity and seams) so they are decided, not implied.

## Areas that hold up

- **Staged multi-step operations (5.3.1)** with a `committed` marker and crash-safe promotion are sound and testable by fault injection; the core returns to a defined state after a crash in setup, restore, re-issue and re-enrolment.
- **Single release train in one `.pkg`** (ADR 0002) keeps the install path auditable and the number of states small. The decision to start the core `locked` after every update (PD-04) also removes the "old key material in a running process" case.
- **Failure and recovery table (8)** is specific and testable, with detection, behaviour and recovery for each row. Fixed `vault_*` refusal codes and exit codes (4.12) make CLI-level assertions straightforward.
- **Update announcement via signed feed, installer never run by the app** (ADR 0025) has the smaller root attack surface; downgrade-by-refusal through the floors is well argued. The residual is OPE-02 and OPE-11.
- **Backup design for operability:** plain-format age files with a documented emergency decrypt, retention bounded and sized (9.3), and descriptors passed through the courier, so a support engineer can reason about a restore without the product.
- **Resource budgets (9)** are bounded with named measuring spikes; log growth controls are specified.
- **Supply-chain controls on paper** (pinned actions, no `pull_request_target` with secrets, SBOM, attestations, the third-party allowlist) are a good baseline; the gaps are the verification procedure (OPE-05) and the key and account runbooks (OPE-09).
- **No telemetry** is consistent with NFR-03; the cost (no field signal) is addressed by OPE-07 rather than by weakening the rule.

## Verdict

**Not ready to proceed to the blueprint unchanged; ready after four additions.** The architecture is operationally coherent for install, first setup, update and restore, and its failure table is better than most designs at this stage. Four lifecycle paths are missing or wrong and must be designed before the implementation plan is written: uninstall (OPE-01), schema and format migration with a compatibility corpus (OPE-02), the access-group skip-release failure (OPE-03), and a real test architecture with a test identity and a software key seam (OPE-04). OPE-05 to OPE-12 are Medium and can be written into the blueprint, the testing strategy and the risk register rather than reopening the architecture. Roughly a quarter of the acceptance criteria can only be proven on real Touch ID hardware with a person; the testing strategy must say so and schedule that work.
