# Security Architecture

**Status:** integrated design, design phase only, 2026-12-07; amended 2026-12-08 for PD-45 (v1 cut list: no device code, slot L, break-glass or 24-hour re-enrolment wait, and no passkey sign-in in the first release); amended 2026-12-08 for PD-46 (zero budget, ADR 0042: spikes and Touch ID tests on the founder's Mac in a separate test account, free CI, an internal cryptography review in place of the external one, and no paid security assessment); amended 2026-12-08 for PD-47 (no paid Apple Developer account, ADR 0043: app and installer ad hoc signed with the hardened runtime and not notarized, no Developer ID and no Team ID; published SHA-256 checksums and build-from-source steps; key confinement and peer admission without a Team ID gated by spikes F1/SP-14 and F1/SP-15). Nothing here has been built or run. **Owner:** Principal Software Architect (integrator). **Approver:** CTO.

**What this document is.** The security view of the architecture in [../architecture/SYSTEM_ARCHITECTURE.md](../architecture/SYSTEM_ARCHITECTURE.md) (cited as `SA` with a section number). It states trust boundaries, peer identities, the authorization model, the cryptographic design, memory hygiene, privilege separation, supply chain and update controls, logging, the claims the product may and must not make, and how each control is verified. It follows the same sources and conventions as SA: CTO rulings on F1 to F5 are final, red-team changes apply unless a ruling says otherwise, founder escalations E-1 to E-8 were answered on 2026-12-07 through the PRD register (PD-29 to PD-43), except E-6 and E-8, which are OQ-36 and still marked "pending founder confirmation", and spike IDs are always qualified (`F1/SP-n`, `F2/S-n`, `F3/Sn`, `F4/Sn`, `F5/SP-n`, `TM/SP-nn`, `SA/S-n`). Threat IDs (`T-nnn`), assets (`AS-nn`), boundaries (`TB-nn`) and invariants (`INV-nn`) are from [THREAT_MODEL.md](THREAT_MODEL.md) version 2 (cited `TM`). Review findings closed here are cited by their IDs in `docs/architecture/review/` (`SEC-nn` from the security review, written "review SEC-nn" where a PRD `SEC-nn` could be meant; `IND-nn`; `FND-nn` integrator findings).

**No custom cryptography.** Every primitive is standard and comes from Apple's frameworks, SQLCipher, the Argon2 reference implementation or the reference age binary. The compositions (nested slot wrap, approval statement, backup manifest and names; the device-code slot is not in the first release, PD-45) are protocol design built from those primitives. Each is checked against test vectors from independent implementations and given an internal adversarial review before build; a blocking finding blocks build and release (5.7, ADR 0042).

---

## 1. Security goals and invariants

The design must keep threat model invariants INV-01 to INV-08 true. Restated briefly with the mechanism that holds each:

| Invariant | Mechanism |
|---|---|
| INV-01 No value leaves the core except through a permitted path | Check order (4.3), egress built from parts (SA 4.9.1), scrubbing, SSH sign rules, fill at the exact recorded host, labelled hand-over, owner view with Touch ID |
| INV-02 Only a fresh Secure Enclave signature over a core statement approves | Approval statement (5.4), signatures accepted only on `<id>.owner`, single use by `request_id` |
| INV-03 No agent-facing request changes policy, clears versions, edits the log or lifts a cut-off | Listener separation (3), operation sets per listener (SA 4.1), no such operations exist on agent faces |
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
| TB-01 | Internet to the Mac | TLS with system roots; host from the owner record; exactly one injected header, named from an allowlist (4.8); no vault certificate in system trust (PD-25, SEC-21) | Strong for transport. Private-address blocking is a pre-request check on URLSession and a dial-time pin only on the fallback engine (SA 4.9). |
| TB-02 | Owner account to the core account | Kernel uid checks on signals, task ports and files; XPC per-message code-signing requirement, pinned without a Team ID in the first release (PD-47, F1/SP-15); `euid` equal to the enrolled owner; socket node ACL plus `getpeereid` | Strong against non-root owner processes, conditional on TM/SP-01 (Full Disk Access), F3/S3 and F1/SP-15. None against root (TB-06). |
| TB-03 | Other owner-account code to the vault app | Hardened runtime, library validation, no `get-task-allow`, keychain access group (none without a Team ID in the first release: key confinement is decided by F1/SP-14, PD-47), no scripted input channels, app bundle root-owned outside `/Applications` | Soft: same uid. F1/SP-7 and F1/SP-15 must show attach and injection fail. Screen control is not stopped (PD-23). |
| TB-04 | Vault app to Secure Enclave and sensor | `biometryCurrentSet` plus `privateKeyUsage`; fresh context, reuse 0, no fallback | Proves a currently enrolled finger touched. Proves nothing about what the owner read. |
| TB-05 | Core to parser helper | Separate role account (uid separation), sandbox, zero rlimits, socket reachable only by the core account, hostile-reply decoding in the core | Uid separation blocks file access to `data/` and signals to the core even if the sandbox fails. Network denial depends on the sandbox (SA/S-2). |
| TB-06 | Root or admin to everything | Nothing | Stated limit (section 11). |
| TB-07 | Mac to off-Mac storage | age to a recipient derived from the recovery key; manifest HMAC; names bound to manifests; ciphertext hashes recorded | Confidentiality and forgery resistance. No availability: any owner process can delete copy 1. |
| TB-08 | What the owner sees to what is real | Popup rendered only from core statement bytes with fixed templates and text rules; 4-character code in the Touch ID reason | Weak by nature against look-alike windows and screen control. |
| TB-09 | Release infrastructure to every Mac | Offline keys, published SHA-256 checksums, attestations, reproducible builds, floors (section 8); no Developer ID or notarization in the first release (PD-47) | Single point of total compromise if keys leak. With no notarization and no Developer ID, macOS shows no project signer, so a substituted download is caught only by an owner who checks the checksum or the attestations (T-119). |
| TB-10 | Other local accounts to the core | `euid` check on XPC; socket ACL and `getpeereid` | Strong if implemented (F1/SP-5, F3/S4, F3/S9). |
| TB-11 | Web page script to extension and browser | Chromium isolation; isolated-world fill; origin re-check before writing | Holds against pages, not against an agent that drives the browser or runs the host itself. |
| TB-12 (new) | Core to age child | Signature and pinned hash check before exec; recipient by descriptor; one-stanza header check; HMAC verify before parsing decrypted output | The child runs with core-account file access while it parses a hostile file at restore (residual, section 13). |
| TB-13 (new) | Chrome Web Store to the extension | Verified uploads with an offline publisher key; reproducible extension builds with published hashes; extension only in the agent's browser profile | Outside the `.pkg` train and the floors. A hijacked publisher account reaches every profile where the extension is installed. |
| TB-14 (from TM) | Between helper jobs | Separate processes, one job per process; sandbox; hardened runtime | **Weak.** All jobs share the helper uid, so isolation between a compromised job and other sessions' jobs rests on the sandbox and hardened runtime, not on uid rules (T-096, TM/SP-28). |

---

## 3. Identities and authentication per peer

| Peer | How it is identified | What that proves | What it does not prove |
|---|---|---|---|
| Owner app on `<id>.owner` | Code-signing requirement pinned without a Team ID (for example the code directory hash recorded at install and at each update from the single package, ADR 0002, plus the identifier; PD-47, F1/SP-15; it replaces the Developer ID designated requirement until a paid account exists), build at or above the peer floor, hardened runtime, no `get-task-allow`, protocol range, `euid` equals enrolled owner (SA 4.1) | A genuine, current vault app from the installed release, running as the owner, if F1/SP-15 passes | That the owner is looking at it, or that it is not being driven by a screen-controlling agent |
| Approval | ECDSA P-256 signature from the pinned approval key over core-stored statement bytes | A currently enrolled finger touched the sensor while the genuine app (or a build carrying the access group; without a Team ID, any build the key confinement admits, decided by F1/SP-14, PD-47) asked | What the owner read (TB-08); see access-group limits below |
| `vault` shim and CLI on `<id>.agent` | Same rule with the CLI requirement | A genuine vault binary running as the owner | Which agent is behind it (R1 S6). Any owner process can run it. |
| Native host on `<id>.fill` | Same rule with the host requirement; reported parent program | A genuine host binary running as the owner | That the browser or the extension is on the other end (F4 RT-2) |
| ssh-agent client | Node ACL and `getpeereid` uid equals owner; ancestry walk for labels | An owner-uid process | Anything about which program (labels only) |
| SSH server | `session-bind` signature verified by the core against a recorded host key | The server holds the recorded host key for this session | That the recorded key was right if recorded "on first connection" (labelled weak) |
| Upstream API host | TLS certificate for the owner-recorded exact host | Transport to that host | That the host does not echo or misuse the key (T-037, T-038) |
| Parser helper | Socket reachable only by the core account; `getpeereid` returns the helper account uid; launchd starts only the pinned binary | The peer is the helper process launchd started | That its replies are honest: every reply is decoded as hostile and re-checked |
| Core, as seen by clients | Clients connect with the privileged option and pin the core's requirement; the helper checks `getpeereid` equals the core account | The genuine core | Nothing more needed |
| Agent session | Root (pid, start time) from kernel facts; nearest non-shell, non-wrapper ancestor | A label for honest agents | A boundary (PD-03). Shown "as reported by macOS" (FR-12 wording change, decided as PD-35 (b), formerly OQ-37). |
| Owner at enrolment | Trust on first use while `uninitialized`, on `<id>.owner` only; owner uid bound when Touch ID enrolment completes | The person at the Mac during setup | Anything if the Mac was already compromised at install (no app attestation on macOS, T-095) |
| Owner at re-enrolment | Only through a restore from backup with the recovery key on this Mac, which enrols new Touch ID keys and rotates every key (4.9, SA 6.16, PD-45); no device code, no wait | Possession of the recovery key and a finger the Mac accepts at enrolment | That an agent did not phish the recovery key while it was typed on this Mac (F1 RT-3, T-060); that the person is the owner if the recovery key was kept with the Mac (T-088) |

**Access-group limits (F1 RT-1, RT-5).** The keychain access group admits every build the team ever signed with it, including same-team Apple Development builds on registered team devices. The peer floor stops old builds at the core, but not as local decrypt or signing oracles. Mitigations: access-group versioning on security releases (SA 6.3 step 9), development certificates never on Macs that run a production vault (section 8), and the conditional ratings in section 11.

**First release without a Team ID (PD-47, ADR 0043).** There is no paid Apple Developer account, so no Team ID access group and no same-team development builds. Whether the Touch ID bound Secure Enclave keys stay usable only by the genuine ad hoc signed app, and how an old build's keys are retired, is decided by gate spike F1/SP-14; whether the core admits only the genuine peers through requirements pinned without a Team ID is decided by gate spike F1/SP-15. Until they pass, the access-group and Developer ID text in this document is not a design to build on, and the claims that rest on it are conditioned on them (section 11). If either fails, dependent work stops and the founder chooses between paying for the account and shipping with that guard weaker, stated in 11.2; there is no silent fallback.

---

## 4. Authorization model

### 4.1 Guard levels

| Level | Agent lookup | Use | Change | Hand-over |
|---|---|---|---|---|
| Free | Name and level | Without the owner, also with the screen locked (FR-08, FR-09); passkey sign-in, when passkey support ships (not in the first release, PD-45 (c)), still needs Touch ID (C-1, PD-22) | Vault-generated: no popup; agent-typed: Touch ID popup (PD-08) | Only if the owner switched it on; no popup |
| Ask | Name and level | Needs a live grant for (session, secret, purpose) from a signed approval (PD-02) | Generated: single-use `change_generated` grant; typed: Touch ID popup bound to the value | Only if switched on; popup says the agent receives the value |
| Never | Invisible: identical to an empty place (PD-10) | Never | Refused as `nothing_available` | Never |

No mode, switch or setting turns checks off (FR-06). Cards, notes and identities are Never with no agent path (PD-12). RSA SSH keys are owner-only.

### 4.2 Grants

- **Created** only when the core verifies a signature over a statement it minted, stored and has not consumed (F1 6.4).
- **Scope:** one session, one secret, one purpose (`use`, `handover`, `change_generated`). A use grant never covers a hand-over or a change (PD-08, PD-11).
- **Lifetime:** the earlier of session end and 3,600 seconds on `mach_continuous_time` from verification (PD-02, AC-41); a screen lock does not end a grant (PD-29); ended early by any vault lock and by any change to that secret's policy or value: guard level, hand-over switch, place, injected header or prefix, fill hosts or match mode, recorded host keys, an owner value change, a version restore or deletion (review SEC-10); SA 6.20 ends grants on every owner item action except `add_item`. Owner tightening therefore takes effect at once. Every hand-over re-reads the hand-over switch at check step 7 (SA 4.4), whatever grant exists.
- **Delivery binding (fills):** a grant for an Ask website login is also bound to the fill channel pinned when the grant is created (4.7).
- **Storage:** memory only. A core restart drops all grants; the vault is locked anyway.
- **Limit stated:** any process in the session's tree can use the grant for its lifetime (T-016, PD-03).

### 4.3 Check order

SA 4.4 is normative: transport, rate and capacity, syntax, lock, visibility, place, level and grant, log before act, execute. Steps before visibility never depend on vault contents. Every face uses the same order.

**Immediate Ask refusals (PD-29, PD-40).** Two refusals are decided at the level and grant step (SA 4.4 step 7), after visibility. A Never or unknown secret has already received `nothing_available` at the visibility step and never reaches them, so they apply only to Ask secrets, whose names and levels agents can already learn (PD-10), and by design they do not change the Never-versus-empty answer (PD-10; tested by F4/S7 and F5/SP-2, section 12).

- **`owner_away` (PD-29).** An Ask request made while the screen is locked, from a session with no live grant for that secret, is refused at once: no popup, not counted toward the cut-off. The agent may ask again after the owner unlocks. Stated limit: the refusal tells an agent that the owner is away (T-114).
- **`touch_id_unavailable` with no Touch ID hardware (PD-40).** When the app reports no biometric hardware at all, an Ask request is refused at once: no popup, not counted toward the cut-off (T-115). When Touch ID exists but is temporarily unavailable, PD-05 applies as written: the popup waits, ends without a yes and counts.
- Both use the fixed-width reason-code field of a refusal entry (ADR 0014, 10).

### 4.4 Owner actions (PD-06)

Each owner action is started in the vault window and approved by one Touch ID over a statement whose `kind` names exactly that change; one fingerprint approves one change, never a window.

| Kind | Widens agent power, removes undo or log, or changes recovery? |
|---|---|
| `lower_guard_level`, `enable_handover`, `confirm_place` (agent-supplied or imported), `record_host_key`, `set_fill_hosts`, `enable_base_domain_fill`, `enable_nonconsole_free` | Widens |
| `clear_versions`, `clear_log_archive` | Removes undo or log |
| `change_backup_place`, `reissue_recovery_key`, `reissue_device_code`, `rotate_device_keys`, `accept_older_vault`, `restore_backup` | Changes recovery |
| `resume_popups`, `raise_write_limit` | Widens (lifts a cut-off or limit) |
| `view_value`, `copy_value` | Each time, no grace (PD-13) |
| `acknowledge_biometry_change` | Retained only as a diagnostic acknowledgement; under `biometryCurrentSet` a finger change already invalidates the keys |
| `set_place` (any change to an owner-set API host, website host list or SSH host), `set_injection` (injected header name or prefix, rules in 4.8) | Widens: changes where or how agents can send a secret (PD-06 as written; review SEC-02) |
| `delete_item` | Removes undo (PD-06 as written). Leaves a tombstone as `clear_versions` does; log references are kept; the product says "cleared", never "erased" (F5 RT-16) |
| `owner_set_value` | The owner's own replacement of a value in the vault window. Keeps undo and widens nothing, but closes the credential-swap path for an agent driving the window (T-055, T-011). Extends PD-06, decided as PD-33 (formerly OQ-34; review SEC-02 item 4) |
| `restore_version` | Makes an earlier version current by appending a copy of it; follows the `owner_set_value` rule (PD-33; SA 6.20, ADR 0037) |
| `uninstall_remove_all` | Removes the vault on this Mac (crypto-erase before the uninstall tool runs; SA 6.19, ADR 0034). Backups are untouched |
| `verify_backup` | Optional owner-started restore drill; the recovery key is typed, nothing changes (SA 5.4, REL-04) |

For `set_place`, `set_injection` and `owner_set_value` the statement binds the change itself: the old and new place or header as trusted fields, and for a value `operation_digest` = HMAC(K_opd, value) as for `agent_typed_change` (SA 6.6). The app shows the same digest code it signs, so a window-driving agent cannot swap the change between display and touch. Creating an item by hand needs no Touch ID, because new items start at Ask. The full owner item flow, including `add_item` and `edit_item` (no Touch ID, nothing widened) and `restore_version` (Touch ID, carries over the agent-exposed flag), is designed under IND-02 in SA 6.20 (Owner secret management); this table and that one use the same kind names.

Read-only views need no Touch ID. Raising security (setting Never, switching hand-over off) needs none either (PD-06 covers only widening). Agent kinds are `use`, `handover`, `change_generated`, `agent_typed_change`, `passkey_signin` (`passkey_signin` is unused in the first release: no passkey sign-in until passkey support ships, PD-45 (c)).

### 4.5 What agents can never do

No agent face accepts a signature, an owner action, a guard-level, place, label or hand-over change, a delete, a log edit, a cut-off resume or any setting change (FR-29, AG-10, INV-03). These operations do not exist on `<id>.agent`, `<id>.fill`, the SSH socket or the gateway. An Accessibility agent can still drive the genuine app's window, leaving the Touch ID sheet as the only barrier (F1 RT-11; stated in section 11). Because every edit that changes a place, an injected header, a value or deletes an item is an owner action (4.4), a window-driving agent needs the owner's touch for each one; it cannot complete any of them alone.

### 4.6 Rate and growth limits

| Limit | Value (starting) | Source |
|---|---|---|
| Refusals per connection | 10 per second, then `rate_limited` | TM 11.2 |
| Distinct refusal rows | 50 per second vault-wide, then counted per (reported program, reason class) with no target in the key | SA 5.5, REL-12 |
| Uses (`http_request`, fill, SSH sign, hand-over; passkey when it ships, PD-45 (c)), charged by kind, never by outcome | Token buckets: session refill 2 per second, burst 100; vault refill 5 per second, burst 200; then `rate_limited` | SA 4.4, REL-05 |
| Egress | 8 in flight per session, 32 vault-wide, then `vault_busy`; request body 1 MiB; 55-second total and 20-second idle deadline | SA 4.9.1, REL-09 |
| Fills | 30 per session per hour, 120 vault-wide per hour | F4 RT-3 |
| Open popup requests | 3 per session, 64 vault-wide | F4 RT-7, SA 7.3 |
| Helper processes | 8 per session, 32 vault-wide | F2 RT-7 |
| Agent writes | L-1 64 KiB per value; L-2 200 per 24 hours; L-3 5,000 records or 32 MiB retained | TM 11.1 |
| Agent-caused backups | Encrypted change delta within 60 seconds; full snapshot at most daily and on owner changes (replaces the F5 RT-14 cap); final cadence after F5/SP-3 | CTO ruling DP-10, SA 5.4 |
| SSH signs | 8 per connection | F4 6.7.2 |
| Break-glass attempts | Not in the first release: there is no break-glass (PD-45 (a)) | F1 6.6 |
| Break-glass uses | Not in the first release: there is no break-glass (PD-45 (a)) | Review SEC-09, CTO ruling |
| Re-enrolment when the biometry domain state changed | No wait in the first release: new keys come only from a restore from backup with the recovery key (4.9, PD-45 (b)) | IND-04, CTO ruling, PD-45 |
| Bitwarden passphrase attempts | 1, 2, 4 seconds, capped at one minute | F5 6.8 |

Raising a limit is an owner action. After the Touch ID keys are invalidated or missing, no setting opens a path to new keys other than a restore from backup (4.9). Reaching one produces a vault-window notice, not an alert (FR-19; decided as PD-38, formerly OQ-40). The agent write limit numbers stay provisional until F5/SP-3 (PD-38).

### 4.7 Fill channel binding for Ask logins (review SEC-01)

The fill channel is agent-reachable (TB-11, SA 4.8.1): any owner process can start the genuine `vault-nmhost` by hand and kill the browser-spawned host. Free logins stay exposed by design (T-046, T-053). For an Ask website login and its live code the core adds:

1. **Pinned at grant time (SA 4.8, SA-D18).** When the grant is created, the core records the set of qualifying channels connected at that moment: channels whose host's reported parent is a signed, supported browser binary (code identity checked against a fixed list of browser Team IDs and identifiers; the same parent check SA 4.8.3 defines for passkey sign-in; passkey sign-in is out of the first release, PD-45, but this check is in force for Ask fill). The pin identifies the parent browser process (pid plus start time), not the native-messaging port, so an MV3 service-worker restart that reconnects the same browser process keeps the pin.
2. **Delivery only to the pinned set.** `locate` and `fill` for that grant go only to channels in the pinned set. A channel whose parent is another process, an unsupported program or an unsigned binary never receives an Ask value, even when it is the only one connected. A channel that connects after the grant is not in the set.
3. **Refusal.** Otherwise the reply is `browser_not_connected` (SA 4.12), and the log records the refused channel's reported parent. If no qualifying channel was connected when the grant was created, the grant cannot be used for fill; the agent connects the browser and asks again.
4. **Visible delivery.** The popup for a login names the browser the value will go to, as reported, and the vault-window log entry for each Ask fill names the delivering channel's reported parent.

Residual, stated: the parent check is reported and racy (SA 3.6); a process already connected as a qualifying channel when the owner approved, or one that launches a real browser binary as the host's parent (T-109), is pinned with it. The fix moves the attack from "any process, any time" to "a process in place before the approval that impersonates a browser parent", so the claim wording in 11.1 is needed either way. The review also proposed refusing whenever the set of connected channels changed at all since the grant; pinning to the browser process gives the same protection against a later rogue channel without breaking fills on a reconnect, so it is not adopted.

### 4.8 Injected header and prefix (review SEC-07)

The header and prefix an agent suggests in `create_secret` are constrained, because the drop list in SA 4.9.1 removes agent copies of a name and then injects the recorded one.

- **Header name, allowlist (case-insensitive):** `Authorization`; any name matching `^X-[A-Za-z0-9-]{1,48}$` except `X-Forwarded-*`, `X-Real-IP` and `X-Original-*`; or a name on a reviewed list of vendor API-key headers shipped with each release. The pattern alone would refuse real APIs that use other names (for example GitLab `PRIVATE-TOKEN` and Azure `api-key`, from memory, UNVERIFIED), which would push those keys to hand-over; the shipped list keeps allowlist semantics without that cost. Every entry on the list has a named reviewer.
- **Always refused**, list or not: framing and hop-by-hop headers, `Host`, `Cookie`, `Referer`, `User-Agent`, `Origin`, `Forwarded`, `Via`.
- **Prefix:** printable ASCII (0x20 to 0x7E), no control characters, at most 32 bytes.
- **Where checked:** when the place is recorded and again at every injection.
- **Shown to the owner:** header and prefix appear in the `confirm_place` statement as agent-written fields; owner changes use `set_injection` (4.4).
- **Tests:** the cases go into the `F4/S2` corpus.

### 4.9 Touch ID outage, re-enrolment and logout lock (review SEC-08; PD-45)

Amended 2026-12-08 (PD-45, ADR 0010 option 3). The first release has no device code, no slot L, no break-glass and no 24-hour re-enrolment wait; the `unlocked_breakglass` state does not exist. The earlier text of this section (real-outage gate, 3-use limit, device-code re-issue, re-enrolment wait; review SEC-09, IND-04, PD-31) is superseded for the first release. The device code and break-glass are later items (V1_CUT_LIST item 7) and return only through a new ADR; the wait is dropped with them (item 8).

**Touch ID outage (PD-45 (a), (d)).**

- When Touch ID cannot unlock (a LocalAuthentication error meaning biometry cannot be used, or Secure Enclave keys missing or invalidated), the vault stays `locked`, Free included, until a Touch ID unlock succeeds (for example after pairing a Magic Keyboard with Touch ID), or, when the keys are missing or invalidated, the owner restores from backup with the recovery key (SA 6.16). A restore enrols new Touch ID keys, so it needs working Touch ID hardware: with a dead sensor and no Touch ID keyboard, the vault stays locked. No paper-secret path is offered in the vault window or in any agent reply.
- An unplugged or unpaired Touch ID keyboard is Touch ID temporarily unavailable (PD-05, PD-40); there is no separate state.
- Consequence, stated to the owner: while Touch ID cannot unlock, agents get nothing, Free included.
- Residual: an agent that deletes keychain items (T-081) or induces an outage (T-100) stops Free until Touch ID returns or the owner restores. It gains no secret from the outage, but a forced restore is a recovery-key typing event on this Mac (T-060, F1 RT-3). `F1/SP-13` checks that an agent cannot induce an outage without the administrator password; `F1/SP-8` covers keychain deletion.

**Re-enrolment only by restore (PD-45 (b)).**

- After a fingerprint change (`biometryCurrentSet` invalidation) or when the Touch ID keys are missing, new keys come only from a restore from backup with the recovery key on this Mac (SA 6.14, 6.16). The restore rotates every key and prints a new recovery key (5.3). There is no wait and no local recovery-key slot (SA-D4 stands).
- Against T-099: a thief with the Mac and the login password who adds a finger invalidates the keys, so Ask, view and copy stay closed (T-087), and without the recovery key he cannot re-enrol.
- Stated costs, accepted by the founder (PD-45): any fingerprint change means a restore; the recovery key is typed on this Mac in that rare event (F1 RT-3 residual).

**Logout lock pinned to the session's `loginwindow` (SEC-08).** At unlock the core pins the owner's session `loginwindow` by pid and start time: the owner-uid process at the system `loginwindow` path whose parent is launchd and whose start time precedes the app's launch. The vault locks when that pinned process exits. Another process at the same path, for example a copy started with `POSIX_SPAWN_START_SUSPENDED`, never keeps the vault unlocked. `SA/S-1` adds the suspended-spawn case and the pinned rule. If `SA/S-1` fails, the pre-approved fallback is the minimal root session watcher (FND-01).

### 4.10 Setup controls (review SEC-03, T-090, T-021)

**Quiet setup (SEC-03).** SA 6.2 hand step 4 (recovery: RK shown and typed back; no device code in the first release, PD-45) and hand step 5 (Bitwarden passphrase shown and typed, and the Bitwarden master password if Bitwarden's export dialog asks for it, UNVERIFIED for the current release) run as a quiet phase:

1. **Order.** Both hand steps finish before the agent's part of setup (SA 6.2), and the quiet phase starts before Touch ID enrolment (SA 6.2, "Quiet phase starts"). Setup tells the owner to finish them before giving any agent host Screen Recording, Accessibility or Input Monitoring.
2. **Agent hosts quit.** Before RK or the passphrase is shown, the app lists running owner processes that match a shipped list of known agent hosts, terminals and automation apps and asks the owner to quit them. It does not show the secret while any still runs, unless the owner explicitly overrides. The override is logged with the names of the processes still running.
3. **Stated limit on the screen.** Detection is best effort: an unknown or renamed program is not found.
4. **Export file.** After a successful import the app moves the export file to the Trash itself (the owner chose the file and it is already open) and reminds the owner to empty the Trash. It shows the imported item counts by type so the owner can compare them with Bitwarden's own count; a swapped file stands out.

**Owner-setup checks (T-090).** At setup and on the status page (SA 10) the app checks and warns; it never blocks:

- **Automatic login:** on means the conditional hand step (SA 6.2, environment checks).
- **Touch ID for sudo:** `pam_tid.so` in `/etc/pam.d/sudo_local` or `/etc/pam.d/sudo`. That a non-admin process can read these files on stock macOS is UNVERIFIED (TM/SP-25 case).
- **Broad privacy grants:** known agent hosts, terminals or IDEs holding Full Disk Access, Accessibility, Input Monitoring or Screen Recording. Whether an app without Full Disk Access can read other apps' grants is UNVERIFIED and likely not (the system TCC database is protected); TM/SP-25 decides. If it cannot, the screen gives fixed guidance with a button that opens the matching System Settings pane instead of a check.
- Each result is logged.

**Approval volume after import (T-021).**

- Guided sorting is the first step of the first session after import: the vault window walks the owner through moving imported items into Free, Ask and Never, grouped by type and place. The owner can defer it; the status page shows it as unfinished until done.
- The status page shows, per reported program per day, the number of approved, denied and unanswered popups, so a slow drip of requests from one program becomes visible.

---

## 5. Cryptographic design

### 5.1 Algorithms and libraries

| Use | Algorithm | Library | Notes |
|---|---|---|---|
| All random secrets, ids, nonces, tokens, generated passwords | System CSPRNG | `SecRandomCopyBytes`, CryptoKit | Passwords by rejection sampling over the allowed alphabet |
| Key derivation | HKDF-SHA256 | CryptoKit | One published label registry (SA 5.2) with test vectors |
| Slot D inner layer | ChaCha20-Poly1305, AAD vault id ‖ epoch | CryptoKit `ChaChaPoly` | Inner key rotated at every unlock (F1 C2) |
| Slot D outer layer | ECIES `eciesEncryptionCofactorX963SHA256AESGCM` to the Secure Enclave unlock key | Security framework | Fallback if F1/SP-3 fails: HPKE `P256_SHA256_AES_GCM_256`, base mode, info `vault/slot-D/v1` ‖ vault id |
| Slot L | HPKE base mode, `DHKEM(X25519, HKDF-SHA256)`, `HKDF-SHA256`, `ChaCha20-Poly1305`, info `vault/slot-L/v1` ‖ vault id, AAD slot epoch; recipient key derived from the device code by HKDF | CryptoKit HPKE | Not in the first release (PD-45): no device code, so no slot L and no review item; returns only with a new ADR (SA 5.2) |
| Approval signature | ECDSA P-256 with SHA-256, DER | Security framework (sign, Secure Enclave); CryptoKit `P256.Signing` (verify) | Consumed by `request_id`, never by signature hash (malleability, R2 C5) |
| Approval statement encoding | Deterministic CBOR (RFC 8949 4.2.1), fixed array, domain prefix `VAULT-APPROVAL\x00` | Our encoder (encode only; the core never decodes statements) | Format in F1 6.4 |
| Database pages | SQLCipher 4.21.x defaults (AES-256 page encryption with HMAC-SHA512 page authentication), raw 256-bit key | SQLCipher, Common Crypto provider | Runtime guard on every open (F5 RT-11) |
| Values | ChaCha20-Poly1305 per version, random 12-byte nonce, AAD `item-payload/v1` ‖ vault id ‖ item id ‖ version id | CryptoKit | Format byte `0x01` |
| K_val wrap in manifests | ChaCha20-Poly1305 under K_bk | CryptoKit | F5 RT-8 |
| Log chain | SHA-256 over `log-entry/v1` ‖ previous hash ‖ fields | CryptoKit | |
| Manifest, names, operation digest | HMAC-SHA256 under K_auth, K_name, K_opd | CryptoKit | Domain labels `backup-manifest/v1`, `backup-name/v1` |
| Trust anchors and policy rows | HMAC-SHA256 under K_anchor | CryptoKit | Label `anchor-mac/v1` (5.8) |
| Backup encryption | age v1, `mlkem768x25519` recipient (HPKE with ML-KEM-768 plus X25519 per draft-ietf-hpke-pq-03, as frozen in the age spec), STREAM payload | Pinned reference age binary (Go) | One recipient per file; no mixing with classical recipients |
| SSH signing | Ed25519; ECDSA P-256, P-384, P-521 | CryptoKit | RSA owner-only (F2 ruling) |
| Passkey assertions | ES256 (ECDSA P-256) | CryptoKit | Software keys sealed as values. Not used in the first release: imported passkey items stay owner-only and unused until passkey support ships (PD-45 (c)) |
| TOTP | HMAC-SHA1, SHA-256 or SHA-512 per RFC 6238 parameters | CryptoKit HMAC | |
| Bitwarden import | PBKDF2-HMAC-SHA256 or Argon2id v0x13; HKDF-Expand; HMAC-SHA256 then AES-256-CBC | CommonCrypto, Argon2 reference (C) | Runs in the helper only |
| Update manifest | Ed25519 | CryptoKit, in the core, over the raw manifest bytes before any parsing (CTO ruling DP-3, ADR 0041) | |
| Transport | TLS with system trust | URLSession or Network.framework | No vault certificate in system trust |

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

The statement format is F1 6.4 (fixed CBOR array, 17 positions, `format` 1), minted by the core at display time, stored under `request_id`, sent only to the app, signed only on an explicit yes, verified against the stored bytes, consumed once. The nonce never reaches agents and is never logged. Popup rules (F1 RT-7, F1 RT-11):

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
- Crockford base32 decoding for RK per F5 6.1 (O to 0; I and L to 1; reject U and any other character; exactly 26 symbols; top 6 bits zero).
- Every derivation from MK includes the vault id (NFR-06). Derivations from the recovery key (backup identity seed, K_auth, K_bk) use the constant salt `recovery-salt/v1` and omit it on purpose, because a new Mac must derive them from the recovery key alone (SA 5.1, 5.2; IND-13).

### 5.6 What is not done

No custom primitives; no password-based KDF for the database (raw key); no compression before encryption; no Secure Enclave-signed log checkpoints in v1 (R5 C8); no system-trust CA; no keys in files in the owner's account (Secure Enclave keys are keychain items, never blobs, F1 6.2).

### 5.7 Review gate

An internal adversarial review, recorded in the CTO worklog, covers before build: the nested slot D wrap and epoch rotation, the approval statement and its consumption rules, the key hierarchy and label registry, the value record format, the manifest, name tags and supersession markers, the K_val wrap, the anchor MAC (5.8), and the age usage (F1 RT-8, F5/SP-11). Each composition is documented with test vectors checked against independent implementations. This replaces the independent cryptographer of ADR 0033 (ADR 0042, PD-46); F5/SP-11 is now this internal review pass. The review with no blocking finding is an M1 entry gate, and a blocking finding blocks build and release. The no-custom-cryptography rule of ADR 0033 stands. An independent review is a roadmap item after the first release works (ADR 0042).

**Slot L is not in the first release (PD-45).** There is no device code, so slot L is not built and is not part of this review (ADR 0010 option 3, ADR 0033). It returns only through a new ADR if break-glass is added later; the earlier design, kept for that case, follows. **Slot L was a gate with a decided fallback (FND-05).** Slot L derives an X25519 key from the paper code with HKDF and seals MK with HPKE, so rotation can rewrite the slot without the owner typing the code. No primitive is custom, but the composition is new. It passes only with the `SA/S-4` test vectors and the review above. If the reviewer rejects it, slot L becomes a ChaCha20-Poly1305 wrap of MK under a key derived from the code by HKDF, which the core can produce only while it holds the typed code. Every MK rotation (recovery, re-issue, restore) then issues a new device code that the owner prints and types back, instead of re-wrapping slot L silently (the 5.3 row "slot L re-wrapped, code unchanged" becomes "re-issue"). That costs one more paper ceremony per rotation and changes nothing else.

### 5.8 Anchor MAC (review SEC-05)

SQLCipher page HMACs give no freshness: `K_db` changes only with MK, so old pages written back still verify. An attacker with write access to `data/` (root, or Full Disk Access if TM/SP-01 fails) could replay only the pages holding one item's policy row, for example to make a Never secret Free again, without touching the log. The F1 ruling asked for core trust anchors MAC'd under a VMK-derived key; this is that MAC.

- **Key:** K_anchor = HKDF(MK, vault id, `anchor-mac/v1`), in the label registry (SA 5.2).
- **What it covers:** one anchor row holds HMAC-SHA256 under K_anchor over the trust anchors (pinned public keys, peer floor, owner uid, domain-state hash, access-group version), a canonical digest of every policy row (guard levels, hand-over switches, places, injected headers and prefixes, recorded host keys, fill hosts and match modes, the Remote Login setting), and the sequence number and entry hash of the latest policy-change log entry.
- **When written:** in the same transaction as every policy change, which already writes a log entry. (The break-glass use count and the re-enrolment wait start, which this row also covered, do not exist in the first release, PD-45.)
- **When checked:** at every unlock, failing closed (relock) unless the HMAC matches, the named entry is in the verified log chain, and no later policy-change entry exists in the chain.
- **Why the policy entry, not the log head:** binding to the latest policy-change entry keeps the MAC valid between policy changes. It also catches a replay of the anchor page together with the policy pages, because the chain then holds later policy-change entries.
- **Stated residual:** a rollback of the database and the log together is the T-025 residual, detected only when a newer authenticated backup is visible.
- **Tests:** the page-replay case is added to TM/SP-26.

---

## 6. Secret hygiene in memory

- **Secret buffer type** in one small, separately reviewed module: `~Copyable`, `mlock`ed pages, `memset_s` on deinit, no `Data` or `String` conversions on the hot path (F2 6.1). The only `unsafe` code outside it is the sandbox entry call.
- **Core:** `RLIMIT_CORE` zero; hardened runtime; no `print` or `NSLog`; `Logger` with private interpolation only (F2 RT-11). VMK and subkeys wiped on lock, logout and exit. Values are unsealed only at the moment of use and wiped after.
- **Known residual copies:** URLSession and Foundation buffers on the egress path; the scrubber's encoded forms of the injected value (five forms per request); SQLCipher's page cache holds sealed payloads only. F2/S-2, extended to the scrubber (F2 RT-11), records every place a canary survives; only documented Foundation and URLSession sinks are acceptable.
- **Helper:** sees import plaintext (whole Bitwarden export) and, on the fallback engine, echoed response bytes. It exits after each job; its memory is unreachable from the owner account.
- **App:** handles the recovery key only for display and type-back (no device code in the first release, PD-45), the Bitwarden passphrase only while typing, values only for view and copy after Touch ID. Secure text fields; nothing written to disk; copy uses the concealed pasteboard type, local only, cleared after 90 seconds (PD-13). Revealed values and RK are shown in views marked not accessible to assistive technology, so Accessibility APIs cannot read them as static text, and in windows excluded from window sharing where macOS honours it (review SEC-02 item 2). Whether ScreenCaptureKit honours `NSWindow.sharingType` on macOS 15 and later is UNVERIFIED (`F1/SP-12`); no capture claim is made either way.
- **CLI:** holds a handed-over value only between receipt and `exec` of the child; wiped before waiting.
- **Statement nonces and approval state** live in core memory only.

---

## 7. Sandboxing and privilege separation

| Process | Account | Can read vault files | Holds keys | Parses agent bytes | Network | Isolation |
|---|---|---|---|---|---|---|
| `vaultd` | Core role account | Yes (`data/`) | VMK and subkeys after unlock | Our code: only XPC plist fields, fixed-layout framing, helper replies and byte-substring scrubbing, with the non-trapping reader (F2 RT-2). Apple's code: TLS, HTTP framing (URLSession, or Network.framework on the fallback) and XPC typed decoding, allowed in the core by CTO ruling DP-1; on the primary egress engine URLSession parses upstream response framing inside the core (review SEC-11) | Upstream HTTPS; one fixed-URL fetch of the signed update manifest (DP-3) | Uid separation from the owner; hardened runtime; `SpawnConstraint` |
| `vault-parse` | Helper role account | No | None | Yes, all of it | Denied by sandbox; gate `SA/S-2` and `F2/S-3`; if the sandbox cannot deny it, a packet-filter rule blocks all network for the helper uid (CTO ruling DP-9, FND-02, 13.1) | Separate uid; sandbox; zero rlimits; one job per process; jobs share one uid (TB-14) |
| `age` child | Core role account | Yes (inherited uid) | Recipient (encrypt) or identity (decrypt) | Backup files at restore | Not needed; not blocked (UNVERIFIED mechanism, F5 RT-9) | Signature and hash checked before exec; clean environment |
| `<Vault>.app` | Owner | No | Secure Enclave key references | Owner input only | None (the update manifest is fetched by the core, DP-3) | Hardened runtime; root-owned bundle; no scripted entry points |
| `vault` shim and CLI | Owner | No | None (hand-over in flight only) | MCP JSON from the agent (untrusted anyway) | None | Hardened runtime; not trusted by the core |
| `vault-nmhost` | Owner | No | None | Framing only | None | Hardened runtime; not trusted by the core |
| Extension | Browser | No | None | Page DOM | Browser | Chromium isolation |

Rules that bind all vault binaries: no writes to caller-chosen paths, no archive extraction, no updater in any agent-runnable binary (R1 8.3 item 5); no actions from launch arguments, URL schemes or Apple Events in the app (R1 8.3 item 6). Fuzzing covers the helper's parsers and the core's whole request handler including the helper-reply decoder, with a zero crash budget (F2 RT-2). Parsers are written as bytes-in, structs-out without Foundation where possible so the fuzzed code equals the shipped code; any Foundation-dependent remainder is fuzzed on macOS with the swift.org toolchain, and each parser's fuzz location is recorded (F2 RT-10). Fuzzing also runs the age binary's decrypt path against hostile backup files (FND-06).

**Upstream bytes on the primary egress engine (review SEC-11).** URLSession in the core parses response framing, and may decode compressed bodies on its own. The core therefore:

- refuses any response whose `Content-Encoding` is not identity as `unscannable_response`, matching the fallback engine;
- disables HTTP/3 where the API allows (UNVERIFIED that Alt-Svc upgrades can be fully disabled);
- is tested with a hostile-response corpus added to `F2/S-6`.

The residual is in 13.1. **Parsing rule scope (CTO ruling DP-1, IND-06):** the core may use Apple system code for TLS, HTTP framing (URLSession or Network.framework) and XPC typed decoding, and may run non-trapping byte-substring scrubbing. Every hand-written parser of agent- or upstream-supplied structured data (JSON bodies, CBOR, SSH wire, the Bitwarden export, the update manifest, the decrypted restore archive) runs in the parser helper. Bugs in Apple's parsers are an accepted residual patched by macOS updates.

**Files from backup destinations and owner-chosen files (review SEC-06).**

- **App side.** The app opens destination files and owner-chosen files (restore, import) with `O_NOFOLLOW | O_NONBLOCK`, requires a regular file by `fstat` (`S_ISREG`), and refuses a file whose size differs from the recorded size.
- **Core side.** The core re-checks `fstat` on every received descriptor and reads at most the recorded size.
- **Unlock is never held.** The rollback check at unlock (SA 5.6) runs with a timeout. A timeout or a refused file counts as a missing backup (warn, write a fresh snapshot) and never holds the move to `unlocked`.
- **Hourly re-list.** While running, the app re-lists copy 1 every hour and reports acknowledged files that have gone missing.

---

## 8. Supply chain and release controls

**Code base.**

- Swift 6 language mode; `-strict-memory-safety` for core and helper; no third-party SwiftPM plugins or macros (F2 ruling).
- Third-party code allowlist on day one: SQLCipher (vendored C), Argon2 reference (vendored C), age (Go source with vendored modules, built with `-mod=vendor`). Sparkle is not shipped (CTO ruling DP-3). Test-only: swift-crypto, for Linux tier 1 tests of modules that touch cryptography, never linked into a shipped binary (CTO ruling DP-12). Each entry has a named owner, pinned revision, written reason, second reviewer and licence check (R6 R-8, R-9). Go has no build scripts; cgo is disabled for the age build.
- SQLCipher amalgamation generated from the signed git tag on a machine with no signing credentials, committed, and regenerated by CI with a byte-for-byte comparison (F2 RT-12).
- Releases built from a git tag only, never from a tarball with generated files (R6 R-8).

**Build and signing.**

- CI: no `pull_request_target` with secrets; third-party actions pinned by commit SHA; protected release environments with required reviewers; short-lived credentials; hardware-key 2FA on every account that can publish or sign; same-day offboarding (R6 R-8).
- The Ed25519 update-manifest signing key (DP-3, ADR 0041) and the Chrome Web Store verified-upload key are held offline or on a dedicated release Mac that runs no agents (F3 6 item 7, F4 RT-9). The first release has no Developer ID certificate and no notarization credentials (PD-47, ADR 0043): the app and installer are ad hoc signed with the hardened runtime and not notarized.
- Apple Development certificates are never present on Macs that run a production vault (F1 RT-5).
- Every release: two independent CI builds of the same commit compared unsigned; unsigned hashes published with the verification procedure; GitHub artifact attestations and an SBOM per artifact (R6 R-8, TM/SP-23); SHA-256 checksums of every shipped artifact published with the attestations, together with build-from-source steps (PD-47).
- The age binary and the extension are built reproducibly in the same pipeline and their hashes published (F5 RT-9, F4 RT-9).
- Each security fix in a client binary raises the peer floor; each security fix in the app also bumps the keychain access-group version (F1 RT-1); without a Team ID, how an old build's keys are retired is decided by F1/SP-14 (PD-47).

**Licence.** AGPL-3.0 with a CLA in place before the code is public or takes an outside contribution; lawyer check (OQ-30); licence allowlist enforced in CI (PD-28, NFR-09, AC-58).

**Open-source builds (E-6, pending founder confirmation, OQ-36).** Builds from source or forks need their own Apple Developer team, profile and access group to get the same security; documentation says so (PD-23, PD-28). In the first release the official build has no Apple Developer team either (PD-47); whether an ad hoc signed build gets the key confinement and peer admission the design needs is decided by F1/SP-14 and F1/SP-15. The question stays open in OQ-36.

---

## 9. Update security

- **Channel:** every update is an ad hoc signed, not notarized `.pkg` with a published SHA-256 checksum, installed through the macOS Installer (F3 ruling, PD-47, ADR 0043). If macOS blocks it, the owner opens it once through System Settings, Privacy and Security, Open Anyway; the product never tells the owner to turn Gatekeeper off. No Sparkle (CTO ruling DP-3, IND-08, FND-08; ADR 0041 supersedes ADR 0025). The product contains no updater and no installer component of its own.
- **Notice:** the core fetches a small manifest from one fixed HTTPS URL compiled into the core (no cookies, no cache, no redirect to another host, a response cap of a few KiB, a per-request deadline, no vault data in the request, AC-38). The response is a fixed-length Ed25519 signature followed by the manifest bytes; the core verifies the signature with CryptoKit against the compiled-in public key over the raw bytes **before anything parses them**, then the helper's `manifest` job parses them (DP-1) and the core re-checks the fields by comparison (SA 3.11, 4.3). The manifest's fixed 32-byte `file_sha256` field (PD-47, ADR 0041 amendment) is new parsed input under the same decoder caps and typed errors; a manifest whose checksum is missing, of the wrong length or otherwise malformed fails closed: it is refused and no update is offered. The core pushes `notice{kind: update_available}`; the app shows no URL from the manifest and opens a compiled-in download page; the vault window warns when the newest valid manifest is older than 45 days, and the core never accepts a manifest older than the last one accepted (F3 RT-5, RT-9). A forged or malformed manifest therefore reaches no parser in the core or the app, and the app, which can use the Secure Enclave keys, parses no update input at all (closes FND-08).
- **Anti-phishing for the admin prompt (F3 RT-4, PD-47):** the app names the expected file name, size and SHA-256 checksum, carried in the signed manifest's fixed `file_sha256` field (ADR 0041 amendment), and tells the owner to check the downloaded file against the checksum before opening it and before typing the password; there is no signer Team ID to check in the first release. A stolen manifest key can name the checksum of an attacker's package, so this check rests on the manifest key (T-107, T-112); the product never raises any other admin prompt; non-security changes are batched so admin prompts stay rare.
- **Downgrade:** peer floor and core floor (SA 4.1); an older core relocks after unlock; restore raises the core floor to the writer build; bad releases are fixed forward.
- **Key hygiene across updates:** access-group version bump on security releases makes old builds' keys useless (F1 RT-1); without a Team ID, the replacement is decided by F1/SP-14 (PD-47).
- **Peer identity after an update (PD-47):** the installer records the code directory hash of each updated binary from the single package and the core pins it for peer admission (F1/SP-15, ADR 0041 amendment); this replaces any Developer ID or Team ID check on the updated binaries.
- **After install:** both daemons restart; the vault is locked until Touch ID (PD-04); old clients above the floor keep working; others get `client_outdated`.
- **Stated consequence:** PD-26's "one administrator approval" holds for install only; every update needs one more (F3 RT-4; decided as PD-32 (a), formerly OQ-33).

---

## 10. Logging and audit

- **Logged (SA 5.5):** every use, refusal (aggregated), popup and its outcome, approval and its statement hash, change, version creation and clearing, hand-over, fill, SSH sign, passkey assertion (when passkey support ships, PD-45), owner action, import, backup and restore, unlock, lock, re-enrolment (by restore, PD-45), key rotations, access-group bumps, rollback findings, app disappearances, helper failures, floor refusals, logout locks, connected browser channels with reported parents, Remote Login requests with audit session id. Added by the review fixes: the delivering channel's reported parent for every Ask fill and every channel refused under 4.7; quiet-setup overrides with the processes still running; owner-setup check results (4.10); anchor MAC failures (5.8).
- **Never logged:** values, usernames, notes, custom fields, card fields, TOTP codes, private keys, statement nonces, tokens, the recovery key, the device code, the Bitwarden passphrase, request or response bodies, header values.
- **Indistinguishability:** refusal entries are fixed-length; every lookup outcome has the same side effects on the log count and backup scheduling (F5 RT-4).
- **Integrity:** hash chain; head anchored in authenticated backup names and manifests; checked at unlock without the recovery key (F5 RT-7).
- **Limits stated:** not tamper-proof against root, the core account or a holder of the recovery key; nothing proven after the newest surviving backup; locked-period refusals lost if the core restarts before unlock; up to about an hour of log-only entries and a minute of changes lost with the Mac (E-5).
- **Agent text** is capped, marked untrusted and escaped on display (T-028).

---

## 11. Security claims

**This is the only claims list (IND-01).** Product screens, documentation and public statements are written from this section and nowhere else. [THREAT_MODEL.md](THREAT_MODEL.md) section 15 points here and keeps no list of its own. Every threat model revision ends with a diff against this section. **Reconciled with THREAT_MODEL version 2 section 15 (revision 2.7), the design reviews (security, independent), the founder decisions PD-29 to PD-43 on 2026-12-07 and PD-45, PD-46 and PD-47 on 2026-12-08**; the blueprint keeps this line current.

A claim may be made only after its condition passes and its results are published (NFR-10). Every claim carries its stated limit next to it (NFR-08). Where another document states a claim differently (SA 6.11 step 5, ADR 0024), the wording here wins and that document is corrected to match.

### 11.1 Claims we may make

| Claim | Condition | Stated limit next to it |
|---|---|---|
| No server run by the project holds, relays or can recover your secrets. | AC-38 network observation | Bitwarden keeps its copy during the phone transition (PD-01) |
| An agent cannot approve its own Ask request; approval needs a fresh Touch ID signature from a Secure Enclave key, checked by the vault core. | F1/SP-1, F1/SP-2, F1/SP-5, and, in the first release without a Team ID, F1/SP-14 and F1/SP-15 (PD-47) | Nothing about agents that control the screen (PD-23); which builds besides the genuine app can use the keys is decided by F1/SP-14 in the first release (PD-47); with a paid account, any build signed with the vault team's access group, including team development builds on team Macs, can use the keys (F1 RT-5). An approval survives a screen lock, bounded by session end or one hour; an Ask request made while the screen is locked, from a session with no live approval for that secret, is refused at once, which tells the agent that the owner is away (PD-29) |
| After any restart, logout, crash or update, the vault key does not exist on the Mac until you touch Touch ID. | F1/SP-6, F1/SP-9, F1/SP-10, SA/S-1 (with the suspended-spawn case) | Logout detection rests on the pinned session `loginwindow` (4.9, SA/S-1); if SA/S-1 shows logout cannot be detected as designed, a small root session watcher is added (PD-35 (e)); when Touch ID cannot unlock, the vault stays locked, Free included, until Touch ID works again; a restore from backup with the recovery key needs working Touch ID hardware (4.9, PD-45 (a)) |
| A copy of the vault's files is useless without this Mac's Secure Enclave and an enrolled finger. | F1/SP-3, F1/SP-6, and, in the first release without a Team ID, F1/SP-14 (PD-47) | Holds while no build carrying the access group (in the first release, no build the key confinement admits, F1/SP-14) can be used as a decrypt oracle (F1 RT-1); not against root waiting for your next touch |
| Secrets you mark Never are not available to agents through the vault, and agents cannot tell they exist. | F4/S7, F5/SP-2 indistinguishability test, and, in the first release without a Team ID, F1/SP-15 (only the genuine app reaches `<id>.owner`, PD-47) | Names of Free and Ask secrets are readable by agents (PD-10) |
| API keys used through the vault are sent only to the exact host you recorded, in one header, and the vault never returns them to the agent. | F2/S-6 (or SA/S-3), F4/S2 published (with the header allowlist cases) | An upstream can echo the key in a form the vault does not recognise (T-037); keys needing signatures or query placement are hand-over (C-5); the header name comes from an allowlist (4.8) |
| With `vault run`, the value goes to the program you start, not into the agent's replies. An agent that chooses the program can still read it; a hand-over is a disclosure. | AC-19; TM/SP-27 published | A hand-over is a disclosure to the agent, whatever the mechanism (PD-35 (c)). Hand-over is off until you switch it on with Touch ID; on Ask each hand-over needs your approval; over Remote Login, Free hand-over is off by default, while Free blind uses still work and are logged (PD-35 (d)); whether other programs on the Mac can read a child's environment is UNVERIFIED (TM/SP-27), so `--stdin` is preferred (T-102) |
| SSH keys sign logins only for servers whose host key you recorded, with clients that support OpenSSH session binding. | F4/S4 published, client list stated | "Seen on first connection" host keys are weak and labelled |
| A program running as you, without administrator rights, cannot read, change or delete the vault's files. | TM/SP-01, F3/S3, AC-56 | Wording narrows further if Full Disk Access defeats it; the separate system account does not protect against anyone with your administrator password (PD-35 (a)), and root defeats it |
| Agents cannot delete secrets, and every change keeps the earlier version until you clear it. | AC-24, AC-52; F1/SP-12 window-edit cases; in the first release without a Team ID, F1/SP-14 and F1/SP-15 (PD-47) | "Cleared", never "erased" (F5 RT-16). An agent that drives the vault window still needs your Touch ID for each delete, value change and place change (4.4), but can stage one for your touch (T-011) |
| Backups are encrypted to a key derived from your recovery key; without it, a copied backup is unreadable. | F5/SP-6, 5.7 review | The recovery key opens every surviving backup made with it, including after re-issue |
| Every request, refusal, change and approval through the vault is logged. | AC-25; TM/SP-26 (page replay) | Identical refusals within 60 seconds, and identical successful uses by the same session, of the same secret, at the same place, within one minute, are each recorded as one entry with a count; the first use is logged before it happens (PD-36); not tamper-proof; policy changes are bound to the log by the anchor MAC (5.8), but a rollback of the database and the log together is detected only when a newer backup is visible (T-025) |
| Website logins are filled for you; the vault never puts the password in its replies to the agent. | AC-20; for the narrower Ask limit, the TM/SP-10 rogue-host Ask fill case and an independent review that confirms it (roadmap, ADR 0042) | Every filled login is labelled "agent can see this". Any program on the Mac can obtain a Free website login, not only the agent driving the browser (F4 RT-3, E-5). An Ask website login goes only to the browser channel pinned when you approved (4.7); a program already posing as that browser at that moment can still receive it (T-109). Until the TM/SP-10 case passes and an independent review confirms the fill pinning (roadmap, ADR 0042), the public limit stays broad: "any program on the Mac can obtain a Free website login, and an Ask website login while any session's approval for it is live" (PD-34 (c), CTO ruling DP-8, review SEC-01). Over Remote Login, Free website fill is off by default, while Free blind uses still work and are logged (PD-35 (d)) |

### 11.2 Claims we must not make

| Claim | Why not |
|---|---|
| "Agents never see your passwords", "blind website logins" | PD-22, T-048, T-053 |
| "Protects your secrets from malware", "safe on a compromised Mac" | Free is usable by any owner program (T-001); root defeats everything (T-023) |
| "The vault knows which agent is asking", "per-agent isolation", "verified requester" | Attribution is reported (T-002); the popup names the requesting program "as reported by macOS", not "verified by the vault" (PD-35 (b), amends FR-12 and AG-07) |
| "The vault verifies which site a passkey sign-in is for" | Origin comes from an agent-reachable channel (F4 RT-2); the vault shows the site as the browser reported it and the owner's Touch ID is the only check (PD-34 (b)). The first release offers no passkey sign-in at all (PD-45 (c)); this row applies when passkey support ships |
| "Touch ID cannot be bypassed by agents that control the screen" | PD-23; F1/SP-12 informs only |
| "Free secrets are protected" | SEC-06 |
| "Tamper-proof" or "complete" log | T-031, AT-3 |
| "Backups are verified to leave your Mac" (Dropbox) | F5/SP-5; Dropbox shows "written, upload not confirmable", and iCloud only if F5/SP-5 confirms the upload signal (PD-37 (c)) |
| "Quantum-safe backups" | 130-bit recovery key; draft KEM (T-059, T-066) |
| "Secure deletion", "erased" | PD-15, F5 RT-16 |
| "One approval covers only this request" | A grant covers the session for up to an hour, and it survives a screen lock (T-016, PD-29) |
| "Community builds have the same protection" | PD-28 with PD-23 (E-6) |
| "Development builds cannot use the vault's keys" | F1 RT-5 |
| "Excluded from Time Machine, so an old vault cannot come back" | Local APFS snapshots include it for up to 24 hours (F5 RT-12) |
| "The vault always picks the newest backup on a new Mac" | F5 6.5 stated limit |
| "One administrator approval" without qualification | One per install and one per update (F3 RT-4, PD-32 (a)) |
| "A compromised parser cannot leak anything" | Network denial for the helper depends on the sandbox or the DP-9 packet-filter rule (SA/S-2); import plaintext passes through it |
| "Audited", "unhackable", "military-grade" | NFR-08 |
| "Independently audited", "externally reviewed", or any warranty of fitness or safety | No paid cryptography review or security assessment in the first release (PD-46 (c), ADR 0042). Stated limit, in the README and every public description: the project is not independently audited, comes with no warranty (AGPL-3.0 sections 15 and 16) and is used at the user's own risk (PD-46 (d)) |
| "Blind" for anything not tested on a real Mac with published results | NFR-10, PD-25 |
| "Handed-over values never reach the agent", "the value never reaches the model context" | The agent chooses the program after `--` (T-102, TM 15) |
| "Apple-notarized", "signed with a Developer ID", "verified by Apple" | The first release has no paid Apple Developer account: the app and installer are ad hoc signed with the hardened runtime and not notarized, macOS blocks the first launch, and the owner opens it once through Open Anyway (PD-47, ADR 0043) |
| "The extension is part of the signed release" | It ships through the Chrome Web Store, outside the `.pkg` train (T-103, E-8, TM 15) |
| "Gateway tokens stay out of the agent's context" (day two) | True only when the person, not the agent, runs `vault env` (T-101, F4 RT-14, TM 15) |
| "Ask website logins can only reach your browser" | The browser parent is reported and racy (4.7, T-109) |
| "Setup is protected from screen-recording or keylogging agents" | Quiet setup detects known agent hosts only, and the owner can override (4.10) |
| "The device code cannot be used by a thief" | Not applicable in the first release: there is no device code (PD-45). If a device code is added later, this row returns with that ADR's stated limit (T-099) |

---

## 12. Verification plan

Every control maps to the spike or test that proves it. All spikes are describe-only in this phase and become pre-implementation spikes in the blueprint. "Gate" means the build does not start until it passes.

**Where spikes and tests run (PD-46, ADR 0042).** There is no dedicated test Mac. Spikes and T3 tests that need Touch ID or the Secure Enclave run on the founder's own Mac, in a separate macOS user account used only for testing, with the spike or test identity and ad hoc signing, after a full Time Machine backup. T2 tests and installer or system spikes that need no Touch ID run in a local macOS virtual machine while the repository is private, then on free GitHub-hosted macOS runners once it is public; T1 runs in free CI on Linux and macOS. Touch ID inside a virtual machine is UNVERIFIED and not relied on. Once a real vault exists on that Mac, T3 runs only in the separate test account, and F1 RT-5 stands: no Apple Development signing on that Mac. Spikes use generated throwaway secrets only.

| Control | Verified by | Gate |
|---|---|---|
| Role-account isolation against owner processes, including Full Disk Access and Override | TM/SP-01, F3/S3, F1/SP-11, AC-56 | Gate (claim wording depends on it) |
| One admin prompt, account creation, `GeneratedUID` marker, re-chown, BTM behaviour | F3/S1, F3/S2, F3/S12, TM/SP-02, TM/SP-25 | Gate |
| Keychain access-group barrier, including a same-team development build and the vault CLI. F1/SP-1 keeps its attacks; its "Developer ID app with profile succeeds" criterion is replaced by F1/SP-14 until a paid account exists (PD-47) | F1/SP-1 (with the F1 RT-5 case), TM/SP-03 | Gate |
| Key confinement without a Team ID (PD-47, ADR 0043): the ad hoc signed vault app creates the Touch ID bound Secure Enclave approval and unlock keys; a second ad hoc app, an unsigned binary and the vault CLI, all as the owner, try to find, load, sign with and decrypt with them, including from copied key blobs and under `DYLD_INSERT_LIBRARIES`. Pass: 0 uses in 20 attempts each; the genuine app succeeds; the keys survive an app update | F1/SP-14, TM/SP-03 | Gate (Wave 1). If it fails, dependent work stops and the founder chooses between paying for the account and a stated weaker guard (11.2); no silent fallback |
| Peer admission and hardened runtime without a Team ID (PD-47, ADR 0043): the core admits only the genuine app and helper through code-signing requirements pinned without a Team ID (for example the code directory hash recorded at install from the single package, ADR 0002); a re-signed or modified copy is refused; library injection into the app is refused. Pass: 0 admissions of a non-genuine peer in 20 attempts each; the genuine peers are admitted after an update | F1/SP-15, TM/SP-06, TM/SP-19 | Gate (Wave 1). If it fails, dependent work stops and the founder chooses between paying for the account and a stated weaker guard (11.2); no silent fallback |
| Biometry only, no password or Watch path, `biometryCurrentSet` invalidation | F1/SP-2, F1/SP-4 (plus removing every finger, F1 RT-12), TM/SP-04 | Gate |
| Unwrap in the Secure Enclave; HPKE fallback vectors | F1/SP-3 | Gate |
| XPC admission: identity, floors, protocol range, other accounts, look-alike services, `SecCodeCreateWithXPCMessage` on macOS 15 | F1/SP-5, F3/S4, F4/S3, TM/SP-06; requirement without a Team ID: F1/SP-15 (PD-47) | Gate |
| Inner key rotation and replay refusal; crash during rotation | F1/SP-6 | Gate |
| App attach and injection refused | F1/SP-7, TM/SP-19; ad hoc signed app without a Team ID: F1/SP-15 (PD-47) | Gate |
| Keychain deletion handled without data loss or unprompted secret requests | F1/SP-8 | Gate |
| Lifecycle: reboot, logout, update, minor OS update, sleep over one hour, login password change, Migration Assistant | F1/SP-9 (with F1 RT-12 cases), SA/S-1 (replaces F3/S14), TM/SP-22 | Gate |
| Touch ID unavailable states (two scenarios after PD-45: lid closed with a non-Touch ID keyboard; lockout after 5 failed matches. An unplugged or unpaired Touch ID keyboard is not a separate case: it is Touch ID temporarily unavailable, PD-45 (d)), including the immediate uncounted refusal when no biometric hardware is reported (PD-40); an agent cannot induce a Touch ID outage without the administrator password | F1/SP-10, F1/SP-13 | Gate |
| Popup text rules against hostile strings; look-alike windows | F1/SP-12 (with F1 RT-7 corpus), TM/SP-05 | Informs |
| Swift parsers, RSA owner-only path, 24-hour fuzzing with zero helper and zero core crashes, fuzz location recorded | F2/S-1 (with F2 RT-2, RT-10) | Gate |
| Secret hygiene including the scrubber | F2/S-2 (with F2 RT-11) | Gate |
| Helper account, launch shape, sandbox network denial (or the DP-9 packet-filter rule), mutual authentication, caps | F2/S-3, SA/S-2 | Gate (FND-02; fallback in 13.1) |
| MCP shim conformance and client matrix, wrappers, `/clear`, long-lived hosts | F2/S-4, F4/S1 (with F4 RT-13), TM/SP-08 | Gate |
| Dependency inventory and build-time code ceiling | F2/S-5 | Gate |
| URLSession `Authorization` behaviour; fallback engine | F2/S-6 (with F2 RT-3, F4 RT-1), SA/S-3 | Gate for the blind HTTP claim |
| age interoperability, CCTV vectors including negative cases, descriptor inputs, header check, identity never on disk | F5/SP-6 (absorbs F2/S-7 and F2 RT-9), TM/SP-18 | Gate |
| Tamper resistance of the install tree and the app outside `/Applications` | F3/S5, SA/S-5, TM/SP-20 | Gate |
| Update manifest: signature verified over raw bytes before any parse, helper parse, high-water mark, oversize and slow responses refused, no vault data in the request (DP-3); hostile-input corpus includes missing, short, long and malformed `file_sha256` fields, each refused with no update offered (PD-47); install, update and replay through the Installer | TM/SP-16 (re-scoped by DP-3; F3/S6 retired) | Gate |
| Update, floors, `client_outdated`, mixed install, downgrade | F3/S7 | Gate |
| Backup courier, descriptor passing, cloud folder writes, TCC prompts | F3/S8, F5/SP-4, TM/SP-13 | Gate |
| Socket node ACL, other accounts refused, no pre-creation | F3/S9 | Gate |
| Native messaging manifests, spoofed host, parent check, Ego Lite | F3/S10, F4/S5, TM/SP-10, TM/SP-24 | Gate for browser fill (E-4) |
| Sandboxed agents reach the shim | F3/S11, TM/SP-21 | Informs |
| App relaunch and LaunchAgent control | F3/S13 | Gate |
| Gateway attacks (day two) | F4/S2, TM/SP-09 | Gate for the gateway |
| Attribution per launch method | F4/S3, TM/SP-07 | Informs |
| SSH bind coverage, forwarding refusal, differential test against stock `ssh-agent` | F4/S4, TM/SP-12 | Gate for the SSH claim |
| Passkey override, WebAuthn client checks, conditional pass-through | F4/S6 (with F4 RT-4 vectors) | Gate for passkeys; out of the first release (PD-45 (c)) |
| PD-10 indistinguishability in replies, timing, log growth and backup side effects, including Never and unknown requests while the screen is locked (`owner_away` only for Ask, PD-29) | F4/S7, F5/SP-2 (with F5 RT-4 test) | Gate |
| Fill targeting across tabs, windows and redirects | F4/S8 | Gate |
| DevTools reach in Ego Lite | TM/SP-11 | Informs |
| SQLCipher build and runtime guard | F5/SP-1 (with F5 RT-11) | Gate |
| Plaintext spill, including large transactions in WAL and rollback modes | F5/SP-2, TM/SP-17 | Gate |
| Durability, latency, size, hostile load against the 5 GB tier | F5/SP-3 (with F5 RT-1 e) | Gate |
| Upload status and eviction | F5/SP-5, TM/SP-14 | Decides PD-18 wording |
| Full setup, restore, rotation and re-issue drill on a second Mac, including supersession markers and copy 2 ordering. With no spare Mac (PD-46), the drill runs in a fresh macOS user account on the founder's Mac with the test identity; restore onto different hardware stays UNVERIFIED until a second Mac is available | F5/SP-7 (with F5 RT-3, RT-6) | Gate |
| Bitwarden import vectors in the helper | F5/SP-8 | Gate |
| Time Machine exclusion and local snapshot behaviour | F5/SP-9 (with F5 RT-12) | Informs |
| CryptoKit, HKDF and Crockford vectors (the slot L vectors and SA/S-4 are removed with slot L, PD-45) | F5/SP-10 | Gate |
| Internal cryptographic review: test vectors checked against independent implementations and an internal adversarial review recorded in the CTO worklog (5.7, ADR 0042) | F5/SP-11 (covers F1 RT-8; an internal review pass since PD-46) | Gate (M1 entry) and release gate |
| Unlock-key rotation per unlock | SA/S-6 | Decides |
| Reproducible unsigned builds; attestations; published SHA-256 checksums and build-from-source steps (PD-47) | TM/SP-23 | Release gate |
| No vendor traffic | AC-38 | Release gate |
| Anchor and hint tampering, whole-file rollback, and page replay of policy rows against the anchor MAC (5.8) | TM/SP-26 (extends F1/SP-6) | Gate |
| `vault run` child environment readable by other owner processes; `--stdin`; grandchildren; crash reports | TM/SP-27 | Decides hand-over guidance and the 11.1 hand-over row |
| Helper cross-job isolation under both launch shapes | TM/SP-28 (extends SA/S-2) | Gate |
| age child network and file reach when started by a launchd daemon | TM/SP-29 (extends F5/SP-6) | Decides whether the helper-account wrapper replaces the core child (13.1) |
| Ask fill channel binding: rogue hand-run host plus a killed genuine host plus an honest Ask fill must fail; MV3 service-worker restart keeps the pin | F3/S10, F4/S5, TM/SP-10 (new case) | Gate for browser fill and for the narrower 11.1 wording |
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

## 13. Residual risks and founder-level items

### 13.1 Residual risks accepted in this design

| Risk | Why accepted | Watch |
|---|---|---|
| Root or the admin password defeats the vault, including capturing the next unlock (T-023) | No design without a root component changes this | Guidance: standard-user owner optional, never Touch ID for sudo, admin password only in the Installer |
| A thief who knows the login password can use Free on a powered-on, unlocked-vault Mac (T-087) | D-07 | Decided as PD-31 (formerly OQ-32): no automatic master-key drop after a long screen lock |
| An Ask request made while the screen is locked, with no live approval for that secret, tells the agent that the owner is away (T-114) | Stated limit of PD-29; Never and unknown secrets keep the PD-10 answer | F4/S7, F5/SP-2 (new case) |
| Screen-controlling agents can drive the genuine app (F1 RT-11) | PD-23 | F1/SP-12 |
| Passkey origin is unverifiable; one owner touch yields an assertion for any origin a hand-run host names (F4 RT-2) | Inside PD-22's Touch ID-every-time rule; parent check reduces the cheapest path. Out of the first release: no passkey sign-in until passkey support ships (PD-45 (c)) | F4/S6 |
| The helper sees import plaintext; if its sandbox fails it may reach the network (F2 RT-5, FND-02) | **Gate:** `SA/S-2` and `F2/S-3` must show that some supported mechanism (`sandbox_init` or an App Sandbox entitlement on the launchd helper) denies the helper network access. Uid separation still protects `data/` and the core either way. **Fallback if neither works (CTO ruling DP-9):** the postinstall adds a packet-filter rule that blocks all network traffic for the helper account's uid. Import decryption stays in the helper; moving it into the core (the former option a) is rejected. Whether `pf` can match by user on macOS is UNVERIFIED and becomes part of `SA/S-2` | SA/S-2 on every new macOS release (T-097) |
| The age child parses hostile backups with core-account file access (TB-12, FND-06) | **Residual:** memory-safe reference code; occurs only at setup verification and restore; the age decrypt path is fuzzed with hostile files (7). **Fallback:** if F5/SP-6 or TM/SP-29 forces the vendored Go wrapper, the wrapper speaks the helper frame protocol and runs under the helper account, so a hostile backup reaches no core-account files | F5/SP-6, TM/SP-29 |
| Echoed keys in unrecognised encodings, or re-encoded by a compromised fallback helper (FND-07) | **Residual, only if F2/S-6 fails and the fallback engine ships:** raw upstream bytes pass through the helper. **Mitigation:** the core already holds the raw stream on the fallback engine, so it scans the raw bytes for the known encodings as well as the decoded body returned by the helper; a helper that re-encodes an echo still leaves the raw echo for the core to find. Chunk-split echoes are covered by scanning across chunk boundaries; other transformations stay the stated T-037 limit | F4/S2, F2/S-6 |
| Update notices from a project host (FND-08, T-112, T-113) | Closed for the app by CTO ruling DP-3: no Sparkle, and the app parses no update input. **Residual:** a stolen manifest key can announce a fake build number (it cannot change the download page or the installer); since PD-47 the manifest also carries the expected checksum (`file_sha256`), so a stolen key can name the checksum of an attacker's package and defeat the owner's checksum check at an update (T-107); a frozen or blocked host can hide a security release for up to 45 days before the warning; the core's fetch is bounded by size and deadline (section 9) | TM/SP-16; release-key controls (section 8) |
| Unnotarized distribution (PD-47): every owner meets a macOS block on first launch and uses Open Anyway, a habit that a look-alike or substituted build can use; no Apple-held signer identity or notarization stands behind the download (T-070, T-107, T-118, T-119) | Founder decision PD-47 (zero budget, ADR 0043). Bounded by published SHA-256 checksums with the reproducible-build attestations, build-from-source steps, the download in a browser no agent drives, an install guide that names the exact file and checksum and never tells the owner to turn Gatekeeper off, and the update notice naming file, size and checksum | ADR 0043 revisit conditions: budget or a sponsor restores Developer ID and notarization (new ADR); usability test of the install guide and update notice |
| Key confinement and peer admission without a Team ID are unproven (PD-47) | **Gate:** F1/SP-14 and F1/SP-15 (Wave 1, section 12). **If either fails:** dependent work stops and the founder chooses between paying for the account and shipping with that guard weaker, stated in 11.2; there is no silent fallback (ADR 0043) | F1/SP-14, F1/SP-15 |
| Slot L is a new composition (FND-05) | Out of the first release (PD-45): no slot L, so no review item and no `SA/S-4`. The earlier gate and fallback (5.7) apply only if a new ADR adds break-glass later | n/a |
| Apple's HTTP stack parses upstream bytes inside the core on the primary egress engine (review SEC-11) | Non-identity encodings refused; HTTP/3 off where possible; a crash locks agents out until restart and unlock but leaks nothing by itself | F2/S-6 hostile-response corpus |
| An Ask website login reaches a rogue channel that was already connected, with a browser parent, when the owner approved (review SEC-01) | Pinning removes the "any process, any time" path; the parent check is reported and racy (T-109) | TM/SP-10 rogue-host case |
| Quiet setup misses an unknown or renamed program with Screen Recording or Input Monitoring, or the owner overrides (review SEC-03) | Detection is best effort; the override is logged | Setup usability test |
| An agent with a captured device code unlocks Free after a restart it caused, while Touch ID cannot unlock (review SEC-09) | Out of the first release (PD-45): there is no device code or break-glass. An outage instead stops Free until Touch ID returns or the owner restores (4.9) | F1/SP-13 |
| A thief with the Mac and the login password adds a finger (T-099) | The invalidated keys are replaced only by a restore with the recovery key, which the thief does not have (4.9, PD-45 (b)); the 24-hour wait and its offline residual are gone with the device code | F1/SP-13 |
| Any fingerprint change means a restore, and the recovery key is typed on this Mac in that event (F1 RT-3) | Accepted by the founder as rare (PD-45 (b)); the recovery key is typed only in the owner-started restore flow | F1/SP-8, F1/SP-13 |
| Owner-setup checks only warn, and may not be able to read privacy grants (T-090) | The product cannot change the owner's system settings; SP-25 decides check or guidance | TM/SP-25 |
| Early approval volume after import still trains fast touches (T-021) | Guided sorting and daily counts reduce, not remove, it | Dogfooding study |
| Agents can force recovery or re-enrolment ceremonies by deleting keychain items (T-081) | Exists in every option. In the first release the forced ceremony is a restore with the recovery key typed on this Mac (PD-45), so each one is a recovery-key typing opportunity (T-060, F1 RT-3); it stays rare only if `F1/SP-8` shows owner processes cannot delete or invalidate the keys | F1/SP-8 |
| Cut-off denial of service (T-079) | Fail-safe property of PD-07, CTO ruling | Visible exited-requester popups (F4 RT-11) |
| Free website logins readable by any owner program (E-5) | PD-22 | Free screen warning |
| No independent cryptographer or security assessor reviews the first release before build or release (PD-46) | Zero budget (ADR 0042). Bounded by keeping the compositions few (PD-45 removed slot L), test vectors checked against independent implementations, an internal adversarial review whose blocking findings block build and release (5.7), and the stated limit that the project is not independently audited (11.2) | ADR 0042 revisit conditions: budget, a sponsor or a free audit program; users holding high-value secrets raise an external review to a release gate again |
| Spikes and T3 tests run on the founder's daily Mac, where an installer spike makes system-wide changes (role accounts, launchd jobs, root postinstall) that a separate user account does not contain (T-116) | No spare Mac (PD-46). Separate test account, spike or test identity with its own prefix, role accounts, install root, plists and Mach services, ad hoc signing; installer and system spikes that need no Touch ID run in a local virtual machine; full Time Machine backup first; throwaway secrets first (T-117) | A spike damages the founder's account or data: stop spikes on that Mac and escalate (ADR 0042) |

### 13.2 Founder-level items

This document keeps no founder list. Every open founder-level item is in the single register, [PRD section 21](../product/PRD.md#21-open-questions) (IND-03), which wins; decided items are in PRD section 0. The register's source notes cite the item numbers of the list this section used to hold; they map as follows. On 2026-12-07 the founder accepted the CTO recommendation on every item below except items 9 and 16.

| Former item | Register entry |
|---|---|
| 1, 2, 20, 21 (device code, `biometryCurrentSet`, break-glass limits, re-enrolment wait) | Decided as [PD-31](../product/PRD.md#0-how-to-read-this-document) (formerly OQ-32); amended by [PD-45](../product/PRD.md#0-how-to-read-this-document) (2026-12-08): no device code, break-glass or 24-hour wait in the first release |
| 3, 17 (Installer prompt per update, quiet setup) | Decided as [PD-32](../product/PRD.md#0-how-to-read-this-document) (formerly OQ-33); PD-32 (d) depends on spike F4/S5 |
| 4, 8, 14 (logout fallback, Remote Login, "reported by macOS") | Decided as [PD-35](../product/PRD.md#0-how-to-read-this-document) (formerly OQ-37); the root session watcher is added only if SA/S-1 fails (PD-35 (e)) |
| 5 (RSA SSH keys owner-only) | Decided as [PD-39](../product/PRD.md#0-how-to-read-this-document) (formerly OQ-41) |
| 6, 7, 18 (passkey origin, exact-host fill, website-login wording) | Decided as [PD-34](../product/PRD.md#0-how-to-read-this-document) (formerly OQ-35); the public website-login wording stays broad until TM/SP-10 passes and an independent review confirms the fill pinning (roadmap, ADR 0042; PD-34 (c)); PD-34 (a) and (b) wait for passkey support (PD-45 (c)) |
| 9, 16 (Chrome Web Store, builds from source) | Open: [OQ-36](../product/PRD.md#21-open-questions) |
| 10 (FR-31 counted entries) | Decided as [PD-36](../product/PRD.md#0-how-to-read-this-document) (formerly OQ-38) |
| 11, 12 (PD-18 readings, re-issue without copy 2) | Decided as [PD-37](../product/PRD.md#0-how-to-read-this-document) (formerly OQ-39) |
| 13 (PD-05 with no Touch ID hardware) | Decided as [PD-40](../product/PRD.md#0-how-to-read-this-document) (formerly OQ-42): immediate uncounted refusal (4.3) |
| 15 (platform floor) | Decided as [PD-30](../product/PRD.md#0-how-to-read-this-document) (formerly OQ-31) |
| 19 (Touch ID on owner value edits) | Decided as [PD-33](../product/PRD.md#0-how-to-read-this-document) (formerly OQ-34) |
