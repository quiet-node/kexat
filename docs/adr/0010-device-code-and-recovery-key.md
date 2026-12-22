# ADR 0010: Device-local unlock code for break-glass and re-enrolment; recovery key opens backups only

## Status

Accepted 2026-12-07 (PD-31; E-2, E-7; formerly PRD OQ-32). Removal of local slot R proposed (SA-D4) and acknowledged (FND-04). Pending internal cryptography review (ADR 0042; the slot L part and spike SA/S-4 are removed from the first release by PD-45). Amended 2026-12-07 (SEC-09, IND-04; PD-31; see Amendments). Amended 2026-12-08 (PD-45): the first release adopts option 3, no break-glass. Amended 2026-12-08 (PD-46, see Amendment): external review gate superseded by ADR 0042. Amended 2026-12-21 (see Amendment, agent-first 0.1 scope; accepted with ADR 0059 on 2026-12-21): in 0.1 the recovery key is shown once in the owner's terminal, typed back once and never stored; it still opens backups only.

## Date

2026-12-07

## Context and problem

A Mac whose Touch ID stops working cannot unlock after a restart, so Free stops too (E-2, PD-04 with PD-05). A fingerprint change under `biometryCurrentSet` or deleted keychain keys also strands the owner. The first F1 draft used the recovery key for break-glass and re-enrolment; F1 RT-3 showed that makes the owner type the one secret that opens cloud backups on a Mac where an agent may capture keystrokes or draw look-alike windows.

## Requirements and constraints

- PD-04, PD-05, PD-19, PD-20, EC-20, FR-33, FS-04; E-2, E-7 (owner prints two secrets), F1 RT-3 (high).
- Decision panel F5: re-issue is a full key rotation including F1 slot R.

## Options considered

1. **Device-local unlock code (DC), separate from the recovery key (chosen).** A second printed 130-bit secret whose slot exists only on this Mac and in no backup.
2. **Recovery-key break-glass (F1 first draft):** shortest path to total loss for a non-root agent that copies the cloud backup and phishes the key.
3. **No break-glass:** a dead built-in sensor is fixed by pairing a Magic Keyboard with Touch ID; F1 RT-3 notes this works on Apple silicon (USB-C models need macOS 15.1 or later); the restart, 48-hour, five-failure and auto-login cases are cleared by the Mac password. Fallback if a second paper secret is declined.
4. **Keep a local slot R (recovery key opens the live vault):** SA-D4 rejects it because a found recovery key plus read of the core account's files opens the live vault (F5 RT-2 seam).

## Trade-off analysis

DC costs the owner a second paper secret (E-7 changes PD-14 step 4) but means the recovery key is typed only in a real recovery, which cuts phishing exposure. `data/` is excluded from Time Machine, but local APFS snapshots still hold `slot_l.bin` for up to 24 hours and are readable by root (SA 5.3, T-098), so root, or Full Disk Access if TM/SP-01 fails, plus a phished code yields the VMK; this needs root or that access, unlike the recovery key (F1 RT-3, IND-12). SA-D4 deletes slot R, so the recovery key opens backups only, and an owner who lost both Touch ID keys and DC restores from backup, which rotates everything. Slot L is an HPKE wrap so the core can re-wrap it after a master-key rotation without the code being typed.

## Security and operational implications

- DC: 130 bits CSPRNG, paper only, never in any backup; X25519 key pair derived by HKDF(IKM = DC, salt = vault id, info `device-code-hpke/v1`); slot L: HPKE base mode `DHKEM(X25519, HKDF-SHA256)`, `HKDF-SHA256`, `ChaCha20-Poly1305`, info `vault/slot-L/v1` || vault id, AAD slot epoch.
- Break-glass: only from the locked Kexat window on the owner's initiative, secure field, growing attempt delay capped at one minute; state `unlocked_breakglass` serves Free only and refuses Ask, hand-over, owner actions, view and copy; logged with a persistent banner; next start is locked again. Requires device-code re-issue once Touch ID works.
- Kexat never asks for either paper secret by popup, notification or agent reply.
- The recovery key typed in a real recovery still passes through the app, rare and owner-initiated.
- The HPKE composition is new and goes to ADR 0033; alternative if rejected: every MK rotation also issues a new device code.

## Evidence

- Decision panels F1 (findings RT-2, RT-3) and F5 (finding RT-2), as summarised in this ADR; [SYSTEM_ARCHITECTURE 5.2, 6.15, 6.16, SA-D4, SA/S-4](../architecture/SYSTEM_ARCHITECTURE.md); [SECURITY_ARCHITECTURE 5.1 to 5.3](../security/SECURITY_ARCHITECTURE.md); stated limits E-2 and E-7 (PRD PD-31).
- HPKE: RFC 9180, https://www.rfc-editor.org/rfc/rfc9180 (primary; not fetched in this task, cited as in SA 5.2).
- Magic Keyboard with Touch ID on Apple silicon: https://support.apple.com/en-gb/102356 .
- Whether enrolled fingerprints work with a newly paired keyboard without re-enrolment is UNVERIFIED (F1 RT-3).

## Decision

Introduce a device-local unlock code (DC) shown once at setup next to the recovery key. DC opens slot L for break-glass (Free only) and same-Mac re-enrolment. The recovery key opens backups only; there is no local slot R. Re-issuing either secret follows the staged-operation rules in SA 5.3.1 and full-rotation rules in ADR 0016.

## Consequences and accepted compromises

- Two paper secrets to keep apart; the loss of both on a working Mac forces a restore from backup.
- PD-13 (view and copy) stays unavailable during break-glass.
- This deviates from the first F1 text, which kept slot R; acknowledged (FND-04, see Status).
- Deleting keychain files can force a re-enrolment ceremony.

