# ADR 0016: Key hierarchy and HKDF label registry; re-issue is a full rotation

## Status

Accepted 2026-12-07 (decision panel F5, findings RT-2, RT-8). Pending spike F5/SP-10 and internal cryptography review (ADR 0042). Amended 2026-12-07 (REL-02, SEC-05, IND-13; PD-37 e; see Amendments). Amended 2026-12-08 (PD-45, see Amendment). Amended 2026-12-08 (PD-46, see Amendment): external review gate superseded by ADR 0042. Amended 2026-12-09 (PD-50, PD-51, see Amendment): Rust implementations of the same constructions. Amended 2026-12-11 (see Amendment; its content is Proposed): write hold during a staged operation; durability order at the commit; pending PRD OQ-65 (owner actions without Touch ID during a staged operation). Amended 2026-12-11 (see Amendment; its content is Proposed): canonical encoding of MAC, AAD and HKDF info inputs. Amended 2026-12-11 (see Amendment, the Seal in the write hold): `lock_now` reads `seal`; the Seal is never delayed and cancels a staged operation, which starts again later. Amended 2026-12-12 (see Amendment, ADR 0048 accepted): ADR 0048 accepted (PRD PD-93), keeping its pending conditions; accepted with it: the amendment of 2026-12-11 "the Seal in the write hold"; the amendments "write hold during a staged operation; durability order at the commit" and "canonical encoding of MAC, AAD and HKDF info inputs" stay Proposed.

## Date

2026-12-07

## Context and problem

F1 and F5 each defined keys and derivations. F5 RT-2 found that re-issuing the recovery key (PD-20) kept the master key, K_name and K_val unchanged, so a found old recovery key plus any old backup still opened current material. Trust anchors at rest had no stated integrity protection (F1 RT-4).

## Requirements and constraints

- PD-19, PD-20, NFR-06 (vault id in every derivation and AAD), SEC-13, FR-33, FS-04.
- No custom cryptography; one registry shared by F1 and F5 (F5 RT-2, RT-8).

## Options considered

1. **One registry, HKDF-SHA256 with published labels and test vectors; re-issue and recovery rotate everything (chosen).**
2. **Re-issue replaces only RK, identity, recipient and K_auth (first F5 draft):** rejected by F5 RT-2.
3. **Anchors as plain files:** a one-shot root write can swap the approval key or the unlock public key (F1 RT-4); rejected.

## Trade-off analysis

A full rotation on re-issue reseals every version (a one-off cost proportional to history, seconds at single-user scale) and retires the old key's power over live data. It cannot retire old backup files outside Kexat's reach. Keeping anchors inside the VMK-encrypted database, authenticated by SQLCipher's page HMAC under a VMK-derived key, removes the unprotected-at-rest case at the cost of verifying them after every unlock before any approval is accepted or slot rewritten.

## Security and operational implications

- Keys: RK (130 bits, paper only); backup identity seed HKDF(RK as 17 bytes, salt `recovery-salt/v1`, info `backup-age-identity/v1`); K_auth, K_bk (never stored; wraps K_val in the manifest); DC and its X25519 key pair; VMK; inner key K_e; Secure Enclave unlock and approval keys; K_db, K_val, K_opd derived from VMK with vault id as salt; K_name (random, retired keys kept); gateway tokens day two (SA 5.2 has the full table and labels).
- Rotation matrix: unlock rotates K_e; recovery key re-issue rotates RK, VMK and subkeys, K_name and the epoch, and re-wraps slot D and slot L without the code typed; restore on a new Mac rotates everything (SEC 5.3).
- Staged multi-step operations (SA 5.3.1): files built in `data/staging/<operation id>/`, promoted by renames finished with an atomic `committed` marker; a crash never leaves committed state that depends on a paper secret the owner never wrote.
- Crockford base32 decoding for RK and DC, constant-time comparison for MACs, tags and tokens.
- Trust anchors (approval public key and id, unlock public key, access-group version, owner uid, peer floor, core floor, slot epoch, domain-state hash) fail closed on mismatch.
- Stated limit: copies of old backups outside Kexat's reach stay readable with the old recovery key.

## Evidence

