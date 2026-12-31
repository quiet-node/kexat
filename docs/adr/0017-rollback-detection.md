# ADR 0017: Rollback detection with authenticated supersession markers; unauthenticated signals never block

## Status

Accepted 2026-12-07 (decision panel F5, findings RT-3, RT-5). Amended 2026-12-11 (see Amendment; its content is Proposed): high-water mark for a restore on this Mac. Amended 2026-12-22 (see Amendment; its content is Proposed): byte layout of the supersession marker tag and body for release 0.1. Amended 2026-12-22 (see Amendment, rollback detection and failed opens in 0.1; Proposed, pending PRD OQ-169): in 0.1 an older vault stops serving until a restore; its rules on backup names and markers apply to every release. Amended 2026-12-22 (see Amendment, the epoch of a restored vault, and the marker rules that follow from it; Proposed, pending PRD OQ-140 and OQ-169): a marker's new epoch counts only within a bound, so a planted marker cannot block a restore; it applies to every release. Amended 2026-12-23 (see Amendment, "high-water mark for a restore on this Mac" accepted): the amendment of 2026-12-11 is accepted (PRD PD-124); where the earlier entry calls its content Proposed, read: accepted (PRD PD-124). Amended 2026-12-28 (see Amendment, a restore that finds more than one generation; Proposed, pending PRD OQ-173, and in effect only with the amendments of 2026-12-22 that it changes, PRD OQ-140 and OQ-169; needs the ADR 0042 review): the epoch rule and the markers count every generation that opens; 0.1 only. Amended 2026-12-28 (see Amendment, segment files in a copy; Proposed): a differing segment file in a copy is not put back in every state. Amended 2026-12-30 (see the note of that date in section 4 of the amendment of 2026-12-22; Proposed): the verifier of a supersession marker checks the file name before it uses a key, and refuses a malformed number of the body while it reads it. Notes 2026-12-30 (Proposed): the high-water mark is compared with `head8` as a backup name is. Notes 2026-12-31 (Proposed): on a new Mac a restore first decrypts the backup that the owner picked, not the top candidate, and the epoch rule of a restore ends at the cap of the counters in the vault database. Note 2026-12-31 (accepted by the maintainers on that day, PRD PD-184 (e)): a chosen backup whose log differs from that of the high-water mark or of a verified name, or cannot be compared with it, needs the extra confirmation.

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
- New Mac: rank candidates by parsed name, decrypt the top candidate, confirm name equals manifest fields, then use its K_name list to verify and re-rank; the owner confirms date, log count and epoch (stated limit). *Note (2026-12-31, Proposed): in place of the top candidate, a restore first decrypts the backup that the owner picked; the rank only orders the list (ADR 0015, amendment of 2026-12-31 on which files a restore opens, point 1).*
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
  - *Note (2026-12-27).* By PRD PD-162, 0.1 also has a root step that makes a new recovery key (ADR 0059, amendment of 2026-12-27). It is a rotation without a restore: it raises the epoch by one, retires the K_name in force and writes one marker for the old epoch, with the meaning of n given below for a rotation. The layout does not change.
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
- *Note (2026-12-30, Proposed): the name is checked first.* The key and the first fields of the input come from the file name, so the verifier reads the name before (a). It strips a known conflict suffix (ADR 0015, item 11) and then refuses every name that is not exactly `<vid8>-e<old>-superseded-<tag>.marker` in the form of section 3, that shows another `<vid8>` than its own vault id gives, or whose `<old>` is not between 1 and the largest u64. No key is used and no tag is computed for such a name; the file is an "unrecognised file" like after any other failure. The largest u64 passes here and is refused later: at (c) as a higher epoch or, if the live epoch has that number, with the body: a body that shows the same number is refused at (d), because `<e>` has to be below the largest u64 (section 2), and any other body that has the form of section 2 at (e). Step (f) stays as a second check of the same rule. Each of these names is a refusal vector.
- *Note (2026-12-30, Proposed): the numbers of the body.* In (d) the verifier reads the sentence with the forms and caps of section 2. It refuses a leading zero, a sign, a number above the largest u64 and an `<e>` or `<e+1>` of 0 while it reads the number, before any comparison of (e). An `<n>` of 0 is read. The rebuilt sentence in (e) stays as a second check of the same rule. Refusal vectors, each under a valid tag: `<e>` as `0` and as `01`, `<e+1>` as `0`, and `<n>` as `00`, as `+1` and one above the largest u64.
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

