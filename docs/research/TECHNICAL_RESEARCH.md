# Technical Research: Consolidated Record

**Status:** consolidated 2026-12-07 from research checked on 2026-12-06. Design phase only: nothing was built, installed or run. This file summarises and links; it does not replace the sources.

**Note (2026-12-09):** later decisions changed some conclusions below. The core is Rust with a small Swift app over a local socket (PD-50, ADR 0044), and the Rust cryptography set replaces CryptoKit in the core (PD-51, ADR 0045). The browser extension, website fill and passkeys are out of the first release (PD-48, ADR 0046). The product is named Kexat (PD-56); "the vault" in this record means the product unless it names the vault file or database. Earlier decisions also change conclusions below: there is no device code, break-glass or 24-hour wait in the first release (PD-45); there is no paid review, so text here on budgeting an external review or on an external review gating release is superseded by test vectors plus a recorded internal adversarial review (PD-46, ADR 0042); there is no paid Apple account, so text here on Developer ID signing, notarization, stapling and forks needing their own Team ID is superseded for the first release by ad hoc signed binaries in an unsigned, not notarized `.pkg` (PD-47, ADR 0043); backups are simplified (PD-53). Where this record and an ADR or the PRD disagree, the ADR or the PRD wins. **Note (2026-12-11):** PD-48 and ADR 0046 were reversed in part: website login, signup and passkeys return in the first release through a Chrome extension and a native messaging bridge, built last (PD-63, PD-65 to PD-67, ADR 0052, accepted 2026-12-12, PD-93). The core never contacts an outside server; a separate courier process is the only part that goes online, and it also performs the update check as a job with no secret (PD-59, PD-71, ADR 0050, accepted 2026-12-12, PD-93).

**Inputs:** [discovery-research.md](discovery-research.md); R1 to R6 in [tech/](tech/): [R1 isolation and IPC](tech/R1-macos-isolation-ipc.md), [R2 Secure Enclave and approvals](tech/R2-secure-enclave-approvals-keys.md), [R3 agent interface and proxy](tech/R3-agent-interface-api-proxy.md), [R4 SSH and browser fill](tech/R4-ssh-browser-fill.md), [R5 storage, backup, import](tech/R5-storage-crypto-backup-import.md), [R6 stack, supply chain, prior art](tech/R6-stack-supplychain-priorart.md). Placement context: [PRD](../product/PRD.md), [THREAT_MODEL](../security/THREAT_MODEL.md), the spike list in [IMPLEMENTATION_PLAN](../architecture/IMPLEMENTATION_PLAN.md) section 2.

## 1. How to read this file

**Labels.** VERIFIED: a reviewer re-read the primary source (Apple documentation, XNU source, SDK headers, local man pages, RFCs, project source, vendor docs) on 2026-12-06. UNVERIFIED: no primary source was fetched (unopened forum threads, secondary blogs, memory, behaviour only a real Mac shows); a lead, never a fact. Inference: a conclusion by researchers, not a source statement. CORRECTED: the first pass was wrong and a verifier fixed it (section 3).

**Priority.** Inside each R file, section 8 (Independent verification) overrides sections 2 to 7; some uncorrected sentences remain in the earlier sections. Across files: the ADRs and the PRD, then R1 to R6 section 8, then the rest of R1 to R6, then discovery (oldest, written before the daemon and keychain findings).

**Identifiers.** R-file test labels (T-01, T1, T-1, "item 1") collide, so they are cited as "R1 T-01". **SP-01 to SP-25** are THREAT_MODEL v1 section 16 spike IDs, used unchanged. **SP-26 to SP-37** are added here for research tests v1 left unmapped. THREAT_MODEL v2 did not adopt them and assigned SP-26 to SP-29 to different tests (anchor tampering, `kexat run` exposure, helper cross-job isolation, age child reach). The IDs are not renumbered. Inside this file SP-26 to SP-37 mean the tests in section 6. Outside it, this catalogue's tests are cited as `TR/SP-26` to `TR/SP-37`, and a bare SP-26 to SP-29 means the threat model's test (THREAT_MODEL section 16). Spike IDs inside the F1 to F5 panels (SP-6, S-1 and so on) are panel-local and not reused.

## 2. Validated conclusions by topic

### 2.1 Approvals and Touch ID

