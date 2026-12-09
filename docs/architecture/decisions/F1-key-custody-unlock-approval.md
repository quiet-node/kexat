# F1: Master key custody, unlock after restart, and the approval signing chain

**Status:** proposed decision, design phase, 2026-12-06. **Decision owner:** Principal Software Architect (fork F1). **Approver:** CTO. Founder-level items are listed in section 7.3 and are not decided here.

**Inputs:** PRD section 0 (PD-01 to PD-28) and sections 7, 11, 12; DISCOVERY D-01 to D-18; R1, R2, R5 (section 8 of each overrides earlier sections); CTO_WORKLOG C-1 to C-6 and E-1 to E-4 (E-1 taken as the working assumption: Apple silicon Mac with Touch ID, macOS 15 or later).

**Decision in one paragraph.** The vault master key (VMK) is wrapped twice. The inner layer is an AEAD seal under a random software key that only the vault core holds, in its own system account directory. The outer layer is a seal to a Touch ID-gated Secure Enclave key that only the vault app (owner session) can use. At every start the app removes the outer layer with one Touch ID and hands the still-sealed inner blob to the core over the pinned XPC channel; the core removes the inner layer, opens the vault, and immediately rotates the inner key and rewrites the device slot so a captured inner blob is never usable again. The VMK therefore never exists in the owner's session, the restart lock is cryptographic, and only documented Apple APIs are used. Approvals are ECDSA signatures from a second, separate Secure Enclave key held as a data protection keychain item in an access group that only the vault app carries, over canonical statement bytes minted by the core and consumed once by request id. Both keys use `biometryAny` with a biometry-change alert. The core refuses any app build below a rising version floor. When Touch ID is unavailable, the owner may type the recovery key in the vault's own window as a rare break-glass unlock that restores Free use only.

---

## 1. Problem and requirements

### 1.1 The problem

The vault core runs as a launchd daemon under its own system account (PD-26, DEP-11, C-6). Apple documents that the data protection keychain, which both Secure Enclave key protection and Touch ID item protection require, "is only available in a user login context" and cannot be used from a daemon (R2 F9, R1 8.1 row 37, R5 8.2 row 27). So the core cannot hold a biometric key, cannot show a Touch ID prompt, and cannot unwrap a master key with the owner's finger. Every Touch ID operation must happen in the vault app, which runs as the owner's uid, next to the agents the design defends against. The decision is where the VMK lives at rest, how it gets from "locked" to "in the core's memory" after each start, and how an approval signed in the owner's session is checked by the core.

### 1.2 Requirements this decision must meet

| Source | Requirement as it binds this decision |
|---|---|
| PD-04, FR-40, AC-42 | Every start (restart, logout, crash, update) leaves the vault locked until a fresh Touch ID. Being logged in to macOS does not count. While locked, every request, Free included, gets "vault locked". |
| D-07, FR-09, AC-03 | After unlock, Free keeps working with the screen locked and nobody present. So the core must hold usable key material in memory after unlock. |
| PD-05, FR-41, FR-11 | Touch ID only. No click-only approval, no typed-password fallback. |
| PD-02, FR-14, AC-41 | Every approval needs a fresh Touch ID; no reuse. A grant ends at session end or one clock hour, counting sleep. |
| PD-06, FR-42 | Each owner action that widens agent power, removes undo or the log, or changes recovery needs a fresh Touch ID that approves exactly the named change. Viewing or copying a value needs Touch ID every time. |
| PD-07, FR-43, C-2, C-3 | Popups wait 5 minutes from display; one popup at a time; a re-call with the same request reference joins the open popup and is not a replay. |
| PD-23, SEC-20 | An approval is a signature from a fingerprint-only Secure Enclave key, usable only by the genuine vault app, over the vault's own description of the request, checked by the core. Never a flag. |
| PD-26, SEC-01 | An agent running under the owner's account cannot read, change or delete the vault's files. |
| D-11, PD-19, PD-20, FR-33, FR-38 | Recovery key (130 bits) plus backup restore the vault on a new Mac; fresh keys after every recovery; lost key re-issue with Touch ID. |
| D-14, AG-04 | The vault enforces rules itself; no rule depends on agent behaviour. |
| NFR-08 | Never state a protection stronger than section 11 of the PRD. This document's section 7.2 states what each property does not cover. |
| E-1 | Apple silicon, Touch ID present, macOS 15 or later. |
| E-2 | Pending this panel: whether the recovery key may be a break-glass unlock when Touch ID is broken. |

### 1.3 Threats considered

| ID | Adversary | Capability assumed |
|---|---|---|
| T-AG | Tricked or hostile agent | Runs as the owner's uid. Reads and writes the owner's files, including cloud backup folders. Runs any binary, including genuine signed vault binaries and older genuine builds it has kept. May hold Accessibility, Full Disk Access or System and App Protection Override through its host (R1 F-18). Cannot produce a fingerprint (R2 F16). Does not have root. |
| T-OFF | Offline copy | A Time Machine disk, a disk image, a stolen powered-off Mac, a cloud backup file. |
| T-ROOT-S | Root, snapshot | Gains root once and reads files, then loses it (for example a one-shot privilege bug). |
| T-ROOT-P | Root or the owner's admin password, persistent | Can replace binaries, edit launchd and the core's files, restart the core, and wait. The owner is normally an admin, so the admin password equals root (R1 S4). `sudo` with Touch ID makes a habitual touch equal root (R1 A10). |
| T-APP | Compromise of the vault app process | A memory read or injection into the running app, for example through a bug or a mistakenly shipped debug entitlement (R2 R2). |
| T-INS | Physical insider | Someone with physical access who knows the Mac password and can add their own finger. |

---

## 2. Options

All options share: a 256-bit VMK from the system CSPRNG, generated by the core; a local recovery slot R (VMK sealed under HKDF-SHA256 of the recovery key, R2 4.3, R5 R5) stored in the core's directory, with the backup's own keying left to the storage panel (R5 R6); the approval key design of section 6.2; XPC with one Mach service per peer class and one code-signing requirement per listener (R1 8.3). They differ only in the device slot D and in what crosses into the owner's session.

### Option A. App unwraps the VMK and sends it to the core

Slot D is the VMK sealed to the app's biometric Secure Enclave unlock key (ECIES or HPKE). At start the app fetches slot D from the core, runs Touch ID, decrypts, and sends the VMK to the core over XPC. This is R2's original recommendation (R2 4.3, 4.4).

### Option B. Policy gate: the core keeps the VMK itself

The VMK sits in the core's directory (0600 file owned by `_vault`, or a file-based keychain). The core refuses service after each start until the app delivers a valid PD-23 signature over a core-issued unlock challenge. No key material crosses into the owner session. This is R5's option (b) and R1 8.2 A1's "policy gate".

Sub-variant B-sys, the System keychain: only root can write it and only the System keychain is on a daemon's search list (R2 F9). A `_vault` role-account core cannot use it without a root helper, which R1 rejects (R1 3.1 option A). File-based keychain APIs are the legacy path in TN3137. The macOS 26.4 protected entropy file in `/var/db/SystemKeys` is described by Apple as not API (R5 R2 correction). B-sys is therefore not a real improvement over a 0600 file and is not considered further.

### Option C1. Nested wrap, inner layer to a core-owned non-biometric Secure Enclave key

Inner layer: VMK sealed with CryptoKit HPKE to a `SecureEnclave.P256.KeyAgreement.PrivateKey` created by the daemon with no biometry, its blob a file in `_vault`'s directory. Outer layer: that inner ciphertext sealed to the app's biometric unlock key. The app removes the outer layer and passes the inner ciphertext; the core removes the inner layer (R2 8.2 C1).

### Option C2. Nested wrap, inner layer under a core-held software key, rotated at every unlock (found in this review)

