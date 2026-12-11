# Security Architecture

**Status:** integrated design, design phase only, 2026-12-07; amended 2026-12-08 for PD-45 (v1 cut list: no device code, slot L, break-glass or 24-hour re-enrolment wait, and no passkey sign-in in the first release); amended 2026-12-08 for PD-46 (zero budget, ADR 0042: spikes and Touch ID tests on the owner's Mac in a separate test account, free CI, an internal cryptography review in place of the external one, and no paid security assessment); amended 2026-12-08 for PD-47 (no paid Apple Developer account, ADR 0043: app and installer ad hoc signed with the hardened runtime and not notarized, no Developer ID and no Team ID; published SHA-256 checksums and build-from-source steps; key confinement and peer admission without a Team ID gated by spikes F1/SP-14 and F1/SP-15, now F1/SP-16); amended 2026-12-09 for PD-48 to PD-56 (browser extension, website fill, signup fill and passkeys out of the first release, ADR 0046; Kexat is the agent vault only, PD-49; a Rust core and a small Swift app that talk over a local Unix socket with peer checks instead of XPC, ADR 0044, gated by spike F1/SP-16; the Rust cryptography set in the core and helper, ADR 0045; no idle auto-lock, PD-52; backup cuts, PD-53 and the ADR 0015 amendment; test tiers and coverage, PD-54 and the ADR 0036 amendment; DCO sign-off for contributions, PD-55; product name Kexat, PD-56). Nothing here has been built or run.

**What this document is.** The security view of the architecture in [../architecture/SYSTEM_ARCHITECTURE.md](../architecture/SYSTEM_ARCHITECTURE.md) (cited as `SA` with a section number). It states trust boundaries, peer identities, the authorization model, the cryptographic design, memory hygiene, privilege separation, supply chain and update controls, logging, the claims the product may and must not make, and how each control is verified. It follows the same sources and conventions as SA: accepted ADRs and PD decisions are final; escalations E-1 to E-8 were answered on 2026-12-07 through the PRD register (PD-29 to PD-43), and E-6 and E-8 (OQ-36) closed as moot with PD-48; spike IDs are always qualified (`F1/SP-n`, `F2/S-n`, `F3/Sn`, `F4/Sn`, `F5/SP-n`, `TM/SP-nn`, `SA/S-n`), and their criteria are in the single spike list, [IMPLEMENTATION_PLAN section 2](../architecture/IMPLEMENTATION_PLAN.md). Threat IDs (`T-nnn`), assets (`AS-nn`), boundaries (`TB-nn`) and invariants (`INV-nn`) are from [THREAT_MODEL.md](THREAT_MODEL.md) version 2 (cited `TM`). Concerns are cited by their IDs (`SEC-nn` from the security review, written "review SEC-nn" where a PRD `SEC-nn` could be meant; `IND-nn`; `FND-nn`; red-team items such as `F1 RT-5`); open ones are tracked in [RISK_REGISTER](../architecture/RISK_REGISTER.md).

**No custom cryptography.** Every primitive is standard. In the core and the helper it comes from the Rust cryptography set of ADR 0045, SQLCipher and the `age` crate (cross-checked in tests against the pinned reference Go binary); in the app, from Apple's frameworks (Secure Enclave and Touch ID). Where 5.1 marks a library as open, an ADR names it before that code is built; no primitive is written by hand. The compositions listed in 5.7 (the device-code slot is not in the first release, PD-45) are protocol design built from those primitives. Their primitives and published formats are checked against test vectors from independent implementations; each composition is checked against vectors from a second implementation written only from its specification (ADR 0042 amendment of 2026-12-11, Proposed), and until that exists its vectors are self-consistency checks only. Each is given an internal adversarial review before build; a blocking finding blocks build and release (5.7, ADR 0042).

---

## 1. Security goals and invariants

The design must keep threat model invariants INV-01 to INV-08 true. Restated briefly with the mechanism that holds each:

| Invariant | Mechanism |
|---|---|
| INV-01 No value leaves the core except through a permitted path | Check order (4.3), egress built from parts (SA 4.9.1), scrubbing, SSH sign rules, labelled hand-over, owner view with Touch ID (website fill at the exact recorded host only when the extension returns, ADR 0046) |
| INV-02 Only a fresh Secure Enclave signature over a core statement approves | Approval statement (5.4), signatures accepted only on the app channel (3), single use by `request_id` |
| INV-03 No agent-facing request changes policy, clears versions, edits the log or lifts a cut-off | Channel separation (3), operation sets per channel (SA 4.1), no such operations exist on agent faces |
| INV-04 Never, empty and pending answers identical in content, timing and side effects | One "not visible" result (SA 4.4 step 5), fixed-length refusal entries and identical backup side effects (SA 5.5), F4/S7 |
| INV-05 Fail closed | Lock states (SA 7.1), anchors fail closed, `storage_error`, poisoned SSH connections |
| INV-06 Everything logged, never a value | SA 5.5 |
| INV-07 Versions dropped only by the owner with Touch ID | No agent delete; pending passwords are versions (SA 6.7); clearing is an owner action |
| INV-08 Backups restore with the recovery key alone and nothing else restores | SA 5.2, 5.4; no local slot R; no vendor server |

Out of scope, stated: root and anyone with the owner's administrator password (T-023, TB-06); a compromised release pipeline beyond the controls in section 8; an agent that controls the screen and the owner's habits beyond what Touch ID can prove (PD-23).

---

## 2. Trust boundaries

Updated from the threat model's TB table to the integrated design.

| ID | Boundary | Control | Strength and limits |
|---|---|---|---|
| TB-01 | Internet to the Mac | TLS with the system trust store; host from the owner record; exactly one injected header, named from an allowlist (4.8); no Kexat certificate in system trust (PD-25, SEC-21) | Strong for transport. Private-address blocking is a pre-request check, plus a dial-time pin where the HTTP client allows it (SA 4.9). The Rust HTTP and TLS client is open: rustls with a RustCrypto provider, or Apple's TLS through a small FFI layer (ADR 0020 amendment, Proposed; decided at M0; F2/S-6 re-scoped). |
| TB-02 | Owner account to the core account | Kernel uid checks on signals, task ports and files; a peer check on every connection to a core socket: the peer audit token (for example `LOCAL_PEERTOKEN`) and a code-signature check against the pinned code identity, without a Team ID in the first release (PD-47, ADR 0044, F1/SP-16); `euid` from the audit token equal to the enrolled owner; socket node ACL plus `getpeereid` | Strong against non-root owner processes only once TM/SP-01 (Full Disk Access), F3/S3 and F1/SP-16 pass. The check is made per connection, not per message as XPC allowed. ADR 0044 requires that a descriptor passed or inherited from a genuine peer is refused, and that is unproven: until F1/SP-16 passes, assume that a descriptor an admitted peer hands to another process keeps its admission, and that a connection opened by another process and then used by a genuine binary may be admitted (R1 F-14) (F1/SP-16 hand-off and borrowed-connection cases, TR/SP-27). None against root (TB-06). |
| TB-03 | Other owner-account code to the Kexat app | Hardened runtime, library validation, no `get-task-allow`, keychain access group (none without a Team ID in the first release: key confinement is decided by F1/SP-14, PD-47), no scripted input channels, app bundle root-owned outside `/Applications` | Soft: same uid. F1/SP-7 must show attach and injection fail, including for the ad hoc signed app without a Team ID (a case F1/SP-15 carried before ADR 0044 replaced it with F1/SP-16). Screen control is not stopped (PD-23). |
| TB-04 | Kexat app to Secure Enclave and sensor | `biometryCurrentSet` plus `privateKeyUsage`; fresh context, reuse 0, no fallback | Proves a currently enrolled finger touched. Proves nothing about what the owner read. |
| TB-05 | Core to parser helper | Separate role account (uid separation), sandbox, zero rlimits, socket reachable only by the core account, hostile-reply decoding in the core | Uid separation blocks file access to `data/` and signals to the core even if the sandbox fails. Network denial depends on the sandbox (SA/S-2). |
| TB-06 | Root or admin to everything | Nothing | Stated limit (section 11). |
| TB-07 | Mac to off-Mac storage | age to a recipient derived from the recovery key; manifest HMAC; names bound to manifests; ciphertext hashes recorded | Confidentiality and forgery resistance. No availability: any owner process can delete copy 1. |
| TB-08 | What the owner sees to what is real | Popup rendered only from core statement bytes with fixed templates and text rules; 4-character code in the Touch ID reason | Weak by nature against look-alike windows and screen control. |
| TB-09 | Release infrastructure to every Mac | Offline keys, published SHA-256 checksums, attestations, reproducible builds, floors (section 8); no Developer ID or notarization in the first release (PD-47) | Single point of total compromise if keys leak. With no notarization and no Developer ID, macOS shows no project signer, so a substituted download is caught only by an owner who checks the checksum or the attestations (T-119). |
| TB-10 | Other local accounts to the core | `euid` from the peer audit token on every socket connection; socket ACL and `getpeereid` | Strong if implemented (F1/SP-5, F1/SP-16, F3/S4, F3/S9). |
| TB-11 | Web page script to extension and browser (roadmap: no extension in the first release, PD-48, ADR 0046) | Chromium isolation; isolated-world fill; origin re-check before writing | Holds against pages, not against an agent that drives the browser or runs the host itself. |
| TB-12 (new) | Core to age decryption of backup files | Changed by ADR 0045: the `age` crate replaces the age child, and the pinned reference Go binary is only a cross-check in tests. One-stanza header check; HMAC verify before parsing decrypted output; the decrypt path fuzzed with hostile backup files | Age decryption parses a possibly hostile file at restore. Which process runs it (the core, or a separate job that holds no other secret) is open (13.1, ADR 0045). |
| TB-13 (new) | Chrome Web Store to the extension (roadmap: no extension in the first release, PD-48, ADR 0046) | Verified uploads with an offline publisher key; reproducible extension builds with published hashes; extension only in the agent's browser profile | Outside the `.pkg` train and the floors. A hijacked publisher account reaches every profile where the extension is installed. |
| TB-14 (from TM) | Between helper jobs | Separate processes, one job per process; sandbox; hardened runtime | **Weak.** All jobs share the helper uid, so isolation between a compromised job and other sessions' jobs rests on the sandbox and hardened runtime, not on uid rules (T-096, TM/SP-28). |

---

## 3. Identities and authentication per peer

**Channels (ADR 0044).** The Swift app and the Rust core talk over local Unix sockets; there is no XPC and no FFI between them. The core serves the app channel (formerly the `<id>.owner` XPC listener), the agent channel for the `kexat` CLI and MCP shim (formerly `<id>.agent`), the ssh-agent socket and, on day two, the gateway socket, all in the core-owned `run/` directory. The fill channel (formerly `<id>.fill`) is out of the first release with the extension (ADR 0046).

| Peer | How it is identified | What that proves | What it does not prove |
|---|---|---|---|
| Kexat app on the app channel | Peer audit token read from the socket (for example `LOCAL_PEERTOKEN`) and a code-signature check against the code identity pinned without a Team ID (for example a code directory hash in the pinned set of genuine builds recorded at install and at each update from the single package, ADR 0002, ADR 0007 amendment of 2026-12-11 (Proposed), plus the identifier; PD-47, ADR 0044, F1/SP-16; it replaces the Developer ID designated requirement until a paid account exists), build at or above the peer floor, hardened runtime, no `get-task-allow`, protocol range, `euid` from the audit token equals enrolled owner (SA 4.1) | A genuine, current Kexat app from the installed release, running as the owner, if F1/SP-16 passes; another process of the same user, a re-signed copy and a reused PID are refused | That the owner is looking at it, or that it is not being driven by a screen-controlling agent |
| Approval | ECDSA P-256 signature from the pinned approval key over core-stored statement bytes, verified in the core with `p256` (verify only, ADR 0045) | A currently enrolled finger touched the sensor while the genuine app (or a build carrying the access group; without a Team ID, any build the key confinement admits, decided by F1/SP-14, PD-47) asked | What the owner read (TB-08); see access-group limits below |
| `kexat` shim and CLI on the agent channel | Same audit-token and code-signature check with the CLI's pinned code identity (ADR 0044, F1/SP-16) | A genuine `kexat` binary running as the owner | Which agent is behind it (R1 S6). Any owner process can run it. |
| Native host on the fill channel (roadmap: not in the first release, PD-48, ADR 0046) | Same check with the host's pinned code identity; reported parent program | A genuine host binary running as the owner | That the browser or the extension is on the other end (F4 RT-2) |
| ssh-agent client | Node ACL and `getpeereid` uid equals owner; ancestry walk for labels | An owner-uid process | Anything about which program (labels only) |
| SSH server | `session-bind` signature verified by the core against a recorded host key | The server holds the recorded host key for this session | That the recorded key was right if recorded "on first connection" (labelled weak) |
| Upstream API host | TLS certificate for the owner-recorded exact host | Transport to that host | That the host does not echo or misuse the key (T-037, T-038) |
| Parser helper | Socket reachable only by the core account; `getpeereid` returns the helper account uid; launchd starts only the pinned binary | The peer is the helper process launchd started | That its replies are honest: every reply is decoded as hostile and re-checked |
| Core, as seen by clients | Clients connect only to sockets in the core-owned `run/` directory, which owner processes cannot pre-create, rename or replace, and check that `getpeereid` returns the core account uid; whether clients also check the core's code identity over the socket, as the XPC design pinned the core's requirement, is open under ADR 0044; the helper checks `getpeereid` equals the core account | The genuine core | Nothing more needed |
| Agent session | Root (pid, start time) from kernel facts; nearest non-shell, non-wrapper ancestor | A label for honest agents | A boundary (PD-03). Shown "as reported by macOS" (FR-12 wording change, decided as PD-35 (b), formerly OQ-37). |
| Owner at enrolment | Trust on first use while `uninitialized`, on the app channel only; owner uid bound when Touch ID enrolment completes | The person at the Mac during setup | Anything if the Mac was already compromised at install (no app attestation on macOS, T-095) |
| Owner at re-enrolment | Only through a restore from backup with the recovery key on this Mac, which enrols new Touch ID keys and rotates every key (4.9, SA 6.16, PD-45); no device code, no wait | Possession of the recovery key and a finger the Mac accepts at enrolment | That an agent did not phish the recovery key while it was typed on this Mac (F1 RT-3, T-060); that the person is the owner if the recovery key was kept with the Mac (T-088) |

**Access-group limits (F1 RT-1, RT-5), with a paid Apple account only (roadmap; the first release has no Team ID, next paragraph).** The keychain access group admits every build the team ever signed with it, including same-team Apple Development builds on registered team devices. The peer floor stops old builds at the core, but not as local decrypt or signing oracles. Mitigations: access-group versioning on security releases (SA 6.3 step 9), development certificates never on Macs that run a production vault (section 8), and the conditional ratings in section 11.

**First release without a Team ID (PD-47, ADR 0043).** There is no paid Apple Developer account, so no Team ID access group and no same-team development builds. Whether the Touch ID bound Secure Enclave keys stay usable only by the genuine ad hoc signed app, and how an old build's keys are retired, is decided by gate spike F1/SP-14; whether the core admits only the genuine peers over the local socket, by audit token and a code-signature check pinned without a Team ID, is decided by gate spike F1/SP-16 (ADR 0044; it replaces F1/SP-15, whose ID is not reused). Until they pass, the access-group and Developer ID text in this document is not a design to build on, and the claims that rest on it are conditioned on them (section 11). If either fails, dependent work stops and maintainers choose between paying for the account and shipping with that guard weaker, stated in 11.2; a failed F1/SP-16 also needs a new ADR for the app-core channel (ADR 0044); there is no silent fallback.

---

## 4. Authorization model

### 4.1 Guard levels

| Level | Agent lookup | Use | Change | Hand-over |
|---|---|---|---|---|
| Free | Name and level | Without the owner, also with the screen locked (FR-08, FR-09); passkey sign-in is out of the first release (PD-45 (c), PD-48); when it returns it still needs Touch ID (C-1, PD-22) | Vault-generated: no popup; agent-typed: Touch ID popup (PD-08) | Only if the owner switched it on; no popup |
| Ask | Name and level | Needs a live grant for (session, secret, purpose) from a signed approval (PD-02) | Generated: single-use `change_generated` grant; typed: Touch ID popup bound to the value | Only if switched on; popup says the agent receives the value |
| Never | Invisible: identical to an empty place (PD-10) | Never | Refused as `nothing_available` | Never |

No mode, switch or setting turns checks off (FR-06). Cards, notes and identities are Never with no agent path (PD-12). RSA SSH keys are owner-only.

### 4.2 Grants

- **Created** only when the core verifies a signature over a statement it minted, stored and has not consumed (ADR 0011).
- **Scope:** one session, one secret, one purpose (`use`, `handover`, `change_generated`). A use grant never covers a hand-over or a change (PD-08, PD-11).
- **Lifetime:** the earlier of session end and 3,600 seconds on `mach_continuous_time` from verification (PD-02, AC-41); a screen lock does not end a grant (PD-29); ended early by any lock of Kexat (on restart, logout, crash or update; there is no idle auto-lock, PD-52) and by any change to that secret's policy or value: guard level, hand-over switch, place, injected header or prefix, fill hosts or match mode, recorded host keys, an owner value change, a version restore or deletion (review SEC-10); SA 6.20 ends grants on every owner item action except `add_item`. Owner tightening therefore takes effect at once. Every hand-over re-reads the hand-over switch at check step 7 (SA 4.4), whatever grant exists.
- **Delivery binding (fills, roadmap with the extension, ADR 0046):** a grant for an Ask website login is also bound to the fill channel pinned when the grant is created (4.7).
- **Storage:** memory only. A core restart drops all grants; Kexat is locked anyway.
- **Limit stated:** any process in the session's tree can use the grant for its lifetime (T-016, PD-03). The popup's "for this program" is narrower than that scope; its wording is open as PRD OQ-48.

### 4.3 Check order

SA 4.4 is normative: transport, rate and capacity, syntax, lock, visibility, place, level and grant, log before act, execute. The write hold of a staged operation (SA 5.3.1 step 7; ADR 0016 amendment of 2026-12-11, Proposed) answers `vault_busy` at the lock step, before visibility. Steps before visibility never depend on vault contents. The syntax step checks form only: an `http_request` host is compared with the owner-recorded host at the visibility step or later, so a host recorded only for a Never item, a host never recorded and an unconfirmed agent-supplied host all get `nothing_available`, and `bad_host` means a malformed host only (PD-10). Every face uses the same order.

**Immediate Ask refusals (PD-29, PD-40).** Two refusals are decided at the level and grant step (SA 4.4 step 7), after visibility. A Never or unknown secret has already received `nothing_available` at the visibility step and never reaches them, so they apply only to Ask secrets, whose names and levels agents can already learn (PD-10), and by design they do not change the Never-versus-empty answer (PD-10; tested by F4/S7 and F5/SP-2, section 12).

- **`owner_away` (PD-29).** An Ask request made while the screen is locked, from a session with no live grant for that secret, is refused at once: no popup, not counted toward the cut-off. The agent may ask again after the owner unlocks. Stated limit: the refusal tells an agent that the owner is away (T-114).
- **`touch_id_unavailable` with no Touch ID hardware (PD-40).** When the app reports no biometric hardware at all, an Ask request is refused at once: no popup, not counted toward the cut-off (T-115). When Touch ID exists but is temporarily unavailable, PD-05 applies as written: the popup waits, ends without a yes and counts.
- Both use the fixed-width reason-code field of a refusal entry (ADR 0014, 10).

### 4.4 Owner actions (PD-06)

Each owner action is started in the Kexat window and approved by one Touch ID over a statement whose `kind` names exactly that change; one fingerprint approves one change, never a window.

| Kind | Widens agent power, removes undo or log, or changes recovery? |
|---|---|
| `lower_guard_level`, `enable_handover`, `confirm_place` (agent-supplied or imported), `record_host_key`, `set_fill_hosts`, `enable_base_domain_fill`, `enable_nonconsole_free` (`set_fill_hosts` and `enable_base_domain_fill` are unused in the first release, PD-48) | Widens |
| `clear_versions`, `clear_log_archive` | Removes undo or log |
| `change_backup_place`, `reissue_recovery_key`, `reissue_device_code` (not in the first release, PD-45), `rotate_device_keys`, `accept_older_vault`, `restore_backup` | Changes recovery |
| `resume_popups`, `raise_write_limit` | Widens (lifts a cut-off or limit) |
| `view_value`, `copy_value` | Each time, no grace (PD-13) |
| `acknowledge_biometry_change` | Retained only as a diagnostic acknowledgement; under `biometryCurrentSet` a finger change already invalidates the keys |
| `set_place` (any change to an owner-set API host, website host list or SSH host), `set_injection` (injected header name or prefix, rules in 4.8) | Widens: changes where or how agents can send a secret (PD-06 as written; review SEC-02) |
| `delete_item` | Removes undo (PD-06 as written). Leaves a tombstone as `clear_versions` does; log references are kept; the product says "cleared", never "erased" (F5 RT-16) |
| `owner_set_value` | The owner's own replacement of a value in the Kexat window. Keeps undo and widens nothing, but closes the credential-swap path for an agent driving the window (T-055, T-011). Extends PD-06, decided as PD-33 (formerly OQ-34; review SEC-02 item 4) |
| `restore_version` | Makes an earlier version current by appending a copy of it; follows the `owner_set_value` rule (PD-33; SA 6.20, ADR 0037) |
| `uninstall_remove_all` | Removes the vault on this Mac (crypto-erase before the uninstall tool runs; SA 6.19, ADR 0034). Backups are untouched |
| `verify_backup` | Optional owner-started restore drill; the recovery key is typed after the quiet phase (4.10 item 5; ADR 0039 amendment of 2026-12-11, Proposed), nothing changes (SA 5.4, REL-04) |

For `set_place`, `set_injection` and `owner_set_value` the statement binds the change itself: the old and new place or header as trusted fields (which position of statement format 1 carries the new place or header in readable form is open, PRD OQ-64), and for a value `operation_digest` = HMAC(K_opd, value) as for `agent_typed_change` (SA 6.6). The app shows the same digest code it signs, so a window-driving agent cannot swap the change between display and touch. Creating an item by hand needs no Touch ID, because new items start at Ask. The full owner item flow, including `add_item` and `edit_item` (no Touch ID, nothing widened) and `restore_version` (Touch ID, carries over the agent-exposed flag), is designed under IND-02 in SA 6.20 (Owner secret management); this table and that one use the same kind names.

Read-only views need no Touch ID. Raising security (setting Never, switching hand-over off) needs none either (PD-06 covers only widening). There is no owner action yet that locks Kexat or ends all grants and sessions at once; ADR 0048 (Proposed, pending PRD OQ-49) adds `lock_now` and `end_grants_and_sessions`, which only tighten and so would need no Touch ID under the same rule, on the owner socket only. Agent kinds are `use`, `handover`, `change_generated`, `agent_typed_change`, `passkey_signin` (`passkey_signin` is unused in the first release: no passkey sign-in until passkey support returns, PD-45 (c), PD-48).

### 4.5 What agents can never do

No agent face accepts a signature, an owner action, a guard-level, place, label or hand-over change, a delete, a log edit, a cut-off resume or any setting change (FR-29, AG-10, INV-03). These operations do not exist on the agent channel, the fill channel (roadmap), the SSH socket or the gateway. An Accessibility agent can still drive the genuine app's window, leaving the Touch ID sheet as the only barrier (F1 RT-11; stated in section 11). Because every edit that changes a place, an injected header, a value or deletes an item is an owner action (4.4), a window-driving agent needs the owner's touch for each one; it cannot complete any of them alone.

### 4.6 Rate and growth limits

| Limit | Value (starting) | Source |
|---|---|---|
| Refusals per connection | 10 per second, then `rate_limited` | TM 11.2 |
| Distinct refusal rows | 50 per second vault-wide, then counted per (reported program, reason class) with no target in the key | SA 5.5, REL-12 |
| Uses (`http_request`, SSH sign, hand-over; fill and passkey when they return, PD-48), charged by kind, never by outcome | Token buckets: session refill 2 per second, burst 100; vault refill 5 per second, burst 200; then `rate_limited` | SA 4.4, REL-05 |
| Egress | 8 in flight per session, 32 vault-wide, then `vault_busy`; request body 1 MiB; 55-second total and 20-second idle deadline | SA 4.9.1, REL-09 |
| Fills | Not in the first release (PD-48); roadmap values 30 per session per hour, 120 vault-wide per hour | F4 RT-3 |
| Open popup requests | 3 per session, 64 vault-wide | F4 RT-7, SA 7.3 |
| Helper processes | 8 per session, 32 vault-wide | F2 RT-7 |
| Agent writes | L-1 64 KiB per value; L-2 200 per 24 hours; L-3 5,000 records or 32 MiB retained | TM 11.1 |
| Agent-caused backups | One snapshot after changes plus the last 30 daily copies; no separate hourly log-delta files (PD-53). The bound on agent-caused backup writes (DP-10: encrypted change deltas within 60 seconds and a full snapshot at most daily, which replaced the F5 RT-14 cap) is stated once in the ADR 0015 amendment of 2026-12-11 and stands until a later amendment sets another; final timing after F5/SP-3 | PD-53, ADR 0015 amendment, DP-10, SA 5.4 |
| SSH signs | 8 per connection | SA 4.7, ADR 0022 |
| Break-glass attempts | Not in the first release: there is no break-glass (PD-45 (a)) | ADR 0010 |
| Break-glass uses | Not in the first release: there is no break-glass (PD-45 (a)) | Review SEC-09, ADR 0010 |
| Re-enrolment when the biometry domain state changed | No wait in the first release: new keys come only from a restore from backup with the recovery key (4.9, PD-45 (b)) | IND-04, PD-45 |
| Bitwarden passphrase attempts | 1, 2, 4 seconds, capped at one minute | SA 9.2 |

Raising a limit is an owner action. After the Touch ID keys are invalidated or missing, no setting opens a path to new keys other than a restore from backup (4.9). Reaching one produces a Kexat window notice, not an alert (FR-19; decided as PD-38, formerly OQ-40). The agent write limit numbers stay provisional until F5/SP-3 (PD-38).

### 4.7 Fill channel binding for Ask logins (review SEC-01)

**Not in the first release (PD-48, ADR 0046).** There is no extension, native host or website fill in the first release. The binding below is the roadmap design (ADR 0040) and applies only when fill returns through a new ADR.

The fill channel is agent-reachable (TB-11, SA 4.8.1): any owner process can start the genuine `vault-nmhost` by hand and kill the browser-spawned host. Free logins stay exposed by design (T-046, T-053). For an Ask website login and its live code the core adds:

1. **Pinned at grant time (SA 4.8, SA-D18).** When the grant is created, the core records the set of qualifying channels connected at that moment: channels whose host's reported parent is a signed, supported browser binary (code identity checked against a fixed list of browser Team IDs and identifiers; the same parent check SA 4.8.3 defines for passkey sign-in; passkey sign-in is out of the first release, PD-45, but this check is in force for Ask fill). The pin identifies the parent browser process (pid plus start time), not the native-messaging port, so an MV3 service-worker restart that reconnects the same browser process keeps the pin.
2. **Delivery only to the pinned set.** `locate` and `fill` for that grant go only to channels in the pinned set. A channel whose parent is another process, an unsupported program or an unsigned binary never receives an Ask value, even when it is the only one connected. A channel that connects after the grant is not in the set.
3. **Refusal.** Otherwise the reply is `browser_not_connected` (SA 4.12), and the log records the refused channel's reported parent. If no qualifying channel was connected when the grant was created, the grant cannot be used for fill; the agent connects the browser and asks again.
4. **Visible delivery.** The popup for a login names the browser the value will go to, as reported, and the Kexat window log entry for each Ask fill names the delivering channel's reported parent.

Residual, stated: the parent check is reported and racy (SA 3.6); a process already connected as a qualifying channel when the owner approved, or one that launches a real browser binary as the host's parent (T-109), is pinned with it. The fix moves the attack from "any process, any time" to "a process in place before the approval that impersonates a browser parent", so the broad public wording of PD-34 (c) is needed either way when fill returns. Refusing whenever the set of connected channels changed at all since the grant was considered; pinning to the browser process gives the same protection against a later rogue channel without breaking fills on a reconnect, so it is not adopted.

### 4.8 Injected header and prefix (review SEC-07)

The header and prefix an agent suggests in `create_secret` are constrained, because the drop list in SA 4.9.1 removes agent copies of a name and then injects the recorded one.

- **Header name, allowlist (case-insensitive):** `Authorization`; any name matching `^X-[A-Za-z0-9-]{1,48}$` except `X-Forwarded-*`, `X-Real-IP` and `X-Original-*`; or a name on a reviewed list of vendor API-key headers shipped with each release. The pattern alone would refuse real APIs that use other names (for example GitLab `PRIVATE-TOKEN` and Azure `api-key`, from memory, UNVERIFIED), which would push those keys to hand-over; the shipped list keeps allowlist semantics without that cost. Every entry on the list has a named reviewer.
- **Always refused**, list or not: framing and hop-by-hop headers, `Host`, `Cookie`, `Referer`, `User-Agent`, `Origin`, `Forwarded`, `Via`.
- **Prefix:** printable ASCII (0x20 to 0x7E), no control characters, at most 32 bytes.
- **Where checked:** when the place is recorded and again at every injection.
- **Shown to the owner:** header and prefix appear in the `confirm_place` statement as agent-written fields; owner changes use `set_injection` (4.4).
- **Tests:** the cases go into the `F4/S2` corpus.

### 4.9 Touch ID outage, re-enrolment and logout lock (review SEC-08; PD-45)

Amended 2026-12-08 (PD-45, ADR 0010 option 3). The first release has no device code, no slot L, no break-glass and no 24-hour re-enrolment wait; the `unlocked_breakglass` state does not exist. The earlier text of this section (real-outage gate, 3-use limit, device-code re-issue, re-enrolment wait; review SEC-09, IND-04, PD-31) is superseded for the first release. The device code and break-glass are roadmap items and return only through a new ADR; the wait is dropped with them.

**Touch ID outage (PD-45 (a), (d)).**

- When Touch ID cannot unlock (a LocalAuthentication error meaning biometry cannot be used, or Secure Enclave keys missing or invalidated), Kexat stays `locked`, Free included, until a Touch ID unlock succeeds (for example after pairing a Magic Keyboard with Touch ID), or, when the keys are missing or invalidated, the owner restores from backup with the recovery key (SA 6.16). A restore enrols new Touch ID keys, so it needs working Touch ID hardware: with a dead sensor and no Touch ID keyboard, Kexat stays locked. No paper-secret path is offered in the Kexat window or in any agent reply.
- An unplugged or unpaired Touch ID keyboard is Touch ID temporarily unavailable (PD-05, PD-40); there is no separate state.
- Consequence, stated to the owner: while Touch ID cannot unlock, agents get nothing, Free included.
- Residual: an agent that deletes keychain items (T-081) or induces an outage (T-100) stops Free until Touch ID returns or the owner restores. It gains no secret from the outage, but a forced restore is a recovery-key typing event on this Mac (T-060, F1 RT-3). `F1/SP-13` checks that an agent cannot induce an outage without the administrator password; `F1/SP-8` covers keychain deletion.

**Re-enrolment only by restore (PD-45 (b)).**

- After a fingerprint change (`biometryCurrentSet` invalidation) or when the Touch ID keys are missing, new keys come only from a restore from backup with the recovery key on this Mac (SA 6.14, 6.16). The restore rotates every key and prints a new recovery key (5.3). There is no wait and no local recovery-key slot (SA-D4 stands).
- Against T-099: a thief with the Mac and the login password who adds a finger invalidates the keys, so Ask, view and copy stay closed (T-087), and without the recovery key they cannot re-enrol.
- Stated costs, accepted with PD-45: any fingerprint change means a restore; the recovery key is typed on this Mac in that rare event (F1 RT-3 residual).

**Logout lock pinned to the session's `loginwindow` (SEC-08).** At unlock the core pins the owner's session `loginwindow` by pid and start time: the owner-uid process at the system `loginwindow` path whose parent is launchd and whose start time precedes the app's launch. Kexat locks when that pinned process exits. Another process at the same path, for example a copy started with `POSIX_SPAWN_START_SUSPENDED`, never keeps it unlocked. `SA/S-1` adds the suspended-spawn case and the pinned rule. If `SA/S-1` fails, the pre-approved fallback is the minimal root session watcher (FND-01).

### 4.10 Setup controls (review SEC-03, T-090, T-021)

**Quiet setup (SEC-03).** SA 6.2 hand step 4 (recovery: RK shown and typed back; no device code in the first release, PD-45) and hand step 5 (Bitwarden passphrase shown and typed, and the Bitwarden master password if Bitwarden's export dialog asks for it, UNVERIFIED for the current release) run as a quiet phase:

1. **Order.** Both hand steps finish before the agent's part of setup (SA 6.2), and the quiet phase starts before Touch ID enrolment (SA 6.2, "Quiet phase starts"). Setup tells the owner to finish them before giving any agent host Screen Recording, Accessibility or Input Monitoring.
2. **Agent hosts quit.** Before RK or the passphrase is shown, the app lists running owner processes that match a shipped list of known agent hosts, terminals and automation apps and asks the owner to quit them. It does not show the secret while any still runs, unless the owner explicitly overrides. The override is logged with the names of the processes still running.
3. **Stated limit on the screen.** Detection is best effort: an unknown or renamed program is not found.
4. **Export file.** After a successful import the app moves the export file to the Trash itself (the owner chose the file and it is already open) and reminds the owner to empty the Trash. It shows the imported item counts by type so the owner can compare them with Bitwarden's own count; a swapped file stands out.
5. **Every later recovery-key flow (ADR 0039 amendment of 2026-12-11, Proposed).** Items 2 and 3 also apply before the recovery key is shown or typed in re-issue (SA 6.15), restore on a new Mac (SA 6.14), restore on this Mac after a fingerprint change or missing keys (SA 6.16) and `verify_backup` (SA 5.4). Re-issue and `verify_backup` log the override at once; a restore logs it when it commits, as setup does. In every such flow, setup included, the app keeps scanning for the whole phase; a new match hides the key, clears the entry field and waits until the program is quit or the owner overrides again, and that override is logged too. The PD-45 residual (the key typed on this Mac in the rare restore) stays accepted, reduced but not removed.

**Owner-setup checks (T-090).** At setup and on the status page (SA 10) the app checks and warns; it never blocks:

- **Automatic login:** on means the conditional hand step (SA 6.2, environment checks).
- **Touch ID for sudo:** `pam_tid.so` in `/etc/pam.d/sudo_local` or `/etc/pam.d/sudo`. That a non-admin process can read these files on stock macOS is UNVERIFIED (TM/SP-25 case).
- **Broad privacy grants:** known agent hosts, terminals or IDEs holding Full Disk Access, Accessibility, Input Monitoring or Screen Recording. Whether an app without Full Disk Access can read other apps' grants is UNVERIFIED and likely not (the system TCC database is protected); TM/SP-25 decides. If it cannot, the screen gives fixed guidance with a button that opens the matching System Settings pane instead of a check.
- Each result is logged.

**Approval volume after import (T-021).**

- Guided sorting is the first step of the first session after import: the Kexat window walks the owner through moving imported items into Free, Ask and Never, grouped by type and place. The owner can defer it; the status page shows it as unfinished until done.
- The status page shows, per reported program per day, the number of approved, denied and unanswered popups, so a slow drip of requests from one program becomes visible.

---

## 5. Cryptographic design

### 5.1 Algorithms and libraries

| Use | Algorithm | Library | Notes |
|---|---|---|---|
| All random secrets, ids, nonces, tokens, generated passwords | System CSPRNG | `getrandom` in the core and helper; `SecRandomCopyBytes` in the app | Passwords by rejection sampling over the allowed alphabet; the `getrandom` review is an open check of ADR 0045 |
| Key derivation | HKDF-SHA256 | `hkdf` with `sha2` (ADR 0045) | One published label registry (SA 5.2) with test vectors |
| Slot D inner layer | ChaCha20-Poly1305, AAD vault id ‖ epoch | `chacha20poly1305` (ADR 0045) | Inner key rotated at every unlock (ADR 0008, option C2) |
| Slot D outer layer | ECIES `eciesEncryptionCofactorX963SHA256AESGCM` to the Secure Enclave unlock key | Decryption: Security framework in the app, inside the Secure Enclave. Sealing: open. ADR 0008 has the core seal to the public key alone, which needs P-256 key agreement and AES-GCM; the ADR 0045 set carries `p256` for verification only and no AES-GCM, so the sealing library, or a move of sealing to the app, is decided by an ADR before slot D is built | Fallback if F1/SP-3 fails: HPKE `P256_SHA256_AES_GCM_256`, base mode, info `vault/slot-D/v1` ‖ vault id; that suite is outside the `hpke` features of ADR 0045 (X25519, ChaCha20-Poly1305), so the fallback needs the same ADR |
| Slot L | HPKE base mode, `DHKEM(X25519, HKDF-SHA256)`, `HKDF-SHA256`, `ChaCha20-Poly1305`, info `vault/slot-L/v1` ‖ vault id, AAD slot epoch; recipient key derived from the device code by HKDF | None (not built) | Not in the first release (PD-45): no device code, so no slot L and no review item; returns only with a new ADR (SA 5.2) |
| Approval signature | ECDSA P-256 with SHA-256, DER | Sign: Secure Enclave through the Security framework in the app. Verify: `p256` in the core, verify only, on public data (ADR 0045; its audit status is UNVERIFIED) | Consumed by `request_id`, never by signature hash (malleability, R2 C5) |
| Approval statement encoding | Deterministic CBOR (RFC 8949 4.2.1), fixed array, domain prefix `VAULT-APPROVAL\x00` | Our encoder (encode only; the core never decodes statements); a CBOR library for any other use needs its own ADR at M0 (ADR 0044) | Format in ADR 0011 |
| Database pages | SQLCipher 4.21.x defaults (AES-256 page encryption with HMAC-SHA512 page authentication), raw 256-bit key | SQLCipher through `rusqlite` with `bundled-sqlcipher` (ADR 0045), the only C compiled at build time; which crypto provider the bundled build links on macOS (Common Crypto intended) is UNVERIFIED (F5/SP-1) | Runtime guard on every open (F5 RT-11) |
| Values | ChaCha20-Poly1305 per version, random 12-byte nonce, AAD `item-payload/v1` ‖ vault id ‖ item id ‖ version id | `chacha20poly1305` | Format byte `0x01` |
| K_val wrap in manifests | ChaCha20-Poly1305 under K_bk | `chacha20poly1305` | F5 RT-8 |
| Log chain | SHA-256 over `log-entry/v1` ‖ previous hash ‖ fields | `sha2` | |
| Manifest, names, operation digest | HMAC-SHA256 under K_auth, K_name, K_opd | HMAC over `sha2`; whether the `hmac` crate is already a dependency of `hkdf` is UNVERIFIED (ADR 0045); it is not named in the ADR 0045 set, and is named there before this code is built | Domain labels `backup-manifest/v1`, `backup-name/v1` |
| Trust anchors and policy rows | HMAC-SHA256 under K_anchor | As the row above | Label `anchor-mac/v1` (5.8) |
| Constant-time comparison | Comparison of MACs, tags and tokens (5.5) | `subtle` (ADR 0045) | |
| Backup encryption | age v1, `mlkem768x25519` recipient (HPKE with ML-KEM-768 plus X25519 per draft-ietf-hpke-pq-03, as frozen in the age spec), STREAM payload | The `age` crate (ADR 0045), cross-checked in tests against the pinned reference age binary (Go); that the crate supports the `mlkem768x25519` recipient is UNVERIFIED (F5/SP-6) | One recipient per file; no mixing with classical recipients |
| SSH signing | Ed25519; ECDSA P-256, P-384, P-521 | Ed25519: `ed25519-dalek` (ADR 0045). ECDSA signing: open; `p256` is verify only in ADR 0045 and no P-384 or P-521 library is named, so agent use of ECDSA SSH keys waits for that ADR | RSA owner-only (PD-39) |
| Passkey assertions | ES256 (ECDSA P-256) | None in the first release | Software keys sealed as values. Not used in the first release: imported passkey items stay owner-only and unused until passkey support returns (PD-45 (c), PD-48); the library is chosen then |
| TOTP | HMAC-SHA1, SHA-256 or SHA-512 per RFC 6238 parameters | None in the first release | Codes reach agents only through website fill, which is out of the first release (PD-48, ADR 0046); the library (SHA-1 is not in the ADR 0045 set) is chosen when fill returns |
| Bitwarden import | PBKDF2-HMAC-SHA256 or Argon2id v0x13; HKDF-Expand; HMAC-SHA256 then AES-256-CBC | Open: PBKDF2, Argon2id and AES-256-CBC are not in the ADR 0045 set, and the Argon2 reference (C) of the earlier allowlist is not in the ADR 0044 allowlist; an ADR names them before import is built | Runs in the helper only |
| Update manifest | Ed25519 | `ed25519-dalek` with `verify_strict` (ADR 0045), in the core, over the raw manifest bytes before any parsing (ADR 0041) | |
| Transport | TLS with system trust | Open: rustls with a RustCrypto provider, or Apple's TLS through a small FFI layer (ADR 0020 amendment, Proposed; decided at M0; F2/S-6 re-scoped) | No Kexat certificate in system trust |

### 5.2 Key lifecycle

| Key | Created | Stored | Used | Rotated | Destroyed |
|---|---|---|---|---|---|
| RK | Setup, recovery, re-issue | Paper only | Backup decryption and K_val unwrap at restore and setup verification | Re-issue, recovery | Wiped from core memory after use; old RK stays able to open surviving old backups (stated) |
| DC | Not in the first release (PD-45): no device code exists | | | | |
| MK | Setup, recovery, re-issue | Memory after unlock; wrapped in slot D (no slot L in the first release, PD-45) | Derives K_db, K_val, K_opd, K_anchor | Recovery, re-issue (full rotation) | Wiped on lock, logout, exit |
| K_e | Every unlock | `slot_d.bin` | Opens the inner layer once | Every unlock | Overwritten by atomic replace (copies may survive in APFS snapshots, root only) |
| Unlock key, approval key | Enrolment, re-enrolment (only by restore from backup, PD-45), access-group bump | Secure Enclave, data protection keychain, access group `k<N>` (no Team ID access group in the first release; confinement decided by F1/SP-14, PD-47) | One Touch ID per operation | Access-group version bump on security releases (without a Team ID, the replacement is decided by F1/SP-14); re-enrolment; new Mac | App deletes old keys after the core confirms the new ones |
| K_db, K_val, K_opd | Derived at unlock | Memory | Database, values, digests | With MK | Wiped on lock |
| K_anchor | Derived at unlock: HKDF(MK, vault id, `anchor-mac/v1`) | Memory | Anchor MAC over trust anchors and policy rows (5.8) | With MK | Wiped on lock |
| K_auth, recipient, wrapped K_val | Setup, recovery, re-issue | Database | Backups | With RK | Replaced |
| K_name | Setup, every rotation | Database; retired list kept | Name tags | Every rotation | Never deleted (decrypts nothing) |
| Gateway token | Per session (day two) | Memory | Gateway authentication | Per session | Session end or core restart |

### 5.3 What each event rotates

| Event | RK | MK and subkeys | K_e | SE keys | K_name | Epoch |
|---|---|---|---|---|---|---|
| Unlock | | | yes | (if SA/S-6 passes: unlock key) | | |
| Re-enrolment (a restore from backup on this Mac, PD-45) | yes | yes | yes | yes | yes | +1 |
| Access-group bump | | | yes | yes | | |
| Recovery key re-issue | yes | yes | yes | | yes | +1 |
| Restore on a new Mac | yes | yes | yes | yes | yes | +1 |

The DC column and the break-glass and device-code re-issue rows are removed for the first release (PD-45); there is no device code to rotate.

### 5.4 Approval statement and popup text

The statement format is ADR 0011 (fixed CBOR array, 17 positions, `format` 1; field table in its amendment of 2026-12-11), minted by the core at display time, stored under `request_id`, sent only to the app, signed only on an explicit yes, verified against the stored bytes, consumed once. The nonce never reaches agents and is never logged. Popup rules (F1 RT-7, F1 RT-11):

- Render only from the decoded statement with a fixed template per `format` and `kind`; reject unknown prefix, format or kind.
- Trusted fields first; agent-written text (reason, agent-created names, reported requester, reported passkey origin) in a visually separate "written by the agent" or "reported" area.
- Remove or escape Unicode control and bidi characters; one line per field; length caps.
- Hosts in ASCII or punycode, with any IDN form beside them and marked.
- The 4-character Crockford code of SHA-256(statement) shown in the popup and in the Touch ID reason.
- The Touch ID sheet is the only "yes"; no separate approve button.
- **Non-activation delay (T-020).** When a popup appears, new or next in the queue, the app waits about 1.5 seconds before it starts the Touch ID evaluation, so a touch already in motion cannot land on a popup that has just replaced another. The value is a starting point for the `F1/SP-12` timing test with two agents.
- **Queue count (T-020).** The popup shows "N more waiting", the vault-wide number of queued requests, without names.

### 5.5 Randomness, encoding and comparison rules

- Constant-time comparison for MACs, tags and tokens.
- Crockford base32 decoding for RK per ADR 0016 (O to 0; I and L to 1; reject U and any other character; exactly 26 symbols; top 6 bits zero).
- Every derivation from MK includes the vault id (NFR-06). Derivations from the recovery key (backup identity seed, K_auth, K_bk) use the constant salt `recovery-salt/v1` and omit it on purpose, because a new Mac must derive them from the recovery key alone (SA 5.1, 5.2; IND-13).

### 5.6 What is not done

No custom primitives; no password-based KDF for the database (raw key); no compression before encryption; no Secure Enclave-signed log checkpoints in v1 (R5 C8); no system-trust CA; no keys in files in the owner's account (Secure Enclave keys are keychain items, never blobs, ADR 0009).

### 5.7 Review gate

A recorded internal adversarial review covers before build: the nested slot D wrap and epoch rotation, the approval statement and its consumption rules, the key hierarchy and label registry, the value record format, the manifest, name tags and supersession markers, the K_val wrap, the anchor MAC (5.8), and the age usage (F1 RT-8, F5/SP-11). Each composition has a written specification of its byte layout. Primitives and published formats are checked against independent oracles: HKDF, age, Crockford base32 and deterministic CBOR against independent implementations (TESTING_STRATEGY DF-03 to DF-07), the other primitives against published known-answer vectors (TESTING_STRATEGY 6.10, UNVERIFIED until pinned at M0); Kexat's own compositions (the slot D wrap, the K_val wrap, the anchor MAC input, the value record AAD, the approval statement, the manifest MAC, name tags and supersession markers) are checked against vectors from a second implementation written only from that specification, used only in tests (TESTING_STRATEGY DF-08). Until a composition has that second implementation, its vectors show self-consistency only and no text may say more. Blocking findings include at least any key or plaintext recovery, any forgery, any guard bypass, and any nonce or key reuse; the reviewer is not the author of what is reviewed (for AI-written work, a separate model session with no shared context, plus maintainer sign-off) (ADR 0042 amendment of 2026-12-11, Proposed). This replaces the independent cryptographer of ADR 0033 (ADR 0042, PD-46); F5/SP-11 is now this internal review pass. The review with no blocking finding is an M1 entry gate, and a blocking finding blocks build and release. The no-custom-cryptography rule of ADR 0033 stands. The libraries of the Rust cryptography set (ADR 0045) are not compositions of ours; their open checks (curve25519-dalek build dependencies, dalek audits, `getrandom`) are tracked in ADR 0045, and every audit claim about them is UNVERIFIED until a primary source is fetched. An independent review is a roadmap item after the first release works (ADR 0042).

**Slot L is not in the first release (PD-45).** There is no device code, so slot L is not built and is not part of this review (ADR 0010 option 3, ADR 0033). It returns only through a new ADR if break-glass is added later; the earlier design, kept for that case, follows. **Slot L was a gate with a decided fallback (FND-05).** Slot L derives an X25519 key from the paper code with HKDF and seals MK with HPKE, so rotation can rewrite the slot without the owner typing the code. No primitive is custom, but the composition is new. It passes only with the `SA/S-4` test vectors and the review above. If the review rejects it, slot L becomes a ChaCha20-Poly1305 wrap of MK under a key derived from the code by HKDF, which the core can produce only while it holds the typed code. Every MK rotation (recovery, re-issue, restore) then issues a new device code that the owner prints and types back, instead of re-wrapping slot L silently (the 5.3 row "slot L re-wrapped, code unchanged" becomes "re-issue"). That costs one more paper ceremony per rotation and changes nothing else.

### 5.8 Anchor MAC (review SEC-05)

SQLCipher page HMACs give no freshness: `K_db` changes only with MK, so old pages written back still verify. An attacker with write access to `data/` (root, or Full Disk Access if TM/SP-01 fails) could replay only the pages holding one item's policy row, for example to make a Never secret Free again, without touching the log. The key custody decision (ADR 0008) called for core trust anchors MAC'd under a VMK-derived key; this is that MAC.

- **Key:** K_anchor = HKDF(MK, vault id, `anchor-mac/v1`), in the label registry (SA 5.2).
- **What it covers:** one anchor row holds HMAC-SHA256 under K_anchor over the trust anchors as ADR 0016 lists them (approval public key and its id, unlock public key, access-group version, owner uid, peer floor, core floor, slot epoch, domain-state hash; SA 5.1 also lists `pending_epoch` and the verified heads of closed log segments), a canonical digest of every policy row (guard levels, hand-over switches, places, injected headers and prefixes, recorded host keys, fill hosts and match modes, the Remote Login setting), and the sequence number and entry hash of the latest policy-change log entry.
- **When written:** in the same transaction as every policy change, which already writes a log entry. (The break-glass use count and the re-enrolment wait start, which this row also covered, do not exist in the first release, PD-45.)
- **When checked:** at every unlock (SA 6.3 step 5), before any request is served (Free included), any approval is accepted or any slot rewritten, failing closed (relock) unless the HMAC matches, the named entry is in the verified log chain, and no later policy-change entry exists in the chain.
- **Why the policy entry, not the log head:** binding to the latest policy-change entry keeps the MAC valid between policy changes. It also catches a replay of the anchor page together with the policy pages, because the chain then holds later policy-change entries.
- **Stated residual:** a rollback of the database and the log together is the T-025 residual, detected only when a newer authenticated backup is visible.
- **Tests:** the page-replay case is added to TM/SP-26.

---

## 6. Secret hygiene in memory

- **Secret buffer type** in one small, separately reviewed crate: a type with no `Clone`, `Copy`, `Debug` or `Display`, held in `mlock`ed pages and zeroed on drop with `zeroize` (ADR 0045), with no conversion to `String` or `Vec<u8>` on the hot path. Every `unsafe` and FFI site (sandbox entry, `mlock`, the audit-token read, the code-signature check) is confined to that one reviewed crate; a second site needs an ADR (ADR 0044).
- **Core:** `RLIMIT_CORE` zero; hardened runtime; no `println!`, `eprintln!` or `dbg!`; logging never formats secret-bearing values (F2 RT-11). VMK and subkeys wiped on lock, logout and exit. Values are unsealed only at the moment of use and wiped after.
- **Known residual copies:** buffers of the HTTP and TLS client on the egress path (client open, ADR 0020 amendment); the scrubber's encoded forms of the injected value (the forms of SA 4.9.4, including each base64 alignment and hex); SQLCipher's page cache holds sealed payloads only. Copies outside the secret buffer type that are not yet assessed (UNVERIFIED until F2/S-2 runs): SQLCipher's own copies of K_db and of the keys it derives, and the key as SQL text if the database is keyed through `PRAGMA key`; the in-memory plain SQLite export built at each backup (SA 5.4: `ATTACH ':memory:'`, `sqlcipher_export`, `sqlite3_serialize`), whose policy and metadata are in clear while values stay sealed as in the page cache; during restore, the `age` crate's identity, file key and decrypted stream; key schedules inside cryptography crate structs whose zeroize features are off. F2/S-2, extended to the scrubber (F2 RT-11), records every place a canary survives, and also searches for K_db, the recovery key and the backup identity seed after lock (IMPLEMENTATION_PLAN section 2); only documented sinks of that client are acceptable.
- **Helper:** sees import plaintext (whole Bitwarden export) and, on the fallback engine, echoed response bytes. It exits after each job; its memory is unreachable from the owner account.
- **App:** handles the recovery key only for display and type-back (no device code in the first release, PD-45), the Bitwarden passphrase only while typing, values only for view and copy after Touch ID. Secure text fields; nothing written to disk; copy uses the concealed pasteboard type, local only, cleared after 90 seconds (PD-13). Revealed values and RK are shown in views marked not accessible to assistive technology, so Accessibility APIs cannot read them as static text, and in windows excluded from window sharing where macOS honours it (review SEC-02 item 2). Whether ScreenCaptureKit honours `NSWindow.sharingType` on macOS 15 and later is UNVERIFIED (`F1/SP-12`); no capture claim is made either way.
- **CLI:** holds a handed-over value only between receipt and `exec` of the child; wiped before waiting.
- **Statement nonces and approval state** live in core memory only.

---

## 7. Sandboxing and privilege separation

| Process | Account | Can read vault files | Holds keys | Parses agent bytes | Network | Isolation |
|---|---|---|---|---|---|---|
| `kexatd` (Rust) | Core role account `_kexat` | Yes (`data/`) | VMK and subkeys after unlock | Our code: only the socket message framing and envelope fields, helper replies and byte-substring scrubbing, with the non-trapping reader (F2 RT-2, ADR 0005). Third-party code: the HTTP and TLS client parses upstream response framing inside the core (review SEC-11; client open, ADR 0020 amendment), and the `age` crate parses backup files at restore if restore decryption runs in the core (open, 13.1) | Upstream HTTPS; one fixed-URL fetch of the signed update manifest (ADR 0041) | Uid separation from the owner; hardened runtime; `SpawnConstraint` |
| `kexat-parse` (Rust) | Helper role account `_kexat-parse` | No | None | Yes, all of it | Denied by sandbox; gate `SA/S-2` and `F2/S-3`; if the sandbox cannot deny it, a packet-filter rule blocks all network for the helper uid (DP-9, ADR 0004; FND-02, 13.1) | Separate uid; sandbox; zero rlimits; one job per process; jobs share one uid (TB-14) |
| `age` reference binary | Tests only (ADR 0045) | n/a | n/a | n/a | n/a | Cross-check of the `age` crate in tests; never shipped or started by the core |
| `Kexat.app` (Swift) | Owner | No | Secure Enclave key references | Owner input only | None (the update manifest is fetched by the core, ADR 0041) | Hardened runtime; root-owned bundle; no scripted entry points |
| `kexat` shim and CLI (Rust) | Owner | No | None (hand-over in flight only) | MCP JSON from the agent (untrusted anyway) | None | Hardened runtime; not trusted by the core |
| `vault-nmhost` (roadmap) | Not in the first release (PD-48, ADR 0046) | No | None | Framing only | None | Hardened runtime; not trusted by the core |
| Extension (roadmap) | Not in the first release (PD-48, ADR 0046) | No | None | Page DOM | Browser | Chromium isolation |

Rules that bind all Kexat binaries: no writes to caller-chosen paths, no archive extraction, no updater in any agent-runnable binary (R1 8.3 item 5); no actions from launch arguments, URL schemes or Apple Events in the app (R1 8.3 item 6). Fuzzing with cargo-fuzz covers the helper's parsers and the core's whole request handler including the helper-reply decoder, with a zero crash budget and a 24-hour gate run overnight (F2 RT-2, PD-54, ADR 0036 amendment). Parsers are pure Rust, bytes in and structs out, so the fuzzed code equals the shipped code, and each parser's fuzz target is recorded (F2 RT-10). Fuzzing also runs the age decrypt path against hostile backup files (FND-06).

**Upstream bytes in the core (review SEC-11).** The HTTP and TLS client in the core (open, ADR 0020 amendment) parses response framing, and may decode compressed bodies on its own. The core therefore:

- refuses any response whose `Content-Encoding` is not identity as `unscannable_response`, on every engine;
- disables HTTP/3 where the client allows (UNVERIFIED for the client chosen);
- is tested with a hostile-response corpus added to `F2/S-6`.

The residual is in 13.1. **Parsing rule scope (DP-1, ADR 0004; IND-06):** the core may use the HTTP and TLS client chosen under the ADR 0020 amendment for TLS and HTTP framing, and may run non-trapping byte-substring scrubbing. Every hand-written parser of agent- or upstream-supplied structured data (JSON bodies, CBOR, SSH wire, the Bitwarden export, the update manifest, the decrypted restore archive) runs in the parser helper. DP-1 accepted bugs in Apple's system parsers as a residual patched by macOS updates; whether the same acceptance covers the Rust client is decided with the ADR 0020 amendment (open). The code-signature evaluation of peer admission (SA 4.1) is Apple system code parsing peer-chosen signature data, inside the core on recalled Apple behaviour (UNVERIFIED; F1/SP-16 records where it runs); whether DP-1's acceptance covers it is decided with IND-06 (ADR 0004 amendment of 2026-12-11; open), and SA 4.1 bounds it with a pre-admission cap and deadline.

**Files from backup destinations and owner-chosen files (review SEC-06).**

- **App side.** The app opens destination files and owner-chosen files (restore, import) with `O_NOFOLLOW | O_NONBLOCK`, requires a regular file by `fstat` (`S_ISREG`), and refuses a file whose size differs from the recorded size.
- **Core side.** The core re-checks `fstat` on every received descriptor and reads at most the recorded size.
- **Unlock is never held.** The rollback check at unlock (SA 5.6) runs with a timeout. A timeout or a refused file counts as a missing backup (warn, write a fresh snapshot) and never holds the move to `unlocked`.
- **Hourly re-list.** While running, the app re-lists copy 1 every hour and reports acknowledged files that have gone missing.

---

## 8. Supply chain and release controls

**Code base.**

- Rust for the core, the CLI and MCP shim, the SSH agent and the parser helper; a small Swift 6 macOS app for the popup UI, Touch ID and the Secure Enclave keys (ADR 0044). No third-party SwiftPM packages, plugins or macros in the app.
- Runtime crates only from the ADR 0044 allowlist: the cryptography set of ADR 0045, `rusqlite` with `bundled-sqlcipher`, and `libc`. Each is pinned, with a named owner, a written reason, a second reviewer and a licence check (R6 R-8, R-9); `cargo-deny` and `cargo-vet` run in CI; the procedural macros and `build.rs` scripts of every dependency are audited; no build-time code is fetched from outside the repository. Any other crate (async runtime, HTTP and TLS client, CBOR) needs its own ADR at M0. Sparkle is not shipped (ADR 0041). The pinned age reference binary (Go source with vendored modules, built with `-mod=vendor` and cgo disabled) is a test cross-check only (ADR 0045). The test-only swift-crypto entry of ADR 0003 (DP-12) is not needed: the Rust crates run on Linux.
- The SQLCipher source that the bundled build compiles is compared byte for byte in CI with an amalgamation generated from the signed upstream tag on a machine with no signing credentials (F2 RT-12).
- Releases built from a git tag only, never from a tarball with generated files (R6 R-8).

**Build and signing.**

- CI: no `pull_request_target` with secrets; third-party actions pinned by commit SHA; protected release environments with required reviewers; short-lived credentials; hardware-key 2FA on every account that can publish or sign; same-day offboarding (R6 R-8).
- The Ed25519 update-manifest signing key (ADR 0041) is held in a separate macOS user account on the project's one Mac, used only for release signing, where no agent program is ever installed or run and no spike runs, with FileVault on (ADR 0027 amendment of 2026-12-09). This is not separate hardware and not an air gap: the owner account on that Mac runs agents, root-level spikes run in its test account, and a compromise of the owner account that reaches root reaches the key (T-072, T-112). The key is not held in a hardware key. The key has no designed successor, expiry, revocation or escrow (PRD OQ-54, RISK_REGISTER R-66); a Chrome Web Store verified-upload key is needed only when the extension returns (ADR 0046, F4 RT-9). The first release has no Developer ID certificate and no notarization credentials (PD-47, ADR 0043): the app and helper are ad hoc signed with the hardened runtime, the installer `.pkg` is unsigned (ADR 0043 amendment of 2026-12-08), and nothing is notarized.
- Apple Development certificates are never present on Macs that run a production vault (F1 RT-5).
- Builds are reproducible and tested per PD-54 (ADR 0036 amendment): coverage 95 percent for decision logic and 85 percent elsewhere, secret-leak scans, known-answer tests and the 24-hour fuzz gate.
- Every release: two separate CI builds of the same commit compared unsigned (they share the workflow definition, the pinned runner images and the toolchain downloads, so the comparison shows determinism and catches a single tampered runner, not a compromised workflow, image, toolchain download or publishing account: T-072, ADR 0027 amendment of 2026-12-11); unsigned hashes published with the verification procedure; GitHub artifact attestations and an SBOM per artifact (R6 R-8, TM/SP-23); SHA-256 checksums of every shipped artifact published with the attestations, together with build-from-source steps (PD-47).
- The age test binary is built from pinned source in the same pipeline (F5 RT-9); no extension is built for the first release (ADR 0046).
- Each security fix in a client binary raises the peer floor; each security fix in the app also bumps the keychain access-group version (F1 RT-1); without a Team ID, how an old build's keys are retired is decided by F1/SP-14 (PD-47).

**Licence.** AGPL-3.0; licence allowlist enforced in CI with `cargo-deny` (PD-28, NFR-09, AC-58). Contributions carry the DCO sign-off (`git commit -s`) for now; no CLA text is adopted and no lawyer review is planned (PD-55, ADR 0032 amendment). Which CLA text to adopt, if any, before accepting outside contributions is an open question in PRD section 21 (PD-55).

**Open-source builds (E-6).** With a paid account (roadmap), builds from source or forks need their own Apple Developer team, profile and access group to get the same security as a team-signed build; documentation says so (PD-23, PD-28). In the first release the official build has no Apple Developer team either (PD-47); whether an ad hoc signed build gets the key confinement and peer admission the design needs is decided by F1/SP-14 and F1/SP-16. OQ-36 is closed as moot (PD-48).

---

## 9. Update security

- **Channel:** every update is an unsigned, not notarized `.pkg` holding ad hoc signed binaries (ADR 0043) with a published SHA-256 checksum, installed through the macOS Installer (ADR 0002, PD-47, ADR 0043). If macOS blocks it, the owner opens it once through System Settings, Privacy and Security, Open Anyway; the product never tells the owner to turn Gatekeeper off. No Sparkle (ADR 0041, which supersedes ADR 0025; IND-08, FND-08). The product contains no updater and no installer component of its own.
- **Notice:** the core fetches a small manifest from one fixed HTTPS URL compiled into the core (no cookies, no cache, no redirect to another host, a response cap of a few KiB, a per-request deadline, no vault data in the request, AC-38). The response is a fixed-length Ed25519 signature followed by the manifest bytes; the core verifies the signature with `ed25519-dalek` `verify_strict` (ADR 0045) against the compiled-in public key over the raw bytes **before anything parses them**, then the helper's `manifest` job parses them (ADR 0004) and the core re-checks the fields by comparison (SA 3.11, 4.3). The manifest's fixed 32-byte `file_sha256` field (PD-47, ADR 0041 amendment) is new parsed input under the same decoder caps and typed errors; a manifest whose checksum is missing, of the wrong length or otherwise malformed fails closed: it is refused and no update is offered. The core pushes `notice{kind: update_available}`; the app shows no URL from the manifest and opens a compiled-in download page; the Kexat window warns when the newest valid manifest is older than 45 days, and the core never accepts a manifest older than the last one accepted (F3 RT-5, RT-9). A forged or malformed manifest therefore reaches no parser in the core or the app, and the app, which can use the Secure Enclave keys, parses no update input at all (closes FND-08).
- **Anti-phishing for the admin prompt (F3 RT-4, PD-47):** the app names the expected file name, size and SHA-256 checksum, carried in the signed manifest's fixed `file_sha256` field (ADR 0041 amendment), and tells the owner to check the downloaded file against the checksum before opening it and before typing the password; there is no signer Team ID to check in the first release. A stolen manifest key can name the checksum of an attacker's package, so this check rests on the manifest key (T-107, T-112). The hand check reads a file in a folder the owner's account can write: a same-user process can swap the file after a correct check and before the Installer opens it, or change the owner's checking tools (T-107). Proposed for updates (ADR 0049, Proposed; unproven until F3/S15 passes): the installed core hashes its own copy of the package, in a directory the owner account cannot write, against `file_sha256` and the app opens the Installer only on that copy, with the hand check kept as a second check; until then the hand check is the only check in force. The first install has no installed core and keeps the manual check (11.2); the product never raises any other admin prompt; non-security changes are batched so admin prompts stay rare.
- **Downgrade:** peer floor and core floor (SA 4.1); an older core relocks after unlock; restore raises the core floor to the writer build; bad releases are fixed forward.
- **Key hygiene across updates:** access-group version bump on security releases makes old builds' keys useless (F1 RT-1); without a Team ID, the replacement is decided by F1/SP-14 (PD-47).
- **Peer identity after an update (PD-47):** the installer records the code directory hash of each updated binary from the single package and the core pins it for peer admission at each socket connection (F1/SP-16, ADR 0044, ADR 0041 amendment); this replaces any Developer ID or Team ID check on the updated binaries. The pinned set also keeps, for each peer binary, the hash of the release it replaced (N-1), so a still-running N-1 shim stays admitted on the agent socket; each update removes every older build, a floor rise removes every entry below it, every security fix raises the floor past the affected builds, and the owner socket admits only the current app build. This admits a retained or copied genuine N-1 binary on the agent socket until the next update or a floor rise, a widening that maintainers decide (PRD OQ-63) (ADR 0007 amendment of 2026-12-11, Proposed; unproven until the retained N-1 peer cases of F1/SP-16 and F3/S7 pass).
- **After install:** both daemons restart; Kexat is locked until Touch ID (PD-04, PD-52); old clients above the floor keep working; others get `client_outdated`.
- **Stated consequence:** PD-26's "one administrator approval" holds for install only; every update needs one more (F3 RT-4; decided as PD-32 (a), formerly OQ-33).

---

## 10. Logging and audit

- **Logged (SA 5.5):** every use, refusal (aggregated), popup and its outcome, approval and its statement hash, change, version creation and clearing, hand-over, SSH sign, website fill and passkey assertion (when they return, PD-48), owner action, import, backup and restore, unlock, lock, re-enrolment (by restore, PD-45), key rotations, access-group bumps, rollback findings, app disappearances, helper failures, floor refusals, logout locks, connected browser channels with reported parents (roadmap), Remote Login requests with audit session id. Also logged: the delivering channel's reported parent for every Ask fill and every channel refused under 4.7 (roadmap); quiet-setup overrides with the processes still running; owner-setup check results (4.10); anchor MAC failures (5.8).
- **Never logged:** values, usernames, notes, custom fields, card fields, TOTP codes, private keys, statement nonces, tokens, the recovery key, the device code, the Bitwarden passphrase, request or response bodies, header values.
- **Indistinguishability:** refusal entries are fixed-length; every lookup outcome has the same side effects on the log count and backup scheduling (F5 RT-4).
- **Integrity:** hash chain; head anchored in authenticated backup names and manifests; checked at unlock without the recovery key (F5 RT-7).
- **Limits stated:** not tamper-proof against root, the core account or a holder of the recovery key; nothing proven after the newest surviving backup; locked-period refusals lost if the core restarts before unlock; log-only entries and changes made since the last snapshot are lost with the Mac (E-5; PD-53: no separate hourly log-delta files).
- **Agent text** is capped, marked untrusted and escaped on display (T-028).

---

## 11. Security claims

**This is the only claims list (IND-01).** Product screens, documentation and public statements are written from this section and nowhere else. [THREAT_MODEL.md](THREAT_MODEL.md) section 15 points here and keeps no list of its own. Every threat model revision ends with a diff against this section. **Reconciled with THREAT_MODEL version 2 section 15 (revision 2.10) and decisions PD-29 to PD-43 (2026-12-07), PD-45 to PD-47 (2026-12-08) and PD-48 to PD-56 (2026-12-09)**; each revision keeps this line current.

A claim may be made only after its condition passes and its results are published (NFR-10). Every claim carries its stated limit next to it (NFR-08). Where another document states a claim differently (SA 6.11 step 5, ADR 0024), the wording here wins and that document is corrected to match.

### 11.1 Claims we may make

| Claim | Condition | Stated limit next to it |
|---|---|---|
| No server run by the project holds, relays or can recover your secrets. | AC-38 network observation | Kexat is the agent vault only: the owner keeps their existing password manager (for example Bitwarden) for daily use, and it keeps its own copy (PD-49) |
| An agent cannot approve its own Ask request; approval needs a fresh Touch ID signature from a Secure Enclave key, checked by the Kexat core. | F1/SP-1, F1/SP-2, F1/SP-5, F1/SP-7 (same-user attach and injection into the app fail, T-013), and, in the first release without a Team ID, F1/SP-14 and F1/SP-16 (PD-47, ADR 0044) | Nothing about agents that control the screen (PD-23); which builds besides the genuine app can use the keys is decided by F1/SP-14 in the first release (PD-47); with a paid account, any build signed with the project team's access group, including team development builds on team Macs, can use the keys (F1 RT-5). An approval survives a screen lock, bounded by session end or one hour; an Ask request made while the screen is locked, from a session with no live approval for that secret, is refused at once, which tells the agent that the owner is away (PD-29) |
| After any restart, logout, crash or update, the Kexat core holds no copy of the vault key until you touch Touch ID: it starts locked, and on logout it wipes its key buffers. | F1/SP-6, F1/SP-9, F1/SP-10, SA/S-1 (with the suspended-spawn case) | Logout detection rests on the pinned session `loginwindow` (4.9, SA/S-1); if SA/S-1 shows logout cannot be detected as designed, a small root session watcher is added (PD-35 (e)); when Touch ID cannot unlock, Kexat stays locked, Free included, until Touch ID works again; a restore from backup with the recovery key needs working Touch ID hardware (4.9, PD-45 (a)); there is no idle auto-lock: while the Mac stays logged in and running, Kexat stays unlocked (PD-52); the claim covers the core's own key buffers, which are `mlock`ed and wiped with `zeroize` (section 6); copies made by the memory allocator, by macOS, in a swap file or in the sleep image are not ruled out, and the memory check (TESTING_STRATEGY SC-03) is a measurement, not a proof |
| A copy of the vault's files is useless without this Mac's Secure Enclave and an enrolled finger. | F1/SP-3, F1/SP-6, and, in the first release without a Team ID, F1/SP-14 (PD-47) | Holds while no build carrying the access group (in the first release, no build the key confinement admits, F1/SP-14) can be used as a decrypt oracle (F1 RT-1); not against root waiting for your next touch |
| Secrets you mark Never are not available to agents through Kexat, and agents cannot tell they exist. | F4/S7, F5/SP-2 indistinguishability test, and, in the first release without a Team ID, F1/SP-16 (only the genuine app is admitted on the app channel, PD-47, ADR 0044) | Names of Free and Ask secrets are readable by agents (PD-10); nothing about agents that can read the screen or use Accessibility: the item list is a read-only view that needs no Touch ID (4.4), so such an agent can read item names, Never names included (PD-23, TM 12.1) |
| API keys used through Kexat are sent only to the exact host you recorded, in one header, and Kexat never returns them to the agent. | F2/S-6 (or SA/S-3), F4/S2 published (with the header allowlist cases) | An upstream can echo the key in a form Kexat does not recognise, and an API that mints new credentials can return one to the agent (T-037); on a multi-tenant or path-routed host (an LLM gateway, an API proxy, a relay), the place binds the exact host only, so an agent can pick a path to a backend it controls and the key reaches it with no echo to scrub (T-037, PRD OQ-50); blind is not safe: the agent can use the key for anything the key allows at the recorded host (T-038); keys needing signatures or query placement are hand-over (C-5); the header name comes from an allowlist (4.8). Owner guidance: use least-privilege keys, and keep keys that can create credentials at Ask or Never |
| With `kexat run`, the value goes to the program you start, not into the agent's replies. An agent that chooses the program can still read it; a hand-over is a disclosure. | AC-19; TM/SP-27 published | A hand-over is a disclosure to the agent, whatever the mechanism (PD-35 (c)). Hand-over is off until you switch it on with Touch ID; on Ask each hand-over needs your approval, and one approval covers every hand-over of that secret in that agent session, by `kexat run` or by `reveal` (which sends the value to the model provider), for up to one hour (4.2; whether `reveal` needs its own approval is open as PRD OQ-59); over Remote Login, Free hand-over is off by default, while Free blind uses still work and are logged (PD-35 (d)); whether other programs on the Mac can read a child's environment is UNVERIFIED (TM/SP-27), so `--stdin` is preferred (T-102) |
| SSH keys sign logins only for servers whose host key you recorded, with clients that support OpenSSH session binding. | F4/S4 published, client list stated | "Seen on first connection" host keys are weak and labelled; SSH is blind to the key, not to the server: any owner process can use a Free key, and a process in a session that holds a live grant can use that Ask key (T-016), against a recorded host (T-043) |
| A program running as you, without administrator rights, cannot read, change or delete the vault's files. | TM/SP-01, F3/S3, AC-56 | Wording narrows further if Full Disk Access defeats it; the separate system account does not protect against anyone with your administrator password (PD-35 (a)), and root defeats it |
| Agents cannot delete secrets, and every change keeps the earlier version until you clear it. | AC-24, AC-52; F1/SP-12 window-edit cases; F1/SP-7 (same-user attach and injection into the app fail, T-013); in the first release without a Team ID, F1/SP-14 and F1/SP-16 (PD-47, ADR 0044) | "Cleared", never "erased" (F5 RT-16). An agent that drives the Kexat window still needs your Touch ID for each delete, value change and place change (4.4), but can stage one for your touch (T-011) |
| Backups are encrypted to a key derived from your recovery key; without it, a copied backup is unreadable. | F5/SP-6, 5.7 review | The recovery key opens every surviving backup made with it, including after re-issue |
| Every request, refusal, change and approval through Kexat is logged. | AC-25; TM/SP-26 (page replay) | Above 50 refusal rows a second vault-wide, further refusals are kept only as counts per program and reason class, with no target (SA 5.5); refusals while Kexat is locked go to a buffer of 10,000 entries, those beyond it are counted and not kept, and the buffer is lost if the core restarts before unlock (T-029, section 10); entries and changes since the last snapshot are lost with the Mac (E-5); identical refusals within 60 seconds, and identical successful uses by the same session, of the same secret, at the same place, within one minute, are each recorded as one entry with a count; the first use is logged before it happens (PD-36); not tamper-proof; policy changes are bound to the log by the anchor MAC (5.8), but a rollback of the database and the log together is detected only when a newer backup is visible (T-025) |

No website fill, signup password fill or passkey claim is made for the first release: the extension is out (PD-48, ADR 0046). The website-login wording, with the broad Ask limit of PD-34 (c) and the fill pinning of ADR 0040, returns only with the extension, through a new ADR and a new revision of this section.

### 11.2 Claims we must not make

| Claim | Why not |
|---|---|
| "Agents never see your passwords", "blind website logins" | PD-22, T-048, T-053; there is no website fill in the first release (PD-48) |
| "Protects your secrets from malware", "safe on a compromised Mac" | Free is usable by any owner program (T-001); root defeats everything (T-023) |
| "Kexat knows which agent is asking", "per-agent isolation", "verified requester" | Attribution is reported (T-002); the popup names the requesting program "as reported by macOS", not "verified by Kexat" (PD-35 (b), amends FR-12 and AG-07) |
| "Kexat verifies which site a passkey sign-in is for" | Origin comes from an agent-reachable channel (F4 RT-2); Kexat shows the site as the browser reported it and the owner's Touch ID is the only check (PD-34 (b)). The first release offers no passkey sign-in at all (PD-45 (c), PD-48); this row applies when passkey support returns |
| "Touch ID cannot be bypassed by agents that control the screen" | PD-23; F1/SP-12 informs only |
| "Free secrets are protected" | SEC-06 |
| "Tamper-proof" or "complete" log | T-031, AT-3 |
| "Backups are verified to leave your Mac" | Kexat does not check uploads: F5/SP-5 is retired and the app shows only a plain "make sure this folder syncs" warning (PD-53, ADR 0015 amendment, which replace the upload readings of PD-37 (c)) |
| "Quantum-safe backups" | 130-bit recovery key; draft KEM (T-059, T-066) |
| "Secure deletion", "erased" | PD-15, F5 RT-16 |
| "One approval covers only this request" | A grant covers the session for up to an hour, and it survives a screen lock (T-016, PD-29) |
| "Community builds have the same protection" | PD-28 with PD-23 (E-6) |
| "Development builds cannot use the vault's keys" | F1 RT-5 |
| "Excluded from Time Machine, so an old vault cannot come back" | Local APFS snapshots include it for up to 24 hours (F5 RT-12) |
| "Kexat always picks the newest backup on a new Mac" | A new Mac cannot know which backup is newest; the owner confirms (SA 5.6, T-062). On this Mac after the Touch ID keys are lost, the high-water mark only warns and proves nothing (ADR 0017 amendment of 2026-12-11, Proposed) |
| "The checksum check protects the install", "a verified install", or any claim that the first-install check closes substitution | The first install has no installed core: the check of the SHA-256 checksum is manual, it rests on the owner's own tools, and a same-user process can swap the downloaded file between the owner's check and the Installer's open (T-107, T-119). The install guide may tell the owner to check and install from a location that other programs of the account cannot write, but whether that closes the window is UNVERIFIED and is not claimed. For updates the hand check is also the only check until ADR 0049 (Proposed) is accepted and F3/S15 passes |
| "One administrator approval" without qualification | One per install and one per update (F3 RT-4, PD-32 (a)) |
| "A compromised parser cannot leak anything" | Network denial for the helper depends on the sandbox or the DP-9 packet-filter rule (ADR 0004, SA/S-2); import plaintext passes through it |
| "Audited", "unhackable", "military-grade" | NFR-08 |
| "Written in a memory-safe language, so it has no memory bugs" | The core keeps `unsafe` and FFI code in one reviewed crate, SQLCipher is C, and the app is Swift (ADR 0044, ADR 0045) |
| "Independently audited", "externally reviewed", or any warranty of fitness or safety | No paid cryptography review or security assessment in the first release (PD-46 (c), ADR 0042). Stated limit, in the README and every public description: the project is not independently audited, comes with no warranty (AGPL-3.0 sections 15 and 16) and is used at the user's own risk (PD-46 (d)) |
| "Blind" for anything not tested on a real Mac with published results | NFR-10, PD-25 |
| "Handed-over values never reach the agent", "the value never reaches the model context" | The agent chooses the program after `--` (T-102, TM 15) |
| "Apple-notarized", "signed with a Developer ID", "verified by Apple" | The first release has no paid Apple Developer account: the app and installer are ad hoc signed with the hardened runtime and not notarized, macOS blocks the first launch, and the owner opens it once through Open Anyway (PD-47, ADR 0043) |
| "The extension is part of the signed release" | There is no extension in the first release (PD-48, ADR 0046); when it returns, it ships through the Chrome Web Store, outside the `.pkg` train (T-103, TM 15) |
| "Gateway tokens stay out of the agent's context" (day two) | True only when the person, not the agent, runs `kexat env` (T-101, F4 RT-14, TM 15) |
| "Ask website logins can only reach your browser" | The browser parent is reported and racy (4.7, T-109); there is no website fill in the first release (PD-48) |
| "Setup is protected from screen-recording or keylogging agents", or the same of restore, re-issue or the backup check | The quiet phase detects known agent hosts only, and the owner can override (4.10) |
| "The device code cannot be used by a thief" | Not applicable in the first release: there is no device code (PD-45). If a device code is added later, this row returns with that ADR's stated limit (T-099) |

---

## 12. Verification plan

Every control maps to the spike or test that proves it. Spike criteria are in the single spike list, [IMPLEMENTATION_PLAN section 2](../architecture/IMPLEMENTATION_PLAN.md). "Gate" means the dependent build does not start until it passes.

**Where spikes and tests run (PD-46, ADR 0042; PD-54, ADR 0036 amendment).** There is no dedicated test Mac. T1 runs pure logic in free CI on Linux and macOS. T2 tests and installer or system spikes that need no Touch ID run in a local macOS virtual machine while the repository is private, then on free GitHub-hosted macOS runners once it is public. Spikes and T3 tests that need Touch ID or the Secure Enclave run on the owner's own Mac, in a separate macOS user account used only for testing, with a person present, the spike or test identity and ad hoc signing, after a full Time Machine backup. Touch ID inside a virtual machine is UNVERIFIED and not relied on. Once a real vault exists on that Mac, T3 runs only in the separate test account, and F1 RT-5 stands: no Apple Development signing on that Mac. Spikes use generated throwaway secrets only. Coverage is 95 percent for decision logic and 85 percent elsewhere; fuzzing uses cargo-fuzz with a 24-hour zero-crash gate run overnight; secret-leak scans, known-answer tests and reproducible builds are gates. Stated gaps (PD-54): no real power-cut test and no restore onto different hardware.

| Control | Verified by | Gate |
|---|---|---|
| Role-account isolation against owner processes, including Full Disk Access and Override | TM/SP-01, F3/S3, F1/SP-11, AC-56 | Gate (claim wording depends on it) |
| One admin prompt, account creation, `GeneratedUID` marker, re-chown, BTM behaviour | F3/S1, F3/S2, F3/S12, TM/SP-02, TM/SP-25 | Gate |
| Keychain access-group barrier, including a same-team development build and the `kexat` CLI. F1/SP-1 keeps its attacks; its "Developer ID app with profile succeeds" criterion is replaced by F1/SP-14 until a paid account exists (PD-47) | F1/SP-1 (with the F1 RT-5 case), TM/SP-03 | Gate |
| Key confinement without a Team ID (PD-47, ADR 0043): the ad hoc signed Kexat app creates the Touch ID bound Secure Enclave approval and unlock keys; a second ad hoc app, a second ad hoc app that reuses the genuine app's bundle identifier, an unsigned binary and the `kexat` CLI, all as the owner, try to find, load, sign with and decrypt with them, including from copied key blobs and under `DYLD_INSERT_LIBRARIES`; a retained older genuine build tries to use them after an update. Pass: 0 uses in 20 attempts each; the genuine app succeeds; the keys survive an app update; the recorded result names what lets the updated build keep the keys; the retained older build's outcome is recorded (section 8) | F1/SP-14, TM/SP-03 | Gate (Wave 1). If it fails, dependent work stops and maintainers choose between paying for the account and a stated weaker guard (11.2); no silent fallback |
| Socket peer admission without a Team ID (PD-47, ADR 0043, ADR 0044): the core admits only the genuine Kexat app (and the helper where it connects) over the local Unix socket by reading the peer audit token (for example `LOCAL_PEERTOKEN`) and checking the peer's code signature against the pinned code identity without a Team ID (for example the code directory hash recorded at install from the single package, ADR 0002); another process of the same user, a re-signed or modified copy, a reused PID, a descriptor passed or inherited from a genuine peer, and a connection opened by another process and then used by a genuine binary are refused; the genuine peers, and a retained N-1 peer whose hash is in the pinned set, are admitted after an update, while a copied build-N-2 binary and an N-1 app on the owner socket are refused (ADR 0007 amendment of 2026-12-11, Proposed); the audit session id read when a Remote Login process gets a console-session process to connect for it is recorded (ADR 0030 amendment of 2026-12-11). F1/SP-16 replaces F1/SP-15, whose ID is not reused; the library-injection case F1/SP-15 also carried is in the app attach row below | F1/SP-16, TM/SP-06 | Gate (Wave 1) for the app-core channel. If it fails, dependent work stops, a new ADR is written for the app-core channel (ADR 0044) and maintainers choose between paying for the account and a stated weaker guard (11.2); no silent fallback |
| Biometry only, no password or Watch path, `biometryCurrentSet` invalidation | F1/SP-2, F1/SP-4 (plus removing every finger, F1 RT-12), TM/SP-04 | Gate |
| Unwrap in the Secure Enclave; HPKE fallback vectors | F1/SP-3 | Gate |
| Socket admission (ADR 0044, replacing XPC admission): identity by audit token and code signature, floors, protocol range, other accounts, look-alike sockets, a descriptor handed on by an admitted peer, a connection opened by another process and then used by a genuine binary | F1/SP-5, F1/SP-16, F3/S4, F3/S9, F4/S3, TM/SP-06 | Gate |
| Inner key rotation and replay refusal; crash during rotation | F1/SP-6 | Gate |
| App attach and injection refused, including library injection into the ad hoc signed app without a Team ID (the case F1/SP-15 carried, PD-47) | F1/SP-7, TM/SP-19 | Gate |
| Keychain deletion handled without data loss or unprompted secret requests | F1/SP-8 | Gate |
| Lifecycle: reboot, logout, update, minor OS update, sleep over one hour, login password change, Migration Assistant | F1/SP-9 (with F1 RT-12 cases), SA/S-1 (replaces F3/S14), TM/SP-22 | Gate |
| Touch ID unavailable states (two scenarios after PD-45: lid closed with a non-Touch ID keyboard; lockout after 5 failed matches. An unplugged or unpaired Touch ID keyboard is not a separate case: it is Touch ID temporarily unavailable, PD-45 (d)), including the immediate uncounted refusal when no biometric hardware is reported (PD-40); an agent cannot induce a Touch ID outage without the administrator password | F1/SP-10, F1/SP-13 | Gate |
| Popup text rules against hostile strings; look-alike windows | F1/SP-12 (with F1 RT-7 corpus), TM/SP-05 | Informs |
| Rust parsers, RSA owner-only path, 24-hour cargo-fuzz run overnight with zero helper and zero core crashes, fuzz target recorded (PD-54; counted in process, plus the T2 real-socket run, TESTING_STRATEGY RG-04; host and schedule: PRD OQ-57) | F2/S-1 (with F2 RT-2, RT-10) | Gate |
| Secret hygiene including the scrubber | F2/S-2 (with F2 RT-11) | Gate |
| Secret-leak scans of logs, tests, fixtures, errors and commits (PD-54) | CI leak scan | Gate |
| Helper account, launch shape, sandbox network denial (or the DP-9 packet-filter rule, ADR 0004), mutual authentication, caps | F2/S-3, SA/S-2 | Gate (FND-02; fallback in 13.1) |
| MCP shim conformance and client matrix, wrappers, `/clear`, long-lived hosts | F2/S-4, F4/S1 (with F4 RT-13), TM/SP-08 | Gate |
| Dependency inventory and build-time code ceiling: crate allowlist, pinning, `cargo-deny`, `cargo-vet`, audit of procedural macros and `build.rs` (ADR 0044) | F2/S-5 | Gate |
| HTTP and TLS client behaviour for the injected header; fallback engine (client open, ADR 0020 amendment, Proposed) | F2/S-6 (re-scoped for the Rust client, with F2 RT-3, F4 RT-1), SA/S-3 | Gate for the blind HTTP claim |
| age interoperability of the `age` crate with the pinned reference Go binary, `mlkem768x25519` support, CCTV vectors including negative cases, header check, identity never on disk (ADR 0045) | F5/SP-6 (absorbs F2/S-7 and F2 RT-9), TM/SP-18 | Gate |
| Tamper resistance of the install tree and the app outside `/Applications` | F3/S5, SA/S-5, TM/SP-20 | Gate |
| Update manifest: signature verified over raw bytes before any parse, helper parse, high-water mark, oversize and slow responses refused, no vault data in the request (ADR 0041); hostile-input corpus includes missing, short, long and malformed `file_sha256` fields, each refused with no update offered (PD-47); install, update and replay through the Installer | TM/SP-16 (re-scoped by ADR 0041; F3/S6 retired) | Gate |
| Update, floors, `client_outdated`, mixed install, downgrade | F3/S7 | Gate |
| Core-verified update copy: the Installer opens the copy the core hashed, from a directory the owner account cannot write (ADR 0049, Proposed) | F3/S15 | Gate |
| Backup courier, descriptor passing, cloud folder writes, TCC prompts | F3/S8, F5/SP-4, TM/SP-13 | Gate |
| Socket node ACL, other accounts refused, no pre-creation | F3/S9 | Gate |
| Native messaging manifests, spoofed host, parent check, Ego Lite | F3/S10, F4/S5, TM/SP-10, TM/SP-24 | Gate for browser fill (E-4); out of the first release (PD-48, ADR 0046) |
| Sandboxed agents reach the shim | F3/S11, TM/SP-21 | Informs |
| App relaunch and LaunchAgent control | F3/S13 | Gate |
| Gateway attacks (day two) | F4/S2, TM/SP-09 | Gate for the gateway |
| Attribution per launch method | F4/S3, TM/SP-07 | Informs |
| SSH bind coverage, forwarding refusal, differential test against stock `ssh-agent` | F4/S4, TM/SP-12 | Gate for the SSH claim |
| Passkey override, WebAuthn client checks, conditional pass-through | F4/S6 (with F4 RT-4 vectors) | Gate for passkeys; out of the first release (PD-45 (c), PD-48) |
| PD-10 indistinguishability in replies, timing, log growth and backup side effects, including Never and unknown requests while the screen is locked (`owner_away` only for Ask, PD-29) | F4/S7, F5/SP-2 (with F5 RT-4 test) | Gate |
| Fill targeting across tabs, windows and redirects | F4/S8 | Gate for browser fill; out of the first release (PD-48) |
| DevTools reach in Ego Lite | TM/SP-11 | Informs; out of the first release (PD-48) |
| SQLCipher build and runtime guard | F5/SP-1 (with F5 RT-11) | Gate |
| Plaintext spill, including large transactions in WAL and rollback modes | F5/SP-2, TM/SP-17 | Gate |
| Durability, latency, size, hostile load against the 5 GB tier; no real power-cut test (stated gap, PD-54) | F5/SP-3 (with F5 RT-1 e) | Gate |
| Upload status and eviction | Retired (PD-53): no upload check, only a plain "make sure this folder syncs" warning; F5/SP-5 and TM/SP-14 retired, IDs not reused | n/a |
| Full setup, restore, rotation and re-issue drill on a second Mac, including supersession markers and copy 2 ordering. With no spare Mac (PD-46), the drill runs in a fresh macOS user account on the owner's Mac with the test identity; restore onto different hardware stays UNVERIFIED until a second Mac is available (stated gap, PD-54) | F5/SP-7 (with F5 RT-3, RT-6) | Gate |
| Bitwarden import vectors in the helper | F5/SP-8 | Gate |
| Time Machine exclusion and local snapshot behaviour | F5/SP-9 (with F5 RT-12) | Informs |
| Known-answer vectors for the ADR 0045 crates (HKDF, ChaCha20-Poly1305, Ed25519, P-256 verification) and Crockford vectors (the slot L vectors and SA/S-4 are removed with slot L, PD-45) | F5/SP-10 | Gate |
| Internal cryptographic review: primitive and format vectors checked against independent implementations, composition vectors checked against a second implementation of each written specification, and a recorded internal adversarial review by a reviewer who is not the author (5.7, ADR 0042 and its 2026-12-11 amendment, Proposed) | F5/SP-11 (covers F1 RT-8; an internal review pass since PD-46) | Gate (M1 entry) and release gate |
| Unlock-key rotation per unlock | SA/S-6 | Decides |
| Reproducible unsigned builds; attestations; published SHA-256 checksums and build-from-source steps (PD-47) | TM/SP-23 | Release gate |
| No vendor traffic | AC-38 | Release gate |
| Anchor and hint tampering, whole-file rollback, and page replay of policy rows against the anchor MAC (5.8) | TM/SP-26 (extends F1/SP-6) | Gate |
| `kexat run` child environment readable by other owner processes; `--stdin`; grandchildren; crash reports | TM/SP-27 | Decides hand-over guidance and the 11.1 hand-over row |
| Helper cross-job isolation under both launch shapes | TM/SP-28 (extends SA/S-2) | Gate |
| Where restore decryption of hostile backup files runs, and what that process can reach (ADR 0045 removed the age child) | TM/SP-29 (re-scoped; extends F5/SP-6) | Decides the 13.1 residual |
| Ask fill channel binding: rogue hand-run host plus a killed genuine host plus an honest Ask fill must fail; MV3 service-worker restart keeps the pin | F3/S10, F4/S5, TM/SP-10 (new case) | Gate for browser fill and for any narrower website-login wording; out of the first release (PD-48) |
| Owner-window edits (place, injected header, value, delete) refused without Touch ID when driven by an Accessibility agent; values not readable through assistive technology | F1/SP-12 (new cases) | Informs (each kind is still covered by AC-14) |
| Injected header allowlist and prefix rules | F4/S2 corpus (new cases) | Gate for the blind HTTP claim |
| Break-glass cases (refused while Touch ID works, fourth use, re-issue, 48-hour and automatic-login parts) | Removed with break-glass (PD-45); not in the first release | n/a |
| After the Touch ID keys are invalidated or missing, the only path to new keys is a restore with the recovery key; thief path with the Mac and the login password (T-099) | F1/SP-13 (new case) | Gate |
| Logout lock with a suspended copy of `loginwindow` (`POSIX_SPAWN_START_SUSPENDED`) and the pinned-process rule | SA/S-1 (new case) | Gate |
| Hostile destination files: FIFO, symlink to `/dev/zero`, wrong size, at unlock, restore and import | New test in the F5/SP-7 drill | Gate |
| Primary egress: non-identity `Content-Encoding` refused; HTTP/3 off where possible; hostile-response corpus | F2/S-6 (new cases) | Gate for the blind HTTP claim |
| Quiet setup detection list and override logging; owner-setup checks: readability of `/etc/pam.d/sudo_local` and of other apps' privacy grants | TM/SP-25 (new cases); setup usability test | Informs (decides check or guidance in 4.10) |
| Popup non-activation delay and queue count with two competing agents | F1/SP-12 timing test | Informs |
| Daily approval counts and guided sorting reduce approval errors | Dogfooding study on seeded bad requests (T-021) | Informs |

---

## 13. Residual risks and open questions

### 13.1 Residual risks accepted in this design

| Risk | Why accepted | Watch |
|---|---|---|
| Root or the admin password defeats the vault, including capturing the next unlock (T-023) | No design without a root component changes this | Guidance: standard-user owner optional, never Touch ID for sudo, admin password only in the Installer |
| A thief who knows the login password can use Free on a powered-on, unlocked-vault Mac (T-087) | D-07 | Decided as PD-31 (formerly OQ-32): no automatic master-key drop after a long screen lock; no idle auto-lock (PD-52) |
| An Ask request made while the screen is locked, with no live approval for that secret, tells the agent that the owner is away (T-114) | Stated limit of PD-29; Never and unknown secrets keep the PD-10 answer | F4/S7, F5/SP-2 (new case) |
| Screen-controlling agents can drive the genuine app (F1 RT-11) | PD-23 | F1/SP-12 |
| Passkey origin is unverifiable; one owner touch yields an assertion for any origin a hand-run host names (F4 RT-2) | Inside PD-22's Touch ID-every-time rule; parent check reduces the cheapest path. Out of the first release: no passkey sign-in until passkey support returns (PD-45 (c), PD-48) | F4/S6 |
| The helper sees import plaintext; if its sandbox fails it may reach the network (F2 RT-5, FND-02) | **Gate:** `SA/S-2` and `F2/S-3` must show that some supported mechanism (`sandbox_init` or an App Sandbox entitlement on the launchd helper) denies the helper network access. Uid separation still protects `data/` and the core either way. **Fallback if neither works (DP-9, ADR 0004):** the postinstall adds a packet-filter rule that blocks all network traffic for the helper account's uid. Import decryption stays in the helper; moving it into the core (the former option a) is rejected. Whether `pf` can match by user on macOS is UNVERIFIED and becomes part of `SA/S-2` | SA/S-2 on every new macOS release (T-097) |
| Restore decryption parses hostile backups (TB-12, FND-06) | Changed by ADR 0045: the `age` crate replaces the age child. If decryption runs in the core, a hostile backup reaches a third-party parser in the process that holds the VMK: a panic is a denial of service and a parser bug is a core compromise. It occurs only at setup verification and restore, and the age decrypt path is fuzzed with hostile files (7). **Open:** which process runs it (the core, or a separate job that holds only the backup identity) is decided with ADR 0045 before restore is built | F5/SP-6, TM/SP-29 (re-scoped) |
| Echoed keys in unrecognised encodings, or re-encoded by a compromised fallback helper (FND-07) | **Residual, only if F2/S-6 fails and the fallback engine ships:** raw upstream bytes pass through the helper. **Mitigation:** the core already holds the raw stream on the fallback engine, so it scans the raw bytes for the known encodings as well as the decoded body returned by the helper; a helper that re-encodes an echo still leaves the raw echo for the core to find. Chunk-split echoes are covered by scanning across chunk boundaries; other transformations stay the stated T-037 limit | F4/S2, F2/S-6 |
| Update notices from a project host (FND-08, T-112, T-113) | Closed for the app by ADR 0041: no Sparkle, and the app parses no update input. **Residual:** a stolen manifest key can announce a fake build number (it cannot change the download page or the installer); since PD-47 the manifest also carries the expected checksum (`file_sha256`), so a stolen key can name the checksum of an attacker's package and defeat the owner's checksum check at an update (T-107); a frozen or blocked host can hide a security release for up to 45 days before the warning; the core's fetch is bounded by size and deadline (section 9) | TM/SP-16; release-key controls (section 8) |
| Unnotarized distribution (PD-47): every owner meets a macOS block on first launch and uses Open Anyway, a habit that a look-alike or substituted build can use; no Apple-held signer identity or notarization stands behind the download (T-070, T-107, T-118, T-119) | PD-47 (zero budget, ADR 0043). Bounded by published SHA-256 checksums with the reproducible-build attestations, build-from-source steps, the download in a browser no agent drives, an install guide that names the exact file and checksum and never tells the owner to turn Gatekeeper off, and the update notice naming file, size and checksum | ADR 0043 revisit conditions: budget or a sponsor restores Developer ID and notarization (new ADR); usability test of the install guide and update notice |
| Key confinement and peer admission without a Team ID are unproven (PD-47) | **Gate:** F1/SP-14 and F1/SP-16 (Wave 1, section 12; F1/SP-16 replaces F1/SP-15, ADR 0044). **If either fails:** dependent work stops and maintainers choose between paying for the account and shipping with that guard weaker, stated in 11.2; a failed F1/SP-16 also needs a new ADR for the app-core channel (ADR 0044); there is no silent fallback (ADR 0043) | F1/SP-14, F1/SP-16 |
| Peer admission over the local socket is checked per connection, not per message. ADR 0044 requires that a descriptor passed or inherited from a genuine peer is refused, and that is unproven: until F1/SP-16 passes, assume that a descriptor an admitted peer hands to another process keeps its admission, and that a connection opened by another process and then used by a genuine binary may be admitted (R1 F-14) (TB-02) | XPC is gone (ADR 0044); F1/SP-16 must show the audit-token and code-signature check holds, including the hand-off and borrowed-connection cases | F1/SP-16 |
| A third-party crate tree in the core and helper, with build-time code in procedural macros and `build.rs` scripts (T-073) | Allowlist, pinning, second reviewer, `cargo-deny`, `cargo-vet`, audit of procedural macros and `build.rs` (ADR 0044); the audit status of the ADR 0045 crates is UNVERIFIED | F2/S-5 |
| Some primitives have no named library yet: the slot D seal, direct HMAC, ECDSA SSH signing, the Bitwarden import set and TLS (5.1) | No code exists; each is named by an ADR before that code is built, under the no-custom-cryptography rule (ADR 0033) | M0 ADRs |
| Slot L is a new composition (FND-05) | Out of the first release (PD-45): no slot L, so no review item and no `SA/S-4`. The earlier gate and fallback (5.7) apply only if a new ADR adds break-glass later | n/a |
| The HTTP and TLS client parses upstream bytes inside the core (review SEC-11; client open, ADR 0020 amendment) | Non-identity encodings refused; HTTP/3 off where possible; a crash locks agents out until restart and unlock but leaks nothing by itself | F2/S-6 hostile-response corpus |
| An Ask website login reaches a rogue channel that was already connected, with a browser parent, when the owner approved (review SEC-01) | Not in the first release (PD-48); when fill returns, pinning removes the "any process, any time" path, and the parent check is reported and racy (T-109) | TM/SP-10 rogue-host case |
| The quiet phase (setup, and once the ADR 0039 amendment of 2026-12-11 is accepted, re-issue, restore and `verify_backup`) misses an unknown or renamed program with Screen Recording or Input Monitoring, or the owner overrides (review SEC-03); the recovery key typed on this Mac in the rare restore after a fingerprint change stays the accepted PD-45 residual | Detection is best effort; the override is logged | Setup usability test |
| An agent with a captured device code unlocks Free after a restart it caused, while Touch ID cannot unlock (review SEC-09) | Out of the first release (PD-45): there is no device code or break-glass. An outage instead stops Free until Touch ID returns or the owner restores (4.9) | F1/SP-13 |
| A thief with the Mac and the login password adds a finger (T-099) | The invalidated keys are replaced only by a restore with the recovery key, which the thief does not have (4.9, PD-45 (b)); the 24-hour wait and its offline residual are gone with the device code | F1/SP-13 |
| Any fingerprint change means a restore, and the recovery key is typed on this Mac in that event (F1 RT-3) | Accepted as rare (PD-45 (b)); the recovery key is typed only in the owner-started restore flow | F1/SP-8, F1/SP-13 |
| Owner-setup checks only warn, and may not be able to read privacy grants (T-090) | The product cannot change the owner's system settings; SP-25 decides check or guidance | TM/SP-25 |
| Early approval volume after import still trains fast touches (T-021) | Guided sorting and daily counts reduce, not remove, it | Dogfooding study |
| Agents can force recovery or re-enrolment ceremonies by deleting keychain items (T-081) | Exists in every option. In the first release the forced ceremony is a restore with the recovery key typed on this Mac (PD-45), so each one is a recovery-key typing opportunity (T-060, F1 RT-3); it stays rare only if `F1/SP-8` shows owner processes cannot delete or invalidate the keys | F1/SP-8 |
| Cut-off denial of service (T-079) | Fail-safe property of PD-07 (ADR 0019) | Visible exited-requester popups (F4 RT-11) |
| Free website logins readable by any owner program (E-5) | PD-22; not in the first release (PD-48) | Free screen warning, when fill returns |
| No independent cryptographer or security assessor reviews the first release before build or release (PD-46) | Zero budget (ADR 0042). Bounded by keeping the compositions few (PD-45 removed slot L), primitive and format vectors checked against independent implementations and composition vectors against a second implementation of each written specification (5.7), an internal adversarial review whose blocking findings block build and release (5.7), and the stated limit that the project is not independently audited (11.2) | ADR 0042 revisit conditions: budget, a sponsor or a free audit program; users holding high-value secrets raise an external review to a release gate again |
| Spikes and T3 tests run on the owner's daily Mac, where an installer spike makes system-wide changes (role accounts, launchd jobs, root postinstall) that a separate user account does not contain (T-116) | No spare Mac (PD-46). Separate test account, spike or test identity with its own prefix, role accounts, install root, plists and Mach services, ad hoc signing; installer and system spikes that need no Touch ID run in a local virtual machine; full Time Machine backup first; throwaway secrets first (T-117) | A spike damages the owner's account or data: stop spikes on that Mac and escalate (ADR 0042) |

### 13.2 Open questions

This document keeps no list of open questions. Every open item is in the single register, [PRD section 21](../product/PRD.md#21-open-questions) (IND-03), which wins; decided items are in PRD section 0. The register's source notes cite the item numbers of the list this section used to hold; they map as follows.

| Former item | Register entry |
|---|---|
| 1, 2, 20, 21 (device code, `biometryCurrentSet`, break-glass limits, re-enrolment wait) | Decided as [PD-31](../product/PRD.md#0-how-to-read-this-document) (formerly OQ-32); amended by [PD-45](../product/PRD.md#0-how-to-read-this-document) (2026-12-08): no device code, break-glass or 24-hour wait in the first release |
| 3, 17 (Installer prompt per update, quiet setup) | Decided as [PD-32](../product/PRD.md#0-how-to-read-this-document) (formerly OQ-33); PD-32 (d) depends on spike F4/S5 |
| 4, 8, 14 (logout fallback, Remote Login, "reported by macOS") | Decided as [PD-35](../product/PRD.md#0-how-to-read-this-document) (formerly OQ-37); the root session watcher is added only if SA/S-1 fails (PD-35 (e)) |
| 5 (RSA SSH keys owner-only) | Decided as [PD-39](../product/PRD.md#0-how-to-read-this-document) (formerly OQ-41) |
| 6, 7, 18 (passkey origin, exact-host fill, website-login wording) | Decided as [PD-34](../product/PRD.md#0-how-to-read-this-document) (formerly OQ-35); the public website-login wording stays broad until TM/SP-10 passes and an independent review confirms the fill pinning (roadmap, ADR 0042; PD-34 (c)); PD-34 (a) and (b) wait for passkey support (PD-45 (c)) |
| 9, 16 (Chrome Web Store, builds from source) | [OQ-36](../product/PRD.md#21-open-questions), closed as moot (PD-48: no extension in the first release) |
| 10 (FR-31 counted entries) | Decided as [PD-36](../product/PRD.md#0-how-to-read-this-document) (formerly OQ-38) |
| 11, 12 (PD-18 readings, re-issue without copy 2) | Decided as [PD-37](../product/PRD.md#0-how-to-read-this-document) (formerly OQ-39) |
| 13 (PD-05 with no Touch ID hardware) | Decided as [PD-40](../product/PRD.md#0-how-to-read-this-document) (formerly OQ-42): immediate uncounted refusal (4.3) |
| 15 (platform floor) | Decided as [PD-30](../product/PRD.md#0-how-to-read-this-document) (formerly OQ-31) |
| 19 (Touch ID on owner value edits) | Decided as [PD-33](../product/PRD.md#0-how-to-read-this-document) (formerly OQ-34) |
