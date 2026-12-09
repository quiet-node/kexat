# ADR 0016: Key hierarchy and HKDF label registry; re-issue is a full rotation

## Status

Accepted (F5 ruling, F5 RT-2, RT-8). Pending spike F5/SP-10 and internal cryptography review (ADR 0042). Amended 2026-12-07 (REL-02, review SEC-05, IND-13; founder answers, PD-37 e; see Amendments). Amended 2026-12-08 (PD-45, see Amendment). Amended 2026-12-08 (PD-46, see Amendment): external review gate superseded by ADR 0042.

## Date

2026-12-07

## Context and problem

F1 and F5 each defined keys and derivations. F5 RT-2 found that re-issuing the recovery key (PD-20) kept the master key, K_name and K_val unchanged, so a found old recovery key plus any old backup still opened current material. Trust anchors at rest had no stated integrity protection (F1 RT-4).

## Requirements and constraints

- PD-19, PD-20, NFR-06 (vault id in every derivation and AAD), SEC-13, FR-33, FS-04.
- No custom cryptography; one registry shared by F1 and F5 (F5 RT-2, RT-8).

## Options considered

1. **One registry, HKDF-SHA256 with published labels and test vectors; re-issue and recovery rotate everything (chosen).**
2. **Re-issue replaces only RK, identity, recipient and K_auth (F5 6.7 first draft):** rejected by F5 RT-2.
3. **Anchors as plain files:** a one-shot root write can swap the approval key or the unlock public key (F1 RT-4); rejected.

## Trade-off analysis

A full rotation on re-issue reseals every version (a one-off cost proportional to history, seconds at single-user scale) and retires the old key's power over live data. It cannot retire old backup files outside the vault's reach. Keeping anchors inside the VMK-encrypted database, authenticated by SQLCipher's page HMAC under a VMK-derived key, removes the unprotected-at-rest case at the cost of verifying them after every unlock before any approval is accepted or slot rewritten.

## Security and operational implications

- Keys: RK (130 bits, paper only); backup identity seed HKDF(RK as 17 bytes, salt `recovery-salt/v1`, info `backup-age-identity/v1`); K_auth, K_bk (never stored; wraps K_val in the manifest); DC and its X25519 key pair; VMK; inner key K_e; Secure Enclave unlock and approval keys; K_db, K_val, K_opd derived from VMK with vault id as salt; K_name (random, retired keys kept); gateway tokens day two (SA 5.2 has the full table and labels).
- Rotation matrix: unlock rotates K_e; recovery key re-issue rotates RK, VMK and subkeys, K_name and the epoch, and re-wraps slot D and slot L without the code typed; restore on a new Mac rotates everything (SEC 5.3).
- Staged multi-step operations (SA 5.3.1): files built in `data/staging/<operation id>/`, promoted by renames finished with an atomic `committed` marker; a crash never leaves committed state that depends on a paper secret the owner never wrote.
- Crockford base32 decoding for RK and DC, constant-time comparison for MACs, tags and tokens.
- Trust anchors (approval public key and id, unlock public key, access-group version, owner uid, peer floor, core floor, slot epoch, domain-state hash) fail closed on mismatch.
- Stated limit: copies of old backups outside the vault's reach stay readable with the old recovery key (F5 7.1 item 4).

## Evidence

- [F5 6.1, 6.7, 10 RT-2, RT-8](../architecture/decisions/F5-storage-log-backup.md); [F1 6.1, 10 RT-4](../architecture/decisions/F1-key-custody-unlock-approval.md); [SYSTEM_ARCHITECTURE 5.1 to 5.3, 6.14, 6.15](../architecture/SYSTEM_ARCHITECTURE.md); [SECURITY_ARCHITECTURE 5.1 to 5.3, 5.5](../security/SECURITY_ARCHITECTURE.md)
- HKDF: https://www.rfc-editor.org/rfc/rfc5869 ; CryptoKit: https://developer.apple.com/documentation/cryptokit ; Crockford base32: https://www.crockford.com/base32.html
- Vectors for HKDF, ChaChaPoly and Crockford are spike F5/SP-10.