Inner layer: VMK sealed with ChaCha20-Poly1305 under a random 256-bit inner key `K_e` held in a 0600 file in `_vault`'s directory, with AAD binding `vault_id` and the slot epoch `e`. Outer layer: the inner ciphertext sealed to the app's biometric unlock key, using the unlock key's public key only, so the core can produce it alone. At start the app removes the outer layer with Touch ID and returns the inner ciphertext. The core opens it with `K_e`, then generates `K_{e+1}`, re-seals, re-wraps the outer layer with the public key, and writes the new slot and new key together in one atomic file replace before discarding `K_e`. It uses only standard primitives already chosen elsewhere (R5 R4) and only documented APIs.

### Options rejected without full evaluation

| Option | Why it is out |
|---|---|
| Core runs in the owner's account (LaunchAgent or inside the app) with the data protection keychain | Overturns PD-26. R1 8.2 rates it the strongest alternative but it loses "change or delete" protection. Not open to this panel. |
| VMK as a biometric keychain generic-password item in the app | The VMK itself lives in the owner's keychain and passes through the app every time (R2 3.2 option 4). Strictly worse than A. |
| Passphrase-derived unlock | Violates PD-05 (R2 3.2 option 5). |
| Hand-built ECDH plus HKDF plus AEAD | Custom cryptography, prohibited (R2 3.2 option 3). |
| Any slot D without biometry (core SE key alone) | Restart lock becomes policy, like B; adds the unsupported daemon SE dependency of C1. |

---

## 3. Comparison

Ratings: strong, adequate, weak, fails. "Root" rows are the honest limit of each option.

| Criterion | A: app unwraps | B: policy gate | C1: nested, SE inner | C2: nested, software inner, rotated |
|---|---|---|---|---|
| T-AG, agent reads files (no FDA) | strong: slot D useless without SE and finger | strong: VMK file is 0600 under `_vault` | strong | strong |
| T-AG with Full Disk Access, if T-01 shows it reads other accounts' 0600 files | strong: slot D useless | **fails: agent reads the VMK, whole vault, no finger** | strong: outer layer still needs finger; SE blob is usable but inner ciphertext is not available | strong: same reasoning, `K_e` alone opens nothing |
| T-OFF, Time Machine or disk image | strong | **fails: VMK is on the copy unless FileVault and TM exclusion both hold; exclusion is hygiene only (R5 F12)** | strong | strong |
| T-ROOT-S, root reads files once | strong | **fails immediately** | strong | strong |
| T-ROOT-P, persistent root or admin password | fails after the owner's next unlock (trojaned core or app) | fails at once, no owner action needed | fails after next unlock | fails after next unlock |
| T-APP, app compromise during or after an unlock | **fails for bulk: VMK in app memory, and Swift copies may linger for the app's whole run** | strong for VMK (never in app) | strong for VMK | strong for VMK |
| PD-04 as a cryptographic property | yes | no, policy only | yes | yes |
| Correctness risk | low | low | medium (unsupported daemon SE path) | low; needs a correct atomic rotation |
| Reliability | good | best (no SE dependency at unlock) | **weak: an OS update that breaks daemon SE use leaves every Mac unable to unlock except with the recovery key** (R2 F10, "trading in implementation details") | good; rotation write failure keeps the old slot |
| Performance | one Touch ID per start, milliseconds of crypto | same | same | same plus one file write per start |
| Operational and maintenance cost | low | low | high: watch every macOS release for daemon SE behaviour | low |
| Complexity | lowest that is cryptographic | lowest overall | highest | A plus one AEAD layer and one atomic file replace |
| Reversibility | can move to C2 at any unlock | **poor: a plaintext VMK that ever reached disk, TM or an SSD block cannot be recalled** | can move to C2 at any unlock | can move to A or C1 at any unlock |

What each option protects against, plainly:

- **A** protects the stored vault against agents, offline copies and one-time root, but puts the whole VMK into a long-running owner-session process at every start.
- **B** protects only against processes that respect Unix permissions. Anything that reads `_vault`'s files, or any copy of the disk, opens the whole vault without a finger.
- **C1** gives C2's protection plus nothing measurable, at the price of an unsupported API on the unlock path.
- **C2** gives A's protection and also keeps the VMK out of the owner session entirely.
- **No option** protects against persistent root or anyone holding the owner's admin password. They can replace the core or the app and wait for the owner's next Touch ID. The difference is that B needs no owner action at all.

---

## 4. Failure modes and edge cases

### 4.1 Option A

- App compromise at any time while VMK remnants remain in the app's heap exposes the whole vault. That Swift `Data` copies cannot be reliably zeroed is engineering judgment, UNVERIFIED. The rejection of A does not depend on it: even with perfect zeroing, a compromise at the moment of unlock reads the VMK in A and only an inner ciphertext in C2.
- An older genuine app build with a memory-disclosure bug, launched by an agent, could unwrap slot D if the core serves slot D to it. The version floor (6.5) is the only defence.
- Same failure modes as C2 for keychain loss, Touch ID loss, logout and auto-login (4.4).

### 4.2 Option B

- Full Disk Access on an agent host (R1 F-18, T-01 pending) reads the VMK directly: total loss with no prompt.
- Time Machine includes the core's files unless excluded; any agent can remove or add exclusions (R5 F12). A TM disk plus no FileVault is total loss.
- Root reads the VMK without waiting.
- A bug in the policy check (wrong state machine after crash, for example) silently opens the vault; there is no cryptographic backstop.

### 4.3 Option C1

- A macOS update changes daemon SE behaviour (the DTS engineer says it is not documented or supported): every vault fails to unwrap the inner layer after the update reboot, and the only way back is the recovery key, on every Mac at once. This trains owners to type the recovery key (R2 8.2 C3).
- The default accessibility class for the daemon key is `AfterFirstUnlockThisDeviceOnly`; its meaning for a role account with no login is UNVERIFIED (R2 F10).
- Keeping an A-style slot next to it as a fallback would make A the effective security level, so C1 cannot hedge.
- Replay: same as C2 without rotation.

### 4.4 Option C2 (recommended)

- **Replay of a captured inner ciphertext.** Without rotation, an inner ciphertext captured once from app memory would open the core after every later restart with no Touch ID, breaking PD-04. Rotation at every unlock plus AAD binding of the epoch closes it: a captured ciphertext names an epoch whose key is already deleted. Spike SP-6.
- **Crash during rotation.** The new slot and new `K_{e+1}` are written to one temporary file, flushed with full fsync, then renamed over the old file. Either the old pair or the new pair survives, never a mix. Spike SP-6.
- **Rotation write fails** (disk full, I/O error). The old slot stays, so the vault still unlocks next time, but epoch `e` stays valid and the replay window reopens. The core retries, logs a security event, and keeps an alert in the vault window until a rotation succeeds.
- **`_vault` key file lost or corrupted.** Slot D is dead; the owner uses the recovery key (slot R) and the vault rebuilds slot D. Same outcome as losing slot D in A.
- **Owner's keychain items deleted by an agent.** The unlock key and approval key are gone. The vault cannot unlock or approve until the owner re-enrols with the recovery key (R2 R3). This is an agent-inducible path that forces recovery-key entry, and it exists in every option. Whether an owner-uid process can delete the data protection keychain files is UNVERIFIED (spike SP-8). The vault window must show a specific "Touch ID keys missing" state, and the vault never asks for the recovery key on its own.
- **Touch ID unavailable after a start** (dead sensor, keyboard unplugged, lid closed, five failed matches, 48 hours without unlock, R2 F8). The vault stays locked, Free included (PD-04 with PD-05, R2 8.2 C7). Section 6.6 gives the break-glass rule.
- **Auto-login Mac.** Touch ID is unavailable until a password login (R2 F8), so the vault never unlocks after a restart. Setup must detect auto-login and require the owner to turn it off. Exact detection method UNVERIFIED.
- **Logout.** PD-04 counts logout as a start, but the daemon survives logout. The core must drop the VMK when the owner's login session ends and must not treat an app crash or quit as logout. Which signal is reliable (console user change, audit session end) is UNVERIFIED; spike SP-9.
- **Fast user switching or a second local account.** The core accepts unlock, approval and owner-action messages only from a connection whose effective uid equals the owner uid recorded at install (R1 A4, 8.3 item 3).
- **Agent triggers the unlock prompt at a moment the owner expects another Touch ID.** The result is an unlocked vault, which is the normal state; it grants nothing beyond Free. Low impact, stated.
- **Look-alike core.** A same-user process registers a service with the core's name in the user bootstrap. The app connects only with the privileged option and requires the core's code identity (R1 F-13), so it never hands the inner ciphertext to a fake.
- **Clock.** Approval expiry and grant length are measured on `mach_continuous_time`, which Apple documents as incrementing "including while the system is asleep" (developer.apple.com/documentation/kernel/1646199-mach_continuous_time, checked 2026-12-06). Wall-clock values in the statement are for display and logs only.

