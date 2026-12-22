# ADR 0009: Secure Enclave keys: biometryCurrentSet, data protection keychain access group, group versioning

## Status

Accepted 2026-12-07 (decision panel F1). Amended 2026-12-07; the earlier status "Pending (TM 17 item 3, biometry flag)" is corrected by the Amendment (IND-10, OPE-03). The re-enrolment consequence: accepted 2026-12-07 (PD-31), see Amendment (2026-12-07, PD-31). Pending spikes F1/SP-1, F1/SP-2, F1/SP-4. Amended 2026-12-08 (PD-45, see Amendment). Amended 2026-12-08 (PD-47, see Amendment): no Team ID access group; confinement pending F1/SP-14. Amended 2026-12-09 (PD-48, PD-50, PD-51, see Amendment): Rust core verifies; keys stay in the Swift app. Amended 2026-12-11 (see Amendment): trade-off rationale after PD-45. Amended 2026-12-21 (see Amendment, agent-first 0.1 scope; accepted with ADR 0059 on 2026-12-21): no Secure Enclave keys and no Touch ID in 0.1; they return with the Mac app in 0.2.

## Date

2026-12-07

## Context and problem

The approval key and the unlock key must be fingerprint-gated Secure Enclave keys usable only by the genuine Kexat app. Because the core cannot use the data protection keychain (ADR 0008), the keys live in the owner's keychain behind a Team ID access group. The first F1 draft chose `biometryAny` with a change alert; finding F1 RT-2 showed that fails against a thief who knows the Mac password.

## Requirements and constraints

- PD-23, PD-05, PD-06, FR-11, SEC-20, E-6 (open-source builds), EC-20 (Touch ID outages).
- F1 RT-1 (access group admits every build the team ever signed), RT-2, RT-5 (development builds).

## Options considered

1. **`biometryCurrentSet` for both keys (chosen).** A finger change invalidates the keys and forces re-enrolment (ADR 0010).
2. **`biometryAny` with a biometry-change alert (F1 first draft).** Fewer re-enrolments, but a thief with the Mac password can add a finger and approve everything.
3. **`userPresence`:** admits the device passcode; violates PD-05.
4. **Keys outside an access group or in the file-based keychain:** not usable by the core and not documented as a barrier.

## Trade-off analysis

`biometryCurrentSet` is the only flag where the Secure Enclave ACL, which root cannot remove, stops a physical thief who has the password. It makes finger changes rare, owner-initiated re-enrolments, made cheap and non-phishable by the device-local code (ADR 0010). Versioning the access group (`<TEAMID>.<id>.k<N>`) on every app security fix makes an old build's keys useless, closing the "old genuine build as decrypt oracle" gap at the cost of a rotation procedure at the next unlock (one Touch ID).

## Security and operational implications

- Two separate keys, P-256, `privateKeyUsage` plus `biometryCurrentSet`: approval key (ECDSA signatures) and unlock key (ECIES cofactor X9.63 SHA-256 AES-GCM; HPKE `P256_SHA256_AES_GCM_256` fallback if F1/SP-3 fails).
- Access-group bump flow: the app creates keys in `k<N+1>`; the core enrols them with a `rotate_device_keys` statement signed by the old approval key; slot D is re-wrapped to the new unlock key; the app deletes the old keys. Each release's app carries entitlements for the current and previous group.
- No Apple Development certificates on Macs that run a production vault (F1 RT-5); a same-team development build carrying the group is a case in F1/SP-1.
- App Attest is unavailable on Mac, so first enrolment is trust on first use.
- Community builds without their own Team ID and profile cannot carry the group (E-6); the documentation says so.
- Whether `biometryAny` admits a password or Watch path is UNVERIFIED (F1/SP-2); `LAContext.domainState.biometry.stateHash` change semantics are UNVERIFIED (F1/SP-4) and the hash is a diagnostic only.

## Evidence

