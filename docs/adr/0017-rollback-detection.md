# ADR 0017: Rollback detection with authenticated supersession markers; unauthenticated signals never block

## Status

Accepted 2026-12-07 (decision panel F5, findings RT-3, RT-5). Amended 2026-12-11 (see Amendment; its content is Proposed): high-water mark for a restore on this Mac. Amended 2026-12-22 (see Amendment; its content is Proposed): byte layout of the supersession marker tag and body for release 0.1.

## Date

2026-12-07

## Context and problem

An attacker (or an agent) can replace the vault database with an older copy, or plant a file in the backup folder that looks newer. Kexat must detect a database older than a visible backup, but F5 RT-3 showed that an unauthenticated "a newer vault may exist" signal is an agent lever: it could block all agent requests or induce the owner to type the recovery key.

## Requirements and constraints

- PD-18, PD-19, PD-04, FS-05, T-025; F5 RT-3 (high), RT-5 (high), RT-13.

## Options considered

1. **Authenticated names plus supersession markers; unauthenticated signals only warn (chosen).**
2. **Block on any newer-looking file name:** an agent can deny service by creating one file.
3. **Hardware monotonic counter:** no public API for daemons; revisit item.
4. **No rollback detection:** accepted silent rollback.

## Trade-off analysis

Authenticating names with the K_name tag (verifiable without the recovery key) makes the signal trustworthy enough to hold agent requests, while anything unauthenticated is listed as "unrecognised file" with no state change, no prompt and no recovery-key path. Hashing the newest three files per destination against recorded ciphertext hashes catches "valid name, swapped content". The residual: a new Mac cannot know the newest backup, and root or the core account can roll back silently.

## Security and operational implications

- At every unlock the app lists copy 1 (and copy 2 if mounted); names are parsed in the helper (`names` job) and the core recomputes the HMAC tag and rebuilds the canonical name.
- Authenticated newer snapshot or live-epoch supersession marker: state `held`, agents get `vault_locked` until the owner, with Touch ID, restores (recovery key needed) or accepts the older vault; logged.
- Content swapped under a valid name: treated as a missing backup; warn and write a fresh snapshot at once.
- New Mac: rank candidates by parsed name, decrypt the top candidate, confirm name equals manifest fields, then use its K_name list to verify and re-rank; the owner confirms date, log count and epoch (stated limit).
- Supersession marker body "epoch e superseded by e+1 at log count n", tagged under the retired K_name.

## Evidence

- Decision panel F5 (findings RT-3, RT-5, RT-13), as summarised in this ADR; [R5 8.3 C5, C6](../research/tech/R5-storage-crypto-backup-import.md); [SYSTEM_ARCHITECTURE 5.4, 5.6, 7.1](../architecture/SYSTEM_ARCHITECTURE.md)

## Decision

Adopt the rollback rules above: authenticated newer snapshots and supersession markers hold Kexat in `held` until the owner decides with Touch ID; unauthenticated signals only warn and never block agents or prompt for the recovery key.

## Consequences and accepted compromises

- `held` is a denial of service if an attacker can plant an authenticated file, which requires K_name (database key or recovery key).
- Rollback is detected only while a newer authenticated name is visible.

## Revisit conditions

- A public monotonic-counter or sealed-storage API for daemons appears.
- F5/SP-7 drill shows the owner flow for `held` is confusing in practice.

## Amendment (2026-12-11): high-water mark for a restore on this Mac

The content of this amendment is **Proposed** (2026-12-11) and waits for maintainers to accept it; the Decision above stands until then. It adds a guard and removes none.

- **The gap.** After the Touch ID keys are lost (a fingerprint change under `biometryCurrentSet`, RISK_REGISTER R-52, or deleted keys, TM T-081) the core cannot open its own database, so the K_name list, log count and epoch it holds are out of reach. The restore on this Mac (SA 6.16) then ranks candidates by parsed name, as on a new Mac, and the owner confirms date, log count and epoch. No record outside the database names the newest backup. An agent that saved an older genuine snapshot, deletes the newer files from copy 1 and leaves or re-plants the older one (its tag is still valid for the current epoch) can get the owner to restore it: older guard levels and older, perhaps leaked, values come back, limited only by the owner noticing the date. Copy 2 is optional (PD-53).
- **Rule.** The core keeps a non-secret high-water mark in its core-only state directory `data/state/` (SA 5.3), outside every generation so a restore does not replace it: the vault epoch, the log entry count, the name tag and the date of the newest backup file the courier has acknowledged for the committed generation. Newest means highest in the order of (epoch, log count): one pair is below another when its epoch is lower, or when its epoch is equal and its log count is lower. A backup written for a staged generation (re-issue, rotation, restore) advances the mark only after that generation commits, so a cancelled or crashed operation never leaves a mark naming a backup of a generation that never committed. It only advances: an acknowledgement of a backup below the mark (for example a late courier retry of an older file) leaves it unchanged. The one exception is a committed restore, after which the first acknowledged backup of the restored generation replaces the mark. Each change is written by temporary name, `F_FULLFSYNC`, rename and directory fsync, and it is readable before unlock with no key. On a restore on this Mac, when the chosen backup's authenticated (epoch, log count) pair is below the mark in that order, which includes an older snapshot of the same epoch, the app shows a plain warning that a newer backup existed, with the mark's date, log count and epoch, and the restore continues only after an explicit owner confirmation. The confirmation is logged in the restored vault when the restore commits. Comparison uses epoch and log count, never the wall clock (REL-16). An absent or unreadable mark means "unknown", never "nothing newer", and the app says so.
- **What the mark holds.** Nothing secret: the epoch, log count and tag already appear in every backup file name (SA 5.4).
- **Stated limits.** A new Mac has no mark, so the new-Mac limit above and TM T-062 are unchanged. Root or the core account can change or delete the mark, the same residual as rolling back the database. The mark warns; it does not prove which backup is newest.