---

## 5. Evidence

| Claim | Source | Status |
|---|---|---|
| Daemon cannot use the data protection keychain; SE key protection and biometric protection need it | TN3137 https://developer.apple.com/documentation/technotes/tn3137-on-mac-keychains ; R2 F9, R1 8.1 row 37, R5 8.2 row 27 | VERIFIED (documentation) |
| CryptoKit SE keys work from a daemon without biometry but are not documented or supported | DTS, https://developer.apple.com/forums/thread/804612 , /799625 , /786171 ; R2 F10 | VERIFIED that the statements exist; behaviour UNVERIFIED (T1) |
| SE key blob is a bearer token; the keychain access group is the only barrier | DTS, https://developer.apple.com/forums/thread/786223 ; R2 F12 and 8.1 V11 | DTS reproduction on iOS; macOS UNVERIFIED (SP-1) |
| `keychain-access-groups` is restricted and must be authorized by a provisioning profile, so other developers cannot impersonate the app | TN3125 https://developer.apple.com/documentation/technotes/tn3125-inside-code-signing-provisioning-profiles ; R2 F11 | VERIFIED |
| Developer ID profiles support keychain sharing | TN3125 and https://developer.apple.com/help/account/reference/supported-capabilities-macos ; R2 8.1 V21 | VERIFIED on paper; behaviour SP-1 |
| `biometryCurrentSet` invalidates on finger change; `biometryAny` survives; `userPresence` admits the passcode | https://developer.apple.com/documentation/security/secaccesscontrolcreateflags ; R2 F2 | VERIFIED |
| Apple's SE article says `biometryAny` may allow "a fallback passcode"; flag pages do not | R2 F3, 8.1 V3 | Contradiction VERIFIED; behaviour UNVERIFIED (SP-2) |
| `localizedFallbackTitle = ""` hides the fallback button | R2 8.1 V3 | VERIFIED |
| Reuse duration default 0 | R2 F4 | VERIFIED |
| `LAContext.domainState` and `LADomainStateBiometry.stateHash` exist from macOS 15.0; `stateHash` is nil when nothing is enrolled; Apple does not say what changes it | https://developer.apple.com/documentation/localauthentication/ladomainstatebiometry (checked 2026-12-06); R2 F5 | Existence VERIFIED; change semantics and cross-reboot stability UNVERIFIED (SP-4) |
| Password needed to add or remove fingers; Touch ID needs password after restart, 48 hours, five failures, auto-login | https://support.apple.com/en-gb/102356 , https://support.apple.com/guide/security/sec067eb0c9e/web ; R2 F8 | VERIFIED |
| SE matches fingerprints; main processor cannot read sensor data | https://support.apple.com/guide/security/sec067eb0c9e/web ; R2 F16 | VERIFIED |
| No App Attest on Mac, so first enrolment is trust on first use | https://developer.apple.com/documentation/devicecheck/dcappattestservice/issupported ; R2 F13 | VERIFIED |
| Apple's SE article names `eciesEncryptionCofactorX963SHA256AESGCM` for SE encryption | https://developer.apple.com/documentation/security/protecting-keys-with-the-secure-enclave ; R2 8.1 V17 | VERIFIED name; SE execution with biometry UNVERIFIED (SP-3) |
| SE key-agreement key conforms to the HPKE protocol; `HPKE.Recipient` macOS 14+ | R2 F17, 8.1 V16 | VERIFIED; biometric prompt on decapsulation UNVERIFIED (SP-3) |
| XPC code-signing requirement per message; must be set once, before resume | https://developer.apple.com/documentation/foundation/nsxpcconnection/setcodesigningrequirement(_:) ; R1 F-12 and 8.1 rows 17 to 20; R2 F14 | VERIFIED |
| Requirement language supports `info [key] >= "value"` with numeric-aware string comparison | Code Signing Requirement Language, https://developer.apple.com/library/archive/documentation/Security/Conceptual/CodeSigningGuide/RequirementLang/RequirementLang.html (checked 2026-12-06) | VERIFIED for `CFBundleShortVersionString` example; same form for `CFBundleVersion` is inferred, SP-5 |
| Same-user `task_for_pid` denied across uids; hardened runtime blocks injection without exception entitlements | XNU sources and Apple entitlement pages; R1 F-08, F-09 | VERIFIED; same-user read of a hardened same-uid app's memory UNVERIFIED (SP-7) |
| Full Disk Access can reach "data from other user accounts" | https://support.apple.com/en-us/149699 ; R1 F-18 | Text VERIFIED; effect on 0600 files of a role account UNVERIFIED (T-01) |
| Override apps can "capture every keystroke" | https://support.apple.com/en-us/149699 ; R1 F-18 | VERIFIED |
| Time Machine exclusion is not a control | R5 F12 | VERIFIED |
| ECDSA signatures are malleable; consume by request, not by signature | R2 8.2 C5 | Reasoning; standard property |
| WebAuthn challenge at least 16 bytes, stored until use | https://w3c.github.io/webauthn/ section 13.5.3; R2 F19 | VERIFIED |
| Deterministic CBOR rules | RFC 8949 section 4.2.1, https://www.rfc-editor.org/rfc/rfc8949.html ; R2 F20 | VERIFIED |
| `mach_continuous_time` counts while asleep | https://developer.apple.com/documentation/kernel/1646199-mach_continuous_time (checked 2026-12-06) | VERIFIED |
| Root cannot attach to a hardened third-party process with SIP on | Not found in a primary source in this pass | UNVERIFIED; this document does not rely on it |

---

## 6. Recommendation

### 6.1 Custody and unlock: option C2

**Layout at rest (core directory, 0600, owner `_vault`, excluded from Time Machine as hygiene):**

```
slot_r.bin      VMK sealed under HKDF-SHA256(recovery key, fixed salt, "vault/slot-R/v1")   (local; how backups are keyed to the recovery key is the storage panel's decision, R5 R6)
slot_d.bin      { epoch e, K_e, outer = Seal_unlockPub( ChaChaPoly_{K_e}(VMK, aad = vault_id || e) ) }
```

**Unlock sequence after every start:**

1. Core starts with no VMK, state `locked`. Every request gets "vault locked" (PD-04).
2. Owner logs in with his password (Touch ID is unavailable until then, R2 F8). The app starts at login and shows "Unlock vault".
3. The app connects to the core's GUI listener (privileged option, core identity required). The core checks the app against its requirement and version floor (6.5) and the owner uid, then sends `outer`.
4. The app decrypts `outer` with the Secure Enclave unlock key (one Touch ID, fresh context, reuse 0) and sends the resulting inner ciphertext back. The app never sees the VMK.
5. The core opens the inner layer with `K_e`, opens the database, then writes `{e+1, K_{e+1}, new outer}` atomically and forgets `K_e`. It sets state `unlocked`.
6. The core keeps the VMK in locked memory with no core dumps until the next stop or owner logout.

**Why C2 and not the alternatives:**

- **Rejected A:** the only difference from C2 is that the VMK enters a long-running owner-session process at every start. C2 removes that for one AEAD layer and one file write, with no new component and no undocumented API. A's simplicity advantage is too small to justify putting the whole vault's key where the agents run.
- **Rejected B:** it fails T-OFF, T-ROOT-S and, if T-01 goes the wrong way, T-AG with Full Disk Access, each as total loss with no finger. It also turns PD-04 into a policy check and is the least reversible option. The fact that the VMK never crosses into the owner session is equally true of C2.
- **Rejected C1:** an SE-bound inner key adds no protection over a software inner key. Offline copies are already stopped by the outer layer. Anyone who can read `_vault`'s files can also use the SE blob on this Mac, because the blob is a bearer token (R2 F12). It pays for that nothing with an unsupported API on the unlock path, where a single macOS change becomes a fleet-wide outage that only the recovery key fixes.