- Decision panels F5 (findings RT-2, RT-6, RT-8) and F1 (finding RT-4), as summarised in this ADR; [SYSTEM_ARCHITECTURE 5.1 to 5.3, 6.14, 6.15](../architecture/SYSTEM_ARCHITECTURE.md); [SECURITY_ARCHITECTURE 5.1 to 5.3, 5.5](../security/SECURITY_ARCHITECTURE.md)
- HKDF: https://www.rfc-editor.org/rfc/rfc5869 ; CryptoKit: https://developer.apple.com/documentation/cryptokit ; Crockford base32: https://www.crockford.com/base32.html
- Vectors for HKDF, ChaChaPoly and Crockford are spike F5/SP-10.

## Decision

Adopt the single label registry and key table in SA 5.2, with a full rotation (new VMK, subkeys, K_name, K_val reseal, recipient, K_auth, epoch +1) on recovery and on recovery-key re-issue, anchors held in the encrypted database and checked after every unlock, and staged promotion for every multi-step operation. No local slot R exists (ADR 0010). The registry and test vectors are published in the format document.

## Consequences and accepted compromises

- Re-issue is expensive and requires the owner to retype the new key and re-mount copy 2; copy 2 stays stale until mounted (finding F5 RT-6; whether re-issue may finish without copy 2 was an open PRD item).
- Old-epoch files outside Kexat's reach remain readable with the old key.
- The slot L composition and registry go to external review.

## Revisit conditions

- Cryptography review (ADR 0033) finds a blocking issue in the registry or slots.
- Teams or multiple users: keys per vault id, one database per vault id.
- F1 adopts a new break-glass wrap: activate or retire the reserved label (the label `break-glass-wrap/v1` is retired by SA-D4).

## Amendment (2026-12-07)

Design-review concern REL-02 (SA-D11). Staged operations (setup, restore, re-issue, re-enrolment, rotation and migration) no longer promote by a sequence of renames finished by a `committed` marker. Each builds a complete generation directory (`data/g<epoch>/` with the database, both slot files and the hints) and commits it with one atomic rename of a small `CURRENT` pointer. The old WAL is checkpointed and closed before the new generation is built and is never shared across generations. Old generations are deleted only after the next successful unlock. A fault-injection spike kills the core at every step of each staged operation and asserts that the vault opens with either the full old or the full new key set. Details in ADR 0035.

Second change, concerns SEC-05 and IND-13. SQLCipher page HMACs give no freshness, so older pages holding one item's policy row could be written back without touching the log. The trade-off text above, which relied on the page HMAC to authenticate anchors, is superseded: the registry gains K_anchor = HKDF(MK, vault id, `anchor-mac/v1`), and one anchor row holds HMAC-SHA256 under K_anchor over the trust anchors, the break-glass use count, a canonical digest of every policy row and the sequence number and entry hash of the latest policy-change log entry. It is updated in the same transaction as each policy change and verified at every unlock against the log chain, failing closed (SA 5.1, 5.2, SEC 5.8). The label goes to the ADR 0033 review list. The rule "vault id in every derivation" applies to derivations from MK; derivations from the recovery key omit it on purpose so a new Mac can derive them from the recovery key alone (SEC 5.5).

## Amendment (2026-12-07, PD-37)

On 2026-12-07 the former PRD OQ-39 was decided as recommended, with no change; the decision is PRD PD-37. Item (e) settles the open point in the consequences above: a recovery-key re-issue may finish without copy 2 mounted; copy 2 is then marked stale and the owner is asked to mount it. "Whether re-issue may finish without copy 2 was an open PRD item" now reads as decided by PD-37 (e). The key hierarchy, labels and the ADR 0033 review are unchanged.

## Amendment (2026-12-08, PD-45 cut list)

PRD PD-45 (2026-12-08) removes slot L and break-glass from the first release (ADR 0010 amendment). In the first release the rotation matrix re-wraps slot D only, there is no slot L, and the anchor row holds no break-glass use count. A recovery-key re-issue and a restore from backup remain full rotations and print a new recovery key. The slot L composition leaves the ADR 0033 review list. No new HKDF label is added; the device-code derivation `device-code-hpke/v1` is not used in the first release. A later release that reintroduces break-glass needs a new ADR.

## Amendment (2026-12-08, PD-46 zero budget)