## Revisit conditions

- Break-glass is used more than rarely, or code phishing is seen in the field: drop break-glass and require a paired Touch ID keyboard.
- A second paper secret is declined: drop break-glass entirely (option 3).
- The cryptography review rejects the HPKE slot: re-issue DC on every rotation.

## Amendment (2026-12-07)

Design-review concerns SEC-09 and IND-04, and acknowledgement of FND-04. Confirmation was tracked as PRD OQ-32.

- **Break-glass only during a real outage (SEC-09).** The core accepts the device code for break-glass only when Touch ID cannot unlock in this boot: the app reported a LocalAuthentication unavailability error, or Secure Enclave keys missing or invalidated, and no Touch ID unlock has succeeded since this boot. Otherwise the app does not offer the field and the core refuses (SECURITY_ARCHITECTURE 4.9).
- **At most three uses.** The core counts break-glass uses since the last device-code re-issue and refuses after three; an outage that spans more than three restarts stops Free until Touch ID works again. At the first successful Touch ID unlock after any break-glass, agents stay refused until the owner completes the device-code re-issue (one extra Touch ID), so an owner who only unlocks still triggers it.
- **24-hour wait before re-enrolment (IND-04).** When the app first reports "fingerprints changed" or "keys missing", the core starts a waiting period of 24 hours, as the starting value, before new keys can be enrolled, with a persistent Kexat window banner and a log entry. The wait also covers "keys missing", because a thief who knows the login password could otherwise delete the keychain items and skip it. During the wait the vault stays in its current state: still unlocked if the Mac has not restarted, otherwise locked with break-glass available (Free only). This gives the owner time to erase a stolen Mac with Find My (T-099); a thief who keeps the Mac offline waits it out.
- **Stated limit and setup copy.** "Never keep the device code with the Mac. With the Mac and your login password, it opens Free secrets at once and gives full control of the vault after a 24-hour wait." (same text in SA 6.2 step 7 and SECURITY_ARCHITECTURE 4.9.) A T-099 case is added to spike F1/SP-13.
- **No local recovery slot (FND-04).** SA-D4 is acknowledged for the security gain: the recovery key opens backups only.

## Amendment (2026-12-07, PD-31)

On 2026-12-07 PRD OQ-32 was decided as recommended, with no change; the decision is PRD PD-31. It covers the device code printed at setup, break-glass for Free use only during a real outage and at most three times before a forced re-issue, the re-issue before agents are served after any break-glass, the 24-hour wait before re-enrolment, no local recovery-key slot, and no automatic master-key drop after a long screen lock. "Confirmation was tracked as PRD OQ-32" above now reads as decided by PD-31. The revisit condition on declining a second paper secret no longer applies. The pending spike SA/S-4 and the external cryptography review (ADR 0033) are unchanged.

## Amendment (2026-12-08, PD-45 cut list)

PRD PD-45 (2026-12-08) accepted the first-release cut list. The first release adopts option 3 above, "No break-glass", this ADR's pre-named fallback. The Decision, the DC and slot L text, the break-glass text and the earlier amendments above stay as written for the record; for the first release they are replaced as follows.

- **No device code, no slot L, no break-glass, no 24-hour wait.** Setup prints only the recovery key. There is no second paper secret, no `slot_l.bin`, no `unlocked_breakglass` state and no waiting period.
- **Touch ID cannot unlock.** Kexat stays locked, Free included, until Touch ID works again (for example by pairing a Magic Keyboard with Touch ID) or the owner restores from backup. An unplugged or unpaired Touch ID keyboard is Touch ID temporarily unavailable (PD-05, PD-40), with no separate state.
- **Fingerprint change or missing Touch ID keys.** After a `biometryCurrentSet` invalidation or when the Touch ID keys go missing, new keys come only from a restore from backup with the recovery key. The restore rotates every key and prints a new recovery key (ADR 0016).
- **No local slot R.** SA-D4 stands: the recovery key opens backups only and never opens the live vault on this Mac.
- **T-099 (thief with the Mac and the login password adds a finger).** The thief has no recovery key and so cannot re-enrol. The 24-hour wait is no longer needed for this case.
- **Stated costs.** Any fingerprint change means a restore. The recovery key is typed on this Mac in that rare event, the F1 RT-3 residual, accepted in PD-45. While Touch ID is broken, agents get nothing until Touch ID works or a restore is done.
- **Review scope.** The slot L HPKE composition and its derivation leave the ADR 0033 review scope. Spike SA/S-4 tested only slot L: that part is removed from the first release.
- **Revisit condition.** A later release may reintroduce device-code break-glass, with or without a waiting period, only through a new ADR; the original Decision text above is the starting point for it.

## Amendment (2026-12-08, PD-46 zero budget)

PRD PD-46 and ADR 0042 replace the external cryptography review gate of ADR 0033 with test vectors checked against independent implementations plus an internal adversarial review recorded before build (ADR 0042). A blocking internal finding blocks build and release. Slot L is not in the first release (PD-45), so nothing from this ADR is on the review list; the references to ADR 0033 above are historical. The no-custom-cryptography rule stands, and no guard changes.

## Amendment (2026-12-21): agent-first 0.1 scope (ADR 0059, Proposed)

ADR 0059 item 16 (PRD OQ-128) proposes that the recovery key, in the PD-20 format, is shown once at install in the owner's terminal and never stored, and that the owner types it back once to prove it. A lost paper recovery key makes every backup unopenable, which is a stated limit of 0.1. The recovery key still opens backups only, and the removal of slot L by PD-45 is unchanged. The original decision stays in force for 0.2 and later, and for 0.1 too until ADR 0059 is accepted and OQ-128 is ruled.