### 6.2 Approval key and unlock key storage

- **Two separate Secure Enclave P-256 keys**, created by the vault app: the approval key (signing) and the unlock key (decryption). Separation by purpose; a compromise of how one is used does not spill into the other.
- **Storage:** persistent Secure Enclave keys in the data protection keychain (`kSecUseDataProtectionKeychain`), `kSecAttrTokenIDSecureEnclave`, permanent, non-synchronizable, `kSecAttrAccessibleWhenUnlockedThisDeviceOnly`, in a keychain access group used **only** by the GUI app. **Never a blob in a file.** Reason: the access group is enforced through a provisioning-profile-authorized entitlement that other developers cannot obtain (TN3125), while a blob is a bearer token (R2 F12).
- **Only the GUI target carries the `keychain-access-groups` entitlement.** The CLI, the MCP shim and the native-messaging host are vault-team binaries that agents can run (R1 4.1); they must not carry the group.
- **Unlock key algorithm:** `SecKeyCreateDecryptedData` with `eciesEncryptionCofactorX963SHA256AESGCM`, the algorithm Apple's Secure Enclave article names, so the key reference never leaves the keychain and the core can produce `outer` with the public key alone. Fallback if spike SP-3 shows it does not run in the Secure Enclave with the biometric prompt: CryptoKit HPKE (RFC 9180, `P256_SHA256_AES_GCM_256`, base mode, `info = "vault/slot-D/v1" || vault_id`) with the CryptoKit key blob stored only inside an access-group keychain item.
- **Approval key algorithm:** `ecdsaSignatureMessageX962SHA256` (ECDSA P-256, SHA-256, DER signature). The core verifies with any standard library.
- **Access control flags:** `privateKeyUsage` plus `biometryAny`. Never `userPresence`, `devicePasscode`, `watch` or `companion`.
- **Prompt context:** a fresh `LAContext` per operation, `touchIDAuthenticationAllowableReuseDuration = 0`, `localizedFallbackTitle = ""`, `localizedReason` = "Approve vault request 7K2Q" where the four characters are the first Crockford base32 characters of SHA-256 of the statement bytes, also shown large in the popup (R2 4.5).
- **First enrolment** is trust on first use (no attestation on Mac, R2 F13): the core accepts the two public keys only in state `uninitialized`, only from the GUI listener, and setup completes only after the recovery key type-back (PD-14 step 4). **Re-enrolment** (keys lost, new Mac) requires the recovery key, entered in the vault window on the owner's initiative.

### 6.3 `biometryAny` with a biometry-change alert, not `biometryCurrentSet`

- **Who can add a finger:** only someone at the physical sensor who knows the Mac password (R2 F8). A remote or software agent cannot. So `biometryCurrentSet` defends only against T-INS, a person who in most homes already has the admin password and therefore root.
- **What `biometryCurrentSet` costs:** every finger add or remove kills both keys, which forces a recovery-key ceremony. Routine recovery-key typing is the largest exposure in the design, because the recovery key opens every cloud backup offline (R2 8.2 C3).
- **Detection instead of invalidation:** the app reads `LAContext.domainState.biometry.stateHash` (macOS 15+) at each unlock and sends it to the core. The core keeps the reference value (the app keeps no security state, R2 8.2 C4). On a change the core logs it, shows a persistent alert in the vault window, and holds approvals and owner actions until the owner acknowledges the change with a Touch ID owner action. This is detection, not prevention: a T-INS person who added a finger can also acknowledge it, but leaves a log entry the owner will see.
- **Decision rules from spikes:** if SP-4 shows `stateHash` is not stable across reboots, drop the alert (it would be noise) and keep `biometryAny`. If SP-2 shows `biometryAny` admits a password or Apple Watch path while `biometryCurrentSet` does not, switch both keys to `biometryCurrentSet`, because PD-05 outranks convenience.
- This trades T-INS protection for fewer recovery-key entries. It is listed for founder confirmation in 7.3.

### 6.4 Signed approval statement

**Encoding.** The signed bytes are the ASCII domain prefix `VAULT-APPROVAL\x00` followed by one CBOR array in core deterministic encoding (RFC 8949 section 4.2.1: shortest forms, definite lengths). Fixed positions, fixed types, no maps, no optional reordering. Absent values are CBOR `null`.

| Pos | Field | Type | Content and reason |
|---|---|---|---|
| 0 | `format` | uint | 1. Any change to fields, kinds or popup templates raises it. |
| 1 | `vault_id` | bstr 16 | Random per vault. A statement from another vault fails. |
| 2 | `key_id` | bstr 32 | SHA-256 of the approval public key (X9.63). Binds to the key epoch; re-enrolment and PD-19 rotation change it. |
| 3 | `request_id` | bstr 16 | Core CSPRNG. The handle for this one approval. May appear in logs and in the agent's reply. |
| 4 | `nonce` | bstr 32 | Core CSPRNG. Sent only to the GUI inside the statement; never to agents, never logged. An agent therefore cannot reconstruct the statement bytes for another signer. |
| 5 | `kind` | uint | Closed enum: use blind, hand-over, agent-typed value change, passkey sign-in, and each PD-06 owner action (lower guard level, enable hand-over, confirm place of use, clear versions, resume popups, change backup place, view value, copy value, re-issue recovery key, acknowledge biometry change). Stops an approval of one kind being used as another (PD-06, PD-11). |
| 6 | `secret_id` | bstr 16 or null | Which secret. Null for vault-wide owner actions. |
| 7 | `secret_version` | uint or null | Which version of that secret's record. |
| 8 | `place_of_use` | tstr or null | Canonical place from the vault's own record (C-4: one exact host), never the agent's claim. |
| 9 | `operation_digest` | bstr 32 or null | SHA-256 of the canonical operation (for a blind API use: method, host, header name; for an owner action: the new value of the changed setting). For an agent-typed value: HMAC-SHA-256 under a core subkey over the new value, so logs cannot be used to guess it. |
| 10 | `session_id` | bstr 16 or null | The core's id for the agent session (PD-03). A label, not a boundary. |
| 11 | `requester` | tstr | Agent program and start time as gathered by the vault, shown as "reported", never as verified (R1 A5). |
| 12 | `secret_name` | tstr | As stored. Marked in the popup as agent-written if an agent created the secret (FR-12). |
| 13 | `agent_reason` | tstr | Untrusted, length-capped, shown as untrusted (AG-06). |
| 14 | `shown_at` | uint | Core wall clock, Unix seconds, at the moment the popup is shown (C-2). Display and log only. |
| 15 | `expires_at` | uint | `shown_at + 300` (PD-07). Enforced on `mach_continuous_time`. |
| 16 | `grant_seconds` | uint or null | 3600 for use grants (PD-02); null for one-shot kinds. A duration, not a time: PD-02 and AC-41 count the hour from when the approval is given, so the core starts the grant when it verifies the signature and measures it on `mach_continuous_time`. The core ends the grant earlier at session end. |

There is no separate display digest. The app renders the popup only from the decoded statement, with a fixed template per `format` and `kind`, so the signed bytes are the displayed content (R2 8.2 C4). The app rejects any statement whose prefix, format or kind it does not know, and signs only bytes that arrived on the pinned connection to the core.

**Core procedure.**

