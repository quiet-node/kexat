# ADR 0016: Key hierarchy and HKDF label registry; re-issue is a full rotation

## Status

Accepted 2026-12-07 (decision panel F5, findings RT-2, RT-8). Pending spike F5/SP-10 and internal cryptography review (ADR 0042). Amended 2026-12-07 (REL-02, SEC-05, IND-13; PD-37 e; see Amendments). Amended 2026-12-08 (PD-45, see Amendment). Amended 2026-12-08 (PD-46, see Amendment): external review gate superseded by ADR 0042. Amended 2026-12-09 (PD-50, PD-51, see Amendment): Rust implementations of the same constructions. Amended 2026-12-11 (see Amendment; its content is Proposed): write hold during a staged operation; durability order at the commit; pending PRD OQ-65 (owner actions without Touch ID during a staged operation). Amended 2026-12-11 (see Amendment; its content is Proposed): canonical encoding of MAC, AAD and HKDF info inputs. Amended 2026-12-11 (see Amendment, the Seal in the write hold): `lock_now` reads `seal`; the Seal is never delayed and cancels a staged operation, which starts again later. Amended 2026-12-12 (see Amendment, ADR 0048 accepted): ADR 0048 accepted (PRD PD-93), keeping its pending conditions; accepted with it: the amendment of 2026-12-11 "the Seal in the write hold"; the amendments "write hold during a staged operation; durability order at the commit" and "canonical encoding of MAC, AAD and HKDF info inputs" stay Proposed. Amended 2026-12-13 (see Amendment; its content is Proposed): one encoding rule for every hash, HMAC, HKDF salt and info, AEAD associated-data and HPKE info input (labels, byte order, widths, length prefixes, absent values, lists, text, time, where the bytes are recorded); on acceptance it replaces the Proposed amendment of 2026-12-11 on canonical encoding; raises PRD OQ-109 (the value-seal nonce against RFC 8439). Amended 2026-12-22 (see Amendment; its content is Proposed): byte layouts of the key schedule, the K_val wrap and the anchor MAC for release 0.1, and the registration of seven new labels. Amended 2026-12-21 (see Amendment, agent-first 0.1 scope; accepted with ADR 0059 on 2026-12-21): in 0.1 a key file replaces `slot_d.bin`, with no Secure Enclave wrap and no per-unlock slot rotation; the key hierarchy below the vault key is unchanged. Amended 2026-12-22 (see Amendment, the policy digest with the root settings and the kind `environment_value`; Proposed, pending PRD OQ-166 and OQ-174): the backup place and the write limits join the policy digest, whose layout for them is the amendment of 2026-12-23, and item type 8 and place kind 3 join its tables; an item of type 8 with no place is refused; the amendment also holds the one list of the cryptographic work owed before build, which names the nonce rule of the K_val wrap and the label and layout of the hash that binds an import commit (completed 2026-12-22; Proposed). Amended 2026-12-23 (see Amendment, byte layout of the backup place and the write limits in the policy digest; Proposed, pending PRD OQ-166): the two places and a list of write limits, each with its kind, join the input under the label `policy-digest/v1`. Amended 2026-12-24 (see Amendment, input bytes of the backup identity seed; accepted 2026-12-24 by the CTO session, PRD PD-137): the info of the backup identity seed ends with one 0x00 byte, and RK is 17 bytes big-endian; the amendments of 2026-12-13 and 2026-12-22 stay Proposed. Amended 2026-12-24 (see Amendment, the canary item in the policy digest; Proposed, accepted only with the ADR 0051 amendment of the same date): item type 9 joins the item table of the policy digest, with one allowed form; the list of the cryptographic work owed before build is brought up to date. Amended 2026-12-24 (see Amendment, raised floors, the open log segment and a flagged gap; accepted 2026-12-24 by the CTO session, PRD PD-146): for 0.1 a raised floor moves the policy-change field of the anchors, the open log segment is verified, from the latest policy-change entry that the anchors name, before any request is served, the rule on the whole chain (SEC 5.8) does not change, and a gap that a restore found is kept in the anchors; the layouts of 2026-12-13 and 2026-12-22 stay Proposed. Amended 2026-12-27 (see Amendment, the restore entry in the anchors and an empty list of segment heads; Proposed): for 0.1 the policy-change field of the anchors names the entry of a restore, and before any request the first entry of the open log segment is checked, with fixed start values when the anchors list no closed segment, and a segment file that the anchors do not list is refused unless an unfinished close explains it.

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

## Amendment (2026-12-13): one encoding rule for hash, MAC, KDF and AEAD inputs

The content of this amendment is **Proposed** (2026-12-13) and waits for maintainers to accept it; the Decision above and the earlier amendments stand until then. It is an encoding rule over the named standard constructions HKDF-SHA256, HMAC-SHA256, SHA-256, ChaCha20-Poly1305 and HPKE (ADR 0045), and invents no primitive, mode, KDF, padding scheme or MAC construction (AGENTS.md section 3 rule 1). It fixes one byte form for each kind of field; it sets no layout for any composition and registers no new label.

**What it supersedes.** On acceptance this amendment replaces, whole, the Proposed amendment of 2026-12-11 "canonical encoding of MAC, AAD and HKDF info inputs" above: its gap, its Requirement and its Tests, whose re-parse vectors are kept in rule 16. The text of that amendment stays in place unchanged, as the amendment "the Seal in the write hold" above changed how the earlier Proposed write-hold amendment reads without editing it. A Proposed amendment that supersedes a Proposed one takes effect only when it is accepted: until then the amendment of 2026-12-11 stays Proposed as written, and maintainers are asked not to accept it separately. If maintainers reject this amendment, the amendment of 2026-12-11 keeps its own status.

**Context.** The amendment of 2026-12-11 requires an injective encoding for HMAC, AEAD AAD and HKDF info inputs "in the registry (SA 5.2)" and leaves every byte choice to each label. As written it lets two compliant implementations produce different bytes, or two inputs collide. Hash inputs (the log entry hash, the SHA-256 branch of the operation digest), HKDF salts and HPKE info are outside its scope, although its own list names the operation digest. The MAC and hash labels `backup-manifest/v1`, `backup-delta/v1`, `backup-name/v1` and `log-entry/v1` are not in the SA 5.2 table it points to. Labels have no byte form, and nothing stops one label from being a prefix of another (`x/v1` and `x/v10`). Absent values (`pending_epoch`, "empty except during a slot rotation", SA 5.1) and lists (the verified heads of closed log segments, SA 5.1) have no rule. Text has no byte form. Byte order, the length-prefix width and the time encoding are chosen per label. The bytes are to be recorded both "next to each label" in SA 5.2 and, by the Decision above, in the format document, which has no rank. It also says the log chain "fixes" a length-prefixed encoding, which ADR 0014 and SA 5.5 name but do not fix: no prefix width, field order or genesis value. RFC 8439 and RFC 5869 leave the structure of associated data and of `info` to the application (Evidence); this amendment is that structure, stated once for every input Kexat composes.

**Decision.**