## Decision

Adopt the single label registry and key table in SA 5.2, with a full rotation (new VMK, subkeys, K_name, K_val reseal, recipient, K_auth, epoch +1) on recovery and on recovery-key re-issue, anchors held in the encrypted database and checked after every unlock, and staged promotion for every multi-step operation. No local slot R exists (ADR 0010). The registry and test vectors are published in the format document.

## Consequences and accepted compromises

- Re-issue is expensive and requires the owner to retype the new key and re-mount copy 2; copy 2 stays stale until mounted (F5 RT-6; whether re-issue may finish without copy 2 is a founder item).
- Old-epoch files outside the vault's reach remain readable with the old key.
- The slot L composition and registry go to external review.

## Revisit conditions

- Cryptography review (ADR 0033) finds a blocking issue in the registry or slots.
- Teams or multiple users: keys per vault id, one database per vault id.
- F1 adopts a new break-glass wrap: activate or retire the reserved label (the label `break-glass-wrap/v1` is retired by SA-D4).

## Amendment (2026-12-07)

CTO ruling on design review, REL-02 (SA-D11). Staged operations (setup, restore, re-issue, re-enrolment, rotation and migration) no longer promote by a sequence of renames finished by a `committed` marker. Each builds a complete generation directory (`data/g<epoch>/` with the database, both slot files and the hints) and commits it with one atomic rename of a small `CURRENT` pointer. The old WAL is checkpointed and closed before the new generation is built and is never shared across generations. Old generations are deleted only after the next successful unlock. A fault-injection spike kills the core at every step of each staged operation and asserts that the vault opens with either the full old or the full new key set. Details in ADR 0035.

Second change, review SEC-05 and IND-13 (recorded by the design-review closure check). SQLCipher page HMACs give no freshness, so older pages holding one item's policy row could be written back without touching the log. The trade-off text above, which relied on the page HMAC to authenticate anchors, is superseded: the registry gains K_anchor = HKDF(MK, vault id, `anchor-mac/v1`), and one anchor row holds HMAC-SHA256 under K_anchor over the trust anchors, the break-glass use count, a canonical digest of every policy row and the sequence number and entry hash of the latest policy-change log entry. It is updated in the same transaction as each policy change and verified at every unlock against the log chain, failing closed (SA 5.1, 5.2, SEC 5.8). The label goes to the ADR 0033 review list. The rule "vault id in every derivation" applies to derivations from MK; derivations from the recovery key omit it on purpose so a new Mac can derive them from the recovery key alone (SEC 5.5).

## Amendment (2026-12-07, founder answers)

On 2026-12-07 the founder accepted the CTO recommendation on PRD OQ-39 with no change; the decision is PRD PD-37. Item (e) settles the open point in the consequences above: a recovery-key re-issue may finish without copy 2 mounted; copy 2 is then marked stale and the owner is asked to mount it. "Whether re-issue may finish without copy 2 is a founder item" now reads as decided by PD-37 (e). The key hierarchy, labels and the ADR 0033 review are unchanged.

## Amendment (2026-12-08, PD-45 cut list)

PRD PD-45 (2026-12-08) removes slot L and break-glass from the first release (ADR 0010 amendment). In the first release the rotation matrix re-wraps slot D only, there is no slot L, and the anchor row holds no break-glass use count. A recovery-key re-issue and a restore from backup remain full rotations and print a new recovery key. The slot L composition leaves the ADR 0033 review list. No new HKDF label is added; the device-code derivation `device-code-hpke/v1` is not used in the first release. A later release that reintroduces break-glass needs a new ADR.

## Amendment (2026-12-08, PD-46 zero budget)

PRD PD-46 and ADR 0042 replace the external cryptography review gate of ADR 0033 with test vectors checked against independent implementations plus an internal adversarial review recorded in the CTO worklog before build. A blocking internal finding blocks build and release. The consequence line that sends the registry to external review and the revisit condition on a cryptography review finding now refer to the internal review. Every derivation still uses a registered HKDF label with published vectors. The no-custom-cryptography rule stands, and no guard changes.