## Amendment (2026-12-22): rollback detection and failed opens in 0.1 (Proposed)

Proposed, pending PRD OQ-169; it takes effect only when maintainers accept it. It can be accepted only together with the amendment of 2026-12-11, which defines the high-water mark it relies on. It applies to 0.1 only, except the rules under "Names and markers", which apply to every release. The Decision above stays as written for 0.2.

In 0.1 there is no app to list the backup folders and no parser helper, so backup names are parsed in the `kexat` process (ADR 0059 item 12). There is no Touch ID, and `accept_older_vault` is absent (ADR 0059 item 19). The hold stays. This amendment sets who detects a rollback, what ends the hold, and what happens when the vault does not open. "Backup directory" means the core-owned directory beside `data/` that the ADR 0059 amendment of 2026-12-22 on the backup copier defines (PRD OQ-165), and "acknowledged" has the 0.1 meaning set there.

**What holds the vault.** Pairs of (epoch, log count) are compared by epoch first and then by log count. The core enters `held` when one of these is true:

- **Own mark.** The committed pair is below the high-water mark in `data/state/`. An absent or unreadable mark is "unknown": it is logged and does not hold. *Note (2026-12-30, Proposed):* the mark also stores the `head8` of the file that it names, which that file name shows anyway. The mark holds the vault too when the epochs are equal and the live log, its closed segments included, has another head at the log count of the mark. Only the first 4 bytes of the heads are compared; the ADR 0015 amendment of 2026-12-22 on byte layouts, item 10, says how often two heads agree in them. The mark carries no tag, so whoever can write to `data/state/` can change it. A mark whose `head8` is missing or malformed is still compared by its pair, only the heads are not, and this is logged. When the log should have an entry at that count and it cannot be read, the log is damaged, and the rules for a damaged vault hold (SA 8). The same is true for "Newer name" below. Refusals grow the log of a held vault, so without this a hold that rests on the mark alone could end by itself once the log count reaches the mark. Test: a vault that was rolled back, with no newer backup name left, refuses requests that differ, so that no two merge, until its log count is above that of the mark. The test checks this count first and then restarts the core; the vault is still `held`. Further tests: a log count of the vault one below that of the mark; and one equal to it and one above it, each once with the same head at the log count of the mark and once with another. A mark without `head8` and one with a malformed one: with a higher pair than that of the vault it holds, with an equal pair it does not, and both are logged. A log entry that cannot be read at the count of the mark, and one at the count of a backup name of the live epoch: the rules for a damaged vault hold each time. Cost: when a loss of power takes back an entry that a finished backup already holds, and the log then goes on, the vault is held too, and a restore ends this. That is right, because its log is no longer the one of the backup.
- **Newer name.** A backup name whose tag verifies under the current K_name for this vault id has a higher pair than the committed one, or has the live epoch and a `head8` that differs from the live log's head at that log count.
- **Marker.** A supersession marker for the live epoch verifies.

Nothing else holds the vault. A name that does not verify under the current K_name, a name of an earlier epoch, a file of an unfinished setup or restore, an unreadable file or an unreachable folder changes no state (Decision above).

**Who checks, and when.**