## Amendment (2026-12-22): byte layout of the supersession marker tag and body for release 0.1 (Proposed)

**Status of this amendment: Proposed.**

It waits for maintainers to accept it and for the internal cryptography review of ADR 0042. Until then the text above stands. It fixes the bytes that enter HMAC-SHA256, which SA 5.4 already names for the tag, and adds no primitive, mode or MAC construction (AGENTS.md section 3 rule 1). The choices that wait for a ruling are PRD OQ-133 (g) and (h), OQ-139 and OQ-140.

### Context

This ADR gives the marker body as "epoch e superseded by e+1 at log count n", tagged under the retired K_name. SA 5.4 gives the file name, `<vid8>-e<old>-superseded-<tag>.marker`. No record gives the label of the tag, its input or the exact bytes of the body. The ADR 0016 amendment of 2026-12-13, rule 15, assigns this gap to this ADR. "Rule n" below means a rule of that amendment, read as in force.

### Scope

- **Release 0.1 writes this marker.** 0.1 has no re-issue of the recovery key (ADR 0059 item 19, `reissue_recovery_key`), but it has restore, and a restore in 0.1 rotates the keys as SA 6.14 step 5 sets out (ADR 0059, Rulings, "Restore in 0.1"). That step raises the epoch and makes a new K_name, with the restored one retired, and step 6 writes the marker. ADR 0059 item 1 leaves the backup format unchanged. The layout is therefore fixed now and not deferred.
- **0.2.** The move from 0.1 to 0.2 is a full master-key rotation (ADR 0059, Consequences, M6). 0.2 takes this layout over or records its own version by its own amendment. No field here exists only for 0.2.
- **Not set here.** When a marker is written, which process lists the backup folder in 0.1, and how `held` is entered and left in 0.1. The rule above lets the owner leave `held` by a restore or by accepting the older vault, with Touch ID. Release 0.1 has no Touch ID and no `accept_older_vault` (ADR 0059 item 19), so only the restore of the root install tool is left. No record says so for `held`; maintainers rule on it before the 0.1 rollback check is built. This amendment changes none of the rules above.
- **Where the body is read (proposed).** In the core, only after its tag has matched, because the K_name list is there. ADR 0059 item 12 and SA 3 do not list this body among the inputs that the 0.1 core parses, so acceptance adds it there and to the F2/S-1 fuzz gate.

### Decision

#### 1. The tag

HMAC-SHA256, key: the K_name of the old epoch, which the rotation retires. Label `backup-superseded/v1`, registered by the ADR 0016 amendment of 2026-12-22 (Proposed). Output: the first 16 bytes of the HMAC. SA 5.4 and ADR 0015 already record that truncation for `<tag>`, and it is recorded here for rule 8. There is no nonce.

| # | Field | Encoding (rule n) | Width or cap |
|---|---|---|---|
| 1 | Label `backup-superseded/v1` | ASCII bytes, then 0x00 (3) | 21 bytes |
| 2 | Vault id, in full | Raw bytes (8) | 16 bytes |
| 3 | Old key epoch, the `<old>` of the file name | u64 (5, 6) | 8 bytes |
| 4 | Body, the file's bytes as received | u32 length, then the bytes (5, 7, 8) | 4 bytes plus at most 95 |

The new epoch and the log count are inside the body, so the tag covers them there and they are not repeated as fields. The old epoch is a field as well, because the name shows it: a marker renamed to another epoch fails its tag check. The vault id is in full because the name shows only its first 8 characters.

#### 2. The body

The file holds the body and nothing else. Proposed: the body is the recorded sentence in ASCII, `epoch <e> superseded by <e+1> at log count <n>`, with one space between words, no quotation marks and no newline. For example, `epoch 1 superseded by 2 at log count 5310`.

| Part | Form | Cap |
|---|---|---|
| `<e>` | Old key epoch, decimal, no sign and no leading zero (0 is `0`, valid for `<n>` only), below the largest u64 | 20 digits |
| `<e+1>` | New key epoch, same form, exactly one more than `<e>`, at most the largest u64 | 20 digits |
| `<n>` | Log count, same form, at most the largest u64 | 20 digits |
| Fixed text | The 35 other characters, spaces included | 35 bytes |

