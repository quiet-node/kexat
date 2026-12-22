# ADR 0017: Rollback detection with authenticated supersession markers; unauthenticated signals never block

## Status

Accepted 2026-12-07 (decision panel F5, findings RT-3, RT-5). Amended 2026-12-11 (see Amendment; its content is Proposed): high-water mark for a restore on this Mac. Amended 2026-12-22 (see Amendment, "high-water mark for a restore on this Mac" accepted): the amendment of 2026-12-11 is accepted (PRD PD-121); where the earlier entry calls its content Proposed, read: accepted on 2026-12-22.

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

## Amendment (2026-12-22): "high-water mark for a restore on this Mac" accepted

- The maintainers accepted the amendment of 2026-12-11 "high-water mark for a restore on this Mac" above (PRD PD-121). The acceptance takes effect with the maintainers' approval of the pull request that adds this section. Where that amendment calls its content Proposed, read: accepted on 2026-12-22. Its text is unchanged.
- The acceptance adds a guard and removes none: an unauthenticated signal still never blocks a restore, and an absent or unreadable mark still means "unknown".
- The amendment describes the restore on this Mac after the Touch ID keys are lost, a flow of the app. Release 0.1 (ADR 0059) has no Mac app and no Touch ID keys; what of this amendment applies in 0.1 is as ADR 0059 states, and this acceptance adds nothing to the 0.1 scope and removes nothing from it.