- **At every start, before any request is served,** the core checks its mark and the names in its own backup directory. By design an agent can write neither; this is UNVERIFIED until TM/SP-01 and F3/S3 have run.
- **After the owner logs in, and at every later pass,** the copier lists copy 1, and copy 2 if mounted, and sends the core the parsed name fields and the bytes of each supersession marker in capped frames (ADR 0059 item 12). The core recomputes every tag and does not trust the copier. This check never delays `unlocked`.
- **A hold found during service takes effect at once.** The core moves from `unlocked` to `held` and starts no new work. The reply of a request the courier has already sent is withheld with the reply-withheld code of SA 4.12, because its outcome is unknown. An import stage that is not committed is dropped. A root restore that is already running continues.
- **Deletion waits for the check.** The core orders no deletion in a copy until it has checked the names listed there in the same pass.
- **Content swapped under a valid name.** The copier rewrites a copy that is missing or does not match from the core's own set (ADR 0059 item 21). In 0.1 this takes the place of the app's hash check and of the fresh snapshot.

**While held.**

- Every agent request gets `vault_locked`, also while a restore runs. A log entry for such a refusal carries the reason code 24, `vault_locked`, which this amendment adds to the table of the ADR 0014 amendment of 2026-12-22. The copier's messages are not agent requests and are still served (PRD OQ-165).
- The core changes no record, writes no new backup and deletes no backup, in its own directory or in a copy, except as part of a restore, committed or not, and the clean-up of `staged/` (ADR 0059 amendment of 2026-12-22, PRD OQ-165), both only by the list in rule 3 of the ADR 0059 amendment of 2026-12-27 on a restore whose commit cannot be made durable. A restore writes the last snapshot of the vault in force, which is not listed for the copier unless it has become an ordinary backup of the vault that stays in force (rule 6 of the ADR 0059 amendment of 2026-12-27 on a restore whose commit cannot be made durable), and the first backup of the restored vault with its copy (ADR 0059 amendment of 2026-12-22 on restore, PRD OQ-173).
- The copier still puts back an acknowledged copy that is missing or does not match, because that restores an existing backup and creates none.
- A restore that is cancelled or fails before its commit returns the core to `held`, never to `unlocked`.

**The one exit.**

- The root step `restore` (ADR 0059 item 19), with the recovery key that opens the chosen backup, ends the hold. No command accepts the older vault as it is.
- It offers the backups in the core's own backup directory as well as those in copy 1 and copy 2, so deleting the copies does not remove the exit while the core's own set is intact.
- Choosing a backup below the mark, or below the highest name the core has verified in any of these places, needs the explicit confirmation of the amendment of 2026-12-11, given in that step. The warning shows the higher of the two. *Note (2026-12-31, accepted by the maintainers on that day, PRD PD-184 (e)):* the pair alone does not find every older backup. Refusals make the log of a held vault longer, so the last snapshot of that vault can have a higher pair than the newest backup of the log it was rolled back from. The core therefore also compares heads. It does so with the mark and with each verified snapshot or delta name, where these have the epoch of the chosen backup and a log count that is not above the end that the restore reaches. That end can lie above the chosen backup when change deltas follow it. If the log up to that end has another `head8` at one of these counts, the restore needs the same confirmation. It needs it too when the head at such a count cannot be read, for example because a segment file is missing, and when the mark has the epoch of the chosen backup and a log count that is not above that end, but its `head8` is missing or malformed. A verified name always has one, because its form is refused without it. A mark that is absent or cannot be read at all shows as unknown, as the amendment of 2026-12-11 says. The warning then also says that this backup belongs to another log. The core knows the other log only at single counts, from the mark and from names. So the warning gives the lowest count at which it saw a difference, as a point by which the logs had already split, and the highest count at which it saw the same head, if there is one. It gives the highest known count of the other log with its date, and says that entries of that log are lost which the core cannot count or list. A difference that was seen is shown even when a head at another count cannot be read. When no difference was seen but one of these comparisons could not be made, the warning says so, with the log count and which side had no head, the mark or the log of the backup. The warning for a lower pair stays, and both are shown when both apply. If the restore has opened both logs and the owner has chosen one of them on its screen (ADR 0015, amendment of 2026-12-30, point 6), that choice is the confirmation for this difference, and the restore does not ask a second time. A test checks each of these texts, and one with both warnings. Tests: a held vault with more refusals than the entries that it lacks, a restore that ends before its commit, and then the choice of its last snapshot. This is done once with the mark still in place, and once with a mark that was rolled back together with the vault, so that only a backup name shows the other log. A third test removes the segment file that holds the head. In a fourth one the backup is at 150, the chosen end at 180, and the mark at 170 is of the other log: the confirmation is asked for, and its text names another log and the count 170; a confirmation without that text fails the test. A fifth one has a mark at 170 without a `head8`, and then with a malformed one: the restore asks and says that it could not compare, also when every backup name agrees. With such a mark at 190, above the chosen end, the warning for the lower pair shows instead. In a sixth one both logs have a backup that opens: the owner chooses once and is not asked again, and when the mark is of a third log, the restore does ask.
- **Epoch rule.** The restored vault takes an epoch one above the highest epoch among the chosen backup, the vault in force, the mark, every backup name on this Mac or in a backup folder whose tag the core has verified, and both epochs of every supersession marker it has verified, leaving out any that cannot be read. This rule is the answer proposed to PRD OQ-140. A committed restore therefore always ends the hold.