PRD PD-46 and ADR 0042 replace the external cryptography review gate of ADR 0033 with test vectors checked against independent implementations plus an internal adversarial review recorded before build (ADR 0042). A blocking internal finding blocks build and release. The consequence line that sends the registry to external review and the revisit condition on a cryptography review finding now refer to the internal review. Every derivation still uses a registered HKDF label with published vectors. The no-custom-cryptography rule stands, and no guard changes.

## Amendment (2026-12-09, PD-50, PD-51)

Read with ADR 0045. The registry, the labels, the key table, the rotation matrix, the anchor MAC and the staged generation rules are unchanged. In the Rust core the constructions come from the ADR 0045 set in place of CryptoKit: HKDF-SHA256 from `hkdf` with `sha2`, HMAC-SHA256 from `hmac` (pending confirmation in ADR 0045), ChaCha20-Poly1305 from `chacha20poly1305`, randomness (RK, K_name, `K_e`) from `getrandom`, constant-time comparison of MACs, tags and tokens from `subtle`, and key material in the zeroising secret buffer type. Crockford base32 encoding and decoding stays a small non-cryptographic routine in the core with its own test vectors. The vectors of spike F5/SP-10 are checked against independent implementations under ADR 0042. HPKE is used only by the slot L composition, which is not in the first release (PD-45 amendment); the slot D outer seal is open (ADR 0008 amendment of 2026-12-09).

## Amendment (2026-12-11): write hold during a staged operation; durability order at the commit

The content of this amendment is **Proposed** (2026-12-11) and waits for maintainers to accept it; the Decision above and the earlier amendments stand until then. It adds guards and removes none. Normative text in SA 5.3 and 5.3.1.