- Decision panel F1 (findings RT-1, RT-2, RT-5), as summarised in this ADR; [R2 F2 to F5, F11 to F13](../research/tech/R2-secure-enclave-approvals-keys.md); [SYSTEM_ARCHITECTURE 5.2, 6.3 step 9](../architecture/SYSTEM_ARCHITECTURE.md); [THREAT_MODEL 17 item 3](../security/THREAT_MODEL.md)
- Flags: https://developer.apple.com/documentation/security/secaccesscontrolcreateflags ; `biometryAny`: https://developer.apple.com/documentation/security/secaccesscontrolcreateflags/biometryany (checked 2026-12-07).
- Keychain access groups and profiles: https://developer.apple.com/documentation/technotes/tn3125-inside-code-signing-provisioning-profiles ; DTS on `TEAMID.*` allowlists: https://developer.apple.com/forums/thread/692904 .
- `LADomainStateBiometry`: https://developer.apple.com/documentation/localauthentication/ladomainstatebiometry (checked 2026-12-06).
- Touch ID settings and password: https://support.apple.com/en-us/102356 .

## Decision

Create the approval key and the unlock key as separate Secure Enclave P-256 keys with `biometryCurrentSet` and `privateKeyUsage`, in the data protection keychain under the versioned access group `<TEAMID>.<id>.k<N>`. Bump the group on each security release of the app, rotating keys with a statement signed by the old approval key. Show "fingerprints changed" or "Touch ID keys missing" and offer re-enrolment with the device code (ADR 0010); never ask for a paper secret unprompted.

## Consequences and accepted compromises

- Any fingerprint change (or keychain deletion) forces a re-enrolment with the device code.
- A thief with root or the admin password who waits for the owner's next touch still wins (stated).
- A screen-controlling or Accessibility agent can drive the genuine app; the Touch ID sheet is the only yes (ADR 0011).
- "Genuine app" means any build signed by the Kexat team that carries the group at or above the floor.
- The biometry flag choice needed confirmation (TM 17 item 3); settled by the Amendments below.

## Revisit conditions

- F1/SP-2 fails for both flags: PD-05 cannot be met as written; raise it in PRD section 21.
- Evidence that `biometryCurrentSet` admits a password or Watch path on any release: re-evaluate the flag through PRD section 21.
- F1/SP-7 fails (same-user code can read or inject into the hardened app): reopen the app process design, for example a minimal separate signer process.
- Apple documents daemon access to the data protection keychain: move keys into the core.

## Amendment (2026-12-07)

Design-review concerns IND-10 and OPE-03.

- **Status.** Decision panel F1 fixed `biometryCurrentSet` and is final, so this ADR is Accepted. Its consequence (every fingerprint added or removed invalidates the keys and requires re-enrolment with the device code, after the waiting period in the ADR 0010 amendment) is information recorded in PRD OQ-32, not a pending decision. The earlier citation "TM 17 item 3" was wrong; that item is now theft with a known login password.
- **Skipped releases.** The app carries entitlements for every keychain access group still inside the 12-month support window (ADR 0035), not only the current and previous group, and rotates through the chain (for example k1 to k2 to k3) in one unlock. An owner who skipped a security release therefore does not fall into re-enrolment. The skip-version case is added to spikes F3/S7 and F1/SP-6.

## Amendment (2026-12-07, PD-31)

On 2026-12-07 PRD OQ-32 was decided as recommended, with no change; the decision is PRD PD-31. The re-enrolment consequence of `biometryCurrentSet` above (a fingerprint change invalidates the keys; new keys are enrolled only after the 24-hour wait, with a banner and a log entry) is part of that decision. The reference to PRD OQ-32 above now reads as PD-31. Nothing in this ADR about builds from source, forks or development builds is decided by this amendment; that remains open as PRD OQ-36.

## Amendment (2026-12-08, PD-45 cut list)