1. An agent request that needs approval is queued. A re-call with the same agent request reference joins the queued or open request and mints nothing (C-3). A request never shown expires after 15 minutes as "no answer" and does not count toward the cut-off (C-2).
2. When the core is about to display it (one popup at a time, PD-07), it mints the statement, stores the exact bytes under `request_id` with state `pending`, and sends the bytes to the GUI listener.
3. The app shows the popup, and on an explicit yes signs the received bytes with the approval key. It returns `{request_id, signature}`. It never returns statement bytes. A no, cancel or timeout returns `{request_id, refused}`, which needs no signature: anything but a valid signed yes is a refusal.
4. The core looks up `request_id`, verifies the signature against **its stored bytes** and the pinned key whose hash equals `key_id`, checks state `pending` and the continuous clock against `expires_at`, then atomically moves the request to `consumed`. Consumption is keyed by `request_id`, never by a hash of the signature, because ECDSA signatures are malleable (R2 8.2 C5).
5. For use kinds the core creates an in-memory grant bound to `session_id` and `secret_id`, starting at verification and ending at the earlier of session end and `grant_seconds` later on the continuous clock. A guard-level change ends it (A-14).
6. Consumed and expired ids stay in memory until well after `expires_at`. A core restart drops all of them, and the vault is locked anyway.
7. Signature submissions are accepted only on the GUI listener. Agent-facing listeners can never submit one.

### 6.5 Minimum-version floor against downgrade

- Every vault binary carries a single integer `CFBundleVersion` build number.
- The core builds each listener's code-signing requirement at start and sets it once before resume (R1 F-12). The requirement is the designated requirement of a real Developer ID release build, copied from what `codesign -d -r-` prints for that build (not typed from memory), so it pins the Developer ID certificate chain and not just the Team ID, plus `identifier "<gui id>"` and `info [CFBundleVersion] >= "<floor>"`. The requirement language supports this comparison (section 5). Pinning the Developer ID chain matters because a team-ID-only clause would also match an Apple Development build from the same team, which can carry `get-task-allow` and has the same keychain access group.
- On each accepted connection the core also reads the peer's signing information (`SecCodeCreateWithXPCMessage`, `SecCodeCopySigningInformation`) and refuses a peer without the hardened runtime flag or with a `get-task-allow` entitlement (R2 4.6).
- `<floor>` is the maximum of the floor compiled into the core and the floor stored in the core's state. It only ever rises; each release that fixes a security bug in the app, CLI, shim or host raises it.
- The core also records in its database the lowest core build allowed to open it, and an older core refuses to serve.
- Why this holds: C-6 installs the core root-owned through the `.pkg`, so an agent cannot downgrade the core together with the app. It can keep an old app copy and launch it, but the core refuses that copy, and the old copy never receives `outer` or a statement.
- If SP-5 shows the requirement clause does not reject an older build, the fallback is for the core to read the peer's signed `Info.plist` through `SecCodeCreateWithXPCMessage` and `SecCodeCopySigningInformation` and refuse below the floor. That value is sealed by the signature, so it is equally trustworthy.

### 6.6 Touch ID unavailable (E-2): recovery-key break-glass unlock, constrained

**Is it safe given recovery-key phishing?** Not against every agent, and the documentation must say so.

- An agent host with System and App Protection Override can "capture every keystroke" (support 149699) and read the screen. A secure field in the genuine window does not stop that.
- The recovery key opens slot R in every cloud backup, which agents can copy (R2 8.2 C3, R5 8.3 C5). A recovery key typed on a compromised Mac means the whole vault, as of that moment, is exposed. Rotation afterwards protects only the future.

**Why accept it anyway.**

- It adds no new capability for an attacker: the key already opens everything through backups.
- It adds little new agent-inducible pressure. An agent cannot fake a fingerprint, and keychain deletion already forces recovery-key entry in every option (4.4). Whether an agent can make Touch ID unavailable is UNVERIFIED: on a desktop Mac, an agent host with Override driving System Settings might unpair or forget a Magic Keyboard with Touch ID without the admin password, which would create an agent-induced reason to type the key (spike SP-13). To blunt this, the break-glass window first shows the LocalAuthentication reason Touch ID failed (for example "no paired sensor") and tells the owner to re-pair or reconnect before typing anything.
- Without it, a dead sensor leaves the vault locked with no way back on this Mac. A full restore on another Mac also means typing the key.

**Rules.**

1. Initiated only by the owner, from the locked vault window ("Touch ID not working?"). The vault never asks for the recovery key unprompted, by popup, notification or agent reply. The documentation says so in those words.
2. Unlocks Free use only. Ask, hand-over, owner actions, viewing and copying still need Touch ID (PD-05, PD-06, PD-13) and stay refused.
3. Changes no keys and no slots. The next start is locked again.
4. Logged, and shown as a persistent banner.
5. When Touch ID works again, the vault requires recovery-key re-issue with Touch ID (PD-20) before any owner action other than viewing the log, and replaces the backup key (R5 8.3 C10).
6. Attempts are rate-limited for availability. Guessing a 130-bit key is not a concern.

**Alternative considered: a device-local break-glass code.** A second printed code whose slot lives only in `_vault` and never in backups would not open cloud backups if phished. Cost: a second paper secret the owner must keep apart from the recovery key, a change to PD-14 step 4, and a slot that still leaks through Time Machine of `_vault`. Not recommended for v1; listed for the founder.

### 6.7 What root and the admin password can do, stated for users

- **With the recommended design:** a process that gains root or the owner's admin password can replace the core or the app and capture the vault at the owner's next Touch ID unlock, and can edit any rule the core stores. The vault does not defend against this.
- **What the design does guarantee in that case:** a root process that only reads files, without waiting for an unlock, gets nothing usable.
- **User guidance:** do not enable Touch ID for `sudo` (R1 A10), and do not type the admin password when an agent asks.

---

## 7. Consequences and accepted compromises

### 7.1 Consequences for the build

- The vault app is a security component: hardened runtime, no `get-task-allow`, no DYLD or library-validation exceptions, native (no unfused Electron), no action from launch arguments, URL schemes, Apple Events or Services (R1 4.2 item 5, 8.3 item 6).
- The core needs a Mach service per peer class, a version-floor ratchet, an atomic slot rotation, owner-logout detection and a continuous-clock expiry.
- The app needs a Developer ID provisioning profile with the keychain access group (R2 R7), renewed by the team.
- The core's language must be able to call the Security framework for ECIES public-key wrapping, or HPKE if the fallback is taken. This is an input to the language panel.
- Audit-log checkpoint signing by a Secure Enclave key is dropped for v1 (R5 8.3 C8). The log head travels in the HMAC-authenticated backup manifest.

### 7.2 Accepted compromises

- The approval key and unlock key live in the owner's keychain, in the agents' account. The access group is the only barrier. If SP-1 fails, PD-23 cannot be claimed under any option.
- A compromised app can still obtain approvals one fingerprint at a time by showing one thing and signing another. Hardened runtime is the defence (SP-7). C2 limits this to per-touch damage rather than the whole vault.
- Persistent root and the admin password defeat the vault (6.7).
- `biometryAny` accepts a finger added later by someone with the Mac password (6.3).
- Break-glass exposes the recovery key to keystroke or screen capture by an agent host with Override (6.6).
- The recovery key, which is stronger than the VMK, passes through the vault app at setup type-back (PD-14 step 4), re-enrolment and break-glass. This is the same owner-session exposure for which A was rejected for the VMK. It is accepted because these events are rare and owner-initiated, while A exposes the VMK at every start. The app derives nothing from it and forwards it to the core at once.
- An agent that can delete the owner's keychain files can force a recovery-key ceremony (4.4).
- Sessions and the "reported" requester are labels, not boundaries (PD-03, R1 S6).

### 7.3 Conflicts with founder decisions (flagged, not overturned)