**When the vault does not open.** In 0.1 the core goes from `locked` to `unlocking` by itself at every start. If the open fails, the core wipes the keys from memory, which is the relock that TM/SP-26 requires, and stays up in `degraded` with one of these reasons:

- **Data missing:** the key file or another file of the generation is absent, the key file is refused by the checks of the ADR 0008 amendment of 2026-12-22, or its vault id differs from the one in the Vault row. For a refused key file the reason names the failed check.
- **Vault key or database damaged:** the key file passes its checks, but the key does not open the database. The core does not claim to know whether the key or the database is at fault.
- **Trust anchors do not match:** an anchor or its MAC fails.
- **Build too old:** the build is below the core floor; the reason names the build to install.

The core never creates a new key file for an existing vault, never enters `uninitialized` from this state and never serves an agent. The exits are the root step `restore`, or a restart once the cause is gone, for example after the right build is installed. In `held` and in `degraded` the owner socket serves, to a peer with euid 0, `kexat status`, `kexat log`, `restore` and `kexat update`. One reason of `degraded` is an exception: with "SQLCipher did not start", `restore` is refused, `kexat log` gives only the reason, and a restart is the one exit (ADR 0013 amendment "a failed first start of SQLCipher is final", point 2, accepted 2026-12-26). A damaged crash-loop record is a second one, and its reason goes before "SQLCipher did not start": a restart does not end that state, and what does is open in PRD OQ-189. When SQLCipher did not start either, `restore` is refused and `kexat log` gives only the reason there too (same point). In `degraded` the log is shown only where the database can still be read (SA 7.1; ADR 0059 amendment of 2026-12-22 on the owner's view, PRD OQ-149). It counts as not readable while the commit of a restore or of a new recovery key cannot be made durable (ADR 0059, amendment of 2026-12-27 on that case, rule 2). An update needs no open vault, because the core checks the package against the signed manifest only. The root step `kexat list` (PRD OQ-160) is not served while the vault is held.

- **Wrong `owner.hint`.** The core relocks and rewrites the hint from the anchor (SA section 8). In 0.1 nobody unlocks the vault, so the core then opens it again by itself, once. If the hint disagrees with the anchor a second time in the same start, the core stays in `degraded` with the reason "trust anchors do not match".
- **Crash-loop counter.** A start that reaches `held` has opened the vault, so it clears the counter of ADR 0035 as reaching `unlocked` does. The counter is otherwise unchanged.

**What is shown.** While the vault is not `unlocked`, every `kexat` command-line and MCP reply carries a fixed line with the state and the reason, in the place of the staleness banner of ADR 0059 item 21. While the vault is `unlocked` and the check of copy 1 has not finished since the last start, the line says that the backup check is pending, beside any staleness warning. The line does not explain the restore and never asks for the recovery key, because an agent reads it too; the owner guide explains the restore.

**Names and markers.**

- The tag of a backup name covers only the vault id and fields that the name itself carries, so `head8` and not the full log head. Otherwise a rolled-back vault, which does not know the newer log head, could not verify the newer name. The byte layout, and the choice of `head8`, are those of the ADR 0015 amendment of 2026-12-22 on byte layouts (PRD OQ-133 (a)). This changes a MAC input, and the marker rule below changes a tagged body, so both need the review of ADR 0042 before they are built.
- A restore supersedes two epochs when the chosen backup is of an earlier epoch than the vault in force. Before the commit, the core prepares one supersession marker for the epoch of the chosen backup and one for the epoch of the vault in force, where that vault opens and the two differ. Each is tagged under the K_name of the epoch it supersedes, and its body has the form of the byte-layout amendment of the same date, `epoch <e> superseded by <f> at log count <n>`, where `<f>` is the epoch of the vault that replaces it. That amendment requires `<f>` to be exactly one more than `<e>`; this rule changes that, in its table of body fields and in check (e) of its verifier, to any epoch greater than `<e>`. In the marker for the vault in force, `<n>` is the log count of that vault when the write hold began, because the new generation carries over none of its entries.
- The prepared markers are stored with the new generation. None is written to the backup directory or to a copy before the commit, so a cancelled or crashed operation never holds the vault still in force. After the commit, or at the next start if the core stopped in between, the core writes them to the backup directory and the copier copies them from there. No report of the copier removes a stored marker. The prior generation is deleted only after the markers are stored.
- If the vault in force does not open, no marker can be made for its epoch, and `restore` says so.

**Stated limits.**

- A held vault stays closed when the owner has no recovery key that opens a surviving backup. That is the case when the key is lost, and also when the only backups left are of an earlier epoch whose key was thrown away after a restore. Nothing is deleted, but 0.1 has no other way to open it.
- If only `data/` is rolled back, the mark goes back with it, but the backup directory beside it does not, and the check at start finds the newer names there. If the whole disk is rolled back, both go back, and only the check of copy 1 and copy 2 can detect it. Until the owner has logged in and that check has run, the older vault is served.
- The backup place is kept in the database. If `data/` and the backup directory are both rolled back to a time before the place was changed, the copier checks the earlier folder. The newer backups in the current folder are then not seen, and the older vault is served until the owner sets the place again.
- If the vault in force did not open at a restore, its epoch has no marker, and a later rollback of both `data/` and the backup directory to that vault is not detected.
- A program running as the owner can stop the copier, or hide or delete the newer files in the copies, and so prevent that detection. It cannot cause a hold without a genuine newer name or marker.
- Root and the vault role account can change the vault, the mark and the backup directory together, as before.

**Options rejected.**

- A root command that accepts the older vault: it reopens an action that ADR 0059 item 19 leaves out and adds one more path for old values and old permissions to return.
- A warning with no hold: it drops the guard and fails TM/SP-26 and F5/SP-7.

**Evidence.**

- A LaunchAgent of the default session type loads only after a graphical login, so the copier cannot check copy 1 at boot. VERIFIED (`man launchctl` on the project's Mac, 2026-12-22).
- SQLCipher reports a wrong key only at the first read, and a wrong key and a damaged file can give the same error. VERIFIED (Zetetic SQLCipher API page and vendor forum topic 6513, 2026-12-22).
- An agent cannot write `data/state/` or the backup directory. UNVERIFIED (TM/SP-01, F3/S3).
- The copier can list copy 1 and copy 2. UNVERIFIED (no spike row tests listing; SA/S-14 is to record it).
- A backup is never acknowledged for a log count that a power cut can still take back. UNVERIFIED (RISK_REGISTER R-63). If it is false, a power cut can hold a healthy vault.

## Amendment (2026-12-22): the epoch of a restored vault, and the marker rules that follow from it (Proposed)

Proposed, pending PRD OQ-140 and PRD OQ-169; it takes effect only when maintainers accept it, together with the two other amendments of this date, and it needs the review of ADR 0042 before any part is built. It replaces the "Epoch rule" of the amendment "rollback detection and failed opens in 0.1" and completes the byte-layout amendment for the marker body that the "Names and markers" rule there already changed. It applies to every release. It adds no construction, no label and no field.

**Why the epoch rule changes.** That rule counts both epochs of every verified marker. A marker for an earlier epoch is checked under a retired K_name, and a retired K_name is inside every old copy of the database and every old backup (byte-layout amendment, "Why the epoch picks the key"). Whoever opens one of those can write a marker that verifies and states any new epoch, the largest u64 included. One such file would leave no epoch above it, and would stop the only exit from `held`.

**The epoch of the restored vault.**

1. **Base.** B is the highest of three epochs: that of the chosen backup, that of the vault in force where it opens, and that of the core's own high-water mark where it can be read.
2. **Names add nothing.** A name's tag is checked by the epoch that the name states, as a marker's is: under the current K_name for the epoch of the vault whose keys are used, under its retired K_names for a lower epoch, and not at all for a higher one. The keys are those of the chosen backup or of the vault in force. A name that verifies therefore never states an epoch above B. The same holds for the old epoch of a marker.
3. **New epoch of a marker.** The `<f>` of a marker that verifies counts only when it is at most B + 1,024 and is not the largest u64. The bound is a proposed choice, far above the number of restores that one vault sees. Any other `<f>` is left out and logged. Leaving it out does not change the other effects of the marker.
4. **Result.** The restored vault takes one more than the highest of B and every `<f>` that counts. The core computes the bound and the result with checked arithmetic; a bound past the largest u64 is read as the largest u64.
5. **Largest u64.** Only a B that is itself the largest u64 has no epoch above it. The core then refuses the restore with a typed error that names the source of B, before it writes anything. Files in a backup folder cannot cause this, unless the owner chooses such a backup; the owner can then choose another. The mark and the vault in force reach that value only by damage, by a writer with the rights of root or of the core account, or by the restore named under "Stated limit" below.

*Note (2026-12-31, Proposed):* in steps 3 to 5 and in the stated limit below, the cap that ADR 0016 sets for a counter in the vault database, 2^63 minus 1, stands where the text says the largest u64. So an `<f>` counts when it is at most B + 1,024 and lies below the cap; a bound past the cap is read as the cap; and a restore is refused for its epoch only when B is at the cap or above it. The restored epoch then never passes the cap, and a planted marker cannot make a restore fail. The form of a marker and what its verifier accepts stay as they are, up to the largest u64. Tests: the vectors below for the largest values, each at the cap as well, and B one below the cap with a marker whose `<f>` is the cap: the marker is left out, and the restore commits with the cap as its epoch.

**What follows.**

- One restore raises the epoch by at most 1,025 above B, so planted markers cannot bring it near the largest u64.
- A committed restore still ends the hold: its epoch is above the mark, and its K_name is new, so no older name and no older marker verifies under it.
- **Stated limit.** A restore of a backup whose epoch is at most 1,025 below the largest u64 can give the restored vault the largest u64 itself. That vault works, but every later restore over it and every later rotation of it is refused, a rotation that answers an exposed key included. No vault gets near that value by its own rotations. A backup that states such an epoch must still pass its check under K_auth (ADR 0015), so only a holder of the vault's keys can make one.
- **Stated cost.** The restored vault can share an epoch number with a vault that this Mac no longer holds, for either of two causes. The first is a genuine marker whose `<f>` is left out by step 3. The second is a genuine later marker that the keys in use cannot check, because it is tagged under a K_name that neither the chosen backup nor the vault in force holds. Example: the chosen backup is of epoch 1, the vault in force does not open and the mark cannot be read, so B is 1. The marker from 1 to 2 verifies, the marker from 2 to 3 does not, and the restore makes a second epoch 3. The effect is the same for both causes: the two vaults have different keys, so their K_names differ, and neither verifies the names or the markers of the other for that epoch.
- **Records that change on acceptance.** Three records still state the rule that a new epoch is exactly one above the old one. SA section 5.4, in the "Names" bullet (line 951 at commit 67eb1f2), gives the marker body as "epoch e superseded by e+1 at log count n". The table of SEC section 5.3, "What each event rotates", gives "+1" in the Epoch column for "Re-enrolment (a restore from backup on this Mac, PD-45)" and for "Restore on a new Mac" (lines 328 and 331 at that commit). Both change in the pull request that accepts this amendment, to the form and the result above; the "+1" of the other rows of that table stays. The third record is the Decision of ADR 0016 (line 47 at commit e0cf330), which gives "epoch +1" in the full rotation on recovery and on recovery-key re-issue. ADR 0016 changes by a dated amendment, not by an edit of the Decision, in the pull request that accepts this amendment; that amendment states which of the two cases, recovery and recovery-key re-issue, the result above governs, and the "+1" of any case it leaves out stays.

**The marker body and its checks.** These lines replace the parts of the byte-layout amendment that assume a new epoch exactly one above the old one.

- **Form.** The sentence is `epoch <e> superseded by <f> at log count <n>`. `<f>` is decimal in the same form as `<e>`, greater than `<e>` and at most the largest u64. The fixed text, the cap of 95 bytes and the tag input do not change.
- **Writer.** `<f>` is the epoch of the vault that replaces the old one: the result above for a restore, and one more than `<e>`, with checked addition, for any other rotation. Where `<e>` is the largest u64, the rotation is refused with a typed error, before anything is written.
- **Verifier, check (e).** `<e>` equals the epoch in the name, `<f>` is greater than `<e>`, and the sentence rebuilt from the three numbers equals the received bytes. The bound of step 3 is not part of this check. It decides only whether `<f>` counts for the epoch of a restored vault, so a marker for the live epoch still holds the vault whatever its `<f>` is.
- **Meaning of n.** In the marker for the epoch of the chosen backup, and in the marker of a rotation without a restore, `<n>` stays the log count of the newest entry under the old epoch that the new generation carries over. In the marker for the vault in force, where its epoch differs from that of the chosen backup, it is the log count of that vault when the write hold began, because the new generation is built from the chosen backup and not from that vault. No rule compares it with anything.

**Test vectors needed.** None is written here; they belong to spike F5/SP-10 with those of the byte-layout amendment. The refusal case "a new epoch that is not one more" there becomes "a new epoch equal to the old one, and one below it".

- Accepted by the verifier: `<f>` one above `<e>`, `<f>` several above `<e>`, and `<f>` at the largest u64.
- Epoch of a restore: no marker; a marker under a retired K_name with `<f>` at B + 1,024 (counts), at B + 1,025 (left out) and at the largest u64 (left out, and the restore still commits); a name that states an epoch above B, tagged under a retired K_name (does not verify).
- The largest values: B one below the largest u64 gives the largest u64, also with a marker whose `<f>` is the largest u64; B at the largest u64 is refused with the typed error and nothing is written, for a restore and for a rotation.
- `<n>` of both markers after a restore from an earlier epoch, and after a restore from a later epoch than that of the vault in force.

**Options considered.**

- Count every verified marker with no bound: rejected, because one planted file then blocks every restore.
- Count no marker: rejected. After the whole `data/` directory is rolled back, a genuine marker is often the only sign on this Mac of the later epoch, and ignoring it would give two vaults the same epoch number in the ordinary case.
- Count markers only under a current K_name: rejected, because it leaves out genuine markers of earlier rotations, and the current K_name of the chosen backup can itself be a retired one.

**Security implications.** No guard is loosened: what holds the vault, and what ends the hold, do not change. No security claim is added (SEC 11 unchanged).

## Amendment (2026-12-23): "high-water mark for a restore on this Mac" accepted

- The maintainers accept the amendment of 2026-12-11 "high-water mark for a restore on this Mac" above (PRD PD-124, answering PRD OQ-52). The acceptance takes effect with the maintainers' approval of the pull request that adds this section. Where that amendment calls its content Proposed, read: accepted (PRD PD-124). Its text is unchanged.
- The acceptance adds a guard and removes none: the mark warns and does not prove which backup is newest, the restore continues on the owner's explicit confirmation, and an absent or unreadable mark still means "unknown", never "nothing newer".
- The amendment describes the restore on this Mac after the Touch ID keys are lost, a flow of the app. Release 0.1 (ADR 0059) has no Mac app and no Touch ID keys; what of this amendment applies in 0.1 is as ADR 0059 and the amendment of 2026-12-22 "rollback detection and failed opens in 0.1" (Proposed, pending PRD OQ-169) state, and this acceptance adds nothing to the 0.1 scope and removes nothing from it.

## Amendment (2026-12-28): a restore that finds more than one generation (Proposed)

**Status of this amendment: Proposed**, pending PRD OQ-173. It applies to 0.1 only. It takes effect only together with rule 6 of the ADR 0059 amendment of 2026-12-27 on a restore whose commit cannot be made durable and with the two amendments of 2026-12-22 that it changes (PRD OQ-140 and OQ-169), and it needs the review of ADR 0042 before any part is built. It adds no construction, no label and no field.

`data/` can hold more than one generation, and rule 6 takes over from each that opens. The amendments of 2026-12-22 above assume a single vault in force. For such a restore they read as follows. "Each generation that opens" leaves out the two leftovers of an update that rule 3 of that amendment names, because what a restore does with them is open (#445).

1. **Base** ("The epoch of the restored vault", step 1, "B is the highest of three epochs"). In place of the epoch of the vault in force, the epoch of each generation that opens counts. One that a restore of a forged backup left behind can then state the largest u64 as well; the way out of the refusal in step 5 for that case is decided in ticket #443, before the restore is built.
2. **Keys** (the same section, step 2, "The keys are those of the chosen backup or of the vault in force"). They are those of the chosen backup or of a generation that opens. Each key still checks only its own epoch and, as a retired K_name, lower ones, so no name states an epoch above B.
3. **Markers** ("A restore supersedes two epochs", in the amendment "rollback detection and failed opens in 0.1"). The core prepares one marker for the epoch of the chosen backup and one for each generation that opens and whose epoch or K_name differs from that of the chosen backup. For a generation other than the vault in force, `<n>` is its log count when the restore opened it. The sentences that no marker can be made for a vault in force that does not open, and that a later rollback to it is not detected, hold for each generation that does not open. The stated limit on the largest u64 holds for every epoch that counts in B.
4. **Stated cost** ("for either of two causes"). There is a third cause: a generation that does not open adds nothing to B, so the restored vault can share its epoch number. The effect stays the one stated there. The step for a new recovery key has the same cost: it counts only the vault in force (ADR 0016, amendment of 2026-12-27, point 4), so its epoch can be that of a finished generation that is still on the disk, and no marker names the K_name of that one.
5. **A last snapshot that waits** ("At every start" and "Nothing else holds the vault"). The core compares the name of a last snapshot that waits (rule 6 of that ADR 0059 amendment) like a name in its own backup directory, by the rule "Newer name" as it stands. This holds for every restore, also with one generation on the disk. The other files of an unfinished setup or restore still change no state.

## Amendment (2026-12-28): segment files in a copy (Proposed)

**Status of this amendment: Proposed.** For segment files, the sentences on putting back a copy that differs, under "While held" and "Content swapped under a valid name", are changed by item 6 of the ADR 0059 amendment of 2026-12-26 on the segment files, which says when such a file is put back. Item 3 of that amendment also lets the copier take the segment files of a last snapshot during a restore over a held vault, as new files in a copy only.