- **The gap.** Re-issue and rotation build the new generation from an export while the vault is unlocked, and the window before the `CURRENT` rename lasts minutes (the new recovery key is shown and typed back, and a new backup must restore). No rule said what happens to writes in that window. Anything written to the committed generation after the export (an agent use's log entry, an owner policy change, a segment close) would be missing from the new generation, and the rename would discard it silently: a raised guard level could fall back, and log entries committed before a value was released could vanish.
- **Write hold.** From the WAL checkpoint and export that start a staged operation run while unlocked, to the `CURRENT` rename that commits it, the core accepts no write to the committed generation, and nothing accepted in that window may be lost:
  - Agent requests are refused with `vault_busy` (SA 4.12), the existing core-side refusal for a temporary state, at the lock step of the check order before any step that reads vault contents (SA 4.4, PD-10); nothing is released, because log-before-act needs a log write. Their refusal entries go to the bounded in-memory buffer used while locked (SA 5.5) and are appended after the window, with that buffer's stated limit (lost if the core exits first).
  - A guard-level raise is never held and never lost. The core enforces it in memory at once (the secret's grants end and it is refused), cancels the staged operation, deletes the uncommitted generation (nothing committed depends on it, SA 5.3.1 step 6), commits the raise with its log entry in the committed generation, and the Kexat window asks the owner to start the operation again. Whether a raise should instead be written into both generations so the operation continues is PRD OQ-65.
  - A lock (the owner's `lock_now` once ADR 0048 is accepted, and the lock on logout, PD-52) and `end_grants_and_sessions` (ADR 0048, Proposed) are never held either: like a guard raise they cancel the staged operation and delete the uncommitted generation, then apply. A restart, crash or update ends the core, and the previous generation stays in force (SA 5.3.1 step 6). A window-driving agent (T-055) can therefore cancel every re-issue with an owner action that needs no Touch ID; that is raised as PRD OQ-65.
  - Every other owner change is refused, with a Kexat window message to finish or cancel the operation first.
  - A log segment that reaches its close condition closes after the commit; courier acknowledgements and retention deletions are applied after the commit (a lost acknowledgement only repeats a warning and a re-list).
  - Nothing is reported to an agent or the owner as done unless it is durable in the generation that is in force after the window.
  - Stated cost: Free use and every other agent request stop for the length of an owner-started re-issue or rotation, bounded by the deadline below.
  - **Deadline.** When the owner gives no input in the Kexat window for a set time during the hold (starting value 15 minutes, SA 5.3.1 step 7), the core cancels the staged operation, deletes the uncommitted generation, ends the hold and logs the cancellation, and the window says so. Refusal entries beyond the bound of the in-memory buffer are lost, its stated limit (SA 5.5).
- **Durability order at the commit.** Before the rename, every new file in `g<n+1>/` (the database and WAL left by `sqlcipher_export`, cloned or re-keyed segments, slot files, hints) is flushed with `F_FULLFSYNC`, then `g<n+1>/` is fsynced, then `data/` is fsynced so the entry for `g<n+1>` is durable. Then `CURRENT.tmp` is written and flushed with `F_FULLFSYNC`, renamed to `CURRENT`, and `data/` is fsynced again. Any deletion of the old generation comes only after that last fsync. That `F_FULLFSYNC` and directory fsync give this ordering on APFS across a real power cut is UNVERIFIED: no real power-cut test exists (RISK_REGISTER R-63), and the `SA/S-7` virtual machine hard stop does not exercise the host's disk cache.
- **Tests.** `SA/S-7` gains the case of writes attempted during the window, and TESTING_STRATEGY 7.1 a T1 row for it: no write acknowledged before the commit is missing after it, a guard-level raise made in the window is in force after a crash at any step, a lock or `end_grants_and_sessions` in the window cancels the operation and then applies, and an operation left past the deadline is cancelled with the hold released.

## Amendment (2026-12-11): canonical encoding of MAC, AAD and HKDF info inputs

The content of this amendment is **Proposed** (2026-12-11) and waits for maintainers to accept it; the Decision above and the earlier amendments stand until then. It adds a requirement and removes none; it invents no construction and picks no byte layout.

- **The gap.** The log chain fixes a length-prefixed encoding of its fields (ADR 0014, SA 5.5), but the inputs of the other MACs, AADs and HKDF info strings do not say how their fields are encoded. For example the backup name tag is HMAC-SHA256(K_name, `backup-name/v1` ‖ vault id ‖ epoch ‖ log count ‖ time ‖ log head) (SA 5.4). If epoch and log count were written as decimal text, the name `e1-23` and the name `e12-3` would give the same MAC input, so an agent that renames a genuine file could make the core read a different epoch under a tag that still verifies.
- **Requirement.** Every input to an HMAC, an AEAD AAD or an HKDF info string in the registry (SA 5.2) is an injective encoding of its fields: each integer has a fixed width, each variable-length field carries a length prefix, and each time has one fixed encoding, so that two different field tuples can never produce the same input bytes. The registry records, next to each label, the field order and the encoding of every field, before any test vector for that label is generated. This covers at least the backup name, delta, segment and supersession-marker tags, the manifest MAC, the anchor MAC, the operation digest, the value-seal AAD and the slot AAD.
- **Tests.** Spike F5/SP-10 and the internal review of ADR 0042 add re-parse vectors: two names or field tuples that differ only in where the digits fall (for example epoch 1 and log count 23 against epoch 12 and log count 3) must give different MAC inputs, and a renamed file whose parsed fields differ from the tagged ones must fail the tag check.

## Amendment (2026-12-11): the Seal in the write hold

- `lock_now` in the amendment of 2026-12-11 on the write hold is read as `seal` (ADR 0048 as amended, proposed 2026-12-11). The Seal is never delayed (technical lead's ruling, recorded as PRD PD-82, which maintainers may revisit, answering OQ-65 for the Seal): a staged re-issue, rotation or restore interrupted by a seal is cancelled, its uncommitted generation deleted, and it is started again later. The denial of service by a window-driving agent that seals during each such operation is a stated, accepted limit (ADR 0048).
- The "courier acknowledgements" in the durability order of that amendment are those of the backup courier (the app, ADR 0015), not of the network courier of ADR 0050.
- This pointer changes nothing else in that amendment, whose content stays Proposed.

## Amendment (2026-12-12): ADR 0048 accepted

- On 2026-12-12 the maintainers accepted ADR 0048 (PRD PD-93), keeping its pending conditions (its spikes, or design-only status, or open questions). Accepted with it, as tied to it: the amendment of 2026-12-11 "the Seal in the write hold" above; nothing in it that depends on a spike is claimed until it passes. Every other amendment above keeps its own status; the amendments "write hold during a staged operation; durability order at the commit" and "canonical encoding of MAC, AAD and HKDF info inputs" stay Proposed.
- The `seal` reading of the amendment of 2026-12-11 above stands. `end_grants_and_sessions` stays as proposed in ADR 0048, and the rest of PRD OQ-65 stays open.