1. **PD-04 and PD-05 conflict (E-2).** Under PD-04 a Mac whose Touch ID is unavailable after a start never unlocks, so Free stops too, not just Ask as PD-05 says. Recommendation: amend PD-04 to "a fresh Touch ID, or, as a rare owner-initiated break-glass, the recovery key typed in the vault's own window, which restores Free only" and reword PD-05 and EC-20 to match.
2. **PD-13 under a Touch ID outage.** The owner cannot view or copy his own secrets until Touch ID returns, even after break-glass. For a password-manager replacement (D-10) that is severe. Options: accept it; or allow viewing under break-glass (weakens PD-06); or publish the backup derivation so the owner can decrypt a backup with stock tools on another machine (R5 8.3 C4). Founder choice.
3. **PD-26 is narrowed.** The Touch ID keys live in the owner's account. The VMK does not cross into it under C2.
4. **PD-23 "usable only by the genuine vault app"** really means any build signed by the vault team that carries the access group, at or above the core's floor. The user documentation should say that.
5. **PD-28.** A community build without its own Apple Developer team cannot carry the access group, so it cannot meet PD-23. The open-source promise must say the security properties apply only to builds signed by a team with its own profile.
6. **`biometryAny` versus `biometryCurrentSet`** trades physical-insider protection for fewer recovery-key entries. Recommended `biometryAny`; founder to confirm.
7. **Auto-login must be off.** This is a new owner requirement at setup (R2 F8).
8. **PD-20 after break-glass.** Re-issue needs Touch ID, so a key exposed during a Touch ID outage cannot be rotated until Touch ID returns. Accept, or allow re-issue proved by the recovery key itself.

---

## 8. Spikes that must pass before build

Each spike runs on a real Apple silicon Mac on macOS 15 and on the current release, with the built-in sensor and with a Magic Keyboard with Touch ID. "Gate" spikes block the build. "Decides" spikes choose between documented branches.

| ID | Spike | Pass criterion | Type |
|---|---|---|---|
| SP-1 | Access-group barrier (R2 T2, T7) | From an unsigned binary, an ad hoc signed binary, a different-team Developer ID app, and the vault's own CLI (same team, no access-group entitlement), all running as the owner: 0 items found, 0 signatures, 0 decryptions in 20 attempts each. The genuine GUI built with a Developer ID profile succeeds. Keys still work after a signed app update. | Gate |
| SP-2 | Biometry only (R2 T3, T4) | With `privateKeyUsage` plus `biometryAny`, fresh context, reuse 0, empty fallback title: in 10 attempts each, no password field, no Apple Watch approval, and no operation succeeds without a fingerprint match; after 5 failed matches the operation fails. Two operations in a row give two prompts. If `biometryAny` fails and `biometryCurrentSet` passes, use `biometryCurrentSet`. If both fail, PD-05 cannot be met: escalate. | Gate |
| SP-3 | Unwrap in the Secure Enclave (R2 T6) | The core, as `_vault`, wraps with the public key only. The app decrypts with `eciesEncryptionCofactorX963SHA256AESGCM` and gets a Touch ID prompt every time; cancel yields no plaintext; a deleted key gives a distinct error. If it fails, the HPKE fallback passes the same tests and matches an independent RFC 9180 implementation's test vectors. | Gate |
| SP-4 | Biometry change detection | Keys keep working after adding and removing a finger. `stateHash` is identical across 3 reboots and differs after each add and each remove. If not stable, the alert is dropped. | Decides |
| SP-5 | XPC and version floor (R1 T-06, T-19; R2 T11) | The GUI listener rejects 100% of: unsigned, ad hoc, other team, the vault CLI, a genuine older GUI below the floor, a same-team Apple Development build with a high `CFBundleVersion` and `get-task-allow`, the genuine GUI under `DYLD_INSERT_LIBRARIES`, and a connection from a second local account. It accepts the current GUI. The app refuses a user-domain look-alike service. If the `info [CFBundleVersion]` clause does not reject the old build, the signed-Info.plist fallback must. | Gate |
| SP-6 | Replay and rotation | A captured inner ciphertext replayed after restart is rejected in 10 out of 10 tries. In 50 forced kills or power cuts during rotation, the vault unlocks with Touch ID every time and never needs the recovery key. | Gate |
| SP-7 | Hostile access to the app (R1 T-11) | As the owner: `lldb` attach, `task_for_pid` and DYLD injection against the release GUI all fail. Root result recorded as information. | Gate |
| SP-8 | Keychain deletion | Record whether an owner-uid process can delete or corrupt the data protection keychain files. Pass: in every case the vault shows "Touch ID keys missing", never asks for the recovery key on its own, and loses no data. | Gate |
| SP-9 | Lifecycle (R2 T8, T12; R1 T-15) | After reboot, logout and login, app update, macOS minor update: locked, then unlocks with one Touch ID. Owner logout drops the VMK within 5 seconds; app crash and quit do not. Screen lock and fast user switching do not affect Free. A grant made before a 2-hour sleep is expired on wake. | Gate |
| SP-10 | Touch ID unavailable (R2 T9) | Lid closed with a non-Touch ID keyboard, keyboard unplugged, 5 failed matches, 48-hour rule, auto-login: each produces a distinct app state and the correct agent refusal. Break-glass is reachable only from the vault window and unlocks Free only. | Gate |
| SP-11 | Full Disk Access across accounts (R1 T-01) | Recorded as information. C2 holds either way. The result changes the threat model's PD-26 statement and confirms the rejection of B. | Informs |
| SP-12 | Prompt spoofing (R2 T5) | Recorded as information for the user documentation. | Informs |
| SP-13 | Agent-induced Touch ID outage | From an owner-uid process with Accessibility or Override, try to unpair or forget a Magic Keyboard with Touch ID, or disable Touch ID for unlock, without the admin password. Pass: impossible without the admin password. If possible: the break-glass window must show the failure reason and re-pair guidance first, and the founder is told that break-glass can be agent-induced on desktop Macs. | Gate |
| SP-14 | Key confinement without a Team ID (added 2026-12-08, PD-47, ADR 0043) | With ad hoc signing, the vault app creates the Touch ID bound Secure Enclave keys; a second ad hoc app, an unsigned binary and the vault CLI, all as the owner, try to find, load, sign with and decrypt with them, including copied key blobs and under `DYLD_INSERT_LIBRARIES`: 0 uses in 20 attempts each; the genuine app succeeds; keys survive an app update. Replaces the SP-1 "Developer ID app with profile succeeds" criterion until a paid account exists | Gate |
| SP-15 | Peer admission and hardened runtime without a Team ID (added 2026-12-08, PD-47, ADR 0043) | The core admits only the genuine app and helper through code-signing requirements pinned without a Team ID (for example the code directory hash recorded at install from the single package, ADR 0002); a re-signed or modified copy is refused; library injection into the app is refused: 0 admissions of a non-genuine peer in 20 attempts each; genuine peers admitted after an update | Gate |

R2 T1 (daemon Secure Enclave use) is not required, because C1 is rejected. Run it only under a revisit.

---

## 9. Revisit conditions