- **Cap: 95 bytes.** It is 35 plus three numbers of at most 20 digits, the length of the largest u64.
- **Decimal text is allowed here.** Rule 5 bars decimal text in a field that Kexat encodes into an input, and exempts this body by name, because it enters whole as one byte string.
- **Meaning of n (proposed; the records do not define it).** It is the log count of the newest entry under the old epoch that the new generation carries over, before the new generation adds its first entry. No rule in the records compares it with anything, and this amendment adds none.
- **No version field.** SA 5.7 says that every format carries a version, and the recorded sentence has none. The version is the suffix of the label. A changed body takes a new label.
- **Alternative.** A binary body of a version byte and three u64 values needs no decimal parser. It is not recommended, because this ADR and SA 5.4 both record the sentence, and a person who opens the backup folder can read it.

#### 3. The written form of the name

The form is that of SA 5.4. `<vid8>`, `<old>` and `<tag>` are written as the ADR 0015 amendment of 2026-12-22 (Proposed), item 11, proposes for the other backup files: lowercase hexadecimal, and decimal with no leading zero. The tag is 32 characters, and a marker name is at most 81 ASCII characters.

#### 4. Order of the checks

- **Writer.** It builds the body, the tag and the name from the same values. The new epoch is computed with checked addition.
- **Verifier.** (a) It reads at most 96 bytes and refuses a file longer than 95. (b) It builds the input from its own full vault id, the epoch in the name and the received body bytes. (c) It picks the keys by the epoch in the name. For the live epoch of the database it checks against, it computes the HMAC under the current K_name only. For a lower epoch it computes it under each retired K_name only. A higher epoch is refused here. It compares the 16 bytes in constant time. (d) Only after a match does it use any field of the body. (e) It checks that `<e>` equals the epoch in the name, that `<e+1>` is one more, and that the sentence rebuilt from the three numbers equals the received bytes. (f) It rebuilds the canonical name and compares it byte for byte with the file name, after a known conflict suffix is stripped (SA 4.3).
- **Why the epoch picks the key.** A database that was rolled back to the old epoch still holds that epoch's K_name as its current one, so a genuine marker for its live epoch always verifies under the current K_name. That is the case this ADR exists to detect. A retired K_name is inside every old copy of the database and every old backup, so whoever opens one of those can compute a valid tag for any epoch number. A tag under a retired K_name on a marker for the live epoch is therefore never genuine and never changes state.
- **A failure at any step.** The file is an "unrecognised file" and changes no state, as the rule for unauthenticated files above says. The size limits hold before any key is used.
- **A verified marker.** For the live epoch it has the effect that this ADR already gives it. For a lower epoch, which the database has already retired, it changes no state. A marker for an epoch above the live one is an "unrecognised file": a genuine one is tagged under a K_name that this database does not hold.

### Test vectors needed

None is written here. They wait for M1 and belong to spike F5/SP-10.

- One vector of body, input bytes, tag and name, and one with every number at 20 digits.
- Refusal cases for the tag: a renamed epoch, another vault id, one changed body byte, a wrong K_name, a marker for the live epoch tagged under a retired K_name, a marker for an epoch above the live one tagged under the current or a retired K_name, a length prefix one byte short and one byte long, and a tag of the same body under `backup-name/v1`.
- Refusal cases for a body with a valid tag: an epoch that differs from the name, a new epoch that is not one more, the largest u64 as the old epoch, a log count one above the largest u64 (still 20 digits), a leading zero, a trailing newline, a double space and an empty body.
- A body of 96 bytes, refused before the tag is computed.

### Evidence

- **HMAC truncation.** RFC 2104 section 5 lets an application output "the t leftmost bits of the HMAC computation" and recommends a length of not less than half the hash output and not less than 80 bits. The recorded 16 bytes are 128 bits, half of the 256-bit output. VERIFIED, https://www.rfc-editor.org/rfc/rfc2104.txt , 2026-12-22.
- **Repository facts.** The name, the truncation and the sentence are in SA 5.4, the restore steps in SA 6.14, and the 0.1 restore ruling in ADR 0059. VERIFIED by reading them, 2026-12-22.

### Consequences

- **At acceptance, in the same change or linked ones (AGENTS.md section 5 step 5):** SA 5.4 (the label, the input and the exact body), SA 5.2 (the registry row), SA 5.6 (which K_name a marker for the live epoch must verify under), SA 3 (its 0.1 note on what the core parses), SEC 5.1 (its list of HMAC labels), F5/SP-10 (the vectors), and the format document under `docs/format/`. The layout depends on the ADR 0016 amendments of 2026-12-13 and 2026-12-22 and on item 11 of the ADR 0015 amendment of 2026-12-22, so it is accepted with those or after them.
- **No migration.** Nothing has been built, so no marker exists under an earlier reading.
- **No security claim changes.** This amendment adds none to SEC 11 and weakens no guard.
