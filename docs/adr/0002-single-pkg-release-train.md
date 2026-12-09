# ADR 0002: Single release train: signed notarized .pkg, everything root-owned, app outside /Applications

## Status

Accepted (F3 ruling, C-6, F3 RT-8). Install location of the app proposed (SA-D6); pending spike SA/S-5. Amended 2026-12-07 (DP-3: no Sparkle, see Amendment). Amended 2026-12-08 (PD-47, see Amendment): ad hoc signed, not notarized.

## Date

2026-12-07

## Context and problem

The vault ships a core, a parser helper, an agent-facing binary, a native messaging host and an owner app. They need a install and replacement mechanism that keeps the core root-owned (ADR 0001), keeps peers consistent, and does not give an owner-account agent a writable place from which root-run or owner-run code is launched.

## Requirements and constraints

- PD-24 and C-6: the owner downloads a signed, notarized `.pkg` in a browser and opens it; no pipe-to-shell.
- PD-26, DEP-10, DEP-11, AC-55, AC-56; PD-04 (restart after update locks the vault).
- F3 RT-8: the owner app is the one plant point if it sits where the admin group can rename it.

## Options considered

1. **Option A (chosen):** one train, one `.pkg`, everything root-owned, same `CFBundleVersion` per release. Sparkle announces only (ADR 0025).
2. **Option B, split train:** Sparkle updates an owner-writable app; core and tools update by `.pkg`. Needs a record of the highest app build ever seen and gives version skew.
3. **Option C, Sparkle installs the `.pkg`:** Sparkle's privileged installer runs; its 2.9.5 and earlier installer advisories (GHSA-3x7w, GHSA-4v99) and replay downgrade (GHSA-gcjm) make it a root attack surface.
4. **Option D, `SMAppService` bundle** (see ADR 0001) and **Option E, root auto-updater** (takes paths from the owner account; rejected, revisit only in a no-argument form).

## Trade-off analysis

Option A has the smallest root attack surface and a single, auditable install path. It costs the owner a browser download, an administrator password and a Touch ID unlock on every update, and patch latency depends on the owner (F3 section 7). Option B removes the admin prompt but leaves the security-critical approval app in an owner-writable location, which defeats the point of PD-23. F3 RT-8 showed that placing the app in `/Applications` is still weak because the admin group can rename entries there and a root-owned LaunchAgent would launch whatever sits at the path; SA-D6 therefore puts the app inside the root-owned install root. That departs from F3 2.1 text ("/Applications/<Vault>.app") and is a proposed sub-decision.

## Security and operational implications

- Install root `/Library/Application Support/<Vault>/` root:wheel 0755; binaries `bin/vaultd`, `bin/vault-parse`, `bin/vault`, `bin/vault-nmhost`, `bin/age`, and `<Vault>.app`, all root:wheel (SA section 11).
- Every binary: Developer ID, hardened runtime, secure timestamp, no `get-task-allow`, no DYLD or library-validation exceptions, arm64 only.
- Postinstall order: accounts, tree and modes, plists, `launchctl bootout` then `bootstrap` for both daemons, kick the owner's LaunchAgent. It never raises another admin prompt (F3 RT-4).
- A curl download carries no quarantine, so Gatekeeper may not assess it; the install guide requires a browser download (F3 section 5, spike F3/S6).
- Open: whether the app works from outside `/Applications` with the keychain access group, iCloud and Dropbox folders and notifications is unproven (SA/S-5).

## Evidence

- [F3 sections 0, 2.1 to 2.5, 7, 10.2 RT-8](../architecture/decisions/F3-process-topology-install-update.md); [SYSTEM_ARCHITECTURE 3.3, 3.11, 11, SA-D6](../architecture/SYSTEM_ARCHITECTURE.md); [CTO_WORKLOG C-6](../CTO_WORKLOG.md)
- Sparkle: https://sparkle-project.org/documentation/package-updates/ and https://sparkle-project.org/documentation/security-and-reliability/ (package installs always require authorization; read 2026-12-06 per F3 section 5).
- Local `ls -ld`: `/Applications` is group-writable by admin; `/Library/Application Support` and `/Library/LaunchDaemons` are not (F3 section 5, VERIFIED on this Mac).

## Decision

Ship one signed, notarized, stapled `.pkg` that installs and replaces every vault binary together, root-owned, under `/Library/Application Support/<Vault>/`. The owner app lives inside that tree (not in `/Applications`) and is started by a root-owned global LaunchAgent. "Same build" is the packaging rule, not the admission rule (ADR 0007).

## Consequences and accepted compromises

- Each update costs a browser download, an admin password and a Touch ID unlock; agents see `vault_locked` until unlock.
- Community builds without the official Team ID and Developer ID profile cannot meet PD-23; each fork needs its own team (E-6).
- Intel Macs and macOS 14 or earlier are unsupported (E-1, ADR 0031).
- If SA/S-5 fails, the app returns to `/Applications` with a different mitigation for the rename risk; this is a proposed element.

## Revisit conditions

- SA/S-5 fails (app outside `/Applications`): reopen the app location.
- Update friction proves real (owners lag on critical releases): reopen Option B or Option E in a no-argument form with external security review.
- macOS 15 leaves Apple's security-update list: raise the floor.

## Amendment (2026-12-07): no Sparkle (DP-3)

CTO ruling DP-3 drops Sparkle entirely. Where this ADR says Sparkle announces updates (option A), read: the core fetches an Ed25519-signed update manifest, the parser helper parses it, and the app shows the notice (ADR 0041, superseding ADR 0025). Options B and C remain rejected; their Sparkle-specific reasons are kept as the historical record. Spike F3/S6 is retired; the browser-download and quarantine check cited above is carried by TR/SP-36 (IMPLEMENTATION_PLAN 2.3).

## Amendment (2026-12-08, PD-47 no paid Apple account)

Read with ADR 0043. The first release ships one `.pkg` that is ad hoc signed with the hardened runtime and not notarized. Every binary carries an ad hoc signature in place of Developer ID; the hardened runtime, secure timestamp where available, no `get-task-allow`, no DYLD or library-validation exceptions and arm64-only rules stand. The release publishes SHA-256 checksums with the reproducible-build attestations (ADR 0027) and build-from-source steps. macOS blocks the first launch; the install guide tells the owner to download in a browser, check the checksum, and use System Settings, Privacy and Security, Open Anyway once, and never to turn Gatekeeper off.

The single package is also the source of the code directory hashes recorded at install for peer admission (ADR 0006, ADR 0007, spike F1/SP-15). The statement that community builds need the official Team ID and Developer ID profile is void: a fork or build from source is a different app with its own signature, and whether it can reach the genuine app's keys is tested by F1/SP-14 (ADR 0009).
