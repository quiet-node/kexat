# ADR 0035: Forward-only staged migration and a 12-month format support window

## Status

Accepted 2026-12-07 (design review REL-03, OPE-02, OPE-03). Pending a fault-injection spike on generation promotion and the format compatibility corpus in the release gate. Amended 2026-12-08 (PD-47, see Amendment): access group chain pending F1/SP-14. Amended 2026-12-09 (PD-50, see Amendment): Rust core, socket listener. Amended 2026-12-22 (see Amendment, ADR 0035 read for release 0.1; Proposed, pending PRD OQ-178): in 0.1 the core writes the pre-migration snapshot, "acknowledged" has the 0.1 reading, the crash-loop counter and the `degraded` state apply with no Touch ID and no app, and no keychain access group is used. Amended 2026-12-26 (see Amendment, a start at which SQLCipher did not start; accepted 2026-12-26 with the ADR 0013 amendment "a failed first start of SQLCipher is final"): such a start counts for the crash-loop counter, and when it is the last of the three, `degraded` shows that reason and names no build. Amended 2026-12-28 (see Amendment, a Seal during an unlock is not counted as a crash; Proposed with ADR 0061 and accepted only with it): an unlock that a Seal or a logout ended does not count for the crash-loop counter, if its record was removed or the marker shows the Seal.

## Date

2026-12-07

## Context and problem

The design raised the core floor to the running build at every unlock and fixed bad releases only by shipping a higher build, but had no migration design. A migration that fails at unlock becomes a crash loop that consumes a Touch ID on every cycle while Free stays down; a migration that corrupts data cannot be rolled back because the floor is already raised. A new Mac must also restore backups written by older builds, and the published emergency decrypt script must keep working. Separately, owners who skip a security release hold Secure Enclave keys in a keychain access group the new app has no entitlement for, which forces a needless re-enrolment.

## Requirements and constraints

- PD-04, PD-18, PD-19, FR-35, FR-37; REL-02, REL-03, OPE-02, OPE-03 (high); ADR 0007 (peer floor), ADR 0009 (access-group versioning), ADR 0016 (staged operations).

## Options considered

1. **Forward-only migration staged as a new generation, floor raised after verified promotion, one 12-month support window for formats and access groups (chosen).**
2. **In-place migration inside one database transaction:** no recovery from a migration bug that commits bad data.
3. **Reversible down-migrations:** doubles migration code and is rarely tested; the floor rule forbids running older builds anyway.
4. **Support only the previous format (N-1):** breaks restores from an older copy 2 and owners who skip releases.

## Trade-off analysis

Staging the migration as a complete new generation reuses the mechanism every key-changing operation already needs (REL-02), so the old generation stays intact until the new one is proven. Raising the floor only after promotion keeps the old build able to open the old generation if the migration fails. Twelve months is longer than the 30-day retention plus the copy 2 staleness window, so any backup an owner can still hold is restorable by a current build.

## Security and operational implications

- Every key-changing or schema-changing operation builds a complete generation directory (`data/g<epoch>/` with the database, both slot files and the hints) and commits it with one atomic rename of a small `CURRENT` pointer. The old WAL is checkpointed and closed first and never shared across generations. Old generations are deleted only after the next successful unlock (REL-02).
- A migration runs after unlock: snapshot first (written by the courier), build the migrated database in a new generation with `sqlcipher_export`, verify row counts, `integrity_check` and the log head, then promote. The core floor is raised only after the promotion commits and is verified (SA 5.7 item 5); the pre-migration generation is kept until the first post-migration snapshot passes its pre-encryption check and is acknowledged by the courier (SA 5.3.1 step 5).
- A crash-loop counter (3 starts in 10 minutes that fail before `unlocked`) and a failed migration put the core in the `degraded` state (ADR 0006 amendment): it stays up, never opens the database for agents, stops asking for Touch ID and names the build to reinstall.
- The core opens and restores every format version released in the last 12 months and refuses older ones with a message naming the last package that can read them.
- The app carries entitlements for every keychain access group still in the support window and rotates through the chain (for example k1 to k2 to k3) in one unlock (OPE-03).
- A format compatibility corpus (one fixture vault and one backup per released format version) is restored in CI on every release; this also proves the emergency decrypt script. Release gate.

## Evidence

- Design review concerns REL-02, REL-03, OPE-02, OPE-03 (plain ids; open concerns in [RISK_REGISTER](../architecture/RISK_REGISTER.md)); [SYSTEM_ARCHITECTURE SA-D11, SA-D12](../architecture/SYSTEM_ARCHITECTURE.md).
- APFS support for `renamex_np` with `RENAME_SWAP` on directories is UNVERIFIED; the pointer-file rename does not depend on it.

## Decision

Migrations are forward-only and staged as a new generation after a snapshot, promoted by one atomic pointer rename, with the core floor raised only after verified promotion. Formats and keychain access groups share one 12-month support window, enforced by a compatibility corpus in the release gate.

## Consequences and accepted compromises

- Disk use briefly doubles during a migration or rotation while two generations exist.
- Formats older than 12 months need an intermediate package to restore.
- The app's entitlement profile lists several access groups at once.

## Revisit conditions

- Spike results show the pointer switch is not atomic under power loss on APFS.
- Owners are seen holding backups older than the window.

## Amendment (2026-12-08, PD-47 no paid Apple account)