1. **Scope.** A covered input is every byte string that Kexat composes and that enters a hash (SHA-256), an HMAC (its message), an HKDF salt or info, an AEAD associated-data field, or an HPKE info string. The rules below bind every covered input, whether or not its key or label is in SA 5.2 today. Keys and other key material (HKDF input key material, HMAC keys, AEAD keys), AEAD plaintexts, and the internals of age, SQLCipher and HPKE are not covered inputs. Nor is an input whose bytes an outside standard or format defines and Kexat does not lay out (for example the data a passkey signature covers under WebAuthn, SSH signing data, TLS, the KDFs and MACs of an import format, and the SHA-256 of a whole file used as its content digest, such as the digest of `vault.sqlite` in the manifest, and `key_id`, the SHA-256 of the approval public key in its X9.63 encoding at ADR 0011 position 2, whose bytes stay as ADR 0011 fixes them): it enters as that standard or format defines it.
2. **A registered label on every input.** Every covered input begins with its registered label in the encoded form of rule 3, with one exception: an HKDF salt is either an encoded registered label (`recovery-salt/v1`) or the 16-byte vault id, as the registry records for that key, because an HKDF derivation carries its label in its info, which is exactly the encoded label. A salt label is at most 63 bytes, so its encoded form fits the 64-byte block of HMAC-SHA256. The 0x00 terminator then does not change HKDF-Extract for a label salt: the salt is the HMAC key, which HMAC pads with zero bytes to its block size (RFC 2104 section 2; a longer key is hashed first, which is why the cap exists), so `recovery-salt/v1` with and without its terminator gives the same pseudorandom key; separation between derivations rests on distinct info labels and distinct input key material, never on the salt. No new covered input is written without a label. Every label used in any covered input is registered, MAC and hash labels included (for example `backup-manifest/v1`, `backup-delta/v1`, `backup-name/v1`, `log-entry/v1`), with its kind of use (hash, HMAC, HKDF info, HKDF salt, AEAD associated data, HPKE info), the key it is used with, its purpose and its status (active, retired or reserved). A retired label is never reused; that is a rule of this amendment. An existing label never changes meaning (IMPLEMENTATION_PLAN section 5). A label has one purpose for each kind of use; where Accepted text gives one label two uses (`item-payload/v1` is the K_val info in SA 5.2 and the value-seal associated-data prefix in ADR 0013), the registry records both uses in one entry, and no new label is given a second use. Accepted inputs that do not begin with a label today are named in rule 15; each keeps its Accepted bytes until its owning ADR is amended. The domain prefix `VAULT-APPROVAL\x00` of the approval statement (rule 13) is a fixed domain prefix owned by ADR 0011, not a registered label: it is exempt from registration under this rule and from the version-suffix part of rule 3, and is tested only for prefix-freeness against the registry (rule 3).
3. **Label form and domain separation.** A label is a string of printable ASCII characters (0x21 to 0x7E), 4 to 64 bytes long (at most 63 for a salt label, rule 2), ending in its version suffix: `/v` followed by a decimal integer of 1 or more with no leading zero (`/v1`, `/v2`, `/v10`; never `/v0`). Its encoded form, used in every covered input, is its ASCII bytes followed by one 0x00 byte, so a label never contains 0x00. Wherever the records write `label ‖ ...`, or name a label as an HKDF info or salt, that label is in its encoded form. Because 0x00 ends every encoded label and occurs in no label, no encoded label is a prefix of another: `x/v1` encodes as `x/v1` then 0x00, and `x/v10` as `x/v10` then 0x00, which differ at their fifth byte. Prefix-freedom is a requirement the registry is tested against: a registry test fails when two registered labels (active, retired or reserved) are equal, when a label breaks the character, length or version-suffix rule, when a salt label is over 63 bytes, or when one encoded label is a prefix of another; the domain prefix `VAULT-APPROVAL\x00` of the approval statement (ADR 0011), which is also printable ASCII ended by 0x00, is in the set tested for prefix-freeness (rule 2). Inputs of different purposes computed under one key carry different registered labels, so an input for one purpose never equals an input for another under that key, and each key's registry entry lists every label it is used with.
4. **Injective layout.** Every covered input is its encoded label followed by its fields in the one order its layout records: `label ‖ field_1 ‖ ... ‖ field_n`, where `‖` joins encoded forms and never raw text, and every field is fixed-width (rules 6, 8 and 12), length-prefixed (rules 7 and 11), built from those by rules 9 and 10, or a constant-shape field of rule 17. Concatenating variable-length fields without their lengths is forbidden, because it is not injective: the field pairs ("ab", "c") and ("a", "bc") both give the bytes `abc`, so a MAC over one also authenticates the other, and if epoch and log count were decimal text the backup names `e1-23` and `e12-3` would give the same tag input. Under this rule the label fixes the layout and the length of each field is known from its width or its prefix, so an input parses back to exactly one tuple with no byte left over, and two different tuples never give the same input bytes.
5. **Byte order.** Every integer in a covered input is unsigned and big-endian (most significant byte first). No field that Kexat itself encodes into a covered input is a signed integer, a floating-point value, or the decimal or hexadecimal text of a number. A byte string defined by another format and entered under rule 8 (for example a `CFBundleVersion` floor string, rule 6) is not such a field either. A whole Kexat file member authenticated as written (`manifest.json`, `delta.json`, `segment.json`, the supersession marker body of ADR 0017) is not such a field: it enters under rule 8 as one length-prefixed byte string, whatever text it holds, and the verifier computes the MAC over the received bytes before any field of the member is parsed (ADR 0015 Security and operational implications and its amendment of 2026-12-07), and does not rebuild them.
6. **Integer widths, fixed here and not per label.** Every counter, epoch (key epoch, slot epoch, `pending_epoch`), sequence number, log count, time and duration (for example `grant_seconds`) is a u64 (8 bytes), and so is every other unsigned integer that this rule does not name, among them ports, the owner uid, the keychain access-group version and the database schema version (SA 5.1), which IMPLEMENTATION_PLAN 6.2 lists with the format versions but which counts schema changes and is not a version byte, so it is a u64 under this rule. The peer and core floors are compared as `CFBundleVersion` strings (ADR 0007 amendment of 2026-12-09, item "Build number"), so they are not integers under this rule: each enters a covered input as a byte string defined by another format under rule 8, its exact bytes, length-prefixed, and the anchor layout (rule 15) sets only its place and its cap. Every format version other than the database schema version (the version byte of a Kexat format, such as the value record's format byte `0x01`, ADR 0013), every closed enumeration (kinds, type tags, reason codes, guard levels, states, origins, match modes and any other) and every boolean, and the presence byte of rule 9, is a u8 (1 byte); a boolean is 0x00 or 0x01. A u32 (4 bytes) is used only for the length prefix of rule 7, the element count of rule 10 and the place length inside a constant-shape field (rule 17). A layout may not choose another width for these kinds of field; a value that does not fit its width is refused with a typed error, never truncated.
7. **Length prefix.** A variable-length field is its length as a u32 count of bytes (never of characters or code points), followed by exactly that many bytes. The form allows at most 2^32 - 1 bytes; each field's own, smaller cap is recorded with its layout, and a longer value is refused with a typed error before the input is built. An empty field is the prefix 0x00000000 and nothing else.
8. **Fixed-width and foreign fields.** Identifiers (vault id, item id, version id and the other 128-bit identifiers of IMPLEMENTATION_PLAN 6.1) are their 16 raw bytes. Hash and MAC values are their full raw output (32 bytes for SHA-256 and HMAC-SHA256) unless the layout records a truncation. No fixed-width field carries a prefix before it (a constant-shape place holds its length inside its width, rule 17), and none is written as text. A byte string defined by another format (the bytes of a file, a JSON member as written, a public key in its stated encoding) enters as those exact bytes, length-prefixed unless that format fixes its length, and is never re-serialized.
9. **Absent values.** An optional field is one presence byte followed by the field: 0x00 means absent and nothing follows; 0x01 means present, followed by the field in its own encoding. No other presence byte is valid (rule 16 says how that is checked). No sentinel value (for example 0 for an absent `pending_epoch`) means absent, and an optional field is never simply left out. Rule 17 sets the one exception, for constant-shape fields.
10. **Lists and sets.** A list is a u32 element count followed by the elements, each in its own encoding, in the order the layout records for that list (for example ascending sequence number, or ascending identifier bytes). A set is written as a list in its recorded order, and a set with a duplicate element is refused before the input is built. An empty list is the count 0x00000000. An optional list that is absent is the presence byte 0x00 and an empty one is 0x01 followed by 0x00000000, so absence and emptiness never share bytes.
11. **Text.** Text enters a covered input as a variable-length field (rule 7) holding its UTF-8 bytes exactly as stored. Neither the writer nor the verifier applies Unicode normalization, case folding, trimming or any other change when building the input: both sides build it from the exact stored bytes. A canonical form that the records require for a kind of text (hosts "stored as lowercase ASCII or punycode, exact, with no trailing dot", IMPLEMENTATION_PLAN 6.1) is applied once, when the value is stored, by the rule that owns it. Text that is not valid UTF-8 is refused with a typed error, and no input is built from it. Rule 17 sets the one exception to the variable-length form, for constant-shape fields.
12. **Time.** A time in a covered input is a u64 count of seconds since the Unix epoch, in UTC, the unit of ADR 0011 position 14. No value of the continuous clock enters a covered input. How a time is written in a file name is not set here.
13. **The CBOR statement.** The bytes of the approval statement (the prefix `VAULT-APPROVAL\x00` followed by one array in core deterministic CBOR, RFC 8949 section 4.2.1) are governed by ADR 0011 and ADR 0056, not by rules 4 to 12: its integers keep their shortest CBOR forms and its absent values stay CBOR `null`. Where the statement enters a hash or a signature (the ECDSA P-256 signature, and SHA-256 for the 4-character code, ADR 0011), it enters as those exact bytes. This amendment builds no statement bytes and does not touch PRD OQ-64.
14. **Where the bytes are recorded.** Labels are recorded in one place: the registry in SA 5.2, with the entry fields of rule 2. The layout of each covered input (its label, field order, the encoding and width or cap of each field, list orders and presence rules) is decided in its owning ADR's amendment (rule 15) and published in one place: the format document under `docs/format/`, which also publishes the registry and the test vectors, as the Decision above says. Recommended rank, until AGENTS.md section 2 ranks the format document (Outside this amendment): the format document is derived from the ADRs and ranks below them, so where it and an ADR disagree the ADR wins and the format document is corrected, and where its published copy of the registry differs from SA 5.2, SA 5.2 wins. SA 5.2 cites the format document for bytes and repeats no layout. A label is registered, and a layout recorded, before any test vector for that input is generated.
15. **Coverage.** This amendment gives the rule that every covered input follows. It gives no composition a layout and completes none; in particular it does not fix the log chain. Each of the following still needs its layout, its label where it has none, and its nonce rule where it has a nonce, in an amendment of its owning ADR:
    - the K_val wrap under K_bk: its associated data (none is stated, SEC 5.1, while SA 5.1 puts the vault id in every AAD), its label and its nonce: ADR 0016;
    - the delta MAC under `backup-delta/v1`, the segment MAC (key and label unstated, SA 5.4) and the manifest MAC input: ADR 0015;
    - the backup name tags: the snapshot tag's fields, the delta tag, which shares `backup-name/v1` with the snapshot tag and adds the marker `d` at no stated place, so it does not meet rule 3 until it has a label of its own, and the segment tag: ADR 0015; the supersession marker's tag and body: ADR 0017;
    - the log entry hash: field order, each field's width or cap, the genesis previous hash, and, under rule 17, the place width and whether the version field holds an identifier or a number: ADR 0014;
    - the anchor MAC: its input label, its coverage (the lists in Security and operational implications above, SA 5.1 and SEC 5.8 differ), the order of its segment-head and policy-row lists, the place and cap of the peer and core floor strings (rule 6), and the policy digest: ADR 0016;
    - the value-seal associated data: whether the format byte `0x01` is inside it: ADR 0013 (ADR 0051 rule 2 repeats the AAD);
    - the slot D inner associated data `vault id || e`, which has no label: ADR 0008;
    - the operation digest: the canonical operation under SHA-256 (no layout) and the K_opd HMAC over the bare new value (no label): ADR 0011, together with PRD OQ-64 (`key_id` is outside rule 1);
    - the nonce rule of the K_val wrap (ADR 0016), which no record states, and the nonce rules of the value seal (ADR 0013) and of the slot D inner layer (ADR 0008, for which ADR 0045 gives "12-byte nonces as ADR 0013"), which are stated and are under question (PRD OQ-109).
16. **Tests.** Kept from the amendment of 2026-12-11: spike F5/SP-10 and the internal review of ADR 0042 add re-parse vectors, in which two names or field tuples that differ only in where the digits fall (epoch 1 and log count 23 against epoch 12 and log count 3) give different input bytes, and a renamed file whose parsed fields differ from the tagged ones fails the tag check. Added: the registry test of rule 3; for each of rules 5 to 12 a vector of encoded bytes with refusal cases (a presence byte 0x02, a length prefix one byte short and one byte long, invalid UTF-8, a duplicate set element, a value over its width); and for rule 17 vectors in which the empty item gives different bytes from every issued identifier (an all-zero identifier is refused at issue), a version number 0 and a reason code 0 are refused where they are not the empty case, a place and the same place followed by 0x00 give different bytes, and a place over its width is refused. These tests belong to spike F5/SP-10 (IMPLEMENTATION_PLAN section 2). Each refusal case is checked on both sides: the encoder refuses to build the input, and a verifier, which rebuilds the input from its own parsed fields (except for a member authenticated as written, rule 5) and compares the result (in constant time for a MAC, AGENTS.md section 7.2), fails on any mismatch; this amendment adds no parser of covered inputs to the core.
17. **Constant-shape fields.** Where Accepted text requires fields to keep one shape whatever the outcome, so that outcomes cannot be told apart, those fields are non-optional fixed-width fields of constant length, and their empty case is itself a value of the field, distinct from every real value, never an absence marker. The outcome-dependent fields of the log entry (item, version, place and reason code, each "a fixed-width blob, zero-filled when empty", ADR 0014 and SA 5.5, so that a Never refusal and an empty-place refusal have identical shape; PD-10, F5 RT-4) are such fields in every entry of the `log-entry/v1` layout, not in refusal entries only (SA 5.1 gives every log entry these fields), so no entry kind gives them another shape. The exemptions are exactly these: rules 9 and 10 do not apply to them, and of rule 11 only the variable-length form does not apply; every other rule applies, rules 6 and 8 included. Inside them: the item, and the version where it is an identifier, is 16 raw bytes (rule 8), and its empty case is 16 zero bytes, which the core never issues as an identifier; a version number is a u64 (rule 6) and a reason code a u8 (rule 6), each with 0 as the empty case: version numbers start at 1, and reason code 0 is reserved and assigned to no reason, so no real value takes 0; the place is a u32 byte length, then its UTF-8 bytes under rule 11, then zero bytes up to the field's width, with a length of 0 as the empty case. The place width is at least 4 bytes more than the cap on a place that its decoder admits (today a host name of up to 253 bytes, SA 9.3), so no place that the decoder admits is refused for its width. That makes each field injective over its values: a place and the same place followed by 0x00 have different lengths, so different bytes. A value over its field's width is refused with a typed error, never truncated. The only width left to the ADR 0014 amendment of rule 15 is the place width, and whether the version field holds an identifier or a number; that amendment keeps every rule above. Where a guard needs constant shape, that shape wins over rules 9 and 10 and the variable-length form of rule 11, and over no other rule.

**Outside this amendment.** Each item below is left to the owner named, under the review gate of ADR 0042; this amendment decides none of them.

- **The value-seal nonce and RFC 8439.** ADR 0013 fixes a random 12-byte nonce for the value seal, and ADR 0045 and ADR 0051 rule 2 repeat it; ADR 0045 gives the inner slot D wrap (ADR 0008) the same nonce rule, so the question covers that wrap too. RFC 8439 section 2.6, on the nonce used to generate the Poly1305 key that the AEAD of section 2.8 relies on, says: "This MUST be unique per invocation with the same key, so it MUST NOT be randomly generated." Section 2.8 lists the AEAD nonce as "different for each invocation with the same key". A random 96-bit nonce is unique only with high probability, so the Accepted record departs from the RFC's wording. The conflict is for an amendment of ADR 0013 (and of ADR 0008 for the inner slot D wrap) and the internal cryptography review of ADR 0042, whose Proposed amendment of 2026-12-11 makes reuse of a nonce where the construction forbids it a blocking finding. It is raised to maintainers as PRD OQ-109 and recorded as RISK_REGISTER R-98. No nonce changes here.
- **Slot D.** Its inner associated data and nonce, `slot_d.bin`, and its outer seal with the HPKE fallback info `vault/slot-D/v1 ‖ vault id` (SEC 5.1) stay with ADR 0008 and the M0 outer-seal decision. Rule 3 gives only the byte form of the label `vault/slot-D/v1` in that info, should the fallback be used.
- **Label values.** No label is added here. Labels for the unlabelled inputs of rule 15 are registry entries made with their owning amendments.
- **Layouts.** No layout of any composition is set here (rule 15).
- **The rank of the format document in AGENTS.md section 2.** Writing it there is a harness-path change for maintainers (AGENTS.md section 12); until then rule 14 gives a recommended rank.

**Evidence.**

- RFC 8439 section 2.8: "Distinct AAD inputs (as described in Section 3.3 of [RFC5116]) shall be concatenated into a single input to AEAD_CHACHA20_POLY1305. It is up to the application to create a structure in the AAD input if it is needed." The AEAD input list gives "A 96-bit nonce -- different for each invocation with the same key". Section 2.6: "This MUST be unique per invocation with the same key, so it MUST NOT be randomly generated." VERIFIED, https://www.rfc-editor.org/rfc/rfc8439.txt , fetched 2026-12-13 without authentication.
- RFC 9180 section 3: `I2OSP(n, w)` converts "non-negative integer n to a w-length, big-endian byte string"; section 4: `LabeledExtract` and `LabeledExpand` put fixed labels before every KDF input (`concat("HPKE-v1", suite_id, label, ikm)`; `concat(I2OSP(L, 2), "HPKE-v1", suite_id, label, info)`), with the labels written raw, with no length and no terminator. Section 9.6: domain separation "is achieved by using prefix-free sets of suite_id values", where "a set is prefix-free if no element is a prefix of another within the set". VERIFIED, https://www.rfc-editor.org/rfc/rfc9180.txt , fetched 2026-12-13. Rules 2, 3 (the prefix-free requirement) and 5 (big-endian) follow this standard practice. The 0x00 terminator of rule 3, which makes the label set prefix-free by construction, is a project choice; it has the form of the ADR 0011 statement prefix.
- RFC 5869 section 2.3: `info` is "optional context and application specific information (can be a zero-length string)"; section 3.2: "There is one technical requirement from 'info': it should be independent of the input key material value IKM." VERIFIED, https://www.rfc-editor.org/rfc/rfc5869.txt , fetched and re-checked 2026-12-13. RFC 5869 sets no structure for `info`; rule 2 puts the label there, which satisfies that one requirement because labels are public constants.
- RFC 8949: "All multi-byte values are encoded in network byte order (that is, most significant byte first, also known as "big-endian")"; section 4.2.1 requires preferred serialization, with arguments "as short as possible"; the text contains no occurrence of "normaliz", so deterministic encoding applies no Unicode normalization. VERIFIED, https://www.rfc-editor.org/rfc/rfc8949.txt , fetched 2026-12-13. Rule 13 leaves the statement to that encoding as ADR 0011 and ADR 0056 fix it; rule 11, like the statement, applies no normalization.
- RFC 2104 section 2: HMAC first appends "zeros to the end of K to create a B byte string". VERIFIED, https://www.rfc-editor.org/rfc/rfc2104.txt , fetched 2026-12-13; a local check on 2026-12-13 gave equal HMAC-SHA256 outputs over one message under the keys `recovery-salt/v1` and `recovery-salt/v1` followed by 0x00. This is the basis of the salt sentence of rule 2.
- NIST SP 800-108r1 writes a 0x00 separation indicator after the label in its fixed input data: UNVERIFIED here (the PDF was fetched on 2026-12-13 but its text was not extracted); resolved by reading section 4 of https://nvlpubs.nist.gov/nistpubs/SpecialPublications/NIST.SP.800-108r1-upd1.pdf . No rule rests on it.
- Project choices that follow no cited standard: the u64 and u8 widths of rule 6 (one width for each kind of field, and no overflow analysis for epochs and counters that only increase), the inner place form and empty values of rule 17, the u32 length prefix and element count of rules 7 and 10, the presence byte of rule 9, the time form of rule 12 (the unit of ADR 0011 position 14) and the 64-byte label maximum of rule 3.
- Labels in the records on 2026-12-13 (`anchor-mac/v1`, `backup-age-identity/v1`, `backup-auth/v1`, `backup-delta/v1`, `backup-kval-wrap/v1`, `backup-manifest/v1`, `backup-name/v1`, `item-payload/v1`, `log-entry/v1`, `op-digest/v1`, `recovery-salt/v1`, `sqlcipher-key/v1`, `vault/slot-D/v1`, and `break-glass-wrap/v1`, `device-code-hpke/v1` and `vault/slot-L/v1`, which are retired or not in the first release) all meet rule 3, and none is a prefix of another; the fixed domain prefix `VAULT-APPROVAL\x00` of ADR 0011 is not a prefix of any encoded label, and no encoded label is a prefix of it. VERIFIED by search of `docs/adr/`, `docs/architecture/` and `docs/security/`, 2026-12-13.

**Consequences.**

- **A reading of Accepted text.** Each label written before fields with `‖` or `||` (the value-seal AAD in ADR 0013 Security and operational implications and in ADR 0051 rule 2; the entry hash in ADR 0014 Security and operational implications; the name tag in ADR 0015 Security and operational implications; SA 5.4 and SA 5.5; the SEC 5.1 algorithms table, the slot D HPKE fallback info included), and each label named as an HKDF info or salt (ADR 0013 Security and operational implications; this ADR's Security and operational implications and its amendment of 2026-12-07 for K_anchor; SA 5.2; SEC 5.1, SEC 5.2, SEC 5.5 and SEC 5.8), is read as the encoded label of rule 3, with its 0x00 terminator. The published emergency derivation script of SA 5.4 derives with the same encoded labels. "Length-prefixed fields" in ADR 0014 Security and operational implications and "fixed length-prefixed encoding of the fields" in SA 5.5 are read as rule 4: variable-length fields carry the length prefix of rule 7, and fixed-width and constant-shape fields carry none. No test vector exists yet, so no stored byte changes; accepting this amendment accepts that reading.
- **Accepted inputs without a label.** The inputs rule 15 names as unlabelled keep their Accepted bytes and do not meet rule 2 until their owning amendments give them a label; the registry lists each of them as not meeting it.
- **Dependents at acceptance.** When this amendment is accepted: SA 5.2 gains the MAC and hash labels named in rule 2, which today appear only in SA 5.4 and SA 5.5, and its sentence on injective encoding, now a pointer, is rewritten to state these rules; SEC 5.1 and SEC 5.2 are updated to the encoded labels; SA 5.5 is updated to the prefix reading; ADR 0013, ADR 0014, ADR 0015 and ADR 0051 each gain a dated pointer amendment to the readings above; and the F5/SP-10 row of IMPLEMENTATION_PLAN section 2, which already carries rule 16 tagged Proposed, drops the tag.
- **Still incomplete.** No composition is specified to the byte by this amendment alone; the internal cryptography review cannot treat a composition as specified until its layout under rule 15 is recorded.
- **Cost.** A few bytes per input (u64 for small counters, one terminator byte per label), with no effect that matters at single-user scale.
- No guard changes, and no security claim is added (SEC 11 unchanged).

## Amendment (2026-12-21): agent-first 0.1 scope (ADR 0059, Proposed)

ADR 0059 item 2 (PRD OQ-116) proposes that the 0.1 key file replaces `slot_d.bin` and the slot D re-wrap of the amendment of 2026-12-08 (PD-45) above: in 0.1 there is no Secure Enclave wrap and no per-unlock rotation of a slot. The key file sits inside the generation directory `g<n>/`, written and flushed with the rest of the generation before the `CURRENT` rename (SA 5.3.1), so one commit point stays one. It is mode 0600 and owned by the vault role account, and the root-set Time Machine exclusion of `data/` covers it. Install checks `fdesetup status` and refuses with FileVault off (fail closed). "Opens on its own at boot" reads "opens on its own once macOS has unlocked the disk". The key hierarchy below the vault key is unchanged, no new HKDF label is added, and the Secure Enclave wraps return in 0.2 through a full master-key rotation in a staged generation (ADR 0059 Consequences). Stated limit: root, and a local APFS snapshot, obtain the key file and the database together. The original decision stays in force for 0.2, and for 0.1 too until ADR 0059 is accepted and OQ-116 is ruled.

## Amendment (2026-12-22): byte layouts of the key schedule, the K_val wrap and the anchor MAC for release 0.1 (Proposed)

**Status of this amendment: Proposed.** It waits for the maintainers and for the internal cryptography review of ADR 0042. No code and no test vector depends on it before both. It accepts nothing, decides no open question and changes no text above. "Rule n" below means a rule of the amendment of 2026-12-13, also Proposed, and this amendment is not accepted before that one. The choices that wait for a ruling are PRD OQ-109, OQ-133 (d) and (h), OQ-134, OQ-135 and OQ-142 (a).

### Context

Rule 15 names two compositions that this ADR owns and that have no layout: the K_val wrap under K_bk (no associated data, label or nonce rule is stated anywhere) and the anchor MAC (no input label, three coverage lists that differ, no list order, no floor cap, no form for the policy digest). The key derivations have labels, but no record gives the byte form of the recovery key, and its 17-byte width and the output length are recorded for the backup identity seed only.

Rule 15 also names a gap in the registry. `segment.hmac` is HMAC-SHA256 under K_auth (ADR 0015, amendment of 2026-12-21; ADR 0059 item 12), and no label is registered for it. This amendment registers one. It is an HMAC message label, not a new derived key: K_auth keeps its one HKDF derivation, and its three MAC uses (manifest, delta, segment) are told apart by the label that begins each message (rule 3).

### Scope

- **In scope:** release 0.1 as ADR 0059 sets it: the label registrations, the HKDF inputs, the K_val wrap, the policy digest and the anchor MAC.
- **Left to 0.2:** every field that exists only with the Mac app, Touch ID or the Secure Enclave. Such a field is absent from the 0.1 layouts: not reserved, not zero-filled and not given a presence byte. Release 0.2 records its own layouts under new label versions, in its own amendment. The move from 0.1 to 0.2 is a full master-key rotation in a staged generation (ADR 0059 Consequences, M6), so K_anchor is new as well and no 0.1 input and 0.2 input are ever computed under one K_anchor.
- **Owned elsewhere:** the 0.1 key file, which holds MK and the vault id, is laid out by the ADR 0008 amendment of 2026-12-22 (Proposed). It is not a covered input and has no label.
- **Addition to rule 17 (proposed choice):** a layout that records the port of the place adds it after the zero bytes as a u64 (rule 6), with 0 in the empty case only. The place width that rule 17 compares with the decoder's cap is the width without that port. The log entry (ADR 0014) uses this form.

### Decision 1: label registrations

Each row is a registry entry in the form of rules 2 and 14. The status is Proposed and becomes active at acceptance. No label has a second use.

| Label | Kind | Key | Purpose | Layout | Status |
|---|---|---|---|---|---|
| `kval-wrap/v1` | AEAD associated data | K_bk | The K_val wrap | Decision 3 | Proposed |
| `anchor-input/v1` | HMAC message | K_anchor | The anchor MAC | Decision 5 | Proposed |
| `policy-digest/v1` | Hash (SHA-256) | None | The digest of the policy rows, a field of the anchor MAC | Decision 4 | Proposed |
| `backup-segment/v1` | HMAC message | K_auth | `segment.hmac` | ADR 0015, amendment of 2026-12-22 | Proposed |
| `backup-name-delta/v1` | HMAC message | K_name | Name tag of a change delta | ADR 0015, amendment of 2026-12-22 | Proposed |
| `backup-name-segment/v1` | HMAC message | K_name | Name tag of a log segment | ADR 0015, amendment of 2026-12-22 | Proposed |
| `backup-superseded/v1` | HMAC message | K_name of the old epoch (retired by the rotation; a rolled-back database still holds it as its current one) | Tag of the supersession marker | ADR 0017, amendment of 2026-12-22 | Proposed |

**Check against rule 3.** The seven labels are 12, 15, 16, 17, 20, 22 and 20 bytes long in the order of the table, inside 4 to 64. Every character is in 0x21 to 0x7E, and each label ends in `/v1`. With the 0x00 terminator appended, no encoded label is equal to, or a prefix of, another in the set of these seven, the 16 labels that the Evidence of the amendment of 2026-12-13 lists, and the domain prefix `VAULT-APPROVAL\x00`. In particular `backup-name/v1`, `backup-name-delta/v1` and `backup-name-segment/v1` differ at their 12th byte or, for the last two, at their 13th, and `kval-wrap/v1` (associated data) is a different string from `backup-kval-wrap/v1` (the HKDF info of K_bk).

### Decision 2: key schedule

**Construction.** HKDF-SHA256, Extract then Expand (RFC 5869), through the crates of ADR 0045. For every row the info is exactly the encoded label, its ASCII bytes then 0x00, with nothing after it (rule 2). Every output is 32 bytes, which is one block of Expand.

| Output | IKM | Salt | Info, encoded label | Info width | Output length | Use in 0.1 |
|---|---|---|---|---|---|---|
| Backup identity seed | RK, 17 bytes | `recovery-salt/v1` then 0x00, 17 bytes | `backup-age-identity/v1` | 23 bytes | 32 bytes | The age identity (ADR 0015) |
| K_auth | RK, 17 bytes | The same | `backup-auth/v1` | 15 bytes | 32 bytes | HMAC key: `manifest.hmac`, `delta.hmac`, `segment.hmac` |
| K_bk | RK, 17 bytes | The same | `backup-kval-wrap/v1` | 20 bytes | 32 bytes | AEAD key of Decision 3 |
| K_db | MK, 32 bytes | Vault id, 16 raw bytes | `sqlcipher-key/v1` | 17 bytes | 32 bytes | SQLCipher raw key (ADR 0013) |
| K_val | MK, 32 bytes | The same | `item-payload/v1` | 16 bytes | 32 bytes | AEAD key of the value seal (ADR 0013) |
| K_anchor | MK, 32 bytes | The same | `anchor-mac/v1` | 14 bytes | 32 bytes | HMAC key of Decision 5 |

- **Byte form of RK (proposed choice).** The Decision of this ADR and SA 5.2 write "RK as 17 bytes" for the seed and give no byte form; for K_auth and K_bk they give no width at all. Recommended: RK is the unsigned 130-bit integer that its 26 Crockford base32 symbols spell, first symbol most significant, written as exactly 17 bytes big-endian. The top 6 bits of the first byte are therefore zero, as SEC 5.5 requires. The same 17 bytes are the IKM of all three derivations. Reason: big-endian is the byte order of rule 5, and one form leaves no second encoding of the same key. The typed text, its dashes and its letter case never enter the HKDF. RK is generated as 17 bytes from `getrandom` with the top 6 bits of the first byte cleared, and no key is made if `getrandom` fails. The printed form uses upper-case symbols. Decoding first refuses a text over 64 bytes (proposed), then drops ASCII hyphens (0x2D), reads letters in either case, reads O as 0 and I and L as 1, and refuses every other character, U and spaces included, and any count other than 26 symbols.
- **Byte form of MK.** Its 32 raw bytes, as field 4 of the 0.1 key file holds them.
- **Output lengths (proposed choice).** The records give 32 bytes for the seed only. The other five follow from the 256-bit keys of ChaCha20-Poly1305 and SQLCipher and, for the two HMAC keys, from the output length of SHA-256.
- **No vault id in the first three rows.** This is deliberate and unchanged: a new Mac must derive them from the recovery key alone (amendment of 2026-12-07).
- **K_opd is not derived in 0.1.** Its only recorded uses are the `operation_digest` of agent-typed values and of owner value changes, inside the approval statement (SA 5.2; ADR 0011; ADR 0037). Release 0.1 has no approval statement and no `owner_set_value` owner action (ADR 0059 item 19). The label `op-digest/v1` stays registered for 0.2 and is not reused. The 0.1 note of SEC 5.2 says so, as Proposed.
- **Not derived.** MK, RK and K_name come from the system random source (SA 5.2; for RK and K_name also the amendment of 2026-12-09), not from HKDF. K_name is 32 raw bytes, used as the HMAC key exactly as they are. The database holds it in the Vault row with the retired ones (SA 5.1), and it has no wrap of its own.

### Decision 3: the K_val wrap

**Construction.** AEAD_CHACHA20_POLY1305 (RFC 8439 section 2.8), as SA 5.2 and SEC 5.1 name it, through the `chacha20poly1305` crate; key K_bk (32 bytes); label `kval-wrap/v1` in the associated data; plaintext the 32 raw bytes of K_val; output 32 bytes of ciphertext and a 16-byte tag.

**Associated data, always 38 bytes.**

| # | Field | Encoding (rule n) | Width or cap |
|---|---|---|---|
| 1 | Label `kval-wrap/v1` | Encoded label: 12 ASCII bytes, then 0x00 (rule 3) | 13 bytes |
| 2 | Format version, value 1 | u8 (rule 6) | 1 byte |
| 3 | Vault id | Raw identifier (rule 8) | 16 bytes |
| 4 | Key epoch | u64 (rules 5 and 6) | 8 bytes |

**Stored form, always 61 bytes,** in the Vault row (SA 5.1). The manifest carries the same 61 bytes; how `manifest.json` writes them as text belongs to ADR 0015.

| # | Field | Encoding (rule n) | Width or cap |
|---|---|---|---|
| 1 | Format version, value 1 | u8 (rule 6) | 1 byte |
| 2 | Nonce | Raw bytes | 12 bytes |
| 3 | Ciphertext | Raw bytes | 32 bytes |
| 4 | Tag | Raw bytes | 16 bytes |

- **Why these fields (proposed choice).** The vault id is required: SA 5.1 puts it in every AAD. The key epoch ties the wrap to the generation of keys that the manifest states, so a wrap placed beside another epoch does not open. No record gives the first value of the key epoch or of the segment id; both start at 1 in every layout of 2026-12-22 (proposed choice), and 0 is refused. The format version is stored, and is inside the associated data, for the reason the ADR 0013 amendment of 2026-12-22 gives for the value seal: the reader learns the version from the stored byte, and a changed byte then fails the tag.
- **No field of one particular manifest.** The log count, log head, time and file name stay out. The wrap is made once, when K_bk exists, and K_bk is then forgotten, while the core checks before every snapshot that the manifest's wrap bytes equal the stored ones (SA 5.4). The manifest binds the wrap to itself through `manifest.hmac`, which covers `manifest.json` as a whole.
- **When it is made.** At setup and at restore only, since 0.1 has no recovery-key re-issue (ADR 0059 item 19). A schema migration rotates no key and copies the stored bytes unchanged.
- **Opening.** `manifest.hmac` is verified before any field is used. The reader then refuses a length other than 61 bytes and a version other than 1, builds the associated data from the vault id and key epoch of the verified manifest, and opens the wrap. A failure gives a typed error and no K_val. Nothing is repaired and no other key or version is tried.

**Nonce rule.** 12 bytes. No record states how this nonce is made. ADR 0045 names the value seal and the inner slot D wrap, not this wrap; PRD OQ-109 names all three. Until OQ-109 is ruled, the rule written here is the current one of ADR 0013: 12 bytes from `getrandom`, drawn fresh for each wrap, and no wrap is made if `getrandom` fails. This amendment does not decide OQ-109. One fact for that ruling: setup and restore each generate a new RK (SA 6.2 step 6, SA 6.14 step 5), so each K_bk seals exactly one K_val and no nonce can repeat under it while that holds. The layout holds for any rule that gives a 12-byte nonce; another width takes a new format version.

### Decision 4: the policy digest

**Construction.** SHA-256, no key, label `policy-digest/v1`, output 32 bytes. The digest is a field of the anchor MAC and has no other use.

This ADR (amendment of 2026-12-07) requires "a canonical digest of every policy row". No record gives its encoding. The one below is proposed. A policy row in 0.1 is an item's policy fields together with its places.

| # | Field | Encoding (rule n) | Width or cap |
|---|---|---|---|
| 1 | Label `policy-digest/v1` | Encoded label (rule 3) | 17 bytes |
| 2 | Items | List (rule 10), ascending by the 16 raw bytes of the item id; every item row is in it, deleted ones included; a repeated id is refused | u32 count, at most 1,048,576; then the elements |

**Each item element.**

| # | Field | Encoding (rule n) | Width or cap |
|---|---|---|---|
| 1 | Item id | Raw identifier (rule 8) | 16 bytes |
| 2 | Item type | u8 (rule 6): 1 API key, 2 SSH key, 3 website login, 4 passkey, 5 card, 6 note, 7 identity | 1 byte |
| 3 | Item status | u8 (rule 6): 1 active, 2 pending owner confirmation, 3 deleted | 1 byte |
| 4 | Guard level | u8 (rule 6): 1 Free, 2 Ask, 3 Never | 1 byte |
| 5 | Mark | u8 (rule 6): 1 blind, 2 visible to agent | 1 byte |
| 6 | Injected header | Optional (rule 9): when present, the header name then the prefix, each text (rules 7 and 11) | 1 byte; then name 1 to 64 bytes and prefix 0 to 32 bytes, each after its u32 length |
| 7 | Places | List (rule 10), ascending by the 16 raw bytes of the place id; an id repeated in the item or in another item is refused | u32 count, 0 to 64; then the elements |

**Each place element.**

| # | Field | Encoding (rule n) | Width or cap |
|---|---|---|---|
| 1 | Place id | Raw identifier (rule 8) | 16 bytes |
| 2 | Place kind | u8 (rule 6): 1 API host, 2 website host | 1 byte |
| 3 | Scheme | u8 (rule 6): 1 `https` | 1 byte |
| 4 | Host | Text as stored (rules 7 and 11) | u32 length, then 1 to 253 bytes |
| 5 | Port | u64 (rule 6) | 8 bytes, value 1 to 65,535 |
| 6 | Recorded as private | u8 boolean (rule 6) | 1 byte |
| 7 | Place status | u8 (rule 6): 1 owner-set, 2 agent-supplied, 3 imported, 4 approved | 1 byte |

- **Enumeration values (proposed choice).** No record numbers them. Item type, item status and place status keep the order in which SA 5.1 lists them; the other numbers are set here. 0 is assigned to nothing, so a zeroed byte is never a valid value. A value outside a table is refused and no digest is built. In 0.1 a guard level other than Free is refused as well, since ADR 0059 item 3 has one level.
- **Fields added to the recorded lists (proposed choice).** The records name guard levels, hand-over switches, places, and injected headers and prefixes. The mark of ADR 0059 item 10 is the 0.1 form of the hand-over switch. The item type, item status and scheme are named in no list. They are added because the core reads each of them to decide whether and how a record is used: without the status, for example, old pages could bring a deleted record back with a matching digest.
- **Caps.** Host: 253 bytes (SA 9.3). Prefix: 32 bytes (SA 4.9.1, ADR 0020). Header name: 64 bytes, a proposed choice; the pattern of SA 4.9.1 gives at most 50, and the vendor list that ADR 0020 and SEC 4.8 allow states no length. Places for each item (64) and items (1,048,576) are proposed choices, since no record bounds them. The core checks every cap when a record is saved, so a stored row can always be encoded. In 0.1 the form of the header name and prefix is checked by the courier at send time (ADR 0059 item 27); the save checks only their lengths and that they are valid UTF-8.
    - *Note (2026-12-23).* The ADR 0059 amendment of 2026-12-23 on the injected header rule (Proposed, pending PRD OQ-143) also checks the form of the header name and prefix at save when `create_secret` saves a record, and keeps the courier's check at send. Until maintainers accept it, the sentence above stands.
- **Several hosts.** A place element holds one host. If a website login has more than one host, each is its own place element.
- **Not in the 0.1 digest.** Recorded host keys, fill hosts and match modes, website relying parties and the starting-level setting do not exist in 0.1 (ADR 0059 items 3, 17 and 19). The Remote Login setting has no 0.1 command and stays off (item 10), so the 0.1 core reads no stored value for it and it is left out; if the 0.1 schema does store one that the core reads, it must be added here before acceptance. The backup place and the write-limit values are set by the root step and stored root-owned (item 19); they are in no recorded coverage list and are not policy rows here.
- **Other state that the anchor MAC does not cover (proposed reading).** No recorded coverage list names any of these.
    - The agent write counters, byte budgets and undo budget (ADR 0059 items 22 and 25) are durable in 0.1, but they are running state that changes at almost every agent write, not policy. Stated limit: a writer that can put older pages of `vault.db` back can restore spent budget, and the anchor check does not detect it.
    - The version rows and the current version id change with every new value. Stated limit: the same writer can make an earlier value of a record current again. The record's host, header, mark and status stay covered.
    - A TOTP seed and its parameters are in the sealed payload of a version (ADR 0045, amendment of 2026-12-22, Proposed), so TOTP adds no policy row.
    - The cut-off state counts popups, and 0.1 has none (ADR 0059 item 19). The seal state, SSH hosts, passkey sites and the owner-only flag come in 0.2 or later (item 17).
    - The name, the creator and the expiry date are labels that decide no use. The import fingerprint only decides which imported record a later import may add a version to (item 26).
    - The backup recipient, K_auth, the wrapped K_val and K_name change in 0.1 only with a new MK, because there is no recovery key re-issue (item 19). Their older pages are then under another K_db and do not open.

### Decision 5: the anchor MAC

**Construction.** HMAC-SHA256 (RFC 2104), key K_anchor (32 bytes), label `anchor-input/v1`, output 32 bytes, stored whole in the anchor row and compared in constant time.

| # | Field | Encoding (rule n) | Width or cap |
|---|---|---|---|
| 1 | Label `anchor-input/v1` | Encoded label (rule 3) | 16 bytes |
| 2 | Owner uid | u64 (rule 6) | 8 bytes |
| 3 | Peer floor | The exact bytes of the `CFBundleVersion` string, length-prefixed (rules 6, 7 and 8) | u32 length, then 1 to 32 bytes |
| 4 | Core floor | The same form | u32 length, then 1 to 32 bytes |
| 5 | Policy digest | Raw hash of Decision 4 (rule 8) | 32 bytes |
| 6 | Latest policy-change log entry | Optional (rule 9): when present, its sequence number, u64, then its entry hash, 32 raw bytes | 1 byte, then 40 bytes when present |
| 7 | Verified heads of closed log segments | List (rule 10), ascending by segment id; a repeated id or one out of order is refused. Each element is the segment id, u64, the last sequence number, u64, the head hash, 32 raw bytes, and the state, u8: 1 present, 2 gap flagged by a restore, any other value refused (proposed) | u32 count, at most 4,096; then 49 bytes for each element |

**Which fields, and why.** The three coverage lists differ. An Accepted ADR outranks SA and SEC (AGENTS.md section 2), so this ADR's list is the base, and ADR 0014 (amendment of 2026-12-07), also Accepted, adds the segment heads.

| Field | This ADR | SA 5.1 | SEC 5.8 | 0.1 layout |
|---|---|---|---|---|
| Owner uid, peer floor, core floor | Yes | Yes | Yes | Fields 2 to 4. ADR 0059 keeps both floors |
| Policy digest | "every policy row" | Named list, with website hosts, relying parties and, recommended, the starting-level setting | Named list without those three | Field 5; its rows are those of Decision 4 |
| Latest policy-change log entry | Yes | Yes | Yes | Field 6 |
| Verified heads of closed segments | Not listed; ADR 0014 adds them | Yes | Named as an SA 5.1 addition | Field 7 |
| Approval public key and `key_id`, unlock public key, access-group version | Yes | Yes | Yes | Absent: no Secure Enclave keys and no app in 0.1 (ADR 0059 items 2 and 13) |
| Slot epoch | Yes | Yes | Yes | Absent: no slot D in 0.1 (amendment of 2026-12-21) |
| `pending_epoch` | Not listed | Yes | Named as an SA 5.1 addition | Absent: no slot rotation in 0.1 |
| Biometry domain-state hash | Yes | Yes | Yes | Absent: no Touch ID in 0.1 |
| Break-glass use count | Removed (PD-45) | No | Removed (PD-45) | Absent |

- **Vault id and key epoch are not fields.** No list names them, and the key already fixes both: K_anchor is derived with the vault id as the salt, and MK is new whenever the key epoch rises (SEC 5.3).
- **No separate version byte.** The label carries the layout version. A later layout takes `anchor-input/v2` or higher, and the same holds for the policy digest.
- **Sizes.** The anchor input is 71 to 200,877 bytes. The policy digest input is 21 bytes with no items; an item element is 25 to 18,369 bytes and a place element 33 to 285 bytes. The core hashes the policy digest input as a stream and never holds it whole.
  - *Note (2026-12-24).* The amendment of 2026-12-23 below (Proposed, pending PRD OQ-166) adds three fields to the policy digest input. When it is accepted, the 21 bytes above read 27 bytes: the same 21 bytes, one presence byte for each of the two places, and the u32 count of the limits. The sizes of an item element and of a place element do not change.
- **Floor strings and cap (proposed choice).** 32 bytes. No record and no Apple source gives a length for the string. 0.1 has no app bundle, so the string is the build string compiled into `kexatd` and `kexat`, one value for each release (SA 11); a peer declares it (ADR 0059 item 12). It is one to three decimal integers joined by periods, each at most 4,294,967,295 and with no leading zero, for example `1.2.0`; any other form is refused before it is stored. Two strings are compared integer by integer, with a missing integer read as 0. A stored floor is replaced only by a strictly higher build, so two spellings of one build never change the stored bytes.
- **Field 6 is optional.** SA 6.2 builds the anchors in step 6 and writes the first log entries in step 9, after the commit, so an anchor row can exist before any policy-change entry does. When the field is absent, the check of SA 5.1 that no later policy-change entry exists means that the chain holds none at all.
- **What counts as a policy-change entry (proposed reading).** The class is set by event type, never judged from an entry's content. An event type is a policy-change type when an entry of that type can accompany a change of a floor or of any byte of the policy digest input. In 0.1 these types are the creation of a record (a signup that saves a new record included), its import, its deletion, its return from deletion, the raise of the peer floor or of the core floor, and a restore from backup, so that after a restore field 6 names an entry that the new generation holds. A floor raise therefore writes its own log entry, which no record asks for today: without it, an older anchor row that holds the lower floor would still match the same policy digest and the same field 6, and the check would accept it. A start that raises no floor writes no such entry. The owner uid changes only at a restore, which makes a new K_anchor. A new value alone is not a policy change, because no value or version is in the digest. If one event type covers both a restored version and the return of a deleted record, the whole type is a policy-change type. Every entry of a policy-change type moves field 6, even when it changes no covered byte, because the next unlock would otherwise find a later entry and fail. The entry of a refused or failed request never has a policy-change type. When one transaction writes several such entries, field 6 names the newest. ADR 0014 owns the event types and marks the class of each (its amendment of 2026-12-22).
- **Segment heads.** The last sequence number names the entry that the head hash belongs to, so the check does not rest on the segment row, which the MAC does not cover. The cap of 4,096 is a proposed choice: segments close monthly or at 64 MiB (ADR 0014), so it stands for more than 300 years of monthly segments or 256 GiB of log. At the worst-case use rate of SA 9.3, about 216 MB of entries a day, 256 GiB is reached in about 3.5 years; the daily log byte cap of ADR 0059 item 22, whose number is not decided, lengthens that time, and the cap is checked again when the number is set. At the cap the core closes no further segment, and the open one keeps growing. The segment id is the number `<n>` of the local file `log-<n>.db` (SA 5.3), a counter that rises by 1, and not one of the 128-bit identifiers of IMPLEMENTATION_PLAN 6.1; the ADR 0015 amendment of 2026-12-22 reads it in the same way. Proposed: at unlock the list must match the log. It has one element for each closed segment and no other, the last sequence numbers rise with the segment id, and the first entry after each closed segment carries that segment's head hash as its previous hash. Any difference fails closed, so an older anchor row with fewer heads is refused. One case is not a difference (proposed): a segment that a restore found missing or altered (SA 6.14 step 4) keeps its element, taken from the verified manifest, with the state byte 2 (gap). The MAC covers that byte, the first entry after the gap is still checked against the head and the last sequence number in the element, and the core reports the gap at every unlock. Only a restore writes state 2; a segment with state 1 that is missing fails closed.
- **When it is computed.** In the same transaction as every change of a covered field. In 0.1 the moments are: every entry of a policy-change type, floor raises included (field 6); the closing of a segment (ADR 0014); and the building of a new generation by setup (SA 6.2 step 6), restore (SA 6.14 step 5) or migration (SA 5.7 step 4). Setup and restore have a new MK, so they compute the MAC under the new K_anchor from the rows of the new generation. A migration keeps MK; it first runs the whole check at unlock on the old generation, and only after it passes computes the new one from the migrated rows. SEC 5.8 and IMPLEMENTATION_PLAN 6.1 point to this list for the moments other than a policy change. After a start that opens an existing generation, the core writes no new anchor MAC until the check at unlock has passed, so a new MAC never covers state that failed or skipped the check.
- **How it is checked.** At every unlock, as SA 5.1 and SEC 5.8 say, failing closed. The core recomputes the policy digest from the item and place rows and never takes the stored digest as input. Proposed: before any request is served, the core also walks the open segment to its newest entry, starting at the entry that field 6 names, or at the first entry of the segment when field 6 is absent or names an entry in a closed segment. It recomputes each entry hash and each link, and refuses a policy-change type after the entry of field 6. Closed segments need no second walk, because each was verified when it closed and field 7 binds its head. SA 5.5 and SA 6.3 step 8 verify the open segment in the background and are corrected at acceptance for this part. The time this takes is UNVERIFIED; the walk covers at most 64 MiB of entries, except after the cap of field 7 is reached, when the open segment has no bound. The 0.1 residual that SEC 5.8 states is unchanged.
  - *Note (2026-12-24).* The amendment of 2026-12-23 below (Proposed, pending PRD OQ-166) adds the backup place and the write limits to the policy digest input. When it is accepted, the core recomputes the digest from the item and place rows and from the Vault row, which holds both settings.

### Coverage for 0.1

This is where each input that rule 15 lists now has its layout. Except for the rows that stay for 0.2, every amendment named is of 2026-12-22 and Proposed.

| Input of rule 15 | Where it is laid out |
|---|---|
| K_val wrap: associated data, label, nonce | Decision 3 here; the nonce rule waits for PRD OQ-109 |
| Anchor MAC and policy digest | Decisions 4 and 5 here |
| Manifest, delta and segment MACs; snapshot, delta and segment name tags | ADR 0015 |
| Supersession marker: tag and body | ADR 0017 |
| Log entry hash | ADR 0014 |
| Value-seal associated data and format byte | ADR 0013; the nonce rule waits for PRD OQ-109 |
| Slot D inner associated data and nonce | Stays for 0.2 (ADR 0008). The 0.1 key file, not a covered input, is laid out in ADR 0008 |
| Operation digest, both forms | Stays for 0.2 (ADR 0011, with PRD OQ-64) |

The approval statement, which rule 13 leaves to ADR 0011 and ADR 0056, also stays for 0.2.

### Evidence

- RFC 5869 section 2.2: "PRK = HMAC-Hash(salt, IKM)". Section 2.3: `L` is the "length of output keying material in octets (<= 255*HashLen)", and "T(1) = HMAC-Hash(PRK, T(0) | info | 0x01)", so 32 bytes of output under SHA-256 are T(1) alone. VERIFIED, https://www.rfc-editor.org/rfc/rfc5869.txt , fetched 2026-12-22.
- RFC 2104 section 2 defines HMAC as "H(K XOR opad, H(K XOR ipad, text))". Section 3: "The key for HMAC can be of any length", and a key shorter than the hash output is "strongly discouraged"; the HMAC keys here have the length of the SHA-256 output. VERIFIED, https://www.rfc-editor.org/rfc/rfc2104.txt , fetched 2026-12-22.
- RFC 8439 section 2.8: the inputs include "A 256-bit key" and "A 96-bit nonce -- different for each invocation with the same key", and the output includes "A 128-bit tag". Section 2.6, on the nonce: "This MUST be unique per invocation with the same key, so it MUST NOT be randomly generated." VERIFIED, https://www.rfc-editor.org/rfc/rfc8439.txt , fetched 2026-12-22.
- The label check of Decision 1 was run on 2026-12-22 over the 23 labels and the one domain prefix named there. It is a check of strings, not a test vector. VERIFIED.
- Apple describes `CFBundleVersion` as "a machine-readable string composed of one to three period-separated integers, such as 10.14.1", which "can only contain numeric characters (0-9) and periods", and says that "missing integers in the format are interpreted as zeros". VERIFIED, https://developer.apple.com/documentation/bundleresources/information-property-list/cfbundleversion , fetched 2026-12-22. That page gives no greatest length, so the cap of 32 bytes rests on no Apple source.
- The time to rebuild the policy digest at each policy change and each unlock: UNVERIFIED. It grows with the number of records.

### Consequences

- **Vectors needed, not written here.** They wait for M1 (spike F5/SP-10) and are checked against a second implementation (ADR 0042), with throwaway values. Key schedule: all six outputs from one RK, one MK and one vault id, and an RK whose typed form uses O, I and L, lower case and hyphens; refusals for typed forms with U, a space, 25 and 27 symbols and 65 bytes. K_val wrap: one wrap with a fixed nonce; refusals for a changed version, vault id, epoch, nonce, ciphertext and tag, for 60 and 62 bytes, and for a version of 0 and 2. Policy digest: no items; one item with and one without a header; an empty prefix against an absent header; two items and two places given in the wrong order; a deleted item; refusals for each enumeration value 0 and one past the last, for a repeated item id, a place id repeated in one item and across two items, a guard level other than Free, and for each cap plus one. Anchor MAC: field 6 absent and present; no segment heads and two; states 1 and 2; refusals for states 0 and 3, an empty floor, a floor of 33 bytes, a floor with a leading zero, with four integers and with an integer of 4,294,967,296, a repeated segment id and heads out of order. Unlock check, in TM/SP-26: an older anchor row put back after a floor raise, and one put back after a segment close, are both refused; a vault restored with a segment missing opens and reports the gap, and a missing segment with state 1 is refused. The registry test of rule 3 runs over the whole registry.
- **Dependents at acceptance.** SA 5.2 (the seven labels, the RK byte form, the output lengths, no K_opd in 0.1); SA 5.1 (the 0.1 anchor fields and policy rows); SEC 5.1 (the K_val wrap row); SEC 5.2 (K_opd in the 0.1 note); SEC 5.5 (hyphens and lower case in the recovery key decoder); SEC 5.8 and IMPLEMENTATION_PLAN 6.1 (coverage); SA 4.1, SA 5.7 and SA 6.3 step 7 (a floor raise writes a log entry); SA 5.5 and SA 6.3 step 8 (the part of the open segment that is verified before any request); ADR 0014 (the class of each event type); THREAT_MODEL T-105 and TM/SP-26 (the replay of an older anchor row after a floor raise and after a segment close); ADR 0045 (its AEAD row does not name the K_val wrap); PRD OQ-109 (its ruling covers this wrap); IMPLEMENTATION_PLAN 6.2 (the wrap's format version); the F5/SP-10 row of IMPLEMENTATION_PLAN section 2; SEC 5.7, TESTING_STRATEGY DF-08 and RG-07 and the F5/SP-11 row of IMPLEMENTATION_PLAN section 2 (the lists of compositions that need a second implementation or a review); RISK_REGISTER R-98 (the K_val wrap); the ADR index; and the format document under `docs/format/` (rule 14). The published emergency derivation script of SA 5.4 uses the inputs of Decision 2.
- **Cost.** Creating, importing, deleting or bringing back a record recomputes the policy digest over all item and place rows.
  - *Note (2026-12-24).* When the amendment of 2026-12-23 below is accepted, a change of the backup place or of a write limit recomputes it too, and every recomputation also reads the Vault row.
- **What stays open.** The nonce rule of the K_val wrap (PRD OQ-109), and the choices marked proposed above, which the maintainers and the ADR 0042 review accept or change. The hash that binds an import commit to the parsed set shown (ADR 0059 item 26; ADR 0018) is a covered input under rules 1 and 2 with no accepted label and no accepted layout yet. The ADR 0059 amendment of 2026-12-23 on the import set hash (Proposed, pending PRD OQ-142 (a)) records both, in place of ADR 0018, and the label joins the registry here, before the import is built.
- No guard is loosened, and no security claim is added (SEC 11 unchanged).

## Amendment (2026-12-22): the policy digest with the root settings and the kind `environment_value` (Proposed)

Proposed; it needs the review of ADR 0042 and takes effect only when maintainers accept it. Part 1 is pending PRD OQ-166 and part 2 is pending PRD OQ-174; each is accepted only with the ADR 0059 amendment for that question, and each can be accepted without the other. It changes Decisions 4 and 5 of the byte-layout amendment of this date. It adds no label and no construction.

**Part 1: the backup place and the write limits.**

- **Decision 4.** The sentence that leaves the backup place and the write-limit values out of the 0.1 digest no longer holds. Both are policy rows and join the policy digest (ADR 0059, amendment pending PRD OQ-166).
- **Decision 5.** Event type 32 of ADR 0014, "Backup place or write-limit value set by a root step", joins the policy-change types. The entry of a committed change of either value therefore moves field 6 and brings a new anchor MAC in the same transaction. The ADR 0014 amendment of this date pending PRD OQ-166 makes the same change to the event table and to the closed list under "Two classes of event"; the two are accepted together.
- **Layout still owed.** The byte layout of these fields is not written. It is a further dated amendment of this ADR, with its test vectors and the review of ADR 0042. Until it is accepted, no policy digest is built for a vault that stores the two values, and neither is the root step that sets them. The same amendment decides whether the label `policy-digest/v1` can keep its name, which it can only while nothing has been built under it. It is the first entry of "Work owed before build" below.

**Part 2: item type 8 and place kind 3.**

- **Item type.** 8 is `environment_value`. Its element has the fields and widths of every other item element. The mark is always 2 (visible to agent), and the injected header is always absent.
- **Place kind.** 3 is look-up only: the place serves to find the record and is never a courier destination (ADR 0051, amendment pending PRD OQ-174).
- **Place element of kind 3 (proposed choice).** It has the seven fields of every other place element, in the same order, with the same widths and caps: place id, kind 3, scheme, host, port, recorded as private, and place status. Each is encoded as the place row stores it. No field is left out because the courier does not read it, so there is one place layout and one encoder, and a change of any stored field changes the digest.
- **Refused, with no digest built.** Place kind 3 under any item type other than 8; item type 8 with a place of kind 1 or 2, with mark 1 or with an injected header. The first value past each table is now item type 9 and place kind 4.
- **Item type 8 with no place (proposed choice).** Refused, with no digest built, whatever the item's status. ADR 0051 (amendment pending PRD OQ-174) gives the type a place among its fields, so a stored item of type 8 with an empty place list is not a valid row, and the encoder fails closed on it rather than encode it as an item of another type would be. With this choice the core refuses to create an item of type 8 without its place and never removes the place of one, a deleted one included, so the encoder meets such an item only after damage. The place list of every other item type may still be empty.
- **Sizes.** Unchanged, since no field is added.
- *Note (2026-12-24).* **Label.** Item type 8 and place kind 3 go under `policy-digest/v1` only if PRD OQ-174 is ruled before the amendment of 2026-12-23 below is accepted, or with it. If it is ruled later, they take a new label, `policy-digest/v2` or higher ("The label keeps its name" in that amendment).
- **Test vectors needed (F5/SP-10).** One item of type 8 with one place of kind 3; the same item with one byte of the host changed; and each refusal above, with item type 0 and 9 and place kind 0 and 4, and an item of type 8 with no place, once active and once deleted.
- *Note (2026-12-24).* The amendment of 2026-12-24 below on the canary item (Proposed) gives item type 9 a meaning. When it is accepted, the first item type past the table is 10, in "Refused, with no digest built" and in the vectors above.

**Work owed before build.** This is the one list of the cryptographic work that the amendments of 2026-12-22 to this ADR, to ADR 0017 and to ADR 0051 leave open, with the two pieces that the byte-layout amendment of 2026-12-22 leaves to PRD questions (entries 5 and 6, added 2026-12-22, Proposed). Each entry needs its own review under ADR 0042 before any part of it is built. Ticket #36 is where the layouts and the vectors are written.

| # | Work | Owning record | Where it is stated | Review |
|---|---|---|---|---|
| 1 | Byte layout of the backup place and the write-limit fields in the policy digest, and whether the label `policy-digest/v1` keeps its name | This ADR, in a further dated amendment (PRD OQ-166) | Part 1 above, "Layout still owed" | Its own, under ADR 0042, before build |
| 2 | Serialization of the version payload, with a version of its own, and the item type and the plaintext of the canary item of setup (ADR 0013 byte-layout amendment of 2026-12-22, item 5), which the ADR 0051 amendment of 2026-12-23 does not set | ADR 0051, in a further dated amendment | ADR 0051, amendment of 2026-12-22 "the name joins the open payload serialization" | Its own, under ADR 0042, before build |
| 3 | Test vectors, with throwaway values | This ADR and ADR 0017, for the compositions each owns, and ADR 0051 for the version payload; run in spike F5/SP-10 (IMPLEMENTATION_PLAN section 2) | This ADR: Consequences of the byte-layout amendment of 2026-12-22, Part 2 above, and "Vectors needed" in the amendment of 2026-12-23. ADR 0017: the byte-layout amendment of 2026-12-22 and "Test vectors needed" in the epoch amendment of the same date. ADR 0051: "Vectors needed" in the amendment of 2026-12-23 | Its own, under ADR 0042, with the composition it tests, before build |
| 4 | A second implementation of each composition, written only from its specification, against which the vectors are checked | ADR 0042 | TESTING_STRATEGY DF-08 | Its own, under ADR 0042, before build |
| 5 | Nonce rule of the K_val wrap under K_bk. The interim rule is 12 bytes from `getrandom`, fresh for each wrap, until PRD OQ-109 is ruled; the ruling may also change the nonce rules of the value seal (ADR 0013) and of the slot D inner layer (ADR 0008), which those ADRs own | This ADR, in a further dated amendment after the ruling on PRD OQ-109 | The byte-layout amendment of 2026-12-22 ("Nonce rule" and "What stays open"), and PRD OQ-109 | Its own, under ADR 0042, before build |
| 6 | Label and layout of the hash that binds an import commit to the parsed set shown. It is a covered input with no accepted label and no accepted layout yet | The ADR 0059 amendment of 2026-12-23 on the import set hash (Proposed) records the label and the layout, in place of ADR 0018; this ADR registers the label, in a further dated amendment (PRD OQ-142 (a)) | The byte-layout amendment of 2026-12-22 ("What stays open"), ADR 0059 item 26, and PRD OQ-142 (a) | Its own, under ADR 0042, before the import is built |

*Note (2026-12-24).* The amendment of 2026-12-24 below on the canary item (Proposed) brings entries 2, 3 and 6 and the sentence on ticket #36 up to date.

**Options considered.** A shorter element for kind 3 without scheme, port and private flag: rejected, because it needs a second layout and leaves stored fields outside the MAC.

**Security implications.** No guard is loosened: the digest covers more, and nothing that it covered is left out. No security claim is added (SEC 11 unchanged).

## Amendment (2026-12-23): byte layout of the backup place and the write limits in the policy digest (Proposed)

Proposed; it needs the review of ADR 0042 and takes effect only when maintainers accept it. It is pending PRD OQ-166 and is accepted only with Part 1 of the amendment of 2026-12-22 above and the ADR 0059 amendment for that question. It writes entry 1 of "Work owed before build". It changes Decision 4 of the byte-layout amendment of 2026-12-22 by adding three fields to the policy digest input, and the size that Decision 5 there gives for that input with no items, which becomes 27 bytes in place of 21. The rows from which Decision 5 recomputes the digest become the item and place rows and the Vault row, which holds the two settings. It changes nothing else there. It adds no label and no construction. "Rule n" means a rule of the amendment of 2026-12-13, also Proposed.

**The label keeps its name.** `policy-digest/v1` keeps its name for the input below. The label is Proposed, and no code and no test vector uses it yet, so nothing has been built under it: the condition that Part 1 above sets for keeping the name. Its first accepted layout is then this one, and no stored digest has another meaning. This layout is the only one `policy-digest/v1` has. Once this amendment is accepted, any change of the input, whether or not a digest has been built (a kind added or removed, or a raised count cap, included), takes a new label registered under rule 2, `policy-digest/v2` or higher (Decision 5, "No separate version byte"). Until then a ruling may still change the table of kinds under the same label. Two pending rulings can change the input: PRD OQ-174 (item type 8 and place kind 3, Part 2 above) and PRD OQ-168 (the import kinds 10 to 16). Both should be ruled before this amendment is accepted, or with it. If one is ruled later and changes the input, the change takes the new label, also where Part 2 above adds its values to the present one. This is stricter than the general condition in Part 1 above ("Layout still owed"), under which a label can keep its name while nothing has been built under it, and it applies to `policy-digest/v1` only.

*Note (2026-12-24).* The amendment of 2026-12-24 below on the canary item (Proposed) is a third pending change of this input, beside the two rulings named above: it adds item type 9 to the item table. The same rule holds for it. It should be accepted before this amendment or with it; if it comes later, item type 9 takes a new label.

**Policy digest input, with the added fields (proposed choice).** Fields 1 and 2 are those of Decision 4, unchanged; fields 3 to 5 follow field 2.

| # | Field | Encoding (rule n) | Width or cap |
|---|---|---|---|
| 1 | Label `policy-digest/v1` | Encoded label (rule 3) | 17 bytes |
| 2 | Items | As Decision 4 | As Decision 4 |
| 3 | Backup place, copy 1 | Optional (rule 9): when present, the path as stored, text (rules 7 and 11) | 1 byte; then a u32 length and 1 to 1,024 bytes when present |
| 4 | Backup place, copy 2 | The same form | The same |
| 5 | Write limits | List (rule 10), ascending by limit kind, whatever the order in which the stored limits are read; a repeated kind is refused | u32 count, 0 to 16; then 9 bytes for each element |

**Each write-limit element.**

| # | Field | Encoding (rule n) | Width or cap |
|---|---|---|---|
| 1 | Limit kind | u8 (rule 6), from the table below | 1 byte |
| 2 | Value | u64 (rule 6), in the unit of its kind | 8 bytes |

**Limit kinds (proposed choice).** No record numbers them. The numbers follow the order in which ADR 0059 names the limits: item 6, item 22, item 25, then its import-limits amendment (pending PRD OQ-168). The import kinds come last, so that if import leaves 0.1 they drop off and no other kind is renumbered. 0 is assigned to nothing, and a kind outside the table is refused and no digest is built.

| Kind | Limit | Unit | Source |
|---|---|---|---|
| 1 | Writes in any 24 hours | Writes | ADR 0059 item 6 |
| 2 | Bytes for each value (L-1) | Bytes | ADR 0028, ADR 0059 item 6 |
| 3 | Bytes agents write each day | Bytes | ADR 0059 item 22 |
| 4 | Retained ceiling C | Bytes | ADR 0059 item 22 |
| 5 | Log bytes each day | Bytes | ADR 0059 item 22 |
| 6 | Free-disk floor | Bytes | ADR 0059 item 22 |
| 7 | Undo budget | Restores and undeletes | ADR 0059 item 25 |
| 8 | Writes in any minute | Writes | ADR 0059 item 25 |
| 9 | Share of one session | Writes (a count, never a fraction) | ADR 0059 item 25 |
| 10 | Import rows for each import | Rows | ADR 0059, import limits |
| 11 | Import bytes for each import | Bytes | The same |
| 12 | Import rows in any 24 hours | Rows | The same |
| 13 | Import bytes in any 24 hours | Bytes | The same |
| 14 | Import bytes kept in total | Bytes | The same |
| 15 | Import rows compared in any 24 hours | Rows | The same |
| 16 | Bytes of the comparison for the checklist | Bytes | The same |

- **Why a list of kinds and values (proposed choice).** Which limits exist is not settled: the import limits are pending PRD OQ-168, the numbers of items 6, 22 and 25 (PRD OQ-120) are set during the build from measured use and F5/SP-3, and ADR 0059 keeps "the write-limit values", the import limits included, in the Vault row (amendment pending PRD OQ-166) without a numbered list of them. A list in which each element names its kind holds for each answer. A limit that a ruling removes is never an element and its number is not reused, and a limit that a ruling adds takes the next free number by an amendment of this ADR; a changed number changes only the value. Until this amendment is accepted, a ruling may still change the table of kinds under the same label. Once it is accepted, any change of the input, whether or not a digest has been built (a kind added or removed, or a raised count cap, included), takes a new label registered under rule 2, `policy-digest/v2` or higher ("The label keeps its name" above). The window, the scope and the meaning of each limit belong to ADR 0059 and ADR 0028; the digest records only the stored value.
- **Kind 9 is a count (proposed choice).** ADR 0059 item 25 calls this limit "a per-session share below the vault-wide cap" and gives no unit. The stored value is a number of writes, like kinds 1 and 8, and not a fraction or a percentage of that cap. This agrees with SA 4.12, where `agent_write_limit` is given for "the limits on writes in 24 hours, per minute and per session", and with SA 4.5.1, where `write_headroom` returns what is left of it as `writes_session`.
- **Absent values.** A place that is not stored is the presence byte 0x00, and a limit kind that is not stored is not an element. The digest therefore holds whatever the row holds, and the rules of the ADR 0059 amendment pending PRD OQ-166 for a missing value (every agent write refused, nothing copied) apply unchanged. A stored value that has the form above but fails a check of that amendment or of ADR 0059 item 22, such as a relative path, is encoded as stored.
- **Values that cannot be encoded.** A stored path that is empty, is not valid UTF-8 (rule 11) or is over 1,024 bytes, a stored limit value that is not an unsigned integer that fits a u64 (rule 6), a limit kind outside the table and a repeated limit kind are refused and no digest is built, as for every other field of Decision 4, so the check at unlock fails closed. Three facts bound this case. The core checks every value before it stores it (ADR 0059 amendment pending PRD OQ-166, "Checks before storing"), and the SQLCipher page HMACs catch damage on disk (SEC 5.1; the amendment of 2026-12-07 above); older pages written back still verify, but they hold values the core once checked. So only a write by someone who holds the database key gives this state. The vault then does not unlock. The way out is a restore from a backup. No repair path rebuilds the digest around the damaged row, because a digest rebuilt that way would also accept any other row changed in the same write. This narrows three parts of that ADR 0059 amendment for this case: "Reads and uses keep working" ("Limits missing or malformed"), the bullet "Place missing or malformed" (nothing copied, the retention set kept, the banner shown), and "Repair" (the owner sets the value again with the root install step). PRD OQ-166 states this case, and the maintainers decide it there.
- **Range of a stored limit (proposed choice).** Field 2 of the element is a u64. The Vault row keeps each limit as a SQLite INTEGER, which is a signed 64-bit integer, so the greatest limit that can be stored is 2^63 minus 1. The check before storing (ADR 0059 amendment pending PRD OQ-166, "Checks before storing") refuses a greater value with a typed error and never clamps or wraps it. Every limit that passes that check can be encoded. A stored value that is negative or is not an integer gives no digest, as "Values that cannot be encoded" above says.
- **Path cap (proposed choice).** 1,024 bytes. The ADR 0059 amendment pending PRD OQ-166 asks for a length cap, and its note of 2026-12-24 gives this same number; the two change only together. The core checks the cap and the absolute form when it stores a place, and the digest checks only the cap.
- **Two copies.** Copy 2 is optional ("where set", ADR 0059 amendment pending PRD OQ-166). Copy 1 is optional in the encoding as well, because a stored row can lack it, a case that the rules for a missing value already cover.
- **Sizes.** The policy digest input with no items, no place and no limit is 27 bytes. Fields 3 to 5 add at most 2,206 bytes. The digest is still 32 bytes, so the anchor input keeps its sizes. Apart from the size with no items and the rows read, Decision 5 is unchanged.
- **When it is computed.** Unchanged from Decision 5 with Part 1 above. Every committed change of either value that the root install step makes on an existing vault writes an entry of event type 32, a policy-change type, and a new anchor MAC in the same transaction. Setup, restore and migration build a new generation and compute the digest at the moments that Decision 5 lists for them; a restore writes event type 31, not 32.

**Options considered.**

- One fixed field for each limit, in a set order: rejected, because the set of limits is still open (PRD OQ-168), and each change of the set would change the layout of every field after it.
- The two places as one list: rejected, because copy 1 and copy 2 have different rules (ADR 0059 item 21), and a list would need a role byte to tell them apart.
- A value that cannot be encoded written as absent: rejected, because two different damaged values would then give the same digest, and the stored bytes would not all be covered.

**Evidence.**

- The fields and the rules for missing values: ADR 0059, amendment of 2026-12-22 pending PRD OQ-166, and items 6, 21, 22 and 25; the import limits: ADR 0059, amendment of 2026-12-22 pending PRD OQ-168. VERIFIED by reading the records, 2026-12-23.
- The 1,024-byte path cap rests on no earlier record and no Apple source cited here. UNVERIFIED.
- A SQLite INTEGER is "a signed integer, stored in 0, 1, 2, 3, 4, 6, or 8 bytes depending on the magnitude of the value". VERIFIED (sqlite.org/datatype3.html, section 2, read 2026-12-24).

**Consequences.**

- **Vectors needed, not written here.** They wait for M1 (spike F5/SP-10) and are checked against a second implementation (ADR 0042), with throwaway values. Both places absent; copy 1 alone; both present; no limits; all 16 limits; the same place in copy 1 and in copy 2, against copy 1 alone; the same two stored limits read in either order, which give the same digest; a path of exactly 1,024 bytes; copy 2 present with copy 1 absent; a relative path, encoded as stored; a limit value of 0, one of 2^63 minus 1, the greatest that can be stored, and one of 2^64 minus 1, which only a direct call of the encoder can give; refusals for limit kinds 0 and 17, a repeated kind, a path of 1,025 bytes, an empty path, a path that is not valid UTF-8, and a limit value that is negative or not an integer. No vector tests the count cap of 16 on its own: with every kind unique and in the table, a list cannot pass it.
- **Dependents at acceptance.** SA 5.1 (the policy rows of 0.1 include the two values); ADR 0059 (its amendment pending PRD OQ-166 gains a dated pointer: the byte layout, which it calls not written yet, is the one above, and a stored place or limit that this layout refuses gives no digest, so the vault does not unlock, where that amendment lets reads go on); the F5/SP-10 row of IMPLEMENTATION_PLAN section 2; and entry 1 of "Work owed before build", which this amendment closes when it is accepted.
- **Review.** It needs its own review under ADR 0042 before build (entry 1 of "Work owed before build").
- No guard is loosened: the digest covers more, and nothing it covered is left out. No security claim is added (SEC 11 unchanged).

## Amendment (2026-12-24): input bytes of the backup identity seed

Accepted 2026-12-24 by the CTO session under PRD PD-112 (PRD PD-137), with its approval comment that names the head commit of the pull request that adds this section. It answers PRD OQ-181 and settles one derivation, the backup identity seed of the Decision above.

**Problem.** The Decision names the info `backup-age-identity/v1` and "RK as 17 bytes". It does not say whether the label carries the terminator that the Proposed amendments give to labels, or in which order the 17 bytes stand. Each reading gives a valid age identity, but a different one. A backup written under one reading cannot be opened under another, and `age` reports only that no identity matches.

**Decision.** The seed is the output of HKDF-SHA256 (RFC 5869, Extract and then Expand) with these inputs:

| Input | Bytes |
|---|---|
| Input key material | RK, 17 bytes: the unsigned 130-bit number that the 26 Crockford base32 symbols of the recovery key spell, first symbol most significant, written big-endian. The top 6 bits of the first byte are zero |
| Salt | The ASCII text `recovery-salt/v1`, 16 bytes. One 0x00 byte after it gives the same output, because HMAC fills a short key with zero bytes up to its block size |
| Info | The ASCII text `backup-age-identity/v1` and then one 0x00 byte, 23 bytes: `6261636b75702d6167652d6964656e746974792f763100`. No other byte follows |
| Output length | 32 bytes |

A typed recovery key becomes RK by these steps, in this order:

1. Refuse a text longer than 64 bytes.
2. Drop every ASCII hyphen (0x2D).
3. Read letters in either case; read O as 0, and I and L as 1.
4. Refuse any other character outside the Crockford alphabet, which includes U and the space.
5. Refuse any count other than 26 symbols.

**Reason.** One rule for every label is easier to implement and to check than a rule with an exception, and the Proposed amendments of 2026-12-13 (rule 3) and 2026-12-22 (Decision 2) end every label with 0x00. The terminator makes this derivation no stronger: the info is a public constant with no field after it, and the raw label would have been sound as well. What matters is that there is one form.

**Options considered.**

- The label without a terminator: rejected, because it would be the only such label once the Proposed amendments are accepted.
- To wait for those amendments: rejected, because they hold open questions that do not concern this derivation, and the test vectors need these bytes now.
- A new label `backup-age-identity/v2`: rejected, because no backup was ever made under `/v1`.

**Evidence.**

- HKDF, and the rule that the info does not depend on the input key material: RFC 5869 sections 2.2, 2.3 and 3.2. VERIFIED 2026-12-24, https://www.rfc-editor.org/rfc/rfc5869.txt .
- The effect of each choice: for the four synthetic recovery keys of spike `F5/SP-6`, the label with and without the terminator gives different seeds, and the salt with and without it gives equal seeds. VERIFIED by local computation, 2026-12-24.
- That the `age` crate and the reference `age` program derive the same recipient from these seeds: UNVERIFIED until `F5/SP-6` runs.

**Consequences.** The Decision of this ADR is read with the bytes above. The amendments of 2026-12-13 and 2026-12-22 stay Proposed, also for K_auth and K_bk; their text for this seed agrees with this section, and this derivation keeps its bytes if they are accepted in another form or not at all. The vectors that ADR 0042 asks for are the matter of PRD PD-138. No guard changes, and no security claim is added (SEC 11 unchanged).

**Revisit conditions.** Once a backup exists, a change of any byte above needs a new label version and a way to open the older backups.

## Amendment (2026-12-24): the canary item in the policy digest (Proposed)

Proposed; it needs the review of ADR 0042. It is accepted only together with the ADR 0051 amendment of this date on the canary item of setup. It applies to 0.1 only. It changes Decision 4 of the byte-layout amendment of 2026-12-22 by one item type, and brings the list "Work owed before build" up to date. It adds no label, no key and no construction.

**Why the digest must know the type.** Decision 4 puts every item row in the policy digest, and Part 2 of the amendment of 2026-12-22 on the root settings refuses item type 9. A vault with a canary of that type would therefore have no digest and would not unlock.

**Item type 9, `canary`.** It joins the item table of Decision 4 (field 2 of the item element). Its element has the fields and widths of every other item element.

- **One allowed form (proposed choice).** Status 1 (active), guard level 1 (Free), mark 1 (blind), no injected header and an empty place list. The element is always 25 bytes: 16 for the item id, one each for the type, the status, the guard level, the mark and the absent header, and 4 for the count of places. Neither PRD OQ-168 nor PRD OQ-174 changes the width of these fields.
- **Refused, with no digest built.** An item of type 9 with any other status, guard level or mark, with an injected header or with a place; and a second item of type 9. The first item type past the table is now 10. If PRD OQ-174 is ruled against item type 8, then 8 is refused as well and type 9 keeps its number, as in the ADR 0051 amendment of this date.
- **No item of type 9.** The digest is still built, so that the vector with no items stays as it is. The check of ADR 0051 finds a canary that was never written. One that is removed later changes the digest, and the anchor MAC then fails.
- **The count.** The canary counts toward the cap on items of Decision 4.
- **Policy-change types.** Unchanged. The canary's row never changes after setup writes it, and setup computes the first anchor MAC after it wrote the row, so no log entry goes with it and field 6 of the anchor MAC does not move.

**The label.** This is a third pending change of the input of `policy-digest/v1`, beside those of PRD OQ-174 and PRD OQ-168. By the rule of the amendment of 2026-12-23 ("The label keeps its name"), type 9 goes under that label only if this amendment is accepted before that one or with it. If it is accepted later, it takes `policy-digest/v2` or higher. Recommended: accept it before or with that one.

**"Work owed before build", brought up to date.** The list stays the one list, and its table is read with these changes:

- **Entry 2 is written.** The serialization is in the ADR 0051 amendment of 2026-12-23, and the item type and plaintext of the canary are in the ADR 0051 amendment of this date. Both are Proposed. The entry closes when both are accepted, each after its review under ADR 0042.
- **Entry 3, more vectors and one more owner.** It also covers the vectors of the ADR 0051 amendment of this date, and those that ADR 0014 needs for its reason codes 25 to 28 (its amendment of 2026-12-22 on four reason codes, Proposed with ADR 0060), which that amendment does not list: one refusal entry for each of the four codes, with the event type that the amendment gives it (12 for code 25, 21 for code 26, and the type of the refused request for 27 and 28), and a refusal of code 29, which is then the one past the last.
- **Entry 6, the lists that name each composition.** When the import set hash is accepted, five lists gain it: SEC 5.7, the DF-08 and RG-07 rows of TESTING_STRATEGY, the F5/SP-11 (design pass) row of IMPLEMENTATION_PLAN section 2, which says what the design review receives, and the reduced list for RG-05 in ADR 0059, which names the compositions that DF-08 covers in 0.1 and gains it by a dated amendment of that ADR. When the version payload is accepted, the same five gain that. The ADR 0051 amendment of 2026-12-23 already says so for the first four. The reduced list for RG-07 in ADR 0059 needs no change: it takes every composition of the RG-07 row that 0.1 builds. Neither is in those lists today, so without this step no gate would ask for a second implementation or a review of them.
- **The sentence on ticket #36.** It says that the layouts and the vectors are written there. The layouts are written in the amendments that the table names. The vectors are written in spike F5/SP-10, not under that ticket, except the vectors that a decision of its own brings forward (PRD PD-138).

**Options considered.** Leaving the canary's row out of the digest: rejected, because the digest would then no longer cover every item row, and the encoder would need a rule for skipping a row, which is a place to hide one.

**Security implications.** No guard is loosened: the digest covers one more row, and nothing that it covered is left out. No security claim is added (SEC 11 unchanged).

**Evidence.** The refusal of item type 9, the coverage of every item row, and the five lists without the two compositions: this ADR, SEC 5.7, TESTING_STRATEGY DF-08 and RG-07, the F5/SP-11 (design pass) row of IMPLEMENTATION_PLAN section 2, and the reduced list for RG-05 in ADR 0059. VERIFIED by reading the records, 2026-12-24.

**Consequences.**

- **Vectors needed, not written here (F5/SP-10).** A vault with the canary alone; the canary with one item of another type, given in the wrong order. Refusals: item type 10, in place of the type 9 that the amendment of 2026-12-22 on the root settings names; the canary with each other status, guard level and mark, with a header, and with a place; and two items of type 9.
- **Dependents at acceptance.** SA 5.1 (the item types, and the policy rows of 0.1); IMPLEMENTATION_PLAN 6.1 (the item types); the F5/SP-10 row of IMPLEMENTATION_PLAN section 2; and the format document under `docs/format/`.

## Amendment (2026-12-24): raised floors, the open log segment and a flagged gap

Accepted 2026-12-24 by the CTO session under PRD PD-112 (PRD PD-146), with its approval comment that names the head commit of the pull request that adds this section. It answers PRD OQ-135 in part and applies to release 0.1. Everything above stays as written and is read with this amendment.

**Context.** The amendment of 2026-12-22, "byte layouts of the key schedule, the K_val wrap and the anchor MAC for release 0.1", marks three rules on the anchor check as proposed and leaves them to PRD OQ-135. They say what the check does, not how its bytes are laid out, so they can be decided before the layouts.

**Decision.** The three rules are accepted as written here. Where that amendment says that one of them is proposed or waits for PRD OQ-135, read: accepted, except its words that the core reports the gap at every unlock, which stay Proposed.

1. **Raised floors.** Each raise of the stored peer floor or of the core floor writes its own log entry of a policy-change type, and the anchor field that names the latest policy-change entry moves to it. A start that raises no floor writes no such entry.
2. **Open log segment.** At every unlock, before the core serves any request, it verifies the open log segment from the entry that the anchor field names, or from the first entry of the segment when the field is absent or names an entry in a closed segment, to the newest entry. It checks each entry hash and each link, and it fails closed on a policy-change entry after the one that the field names, or on any policy-change entry when the field is absent. This check is added: the check of the open segment in the background (SA 5.5) stays and covers the entries before that one.
3. **Flagged gap.** A log segment that a restore found missing or altered keeps its element in the list of segment heads, taken from the verified manifest, with a state that marks it as a gap. The anchor MAC covers the state. The first entry after the gap is still checked against that element, and a check of the log that meets the mark never finds the log complete. Only a restore writes the state. A segment that is not marked and is missing fails closed. The rule of ADR 0059 that a restore stops at the first gap in the chain is about change deltas, not about closed log segments.

**The rule on the whole chain does not change.** By SEC 5.8 and SA 5.1 the check at every unlock, before any request is served, fails when a later policy-change entry exists anywhere in the log chain. An anchor row that is older than the newest policy change in the log, a raised floor included, is therefore refused, whether the segment that holds the entry is open or closed. Rule 2 only sets which part of the open segment is checked before the first request. What is still Proposed is the mechanism by which the core notices a later policy-change entry in a closed segment: by the amendment of 2026-12-22, the list of segment heads must match the log. It is decided before the anchor MAC is built, and the anchor MAC is not built without a mechanism that meets the rule.

**What stays open.** The byte layouts, the field numbers and the values of the states, the HKDF labels and every other part of the amendments of 2026-12-13 and 2026-12-22 stay Proposed, with PRD OQ-109, OQ-133 (d) and (h), OQ-134 and OQ-142 (a). When, where and how the owner sees a flagged gap in 0.1 stays open (PRD OQ-135). The internal cryptography review of ADR 0042 still comes before the anchor MAC is built, and it covers these three rules with the layouts. The anchor rules of 0.2 are not decided here.

**Tests.** The code that builds the anchor check brings the unlock checks that the amendment of 2026-12-22 names for these rules: an older anchor row put back after a raised floor is refused; an older anchor row put back after a later policy change whose segment has since closed is refused, a test that needs the mechanism named above; a vault restored without one log segment opens, and a check of its log does not find it complete; a missing segment that is not marked as a gap is refused. The method and the pass criteria of `TM/SP-26` and `SA/S-19` do not change here.

**Options considered.**

- No log entry for a raised floor: rejected, because an older anchor row that holds the lower floor would still match the policy digest and the latest policy-change entry.
- Verifying the open segment in the background only: rejected, because the core could serve requests before it finds a policy change that the anchors do not cover.
- Refusing a restore whose backup lacks a log segment, or opening with no trace of the gap: rejected. The first loses the values because a part of the log is lost, and the second hides the loss.

**Security implications.** No guard is loosened and no security claim is added. Nothing here is built, and no spike has shown any of these refusals (neither `SA/S-19` nor `TM/SP-26` has run). Stated limits: a program of the owner account can delete backup copies outside this Mac, so a later restore can find a segment missing and record the gap; the gap shows that log entries are missing and not why. An unlock takes longer while the open segment is large: the time is UNVERIFIED.

**Revisit conditions.** A measured unlock time that misses its budget, or a finding of the ADR 0042 review on one of the three rules.

## Amendment (2026-12-27): the restore entry in the anchors and an empty list of segment heads (Proposed)

**Status of this amendment: Proposed.** It waits for acceptance by the CTO session (AGENTS.md section 8) and applies to release 0.1. Everything above stays as written and is read with this amendment. The ADR 0014 amendment of the same date holds the rules for the log itself: the class and the place of the restore entry, the two values of the first entry of a log, and the transaction that closes a segment.

**Context.** Two points of the anchor check have no decided answer. First, only Proposed text says that a restore writes an entry of a policy-change type and that the anchor field for the latest policy-change entry then names an entry of the new generation. Second, the Proposed rule that the list of segment heads must match the log compares the first entry after each closed segment with that segment, and it does not say what holds when the list is empty. Both are settled before the first code of release 0.1 that writes or checks the anchors, and the second before that mechanism is accepted.

**Decision.**

1. **The anchor field names the restore entry.** A restore writes its entry into the new generation in the same transaction as the first anchor MAC of that generation, and before it computes that MAC. In a generation that a restore has committed, the field for the latest policy-change entry therefore names the restore entry, until a later policy change moves it. The field is never taken from the backup. It is never absent after a restore, and it never names an entry in a flagged gap, because the restore entry comes after every gap.
   - A restore that stops before its commit (SA 5.3.1) puts no new generation in force. A generation that was in force before it stays in force with its own anchor row. The next attempt builds a new generation with its own restore entry, and only the entry in the generation that is committed counts.
   - A migration inside a restore (SA 5.7 rule 9) keeps the restore entry, and the anchor row that it writes names the same entry.
   - Each later restore writes its own restore entry, and the field names that one.
2. **An absent field.** The field is absent only while the log holds no policy-change entry, which is the case from setup to the first policy change. The input of the anchor MAC says whether the field is present, so a field that was removed from the row fails the MAC. An older row, from before the first policy change, has a valid MAC with the field absent. The check refuses it because the log holds a policy-change entry or, if the segment with that entry is not in the list, because rule 3 or rule 4 fails. The case of an empty open segment whose closed segment files were deleted is a limit stated below.
3. **The first entry of the open segment, before any request.** At every unlock, before the core serves any request, it checks the first entry of the open segment by rule 3 of the ADR 0014 amendment of the same date: its entry hash, its previous hash and its sequence number. This adds one entry to the part of the open segment that the amendment of 2026-12-24 checks before the first request.
   - **Empty list.** The first entry must have sequence number 1 and a previous hash of 32 zero bytes. If the anchor field names an entry, the open segment must hold that entry.
   - **List with elements.** The first entry follows the newest element, also when that element is a flagged gap. If the anchor field names an entry with a sequence number above the last one in the list, the open segment must hold that entry. A named entry at or below that number must be in its closed segment, as SEC 5.8 requires.
   - **Open segment without entries.** This passes only when the anchor field needs no entry in it. It occurs right after a segment closes and, with an empty list, from the commit of setup to the first log entry (SA 6.2 step 9).
   - Everything else fails closed.
4. **A segment file that the list does not name, before any request.** A segment file is a file in the directory of the committed generation whose name is exactly `log-<n>.db`, with `<n>` in decimal, from 1 to the largest u64, without a leading zero. The core looks at no other name here: a file such as `log-5.db-wal` does not stop an unlock, and a segment file under another name counts as deleted. In a correct state only an unfinished close leaves a segment file that the list does not name (rule 4 of the ADR 0014 amendment of the same date). It then has the number of the open segment, which is one above the highest segment id in the list, or 1 when the list is empty, and the open segment still holds every entry of the file. The core therefore looks at the names of the segment files at every unlock, before it serves any request. An unlisted file passes only when all three conditions hold, and every other unlisted file fails closed:
   - It has the number of the open segment.
   - The open segment holds at least one entry.
   - The last entry of the file, which is the one with the highest sequence number, is one of the entries of the open segment, with the same sequence number and entry hash. This condition does not apply when the core cannot get such an entry from the file: the file is shorter than one page, it does not open, a read of it fails, or it holds no table or no entry. Such a file shows no more than a deleted one.

   A file that passes does not lead to `degraded`, also when it is too short or a read of it fails: by the ADR 0013 amendment of 2026-12-26 on page checks a segment counts as closed only after its checks have passed, so the file is not yet a part of the committed generation, and its entries are still in `vault.db`.
5. **Place in the Proposed mechanism.** Rules 3 and 4 are parts of the mechanism that notices a later policy-change entry in a closed segment. That mechanism is not accepted without them. Its other parts, the check of the closed segments against the list included, stay Proposed.

**What rule 3 stops.** A program that can write to `data/` puts back the anchor row and the item rows from between setup and the first policy change, and deletes every closed segment file. That row has a valid MAC, no named entry, an empty list, the floors of setup and a digest that covers no record of the owner or of an agent. If the open segment holds no policy-change entry, no written step of the check says that this is refused, and the stored floors would be back at their setup values; the compiled-in floor still holds. With rule 3 the unlock fails closed, because the first entry of the open segment is not the first entry of a log. Only an open segment without entries passes, a limit stated below. A row that names an entry of a deleted segment is already refused by SEC 5.8, because the named entry must be in the log; rule 3 says how the core notices it.

**What rule 4 stops.** The same program leaves the closed segment files in place. Right after a segment closes, the open segment is empty, so rule 3 has no entry to check, and an older anchor row with the older item rows would pass although a closed segment file holds the later policy change. The same holds for an older `vault.db` that is put back alone, with its older open segment, while the newer closed segment files stay. In both cases a file that the list does not name holds a later entry than the open segment, so rule 4 refuses the unlock. This keeps the rule of the amendment of 2026-12-24 that such a row is refused whether the segment of the later entry is open or closed.

**What the anchors still do not show.** The first, the second and the fourth limit are stated in other records. The third is stated here first, and so are the details of the first.

- **An older state put back as a whole.** The anchor row, the policy rows and the log, put back together to an older state, pass every check of this section, whatever the value rows hold (PRD OQ-134). The state of setup with its empty log is one such state. The open segment is a part of `vault.db`, so an older `vault.db` alone is enough when no closed segment file shows a later entry: none exists, it was deleted or renamed, or the one with the number of the open segment was damaged so that its last entry cannot be read, or replaced by an older copy whose last entry the older open segment holds. Right after a segment closes, the open segment is empty, and the older anchor row and item rows are then enough once the later closed segment files are deleted, if that row names no entry above the last one in its list. This is the residual of THREAT_MODEL T-025 that SEC 5.8 states: it is detected only when a newer authenticated backup is visible.
- **Missing entries at the end of the log**, when none of them is a policy change. Only the comparison with a visible backup shows this (SA 5.5).
- **An older copy of a closed segment file.** By the amendment of 2026-12-22 an unlock does not walk a closed segment again, so such a copy, for example one from an unfinished close, can lack entries at its end without a refusal, unless the entry that the anchor field names is one of them. The anchor row is then the current one, so no older policy comes back.
- **A writer that can read the key file of 0.1.** It can compute the anchor MAC itself (SEC 5.8, 0.1 residual).

**Options considered.**

For the restore entry:

- The anchor field is taken from the backup: rejected. If the named entry lies in a segment that the restore flags as a gap, the vault never opens again, or the check needs an exception for a named entry that is not there.
- The field is absent after a restore: rejected, because an absent field means that the log holds no policy-change entry, which is false for almost every restored log.
- The field names the newest policy-change entry that the backup still holds: rejected. It hides that a newer one may lie in the gap, and it still needs a case for a backup that holds none.
- The restore entry is not a policy change, and the field names it all the same: rejected, because the check would then need a second kind of named entry.

For the first entry when the list is empty:

- Relying on the start values alone, with no check named: rejected, because the values say what a writer does and not what a verifier refuses.
- A mark or a counter in the anchor row that says whether a segment has closed: rejected, because it is put back together with the row.
- A segment number in the row of the open segment: rejected, because the anchor MAC does not cover that row.
- The setup entry as a policy change, so that the field is never absent: rejected. It changes the order of setup and it still needs a fixed start of the log.
- An entry that every close writes into the new open segment, so that it is never empty: rejected. It adds an event type, and whoever has the old anchor row also has the old log pages, so the whole older state can still be put back.
- The check in the background only: rejected, because the core could serve requests under the old floors before it finds the difference.
- The first entry of every closed segment too, before any request: rejected. It moves the check of the links between closed segments, which runs in the background (SA 5.5), before the first request, so the wait for that request would grow with the number of segments. The attack above does not need it.

For a segment file that the list does not name:

- It is ignored: rejected, because an older anchor row then passes while the file with the later policy change is still there.
- Every such file fails the check: rejected, because the vault would then stay locked after an unfinished close.
- The core deletes it at the start: rejected, because the file can be the only trace of a later policy change.

**Tests.** The unlock checks that the amendment of 2026-12-22 places in `TM/SP-26` gain this page-replay case: the anchor row and the item rows from between setup and the first policy change are put back after a segment has closed, the closed segment files are deleted, and the open segment holds entries but no policy change; the unlock is refused. Two more cases leave the closed segment files in place: the older rows are put back while the open segment is empty, and an older `vault.db` is put back alone while a closed segment file holds a later entry; both unlocks are refused. For release 0.1 they belong to `SA/S-19` in the same way. The pass criterion that applies, "relock on mismatch or anchor MAC failure", does not change. The code that builds the anchor check also brings these: the same case with an anchor row that names an entry of a deleted segment is refused; a vault opens after a restore with and without a flagged gap, after a restore of backup 1, after a restore of an older format, after a restore that was stopped before its commit and started again, after setup with and without a log entry, after a close that was stopped at each step, after a close whose file is damaged at its last page, cut short, empty, or without a table or an entry, and with a `-wal` file or a file under a temporary name left in the directory.

**Dependents at acceptance.** The words "Proposed" on these rules in SA 5.5, SA 6.3, SA 6.14 step 5, SEC 5.8, SA section 14 and the ADR index; THREAT_MODEL T-105 and the residual of T-025; and the method of `TM/SP-26` and of `SA/S-19`, in THREAT_MODEL and in IMPLEMENTATION_PLAN section 2, which gains the replay cases above. Their pass criteria stay.

**Security implications.** The rules add checks and loosen no guard. No security claim is added. Nothing here is built, and neither `TM/SP-26` nor `SA/S-19` has run. An unlock reads the names of the segment files and one entry more, or two after an unfinished close, whatever the number of closed segments.

**Revisit conditions.** An action that takes an element out of the list of segment heads; a finding of the ADR 0042 review on one of these rules.
