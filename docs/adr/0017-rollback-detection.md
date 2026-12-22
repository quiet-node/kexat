# ADR 0017: Rollback detection with authenticated supersession markers; unauthenticated signals never block

## Status

Accepted 2026-12-07 (decision panel F5, findings RT-3, RT-5). Amended 2026-12-11 (see Amendment; its content is Proposed): high-water mark for a restore on this Mac. Amended 2026-12-22 (see Amendment, rollback detection and failed opens in 0.1; Proposed, pending PRD OQ-137): in 0.1 an older vault stops serving until a restore; its rules on backup names and markers apply to every release.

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

## Amendment (2026-12-22): rollback detection and failed opens in 0.1 (Proposed)

Proposed, pending PRD OQ-137; it takes effect only when maintainers accept it. It can be accepted only together with the amendment of 2026-12-11, which defines the high-water mark it relies on. It applies to 0.1 only, except the rules under "Names and markers", which apply to every release. The Decision above stays as written for 0.2.

In 0.1 there is no app to list the backup folders and no parser helper, so backup names are parsed in the `kexat` process (ADR 0059 item 12). There is no Touch ID, and `accept_older_vault` is absent (ADR 0059 item 19). The hold stays. This amendment sets who detects a rollback, what ends the hold, and what happens when the vault does not open. "Backup directory" means the core-owned directory beside `data/` that the ADR 0059 amendment of 2026-12-22 on the backup copier defines (PRD OQ-133), and "acknowledged" has the 0.1 meaning set there.

**What holds the vault.** Pairs of (epoch, log count) are compared by epoch first and then by log count. The core enters `held` when one of these is true:

- **Own mark.** The committed pair is below the high-water mark in `data/state/`. An absent or unreadable mark is "unknown": it is logged and does not hold.
- **Newer name.** A backup name whose tag verifies under the current K_name for this vault id has a higher pair than the committed one, or has the live epoch and a `head8` that differs from the live log's head at that log count.
- **Marker.** A supersession marker for the live epoch verifies.

Nothing else holds the vault. A name that does not verify under the current K_name, a name of an earlier epoch, a file of an unfinished setup or restore, an unreadable file or an unreachable folder changes no state (Decision above).

**Who checks, and when.**

- **At every start, before any request is served,** the core checks its mark and the names in its own backup directory. By design an agent can write neither; this is UNVERIFIED until TM/SP-01 and F3/S3 have run.
- **After the owner logs in, and at every later pass,** the copier lists copy 1, and copy 2 if mounted, and sends the core the parsed name fields in capped frames (ADR 0059 item 12). The core recomputes every tag and does not trust the copier. This check never delays `unlocked`.
- **A hold found during service takes effect at once.** The core moves from `unlocked` to `held` and starts no new work. The reply of a request the courier has already sent is withheld with the reply-withheld code of SA 4.12, because its outcome is unknown. An import stage that is not committed is dropped. A root restore that is already running continues.
- **Deletion waits for the check.** The core orders no deletion in a copy until it has checked the names listed there in the same pass.
- **Content swapped under a valid name.** The copier rewrites a copy that is missing or does not match from the core's own set (ADR 0059 item 21). In 0.1 this takes the place of the app's hash check and of the fresh snapshot.

**While held.**

- Every agent request gets `vault_locked`, also while a restore runs. The copier's messages are not agent requests and are still served (PRD OQ-133).
- The core changes no record, writes no new backup and deletes no backup, in its own directory or in a copy, except as part of the restore that ends the hold. That restore writes the last snapshot of the vault in force, which goes only into the backup directory, and the first backup of the restored vault with its copy (ADR 0059 amendment of 2026-12-22 on restore, PRD OQ-141).
- The copier still puts back an acknowledged copy that is missing or does not match, because that restores an existing backup and creates none.
- A restore that is cancelled or fails before its commit returns the core to `held`, never to `unlocked`.

**The one exit.**

- The root step `restore` (ADR 0059 item 19), with the recovery key that opens the chosen backup, ends the hold. No command accepts the older vault as it is.
- It offers the backups in the core's own backup directory as well as those in copy 1 and copy 2, so deleting the copies does not remove the exit while the core's own set is intact.
- Choosing a backup below the mark, or below the highest name the core has verified in any of these places, needs the explicit confirmation of the amendment of 2026-12-11, given in that step. The warning shows the higher of the two.
- **Epoch rule.** The restored vault takes an epoch one above the highest epoch among the chosen backup, the vault in force, the mark and any supersession marker the core has verified, leaving out any that cannot be read. A committed restore therefore always ends the hold.

**When the vault does not open.** In 0.1 the core goes from `locked` to `unlocking` by itself at every start. If the open fails, the core wipes the keys from memory, which is the relock that TM/SP-26 requires, and stays up in `degraded` with one of these reasons:

- **Data missing:** the key file or another file of the generation is absent.
- **Vault key or database damaged:** the key file is unreadable or has the wrong length, owner or mode, or the key does not open the database. The core does not claim to know whether the key or the database is at fault.
- **Trust anchors do not match:** an anchor or its MAC fails.
- **Build too old:** the build is below the core floor; the reason names the build to install.

The core never creates a new key file for an existing vault, never enters `uninitialized` from this state and never serves an agent. The exits are the root step `restore`, or a restart once the cause is gone, for example after the right build is installed. In `held` and in `degraded` the owner socket serves, to a peer with euid 0, `kexat status`, `kexat log`, `restore` and `kexat update`. In `degraded` the log is shown only where the database can still be read (SA 7.1; ADR 0059 amendment of 2026-12-22 on the owner's view, PRD OQ-149). An update needs no open vault, because the core checks the package against the signed manifest only. The root step `kexat list` (PRD OQ-160) is not served while the vault is held.

- **Wrong `owner.hint`.** The core relocks and rewrites the hint from the anchor (SA section 8). In 0.1 nobody unlocks the vault, so the core then opens it again by itself, once. If the hint disagrees with the anchor a second time in the same start, the core stays in `degraded` with the reason "trust anchors do not match".
- **Crash-loop counter.** A start that reaches `held` has opened the vault, so it clears the counter of ADR 0035 as reaching `unlocked` does. The counter is otherwise unchanged.

**What is shown.** While the vault is not `unlocked`, every `kexat` command-line and MCP reply carries a fixed line with the state and the reason, in the place of the staleness banner of ADR 0059 item 21. While the vault is `unlocked` and the check of copy 1 has not finished since the last start, the line says that the backup check is pending, beside any staleness warning. The line does not explain the restore and never asks for the recovery key, because an agent reads it too; the owner guide explains the restore.

**Names and markers.**

- The tag of a backup name covers only the vault id and fields that the name itself carries, so `head8` and not the full log head. Otherwise a rolled-back vault, which does not know the newer log head, could not verify the newer name. The byte layout is set in ADR 0015 (ADR 0016 amendment on input encoding). This changes a MAC input, and the marker rule below changes a tagged body, so both need the review of ADR 0042 before they are built.
- A restore supersedes two epochs when the chosen backup is of an earlier epoch than the vault in force. Before the commit, the core prepares one supersession marker for the epoch of the chosen backup and one for the epoch of the vault in force, where that vault opens and the two differ. Each is tagged under the K_name of the epoch it supersedes, and its body reads "epoch e superseded by epoch f at log count n", where f is the epoch of the vault that replaces it and need not be the next number.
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
