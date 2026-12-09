# ADR 0017: Rollback detection with authenticated supersession markers; unauthenticated signals never block

## Status

Accepted 2026-12-07 (decision panel F5, findings RT-3, RT-5).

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