Read with ADR 0043. The 12-month support window and the chain of keychain access groups (k1 to k2 to k3) assume a Team ID access group, which the first release does not have. What replaces the group chain for key rotation is decided after spike F1/SP-14 (ADR 0009 amendment). The format window and forward-only migration rules are unchanged.

## Amendment (2026-12-09, PD-50)

The core is the Rust daemon of ADR 0044, which supersedes ADR 0006 (XPC listeners). The `degraded` state named above (from the ADR 0006 amendment) is a state of the core, not of XPC: in it the core stays up, never opens the database for agents, stops asking for Touch ID and names the build to reinstall, and it answers over the local Unix socket of ADR 0044. The migration runs in the Rust core with `sqlcipher_export` through rusqlite with bundled-sqlcipher (ADR 0045). The generation directories, the atomic `CURRENT` rename, the floor rule, the 12-month format window and the compatibility corpus are unchanged.

## Amendment (2026-12-22): ADR 0035 read for release 0.1 (Proposed)

Proposed, pending PRD OQ-178; it takes effect only when maintainers accept it. A part that rests on another amendment still pending takes effect only with that amendment. It applies to 0.1 only, restates ADR 0059 and its amendments, and decides nothing of its own. Release 0.1 has no app, no Touch ID and no Secure Enclave key, and the core opens the vault on its own (ADR 0059 item 2). The item numbers below are those of ADR 0059.

- **Snapshot before a migration.** The core writes it through the normal backup path, with its pre-encryption check, into its own backup directory, and the copier copies it to copy 1 and copy 2 (item 21 and its amendment pending PRD OQ-165; SA 5.4). Where the text above says that the courier writes the snapshot, 0.1 reads the core. The daily snapshot limit does not hold it back (ADR 0038, amendment of the same date for release 0.1).
- **The acknowledgement that lets the old generation go.** The pre-migration generation is kept until the first post-migration snapshot passes its pre-encryption check and is acknowledged. In 0.1 "acknowledged" reads "finished in the backup directory, read back from there and equal to its recorded SHA-256" (ADR 0059, amendment pending PRD OQ-165, "Acknowledged in 0.1"), which states the cost: the old generation can go before the new backup has left this Mac.
- **Crash-loop counter.** It applies unchanged: 3 starts in 10 minutes that fail before `unlocked` put the core in the `degraded` state (ADR 0059, Consequences, M3; SA 5.7, 0.1 paragraph).
- **The `degraded` state.** The core stays up, never opens the database for agents and names the build to reinstall, as the amendment of 2026-12-09 says. With no Touch ID there is no request to stop, and with no app there is no Kexat window (SA 5.7, 0.1 paragraph). The owner sees the state and its reason in `kexat status` (ADR 0059, amendment pending PRD OQ-149).
- **Keychain access groups.** 0.1 holds no Secure Enclave key and has no app, so the access-group bullet above, its chain and the amendment of 2026-12-08 do not apply; the key that opens the vault is the 0.1 key file (item 2). They return with the app in 0.2, and the format window of 12 months covers formats only in 0.1. The migration from 0.1 to 0.2 is a full master-key rotation in a staged generation (ADR 0059, Consequences, M6).

Forward-only migration, the staged generation, the atomic `CURRENT` rename, the floor rule, the 12-month format window and the compatibility corpus are unchanged. The text above stays in force for 0.2.

## Amendment (2026-12-26): a start at which SQLCipher did not start (Proposed)

**Status of this amendment: Proposed**, with the ADR 0013 amendment "a failed first start of SQLCipher is final" and accepted only with it. It concerns the crash-loop counter above: 3 starts in 10 minutes that fail before `unlocked`. No limit changes.

- **Such a start counts.** It is one of the 3, although no unlock began and the core did not exit. The core records it in `state/` with the note that SQLCipher did not start.
- **Its own reason is shown.** When the counter has reached three and the last counted start ended this way, the next start does not try to start SQLCipher and is not counted. The core is in `degraded` with the reason "SQLCipher did not start". It names no build to reinstall, because too little free memory on the Mac can be the cause, and another build does not change that. The next attempt is possible ten minutes after the first of the three starts.
- **Every other case is unchanged.** When the last counted start ended in another way, `degraded` names the build to reinstall, as the text above says. The next start still tries to start SQLCipher. If SQLCipher does not start then, the reason is "SQLCipher did not start", no build is named, and that start is not counted.
- **A damaged record.** A record that its decoder refuses, one with an unknown note included, is damaged. What the core does then is in point 2 of that ADR 0013 amendment.

This also holds in release 0.1, for which the amendment of 2026-12-22 says that the counter applies unchanged. What the owner can do in this state is in point 2 of that ADR 0013 amendment.

## Amendment (2026-12-28): a Seal during an unlock is not counted as a crash (ADR 0061, Proposed)

**Status of this amendment: Proposed** with ADR 0061, and accepted only with it. "Rule" means a rule of the Decision of ADR 0061.

ADR 0061 lets a Seal end the core process, also while an unlock is running. The crash-loop counter would take three such Seals within 10 minutes for a build that cannot open the vault. Rule 6 prevents this: the old process removes its open unlock record before it ends, and a start does it when it finds that the marker has changed since the unlock began.

A logout during an unlock leaves no marker, so it is not counted only if the old process removed the record before it ended. In every other case an open record counts as before, also when the vault is sealed. No number, no time and no reason of `degraded` changes. 0.1 has no Seal; its planned end comes only from `unlocked`, where the record is already removed, or from `uninitialized`, where there is none.