PRD PD-45 (2026-12-08) removes the device code and the 24-hour wait from the first release (ADR 0010 amendment). Every "re-enrolment with the device code", and "after the waiting period" above, now reads: after a fingerprint change or when the Touch ID keys go missing, new keys come only from a restore from backup with the recovery key, which rotates every key and prints a new recovery key. The app still shows "fingerprints changed" or "Touch ID keys missing", and offers the restore. `biometryCurrentSet` is unchanged. The cost is stated in ADR 0010: any fingerprint change means a restore.

## Amendment (2026-12-08, PD-47 no paid Apple account)

Read with ADR 0043. Without a paid Apple account there is no Team ID and therefore no `<TEAMID>.<id>.k<N>` access group. Spike F1/SP-14 (key confinement without a Team ID) decides whether Touch ID bound Secure Enclave keys created by the ad hoc signed Kexat app stay unusable by a second ad hoc app, an unsigned binary and the `kexat` CLI, including from copied key blobs and under `DYLD_INSERT_LIBRARIES`. Pass: 0 uses in 20 attempts each, the genuine app succeeds, and the keys survive an app update. F1/SP-1 keeps its attacks; its "Developer ID app with profile succeeds" criterion is replaced by F1/SP-14 until a paid account exists.

Until F1/SP-14 passes, the Team ID statements above (the access group, group versioning on each app security fix, and "genuine app means any build signed by the Kexat team") are not a design to build on, and the PD-23 claim is conditioned on F1/SP-14 (SEC 11). If F1/SP-14 passes, a further amendment records the confinement mechanism and how an old build's keys are retired. If it fails, dependent work stops and the maintainers choose between paying and a stated weaker guard (SEC 11.2); there is no silent fallback. The statement that community builds need their own Team ID is void: a fork or build from source is a different app and is covered by the same spike.

## Amendment (2026-12-09, PD-48, PD-50, PD-51)

Read with ADR 0044 and ADR 0045. The app stays Swift and keeps both Secure Enclave keys, `biometryCurrentSet`, LocalAuthentication and the popup; nothing about key creation, flags or confinement changes. The Rust core verifies approval signatures with `p256` (verify only, ADR 0045) against the pinned approval public key, and the app exchanges statements and signatures with the core over the owner socket (ADR 0044). How the core seals slot D to the unlock public key is open (ADR 0008 amendment of 2026-12-09). In spike F1/SP-14, "the vault CLI" is the Rust `kexat` binary. PRD OQ-36, cited in the PD-31 amendment above for builds from source, is closed as moot (PD-48); builds from source are covered by F1/SP-14 as the PD-47 amendment says.

## Amendment (2026-12-11): trade-off rationale after PD-45

The Trade-off analysis above justifies `biometryCurrentSet` partly by finger-change re-enrolments "made cheap and non-phishable by the device-local code (ADR 0010)". PD-45 removed the device code from the first release, so that part of the rationale no longer holds. What still holds: `biometryCurrentSet` is the only flag where the Secure Enclave ACL stops a physical thief who knows the login password (THREAT_MODEL T-099). Its cost in the first release is the one PD-45 (b) states: any fingerprint change, or keys gone missing, means a restore from backup with the recovery key typed on this Mac (RISK_REGISTER R-52, R-65; ADR 0010). F1 RT-2 tied the flag to the device code and said the choice between the flags returns to the maintainers, with the theft case stated plainly, if the code were rejected. No document records that the alternative flag was weighed again when PD-45 was decided; PD-45 records the cost and keeps the flag. This amendment changes nothing: the flag stays `biometryCurrentSet`, and any change to it is a new decision raised through PRD section 21.

## Amendment (2026-12-21): agent-first 0.1 scope (ADR 0059, Proposed)

ADR 0059 items 2, 13 and 17 (PRD OQ-115, OQ-116, OQ-125) propose that 0.1 has no Secure Enclave keys and no Touch ID, because 0.1 has no Mac app. The `biometryCurrentSet` flag, the access group and the group versioning of this ADR return with the Mac app in 0.2. The original decision stays in force for 0.2, and for 0.1 too until ADR 0059 is accepted and OQ-115, OQ-116 and OQ-125 are ruled.