- **SP-1 fails** (another same-user process can use the vault's keys). PD-23 cannot be claimed in any option. Stop and escalate to the founder.
- **SP-2 fails for both flags.** PD-05 cannot be met as written. Escalate.
- **SP-7 fails** (same-user code can read or inject into the hardened app). C2 still protects the VMK, but approvals are forgeable. Reopen the app's process design, for example a minimal separate signer process.
- **Apple documents daemon access to biometric keys or the data protection keychain.** Move the unlock and approval keys into the core, removing the owner-session dependency.
- **Apple documents daemon Secure Enclave use, and T1 passes on two consecutive major releases.** Reconsider C1 only if a threat appears that a software inner key does not cover.
- **Evidence that `biometryAny` admits a password or Watch path on any release.** Switch to `biometryCurrentSet`.
- **Break-glass is used more than rarely,** or recovery-key phishing is seen in the field. Reconsider the device-local code (6.6) or removing break-glass.
- **The founder rejects break-glass (E-2).** A Touch ID outage then means a locked vault until Touch ID returns. Update PD-05 wording and user documentation accordingly.
- **PD-26 or C-6 changes** (for example the core moves into the app bundle, R1 option II). The downgrade argument in 6.5 must be redone, because an agent with App Management could then swap the core.
- **The core language panel picks a language that cannot call the Security framework.** Take the HPKE branch of 6.2.
- **Multi-user or team features begin (NFR-06).** Keys are per owner and per Mac today, and the statement has no principal field. Add one in a new `format` version.

---

## 10 Red-team review (2026-12-06)

**Reviewer role:** independent red-team reviewer for F1. **Method:** read sections 1 to 9, R1 section 8, R2 sections 4 to 8, R5 section 8, PRD section 0 and the CTO worklog, then attacked the recommendation as an owner-uid agent, malware with Full Disk Access, one-shot and persistent root, a thief, and a supply-chain attacker. Fresh fetches on 2026-12-07 (listed per challenge). Nothing was run. Sections 1 to 9 are unchanged; where this section disagrees with them, this section states what must change.

**Summary.** The custody choice (C2 over A, B and C1) survives every line of attack below. What does not survive is part of the reasoning built around it: the `biometryAny` argument fails for a thief who knows the Mac password, the recovery-key break-glass is weaker than the device-local code that 6.6 rejected, the T-ROOT-S and Full Disk Access "strong" ratings hold only while no build with the access group can be used as a decrypt oracle, and the core's trust anchors at rest have no stated integrity protection.

### 10.1 Challenges

**RT-1. A one-time copy of `slot_d.bin` plus one later finger-gated decrypt yields the VMK permanently.** Severity: **high**.

- Attack. `slot_d.bin` holds a matched pair, `K_e` and `outer_e`, in one file (6.1). The VMK changes only at recovery (PD-19). Anyone who reads that file once (a one-shot root from a single `sudo` the owner was talked into, an unencrypted Time Machine disk with the Mac, or Full Disk Access if T-01 goes the wrong way) holds a pair that stays valid for the VMK forever. Later, with no root, the attacker needs one decryption of `outer_e` by the unlock key. Any binary carrying the access group can do that: an old genuine build with a bug that decrypts caller-supplied input, a compromised current app (T-APP), or a same-team development build (RT-5). The owner gives one touch to what looks like the normal unlock prompt. `inner_e` plus `K_e` gives the VMK.
- Why the stated defences miss it. Rotation (4.4) only stops replay of a captured inner ciphertext *alone*; the snapshot carries its own `K_e`. The version floor (6.5) is enforced by the core on XPC, and its argument that "the old copy never receives `outer`" assumes `outer` comes only from the core. The keychain access group admits every build the team ever signed (TN3125; DTS, developer.apple.com/forums/thread/692904, profile allowlist `TEAMID.*`, checked 2026-12-07).
- Evidence. F1 6.1, 6.5, 6.7; R2 8.2 C2; R2 F12.
- Verdict: **must add mitigation and must change wording.** (a) Section 3 rows T-OFF, T-ROOT-S and Full Disk Access, and the 6.7 guarantee, become "strong while no build with the access group can be used as a decrypt oracle". (b) Version the keychain access group: when a release fixes a security bug in the GUI, the new build creates new unlock and approval keys in a new group (for example `TEAMID.vault.k2`), enrols them with a statement signed by the old approval key (one Touch ID), the core re-wraps slot D to the new unlock key, and the app deletes the old keys. Old builds then hold no usable key. This does not stop a same-team development build (RT-5), which can claim any `TEAMID.*` group, including the new one. (c) Evaluate, as a spike, rotating the unlock key at every unlock: one evaluated `LAContext` authorises both the decrypt of `outer` and an approval-key signature over a fresh unlock public key, so a stolen `outer_e` dies at the next unlock. Whether one evaluated context can authorise two Secure Enclave operations with one touch is UNVERIFIED.

**RT-2. The `biometryAny` argument (6.3) fails for a thief who knows the Mac password.** Severity: **high**. Founder-level.

- Attack. A MacBook is stolen after the password was shoulder-surfed, or a household member knows it. The person logs in, adds a finger (password required, which he has), unlocks the vault with that finger, acknowledges the biometry-change alert with the same finger (6.3 admits this), then views and copies every secret, one touch each (PD-13). Total loss.
- Why 6.3 is wrong here. 6.3 dismisses T-INS because such a person "already has the admin password and therefore root". Root defeats the vault only by waiting for the *owner's* next touch (6.7). A thief has no owner to wait for. An admin with physical access can also disable SIP from recovery, and may then be able to tamper with the app's `stateHash` report (reasoning, UNVERIFIED; F1 section 5 lists root attach as unconfirmed). Either way the alert is no control against him, because he can acknowledge it himself. The one barrier root cannot remove is the Secure Enclave ACL, and only `biometryCurrentSet` uses it against a new finger.
- Evidence. Apple, `biometryAny`: "The item is still accessible by Touch ID if fingers are added or removed" (developer.apple.com/documentation/security/secaccesscontrolcreateflags/biometryany, checked 2026-12-07). Password needed to change Touch ID settings (support.apple.com/en-us/102356, checked 2026-12-07).
- Counterpoint that stands. `biometryCurrentSet` makes every finger change a re-enrolment, and 6.3 is right that routine recovery-key entry is a large exposure. RT-3 removes that cost.
- Verdict: **must change.** Use `biometryCurrentSet` for both keys, with same-Mac re-enrolment proved by the device-local code of RT-3 rather than the recovery key. Finger changes are rare, owner-initiated events, not routine. If the founder rejects the device-local code, the choice between the flags returns to the founder with the theft case stated plainly, not as "T-INS already has root". SP-13 must also confirm that an Override agent cannot remove a fingerprint without the password.

**RT-3. Recovery-key break-glass, and agent-inducible re-enrolment, are the shortest path to total loss for an agent with no root.** Severity: **high**. Founder-level (E-2).

- Attack. Any owner-uid agent can copy the cloud backup (PD-18; R5 8.3 C5). It then needs only the 130-bit recovery key. Two agent paths lead the owner to type it on this Mac: (1) an Override agent captures keystrokes (support.apple.com/en-us/149699, per R1 8.1 row 29), or (2) any agent draws a look-alike window. The rule "initiated only by the owner" (6.6 rule 1) cannot be enforced against an Accessibility agent, which can click "Touch ID not working?" in the genuine window and then tell the owner the vault needs his key. Keychain deletion (4.4, SP-8) gives the agent a second way to make re-enrolment, and so recovery-key entry, necessary.
- The case for break-glass is overstated. 6.6 says that without break-glass "a dead sensor leaves the vault locked with no way back on this Mac". Under E-1 every supported Mac is Apple silicon, and a Magic Keyboard with Touch ID works with Apple silicon Macs (USB-C models need macOS 15.1 or later; support.apple.com/en-us/102356, checked 2026-12-07). So a dead built-in sensor is a hardware fix, not a lockout. The restart, 48-hour, five-failure and auto-login cases are cleared by the Mac password, not by break-glass. Whether fingerprints already enrolled work with a newly paired keyboard without re-enrolling is UNVERIFIED (the page is silent). If re-enrolment is needed, that is a finger change, which brings RT-2 into play.
- The rejected alternative is better. The device-local code in 6.6 is a second printed 130-bit secret whose slot exists only in `_vault` and never in backups. If phished, it gives a non-root agent nothing, because the agent cannot read `_vault`. One risk remains, as 6.6 notes: its slot travels in any Time Machine copy of `_vault`, so a Time Machine disk plus a phished code yields the VMK. That needs physical access or root, unlike the recovery key, which needs neither. One code covers three needs: break-glass, re-enrolment after keychain loss, and re-enrolment after a finger change under `biometryCurrentSet` (RT-2). The recovery key would then be typed only at setup type-back and when restoring on a new Mac. The cost is real but bounded: a second paper secret and a change to PD-14 step 4.
- Verdict: **must change.** Replace recovery-key break-glass and same-Mac re-enrolment with the device-local code. Keep rules 1 to 6 of 6.6 for it. If the founder declines a second paper secret, drop break-glass entirely, document "pair a Magic Keyboard with Touch ID" as the fix for a dead sensor, and keep the recovery key for new-Mac restore only. Either way, update the CTO's E-2 recommendation.

**RT-4. The core's trust anchors at rest have no stated integrity protection.** Severity: **high**. It needs less than RT-1: one write and no owner touch. It also exposes a hidden assumption: T-ROOT-S in 1.3 is defined as read-only, but a real one-shot privilege bug can usually write too.

- Attack. F1 never says where these are stored or how they are protected: the pinned approval public key and `key_id`, the unlock public key the core wraps `outer` to, the stored version floor, the owner uid, the `stateHash` reference, and the `uninitialized` state. If they are plain files in `_vault`, a one-shot root *write*, or Full Disk Access with write access if T-01 goes badly, can do two things. It can swap the approval key, which forges approvals with no finger, permanently. Or it can swap the unlock public key, so the core's next rotation wraps the VMK to an attacker key and the next start unlocks with no finger. That turns a one-shot event into lasting control without the owner's touch, which 6.7 does not state.
- Evidence. F1 6.1, 6.2, 6.5; R5 8.3 C6 (whole-file rollback is not detected).
- Verdict: **must add mitigation.** Keep every anchor inside the VMK-encrypted database, or protect it with a MAC under a VMK subkey. Check every anchor after unlock, before any approval is accepted or `outer` is rewritten. Fail closed. Pre-unlock checks use only the floor compiled into the core. The core enters `uninitialized` only when it holds no slot files and no database, never because of a flag.

**RT-5. A same-team Apple Development build carries the production access group.** Severity: **medium**.

- Attack. Provisioning profiles allowlist keychain groups by Team ID prefix (`TEAMID.*`; DTS, developer.apple.com/forums/thread/692904, checked 2026-12-07). Development profiles run only on registered devices (same thread), and those are the team's own Macs, which run agents heavily and keep the team's development certificate in the login keychain. An agent on such a Mac can build and sign a binary with the production access group. The core rejects it on XPC (6.5), but the binary can still use the keys as a decrypt or signing oracle (RT-1), behind a Touch ID sheet showing the genuine app name.
- Evidence. Thread 692904. Whether every development profile carries the wildcard, and whether an explicit, non-wildcard group list can be enforced, is UNVERIFIED.
- Verdict: **must add mitigation.** Add a "same-team Apple Development build that carries the group" case to SP-1. Keep development certificates off Macs that run a production vault. State in 7.3 item 4 that "genuine" includes development-signed builds on registered team devices.

**RT-6. Supply-chain compromise is not stated as a limit.** Severity: **medium**. Founder-level as a claims statement.

- Attack. A leaked Developer ID key or a compromised CI pipeline produces an app with a high `CFBundleVersion`, and it passes 6.5. Under C2 it never gets the VMK, but it can show one thing and sign another, one touch at a time, and it receives every value the owner views. A malicious core `.pkg` is root-equivalent and ends in total loss once the owner installs it.
- Evidence. F1 6.5 and 6.7; C-6.
- Verdict: **must add mitigation.** Add the limit to 6.7 and 7.2. Hand signing-key custody, reproducible builds and update transparency to F3 as requirements.

**RT-7. Agent-controlled text in the popup has no rendering rules.** Severity: **medium**.

- Attack. `secret_name`, `agent_reason`, `requester` and agent-supplied places of use are agent-written (PD-08, FR-12). Bidi overrides, homoglyph hosts (a Cyrillic "а" in `аpi.stripe.com`), embedded newlines that imitate template lines, and very long strings can make the popup say something other than what the statement means. The owner then signs a true statement he misread.
- Evidence. F1 6.4 ("fixed template" only); R1 8.2 A5.
- Verdict: **must add mitigation.** Remove or escape Unicode control and bidi characters. Show hosts in ASCII or punycode, with any IDN form beside them and marked. Keep each field on one line with a length cap. Show agent text only in a visually separate "written by the agent" area below the trusted fields. Add a test set of hostile strings to SP-12.

**RT-8. External cryptography review was dropped.** Severity: **medium**.

- Issue. R2 8.2 C1 asked that "a cryptography reviewer should still sign off on the layering". F1 adds more design on top of it: the nested ECIES and ChaCha20-Poly1305 envelopes, epoch AAD and rotation, the HPKE fallback, and the CBOR statement. No primitive is custom, but the composition is protocol design, and the project rules forbid custom cryptography.
- Verdict: **must add mitigation.** Add a gate to section 8: an independent cryptographer reviews 6.1, 6.2 and 6.4 before build.

**RT-9. "Never usable again" holds only after a successful unlock.** Severity: **low**.

- The core cannot rotate while locked, because re-sealing needs the VMK. If an app compromise suppresses delivery, every retry gets the same epoch `e`, and the captured inner ciphertext stays valid until a later unlock succeeds. Deleted `K_e` values also survive in APFS local snapshots and on SSD blocks, which only root can read (already T-ROOT-S).
- Verdict: **recommendation survives;** correct the wording in 4.4 and the decision paragraph.

**RT-10. Same-uid denial of service against the app.** Severity: **low**.

- An agent can SIGKILL the vault app (R1 F-07: same-uid signals), either during the unlock prompt after a restart, which keeps the vault locked so Free stops, or during a popup, which stalls Ask. Availability only.
- Verdict: **must add mitigation (small).** The app runs under launchd KeepAlive. The core logs app disappearances and shows them in the vault window. An app disconnect while a popup is open counts as "no answer" under PD-07.

**RT-11. An Accessibility agent can drive the genuine app.** Severity: **low** (inside the PD-23 limit).

- An agent can click "Yes" in a popup, or start an owner action such as lowering a guard level in the vault window. That leaves only the system Touch ID sheet between the agent and the action, and an owner who touches out of habit approves it. PD-23 makes no claim against screen-controlling agents, so this is within the founder's decision.
- Verdict: **recommendation survives.** Make the Touch ID sheet itself the only "yes", with no separate click, so a synthetic click adds nothing. Keep the 7K2Q code.

**RT-12. Lifecycle gaps in the spikes.** Severity: **low**.

- `biometryAny` requires Touch ID "enrolled with at least one finger" (Apple page above), so removing every finger may disable the keys. A login password change and Migration Assistant copying `_vault` to a new Mac are not in SP-9.
- Verdict: **must add mitigation.** Add these three cases to SP-4 and SP-9. Expected result: "Touch ID keys missing" with no data loss.

### 10.2 Lines of attack the recommendation survives

- **Rejecting B.** Survives. Time Machine, one-shot root and Full Disk Access (if T-01 is positive) each mean total loss with no finger.
- **Rejecting C1.** Survives. The daemon Secure Enclave path is unsupported (R2 F10), and its key blob is a bearer token (R2 F12), so it adds nothing over a software inner key.
- **C2 over A against app compromise alone.** Survives. Without a copy of `_vault`, the app sees only an epoch-bound inner ciphertext (RT-1 covers the combined case).
- **Thief who does not know the password.** Survives. Touch ID needs the password after a restart (support 102356), and `outer` needs the Secure Enclave plus an enrolled finger.
- **Statement consumption and replay.** Survives. Requests are consumed by `request_id`, the core verifies against bytes it stored itself, and the nonce never reaches agents. Canonical encoding matters only for display, because the core never re-encodes.
- **Version floor on XPC.** Survives. The requirement language compares strings "with the `kCFCompareNumerically` option flag; for example, "17.4" is greater than "7.4"" (Code Signing Requirement Language, checked 2026-12-07).
- **Continuous clock, look-alike core via privileged XPC, owner-uid check.** Survive.
- **Performance.** Survives. One Touch ID, milliseconds of cryptography and one full fsync per start.
- **Persistent root and the admin password.** Correctly stated as a limit in 6.7. Add the theft case from RT-2 and the supply-chain case from RT-6 next to it.
- **Founder decisions.** F1 does not overturn any PD or D decision. The PD-04 and PD-05 conflict is flagged correctly in 7.3. RT-2 and RT-3 change the recommendations that go to the founder under 7.3 items 1 and 6 and E-2. They do not change the decisions themselves.

### 10.3 Final verdict

**Custody option C2 survives; F1 must change before approval.** Required changes:

1. Use `biometryCurrentSet` and a device-local code for break-glass and same-Mac re-enrolment, in place of `biometryAny` and recovery-key break-glass. Both are founder-level.
2. Protect the core's trust anchors with a VMK-bound MAC or the database, failing closed.
3. Restate the T-ROOT-S and Full Disk Access ratings as conditional on there being no decrypt oracle, and add access-group versioning.
4. Add popup text rules, a cryptography review gate, and the supply-chain limit.
