# ADR 0035: Forward-only staged migration and a 12-month format support window

## Status

Accepted 2026-12-07 (design review REL-03, OPE-02, OPE-03). Pending a fault-injection spike on generation promotion and the format compatibility corpus in the release gate. Amended 2026-12-08 (PD-47, see Amendment): access group chain pending F1/SP-14. Amended 2026-12-09 (PD-50, see Amendment): Rust core, socket listener.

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