- At the Mac, every proven system uses a local prompt from a trusted process with no server (1Password, Secretive, `ssh-add -c`). A click-only prompt can be bypassed by software that controls the screen (1Password's own page). VERIFIED.
- Approve-only push is an attack target (MITRE T1621, Uber 2022; NIST SP 800-63B-4). Duo, PingID and NIST count unanswered pushes, so timeouts count toward the cut-off (OQ-09, OQ-15). Phone push needs a vendor relay except Web Push; deferred. VERIFIED; Web Push reliability UNVERIFIED.
- An approval is a signature from a fingerprint-gated Secure Enclave key over bytes the core built and checked against its own stored copy, consumed by `request_id` and nonce (not signature hash, because ECDSA is malleable). Fields and attack coverage: R2 4.5; deterministic CBOR (RFC 8949 4.2.1). Matching happens in the Secure Enclave, so screen control cannot fake a finger (VERIFIED, R2 V15). It does not prove the owner understood the request or stop look-alike windows (OQ-04, SP-05).
- The approval key lives in the owner-session app, never the core: the data protection keychain is unavailable to a launchd daemon and Secure Enclave and biometric protection need it (TN3137; VERIFIED). The core holds only the pinned public key, so the Touch ID trust anchor sits in the agents' account (THREAT_MODEL SW-1).
- Use `biometryCurrentSet`, not `biometryAny`. Fresh `LAContext` with reuse 0 per approval. Whether a password or Apple Watch path exists on a biometry-only key: UNVERIFIED (SP-04).
- Genuine-but-old builds pass any Team ID XPC check, so the core enforces a version floor (R2 C2; F1, F3).

### 2.2 Key custody, unlock, recovery key

- Vault master key (VMK): 256 random bits from the core. Device slot wrapped to the app's Secure Enclave key; recovery slot wrapped under HKDF of the recovery key (26 Crockford base32 characters, 130 bits; HKDF cannot add entropy, RFC 5869). Per-record subkeys by HKDF with record id as `info`. (Superseded in the design: there is no local recovery slot; the recovery key opens backups only, FND-04, ADR 0010, ADR 0016.)
- Nested wrap (R2 C1, adopted in F1): the VMK stays out of the owner's session, sealed to a core-account CryptoKit Secure Enclave key, with an outer layer needing the finger. Apple DTS says CryptoKit Secure Enclave keys work from a daemon since CryptoKit's introduction but gives no support statement (VERIFIED as text); on the role account UNVERIFIED (SP-15).
- A CryptoKit key blob is a bearer token: a DTS engineer reproduced cross-app use in May 2026. The keychain access group is the only barrier (TN3125). Developer ID profiles do support Keychain sharing. Different-team and ad hoc use: UNVERIFIED (SP-03).
- PD-04 and PD-05 conflict: no working Touch ID means Kexat never unlocks, so Free stops (R2 C7). Ruling: a device-local unlock code printed at setup restores Free only (F1, E-2, E-7).
- `biometryCurrentSet` makes every finger change a recovery, which trains typing the recovery key; slot R is in every backup, so a leaked key is total loss (R2 C3). F1 answers with the separate unlock code and recovery started only from Kexat's own window.
- Secure Enclave `SecKey` is P-256 only; CryptoKit adds ML-KEM and ML-DSA from macOS 26.0 with no matching HPKE suite; no Ed25519. `DCAppAttestService.isSupported` is false on a Mac. VERIFIED.

### 2.3 Isolation, install, client identity

- A role-account LaunchDaemon sits outside the owner's uid: non-root cannot signal or `task_for_pid` other uids, and `KERN_PROCARGS2` is refused across uids (XNU source; VERIFIED). `UserName` works only for system-domain daemons; SMAppService approves launching, not account creation, so "one admin approval" (PD-14, PD-26) is unproven. Ruling C-6: signed notarized `.pkg`.
- Root-owned core and plist (option I) beat an in-bundle core (option II): same-team binaries may write the bundle by default (`NSUpdateSecurityPolicy`), so no agent-runnable vault binary writes to a caller-chosen path (R1 A2, A3).
- Client identity is a filter, not a principal. The core trusts kernel uid and an XPC code-signing requirement; it cannot trust arguments, environment, launcher or any session claim, because any same-user process can run the genuine CLI. Sessions are labels (PD-03). Authorise by requirement, never pid; pid, start time and parent are readable across uids and shown as "reported".
- XPC specifics (VERIFIED): the audit token is not public API; set the requirement once before `resume()`; one Mach service per peer class; check `euid` equals the owner uid; `LOCAL_PEERTOKEN` resolves `last_pid` at query time and is racy; `getpeereid` gives uid and gid only.
- Minimum OS macOS 15 (13 and 14 get no security fixes; macOS 27 is Apple silicon only; with E-1 the floor is Apple silicon, macOS 15).
- Limits to state: root or the owner's admin password defeats it; Touch ID for `sudo` hands root to any prompt the owner touches; Full Disk Access or macOS 27.3 Override may reach other accounts' files (UNVERIFIED, SP-01).
- Parsers of agent-reachable bytes run in a sandboxed helper with no file access (R1 8.2; F2, F3). Electron fuses default to enabled `runAsNode` and `nodeOptions` (VERIFIED), so the UI is native.

### 2.4 Agent interface

- Primary: MCP over stdio, started by the agent, plus a CLI mirroring it. Only this works under default sandboxes: Claude Code's sandbox is off by default and local MCP servers run outside it; Codex blocks network and Unix sockets by default. VERIFIED, except whether Codex runs stdio servers inside its sandbox (SP-21).
- No vault property may rest on the agent sandbox: repository `.claude/settings.json` can widen socket and loopback allowances unless the sandbox is admin-required (R3 V10, C12).
- MCP has two eras: revision 2026-07-28 removed sessions and `initialize` and deprecated SSE, DCR, Roots, Sampling, Logging; clients are mixed, so support both (VERIFIED). Approval is never an MCP elicitation: the spec forbids form-mode elicitation for passwords and keys.
- Timeouts: Claude Code HTTP and connector calls 60 s, stdio none, calls over 2 minutes move to background; Codex 60 s default. Hence two phases: request access blocks about 50 s then returns `awaiting_owner`; a re-call with the same id joins the open popup (C-3). Session equals shim lifetime is an assumption (clients restart exited stdio servers; SP-08).
- Rejected: general local HTTP API, local Streamable HTTP MCP, MCP OAuth for local access, 1Password's partner allowlist (breaks D-06, D-08), value-returning MCP (Bitwarden).

### 2.5 Blind API use

- What works: a component outside the agent attaches the credential only for its real destination (Claude Code `mask`, Docker Sandboxes, Fly Tokenizer, Infisical Agent Vault, Secretless Broker). Handing a secret to a child is never blind (`op run`, `aws-vault`, `git credential fill`, `gh auth token`); real attacks (Nx, Shai-Hulud, CVE-2026-21852) took secrets that way. VERIFIED.
- Egress rules: exact host, HTTPS only, replace the header, no cross-origin redirect, dial-time IP pinning, echo redaction, identical answer for nothing, Never and unapproved places (PD-10 oracle). Go keeps `Authorization` when only the scheme changes on the same host, so same scheme, host and port is required. Reject host-parsing tricks (userinfo, percent-encoding, trailing dot, IDN, IPv6) before lookup.
- Day one: `http_request` through the shim first, plus exact-host base-URL clients. No loopback gateway (ADR 0021): port squatting, rebinding, no TCP peer identity; Chrome 142 prompts for loopback. A CA-in-trust proxy is excluded (PD-25); Go before 1.27 ignores `SSL_CERT_FILE` on macOS and 1.27 depends on `go.mod`.
- Signed-request keys (SigV4) are hand-over (C-5). Short-lived derived tokens (GitHub App one hour, STS) are the better later answer. Residual confused-deputy risk is non-goal D-02. "Site" means one exact API host (C-4).

### 2.6 SSH

- RFC 9987 (May 2026) is the agent protocol; `session-bind@openssh.com` and destination constraints are OpenSSH extensions. VERIFIED.
- Build Kexat's own agent with OpenSSH's checks: no bind, no signature; bound host key in the owner's recorded list; data must parse as user-auth with matching session ID; refuse forwarding binds and sshsig (no commit signing); one bind per connection and any failed bind poisons it; same bind handling when locked; no SHA-1 RSA; 256 KiB cap; fuzz. OpenSSH's own enforcement failed open in 9.3, 9.6 and 10.5, hence these rules (VERIFIED release notes).
- Unsolved: a bind reveals a host key not a name; first-seen recording trusts whatever answered, so use published fingerprints or owner-entered values (R4 C-3).
- No Enclave Ed25519, so SSH keys are Kexat-held software keys. Secretive disables session-bind, so this will be the first macOS enforcement; budget external review. Stock `ssh-agent` under the core was rejected (exit-code confirm, no destination in prompt, no attribution).

### 2.7 Browser fill, TOTP, passkeys

- Promise the fill, not blindness (PD-22, OQ-03). An agent driving the browser can read page values; Free website logins are agent-readable in practice.
- The extension and native-messaging shim are not a boundary: Chromium reads the user-level manifest first; only managed `NativeMessagingUserLevelHosts=false` disables it; extension IDs can be cloned by manifest `key` (VERIFIED from Chromium source). Service workers die on a single request over 5 minutes, equal to the PD-07 wait, so use async port messages (R4 C-6).
- Ego Lite is unproven: Chromium 158, no extensions, no `NativeMessagingHosts` in its data directory (local check). Gates the fill build (E-4, SP-10). CDP scope unknown (SP-11).
- TOTP: vault computes, waits if under about 3 s remain, no HOTP day one. Passkeys: main-world override with native fallback, origin from the extension side, Touch ID per assertion showing rpId and origin; conditional create must never be silent (UP and UV false unless explicit); passkeys made while an agent drives are agent-supplied (PD-08, PD-09). Generated passwords stored as pending versions (F4). Unheld second steps are out of scope (OQ-28).

### 2.8 Storage and log

- SQLCipher at rest plus per-value encryption under an HKDF subkey, AAD binding item and version (R5 C2; F5). The cipher is XChaCha20-Poly1305 (PRD PD-180, ADR 0013 amendment of 2026-12-30); the two sources named ChaCha20-Poly1305. Raw 256-bit key, no password KDF.
- Build with `SQLITE_TEMP_STORE=3` because the compile-time setting overrides the pragma; SQLCipher 4.21.x now, 5.x when stable; plaintext spill UNVERIFIED (SP-17). Backup export must use `ATTACH ':memory:'`, not the documented `plaintext.db` example (R5 C7).
- Whole-file rollback is undetected: stated limit (R5 C6). Log head rides in the HMAC manifest; the Enclave checkpoint signature was dropped for v1. Last log entries can be lost with the Mac (E-5).

### 2.9 Backup, recovery, import

- A Secure Enclave key cannot leave its Mac and a dead Mac's disk is unreadable elsewhere, so recovery needs a portable key and an off-Mac copy. Human-password-only backups are offline-guessable (LastPass 2022); use a generated key (128 bits or more, NIST SP 800-57). VERIFIED.
- Container: age v1 to a hybrid recipient derived by HKDF from the recovery key, HMAC manifest with sequence number, app as courier (F5). age PQ rests on `draft-ietf-hpke-pq-03`: pin vectors, keep a reference decryptor, publish the derivation (R5 C4). X-Wing byte compatibility UNVERIFIED (SP-18). External cryptographic review gates release.
- Deleting newer backups leaves older genuine ones that pass HMAC: show date and sequence at restore, keep the drive as freshness reference (R5 C5). Copies follow 3-2-1 (ITSAP.40.002). "Checks it leaves the Mac" is conditional: upload status UNVERIFIED (SP-14).
- Re-issuing a recovery key is a full rotation and replaces reachable backups; unplugged drives stay readable under the old key (R5 C10).
- Import only Bitwarden's password-protected JSON from the desktop app. Argon2id derives from SHA-256 of the salt string (CORRECTED). Limit attempts and parameters (R5 C9).

### 2.10 Stack, distribution, supply chain, licence

- Swift everywhere, Apple frameworks first (F2). Weak spots: no `zeroize` analogue, copy-on-write `Data`, hand-written parsers (R6 C-4), so the parser helper is binding.
- Developer ID, Hardened Runtime on every executable, no `get-task-allow`, notarize and staple. `curl` downloads skip quarantine (DTS 2020; SP-36). A cask is an agent-runnable install, which PD-24 excludes.
- Sparkle only announces; updates are signed `.pkg` through Apple Installer (F3). Floor Sparkle 2.10.1 (2.11 when stable) with signed feed settings and the core's own minimum version; versions below 2.9.6 had High local privilege escalations and a `.pkg` replay advisory dates to 2026-11-17 (VERIFIED). **Note (2026-12-07):** Sparkle was ruled out entirely (ADR 0041). Updates are announced by an Ed25519-signed manifest that the core fetches from one fixed URL, verifies over the raw bytes and has the parser helper parse ([ADR 0041](../adr/0041-update-notice-signed-manifest.md)). Changed by PD-71 (2026-12-11): the courier performs the fetch as a job with no secret; the core verifies the raw bytes and opens no outbound connection. The Sparkle findings here are kept as the research record.
- Controls: dependency allowlist, lock files, adoption cooldown, no `pull_request_target` with secrets, SHA-pinned actions, protected release job, hardware-key 2FA, attestations (SLSA Build L2, L3 by isolated workflows), SBOM, reproducible unsigned builds. Developer machines run agents, so hold no release secrets.
- Licence AGPL-3.0 plus CLA (PD-28; contributions use the DCO sign-off for now, PD-55); GPLv3 s13 and MPL-2.0 permit AGPL combination (VERIFIED); no lawyer review (PD-55); forks need their own Team ID (E-6). Build, do not adopt (copyleft or poor fit).

### 2.11 Owner policy (open questions)

Approvals last to session end or one hour of clock time through sleep, new `LAContext` each time, three refusals Kexat-wide including timeouts, fixed 5-minute wait, one popup (OQ-02, 09, 15). Owner actions that widen agent power, remove undo or change recovery need Touch ID (OQ-21). A session is a label; the reviewer rejected "one connection" because each `ssh` call opens one (OQ-01). Agents see only name and guard level for a place, Never looks like empty (OQ-18). Hand-over is an owner switch (OQ-20). Versions kept until the owner clears them (OQ-27). Setup ends when a typed-back recovery key restores a backup (OQ-24, 25).

## 3. Corrections made during verification

| # | Was said | Right | Where |
|---|---|---|---|
| 1 | The core can hold a Touch ID Secure Enclave key | No: keychain protection needs a user login context. Touch ID and approval signing live in the app; a non-biometric CryptoKit key may work from a daemon (unsupported) | R1 #37; R2 V8, V9; R5 #27; R6 V-2, V-3 |
| 2 | Audit token readable per message | Not public API; pid is racy | R1 #21 |
| 3 | Set the XPC requirement again per connection | Second set is an error; one Mach service per peer class | R1 #17, #20 |
| 4 | Core cannot read client start time | `kern.proc.pid` returns it across uids (advisory) | R1 #13 |
| 5 | Launch constraints protect the core | Key is `SpawnConstraint`; only protects a root-owned core | R1 #6 |
| 6 | Minimum OS macOS 13 | macOS 15 | R1 #36 |
| 7 | Root-owned system native-messaging manifest stops the agent | User-level manifest wins; only managed policy disables it | R4 #14 |
| 8 | Passkey conditional create may have UP false | Client MUST set UP and UV false unless explicit; never create silently | R4 #27 |
| 9 | RFC 9987 s10 says "must" | SHOULD, in the Introduction | R4 #2 |
| 10 | Agent refuses duplicate session ID | Per connection only; bind after auth bind refused | R4 #4 |
| 11 | "Three OpenSSH extensions" | Two plus Kexat's own recorded-host list; add fail-closed rules 7 to 11 | R4 rec 1 |
| 12 | Bitwarden Argon2id uses the stored salt | SHA-256 of the salt string; MiB to KiB | R5 #1 |
| 13 | `temp_store=MEMORY` is safe | Compile with `SQLITE_TEMP_STORE=3` | R5 #10 |
| 14 | Secure Enclave is P-256 only | True for `SecKey`; CryptoKit adds ML-KEM and ML-DSA (macOS 26.0) | R2 V1; R6 V-1 |
| 15 | Developer ID cannot use access groups | It can with a profile | R2 V21; R6 V-5 |
| 16 | SE ECIES variant `...VariableIV...` | Test `eciesEncryptionCofactorX963SHA256AESGCM` first | R2 V17 |
| 17 | SE key blob not bound to app (anecdote) | Cross-app use reproduced by DTS; the access group is the barrier | R2 V11 |
| 18 | Pin Sparkle 2.9.2 or later | 2.10.1 or later (2.11 when stable) plus feed settings. Moot: Sparkle is ruled out (ADR 0041) | R6 V-12 |
| 19 | Nx incident about two hours | About four hours; two packages until 06:20 EDT 2025-08-27 | R6 V-16 |
| 20 | Project settings cannot widen Claude Code sandbox | They can unless admin-required | R3 V10 |
| 21 | Go ignores `SSL_CERT_FILE` on macOS | Go 1.27 honours it depending on `go.mod` | R3 V13 |
| 22 | Codex blocks Unix sockets by default | Network off confirmed; socket allowlist is in opt-in `network_proxy` | R1 #35 |
| 23 | Enclave-signed audit checkpoints | Dropped for v1 (Enclave only in owner session) | R5 C8 |
| 24 | OQ-16 allow password fallback; OQ-26 terminal check of setup | Reversed: fingerprint-only is stronger; the owner downloads the app themselves | Earlier open-question review |
| 25 | OQ-10 protects against silent sync stop | Removed: local reads cannot show upload | Earlier review of OQ-10 |
| 26 | OQ-12 Apache-2.0 with DCO cannot be closed later | False; superseded by PD-28 (AGPL-3.0 plus CLA) | Earlier review of OQ-12 |

## 4. Prior art and competitive landscape

As of 2026-12-06. Sources in section 7 and each R file's section 7.

| Product | Relevant | Gap |
|---|---|---|
| 1Password SSH agent, CLI | Local prompt, scoped approvals (CLI 10 min idle, 12 h cap), XPC checks | Approves app plus subprocesses; accessibility bypass; no bind or destination rules documented |
| 1Password for Claude and for Agents | Partner allowlist, per-session credentials, owner approves on own device | Names Claude desktop and Browserbase only; local-browser coverage UNVERIFIED |
| Secretive (MIT) | Enclave SSH keys, notifications | Disables session-bind; needs user session; GUI-ancestor attribution |
| OpenSSH ssh-agent | Reference bind and constraints | Any same-user process |
| KeePassXC | Single encrypted file, passkeys, browser proxy over native messaging | Backups off by default, beside the database |
| Bitwarden, Vaultwarden, Agent Access | Export model, password-protected export | Agent Access is early preview and returns the password; MCP returns values; push relay through Bitwarden |
| OneCLI (Apache-2.0) | Write-only vault, Free/Ask/Never-like modes, 3-minute wait | Docker-centred, defaults to always allow, no Touch ID, browser, TOTP, passkey, SSH |
| Infisical Agent Vault (MIT outside `ee`) | Proxy plus CA env vars, broker | Own CA, relies on agent keeping the variable, preview |
| Fly Tokenizer, Secretless Broker (Apache-2.0) | Sealed secrets with `allowed_hosts`; protocol-aware login | Server and infrastructure tools |
| Claude Code `mask`, Docker Sandboxes | Per-session sentinel and TLS termination; host proxy overwrites auth; CVE-2026-136998 (fixed 0.55.0) | Claude-only and experimental; destination binding is the hard part |

**Difference:** local only, no vendor server; fingerprint-signed Enclave approvals; one vault for logins, codes, passkeys, API keys and SSH; fixed Free, Ask, Never; honest labelling where blindness stops. **Risk:** 1Password for Agents and OneCLI overlap the core idea and harness vendors can add proxy features (R3 S9, R6 S-7).

## 5. Unverified claims still relied on

| # | Claim | Matters for | Spike |
|---|---|---|---|
| U-1 | Full Disk Access or Override cannot read, rename or delete other-account 0600 files | PD-26 | SP-01 |
| U-2 | Admin prompt count and Settings approvals for `.pkg` account creation plus daemon | PD-14, PD-26 | SP-02 |
| U-3 | Role accounts survive upgrades, migration, restore, FileVault, fast user switching | PD-19 | SP-28 |
| U-4 | Other-team or ad hoc process cannot use the approval key or blob; no password or Watch path | PD-23, PD-05 | SP-03, SP-04 |
| U-5 | Non-biometric CryptoKit Enclave key works from the role-account daemon | F1 inner layer | SP-15 |
| U-6 | Locked-screen key behaviour; clock across sleep over an hour; 48-hour rule | PD-02, D-07 | SP-22 |
| U-7 | Touch ID sheet naming, look-alike sheets, synthetic clicks, capture exclusion | Popup trust | SP-05 |
| U-8 | Attribution per launch method; peer-token races; responsible process | PD-03 labels | SP-07, SP-27 |
| U-9 | SMAppService update and restart; BTM re-check; Login Items toggle; quarantined plists | F3 | SP-16, SP-20, SP-25 |
| U-10 | Which SSH clients bind; ProxyJump; login grace versus Ask wait | SSH coverage | SP-12 |
| U-11 | Ego Lite extension, native messaging, policy, CDP scope | E-4, PD-22 | SP-10, SP-11, SP-24 |
| U-12 | Codex sandbox and shim lifetime and timeouts per host | Usability, session label | SP-21, SP-08 |
| U-13 | Gateway browser attacks, squatting, `Origin` defaults | Day-two gateway | SP-09 |
| U-14 | Base-URL, TLS env and git/`gh` coverage per client | PD-25 claim | SP-31 |
| U-15 | SQLCipher spill and crash safety; age PQ derivation and interop | F5 | SP-17, SP-18 |
| U-16 | Core writes cloud folders; upload status and delete propagation | PD-18 claim | SP-13, SP-14 |
| U-17 | Hardened runtime blocks same-user memory reads | Key exposure | SP-19 |
| U-18 | Reproducible builds; Time Machine exclusion; Gatekeeper and cask behaviour | Trust claims | SP-23, SP-35, SP-36 |
| U-19 | Bitwarden value formats and passkey `keyValue` | Import | SP-34 |
| U-20 | Swift feasibility including `Authorization` injection | F2 | SP-37 |
| U-21 | Web Push reliability, 1Password relay, AGPL plus CLA soundness, Apple platform drift | Deferred or external | none (lawyer, re-verify per release) |

## 6. Spike catalogue

All spikes are describe-only now and become pre-implementation spikes in the blueprint; IMPLEMENTATION_PLAN section 2 maps each `TR/SP-nn` test to the spike that carries it. Gate: build or claim cannot start without it. Decides: chooses between documented options. Claim: a public statement depends on it. SP-01 to SP-25 keep THREAT_MODEL v1 IDs and scope (threat IDs in brackets); SP-26 to SP-37 are new. Every R-file test appears once.

| ID | Source tests | What is tested | Kind |
|---|---|---|---|
| SP-01 | R1 T-01 | Role-account 0700 folder and 0600 file; list, read, rename, delete from a non-root process in a terminal with Full Disk Access and with 27.3 Override [T-022] | Gate |
| SP-02 | R1 T-02, R6 T-1 | Daemon `UserName` for missing, pkg-created and bootstrap-created accounts; count every prompt and toggle; option C privilege drop | Gate |
| SP-03 | R2 T2, R6 T-4 | From different-team, unsigned and ad hoc processes: query, use, load copied blob; hardened or not; `DYLD_INSERT_LIBRARIES`; deleting keychain items; profile and access group survive updates [T-010, T-081] | Gate |
| SP-04 | R2 T3 | Cancel, fallback button, typed password, Apple Watch, five failures; empty `localizedFallbackTitle`; `biometryCurrentSet` versus `biometryAny` [T-018] | Gate |
| SP-05 | R1 T-08, R2 T5 | Synthetic clicks (Accessibility, Override "ask first"), reading window text, capture exclusion, Touch ID sheet naming, look-alike reasons [T-011, T-014, T-020, T-030, T-060, T-061] | Claim |
| SP-06 | R1 T-06, T-19, R2 T11 | XPC requirement matrix: unsigned, ad hoc, other team, copied CLI, injection, re-signed, `lldb`, same service name in user domain; second local account; old build against version floor [T-001, T-003, T-004, T-005, T-012, T-095] | Gate |
| SP-07 | R1 T-07, R3 T4 | What the core sees per launch method (Terminal, `open`, `launchctl`, `nohup`, wrappers, `npx`) [T-002] | Decides |
| SP-08 | R3 T3, T5 | Shim lifetime in Claude Code, Codex, LM Studio; blocking 55 s, 90 s, 6 min with and without progress; 50 s `awaiting_owner` [T-009] | Decides |
| SP-09 | R3 T2, T10, C3, C4 | Browser attacks on any gateway (POST, rebinding, `Host`, `Origin`), port squatting, host parsing, echo, redirects [T-032 to T-037] | Gate (gateway) |
| SP-10 | R4 T1, T2, R1 T-10 | Ego Lite loads MV3 extension and native messaging; manifest location and order; managed policy; wrapper host [T-046, T-047, T-053] | Gate (E-4) |
| SP-11 | R4 T4 | Which CDP commands reach Ego's agent channel (`Runtime.evaluate`, `DOMSnapshot`, `Network.getRequestPostData`, `Fetch.fulfillRequest`, `Extensions.*`) [T-048, T-053] | Claim |
| SP-12 | R4 T3, T8 | Which SSH clients send bind; fail-closed error; ProxyJump; `ForwardAgent`; Ask versus `LoginGraceTime` [T-041, T-044] | Decides |
| SP-13 | R5 item 1 | Can a non-admin system-account daemon write iCloud Drive, Dropbox, external drive; TCC prompts [T-063] | Decides |
| SP-14 | R5 items 3, 4 | iCloud and Dropbox upload status, eviction, conflicts, remote delete propagation [T-062, T-063] | Claim |
| SP-15 | R2 T1, R5 item 2, R6 T-2 | Enclave keys from a daemon (own account, root; before login; CryptoKit and `SecKey`; wrap and unwrap) [T-022, T-024, T-027, T-086] | Gate |
| SP-16 | R6 T-5, R1 T-03 | Sparkle 2.10.1 or later with registered daemon; update via app and installer; `unregister` then `register`; reboot; replay [T-074, T-075]. Note: Sparkle ruled out (ADR 0041); the installer, re-registration, reboot and replay parts are carried by `F3/S7` (IMPLEMENTATION_PLAN 2.3) | Gate |
| SP-17 | R5 items 5, 6 | SQLCipher crash points, `fullfsync` cost, plaintext scan with `SQLITE_TEMP_STORE=3`, page-HMAC binding [T-024, T-026] | Gate |
| SP-18 | R5 item 8 | age PQ recipient from recovery key, 50 MB round trip, tamper, interop with reference age and X-Wing; external review [T-031, T-059, T-064, T-066] | Gate |
| SP-19 | R1 T-11, R6 T-9 | Hostile attach and injection against hardened app; memory search for dropped secrets [T-013, T-026, T-027] | Claim |
| SP-20 | R1 T-16, T-17, T-18 | Quarantine and launchd; in-bundle plist tamper; same-team bundle write and `AllowProcesses` [T-006, T-078, T-082] | Gate |
| SP-21 | R1 T-09, R3 T6 | CLI, shim, sockets under Claude Code sandbox on and off and Codex default; settings that fix it | Decides (usability) |
| SP-22 | R2 T8, T9, T10, T12 | Key lifecycle, Macs without usable Touch ID, finger changes, restart, 48-hour sleep, one-hour clock over long sleep [T-019, T-083] | Gate |
| SP-23 | R6 T-8 | Same tag built twice on clean runners; compare unsigned binaries [T-072] | Claim |
| SP-24 | R4 T5, T6 | Direct launch of native host; passkey override, conditional mediation, pending `get()` versus 5-minute popup [T-046, T-050, T-051] | Decides |
| SP-25 | THREAT_MODEL, R1 A9, A10 | Non-admin process can log out, restart, switch off login item; read sudo PAM and auto-login [T-023, T-080, T-082, T-090] | Decides |
| SP-26 | R1 T-04, T-13 | Overwrite in-bundle core; does launchd or BTM refuse; `SpawnConstraint`; root-owned core; GUI `launch-type` 3 | Gate |
| SP-27 | R1 T-05 | `LOCAL_PEERTOKEN` and `LOCAL_PEERCRED` after `SCM_RIGHTS`, `fork`, `exec` handoff | Decides |
| SP-28 | R1 T-14, T-15 | Role account lifecycle (UID, hidden, upgrades, Migration Assistant, FileVault, fast user switching); locked screen and other users | Gate |
| SP-29 | R1 T-12 | `SIGUSR1` to Node agent hosts opens an inspector | Decides (low) |
| SP-30 | R2 T4, T6, T7, R6 T-3 | Reuse 0 across contexts; unwrap with `SecKeyCreateDecryptedData` (Apple's named ECIES variant first) and `HPKE.Recipient`; Developer ID profile, updates, re-signing; app signs and other-account core verifies | Gate |
| SP-31 | R3 T1, T7, T8, T9, T11, T12 | Base-URL matrix (SDKs, `curl`, `fetch`, Go, `gh`), streaming, absolute `Link` URLs, Go 1.26 versus 1.27, Apple curl, git and `gh` through prefix URL, masked-value storage | Claim |
| SP-32 | R4 T7 | `webAuthenticationProxy` origin; only if reopened | Decides (conditional) |
| SP-33 | R4 T9 | 20 real signup and change pages: `passwordrules`, quirks, `.well-known/change-password`, success detection | Decides |
| SP-34 | R4 T10, R5 item 7 | Real Bitwarden export (PBKDF2, Argon2id, TOTP, Steam, SSH, passkey): derivation, MAC, `keyValue`, passkey signs | Gate (import) |
| SP-35 | R5 item 9 | Time Machine exclusion of the data directory, loss after atomic save | Decides |
| SP-36 | R6 T-6, T-10 | Notarize, staple, browser download, `spctl`; unstapled offline; `curl` has no quarantine; cask behaviour (no Homebrew cask, decided 2026-12-07) | Claim |
| SP-37 | R6 T-7, ADR 0003 (superseded by ADR 0044) | Swift spikes: ssh-agent protocol, HTTPS with injected `Authorization` (else Network.framework), peer-credential socket, dependency count | Gate |

**Order.** Run SP-01, SP-02, SP-20, SP-26 before installer work and decide install shape jointly with keys. SP-03, SP-04, SP-15, SP-30 decide F1 keys; SP-18 plus external review gate the backup format. SP-10 gates the fill build; SP-09 gates any gateway. Record macOS version, hardware and keyboard for every run.

## 7. Source index

Full lists with the claim each URL supports are in section 7 of each R file. V: re-read by a verifier 2026-12-06.

- **Apple (V):** [Protecting keys with the Secure Enclave](https://developer.apple.com/documentation/security/protecting-keys-with-the-secure-enclave); [TN3137](https://developer.apple.com/documentation/technotes/tn3137-on-mac-keychains); TN3125; SMAppService and `NSUpdateSecurityPolicy` pages; launch constraints; Hardened Runtime; notarization; CryptoKit and LocalAuthentication pages; WWDC22 10096; macOS 27 and 27.3 release notes; [security releases](https://support.apple.com/en-us/100100); support 149699 and 102356; Platform Security guide; XNU source on GitHub; macOS 27.0 SDK headers and local man pages. DTS forum threads 786171, 804612, 799625, 826107, 666452 (V); 786223 and 115833 UNVERIFIED.
- **Standards (V):** [RFC 9987](https://www.rfc-editor.org/rfc/rfc9987.html), OpenSSH `PROTOCOL.agent` and `ssh-agent.c`; RFC 5869, 8949, 9180, 6238, 4226, 8292, 8628; WebAuthn Level 3 source; NIST SP 800-57 Rev 5, 800-63B-4; OWASP password storage; [MCP 2026-07-28](https://modelcontextprotocol.io/specification/2026-07-28/changelog); NVD CVE-2026-24071.
- **Vendors and projects (V):** 1Password pages ([CLI](https://www.1password.dev/cli/app-integration-security/), [SSH agent](https://www.1password.dev/ssh/agent/security/), [Claude](https://support.1password.com/1password-claude-security/)); Claude Code sandboxing, MCP, settings docs; Codex MCP and approvals docs; Docker Sandboxes; Bitwarden export, passkey and `sdk-internal` source; Fly Tokenizer, Infisical Agent Vault, Secretless Broker, OneCLI, Secretive, KeePassXC, Sparkle docs and advisories; Go, Node, `requests`, curl docs and source; Chrome native messaging, service worker, LNA, `webAuthenticationProxy` docs; Chromium launch-context source; DevTools protocol JSON.
- **Incidents (V):** MITRE T1621; Uber 2022; LastPass 2022; Nx GHSA-cxm3-wv7p-598c; GitGuardian s1ngularity; Wiz Shai-Hulud 2.0; Check Point CVE-2026-21852; xz oss-security post; arrayref write-up; Sparkle GHSAs. CISA alerts returned 403 (UNVERIFIED).
- **Licence and practice (V):** GPLv3 and MPL-2.0 text; Apache-2.0; developercertificate.org; Redis licence blog; Canadian Centre for Cyber Security ITSAP.40.002.
