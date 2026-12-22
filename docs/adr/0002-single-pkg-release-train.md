# ADR 0002: Single release train: signed notarized .pkg, everything root-owned, app outside /Applications

## Status

Accepted 2026-12-07 (decision panel F3, finding F3 RT-8, PD-24). Install location of the app proposed (SA-D6); pending spike SA/S-5. Amended 2026-12-07 (DP-3, ADR 0041: no Sparkle, see Amendment). Amended 2026-12-08 (PD-47, see Amendment): ad hoc signed, not notarized. Amended 2026-12-09 (PD-48, PD-50, PD-56, see Amendment): binary set and names. Amended 2026-12-11 (see Amendment, the courier and the browser bridge in the package): the courier's binary, LaunchDaemon and role account, and the native messaging host with its system-wide manifest, ship in the package; the extension does not. Amended 2026-12-12 (see Amendment, ADR 0050 and ADR 0052 accepted): ADR 0050 and ADR 0052 accepted (PRD PD-93), keeping their pending conditions; accepted with them: the amendment of 2026-12-11 "the courier and the browser bridge in the package". Amended 2026-12-21 (see Amendment, agent-first 0.1 scope; accepted with ADR 0059 on 2026-12-21): the 0.1 package installs no owner app, and its only LaunchAgent runs the `kexat` backup copier; the administrator password is needed at install and at every update.

## Date

2026-12-07

## Context and problem

Kexat ships a core, a parser helper, an agent-facing binary, a native messaging host and an owner app. They need a install and replacement mechanism that keeps the core root-owned (ADR 0001), keeps peers consistent, and does not give an owner-account agent a writable place from which root-run or owner-run code is launched.

## Requirements and constraints

- PD-24: the owner downloads a signed, notarized `.pkg` in a browser and opens it; no pipe-to-shell.
- PD-26, DEP-10, DEP-11, AC-55, AC-56; PD-04 (restart after update locks Kexat).
- F3 RT-8: the owner app is the one plant point if it sits where the admin group can rename it.

## Options considered

1. **Option A (chosen):** one train, one `.pkg`, everything root-owned, same `CFBundleVersion` per release. Sparkle announces only (ADR 0025).
2. **Option B, split train:** Sparkle updates an owner-writable app; core and tools update by `.pkg`. Needs a record of the highest app build ever seen and gives version skew.
3. **Option C, Sparkle installs the `.pkg`:** Sparkle's privileged installer runs; its 2.9.5 and earlier installer advisories (GHSA-3x7w, GHSA-4v99) and replay downgrade (GHSA-gcjm) make it a root attack surface.
4. **Option D, `SMAppService` bundle** (see ADR 0001) and **Option E, root auto-updater** (takes paths from the owner account; rejected, revisit only in a no-argument form).

## Trade-off analysis

Option A has the smallest root attack surface and a single, auditable install path. It costs the owner a browser download, an administrator password and a Touch ID unlock on every update, and patch latency depends on the owner. Option B removes the admin prompt but leaves the security-critical approval app in an owner-writable location, which defeats the point of PD-23. F3 RT-8 showed that placing the app in `/Applications` is still weak because the admin group can rename entries there and a root-owned LaunchAgent would launch whatever sits at the path; SA-D6 therefore puts the app inside the root-owned install root. That departs from the first F3 text (app in `/Applications`) and is a proposed sub-decision.

## Security and operational implications

- Install root `/Library/Application Support/Kexat/` root:wheel 0755; binaries `bin/kexatd`, `bin/kexat-parse`, `bin/kexat`, `bin/vault-nmhost`, `bin/age`, and `Kexat.app`, all root:wheel (SA section 11; the binary set is amended below).
- Every binary: Developer ID, hardened runtime, secure timestamp, no `get-task-allow`, no DYLD or library-validation exceptions, arm64 only.
- Postinstall order: accounts, tree and modes, plists, `launchctl bootout` then `bootstrap` for both daemons, kick the owner's LaunchAgent. It never raises another admin prompt (F3 RT-4).
- A curl download carries no quarantine, so Gatekeeper may not assess it; the install guide requires a browser download (spike F3/S6).
- Open: whether the app works from outside `/Applications` with the keychain access group, iCloud and Dropbox folders and notifications is unproven (SA/S-5).

## Evidence

- Decision panel F3 (process topology, finding RT-8), as summarised in this ADR; [SYSTEM_ARCHITECTURE 3.3, 3.11, 11, SA-D6](../architecture/SYSTEM_ARCHITECTURE.md); [PRD PD-24](../product/PRD.md)
- Sparkle: https://sparkle-project.org/documentation/package-updates/ and https://sparkle-project.org/documentation/security-and-reliability/ (package installs always require authorization; read 2026-12-06).
- Local `ls -ld`: `/Applications` is group-writable by admin; `/Library/Application Support` and `/Library/LaunchDaemons` are not (VERIFIED with `ls -ld` on a local Mac, checked before 2026-12-07).

## Decision

Ship one signed, notarized, stapled `.pkg` that installs and replaces every Kexat binary together, root-owned, under `/Library/Application Support/Kexat/`. The owner app lives inside that tree (not in `/Applications`) and is started by a root-owned global LaunchAgent. "Same build" is the packaging rule, not the admission rule (ADR 0007).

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

Decision point DP-3 (ADR 0041) drops Sparkle entirely. Where this ADR says Sparkle announces updates (option A), read: the core fetches an Ed25519-signed update manifest, the parser helper parses it, and the app shows the notice (ADR 0041, superseding ADR 0025). Options B and C remain rejected; their Sparkle-specific reasons are kept as the historical record. Spike F3/S6 is retired; the browser-download and quarantine check cited above is carried by TR/SP-36 (IMPLEMENTATION_PLAN 2.3).

## Amendment (2026-12-08, PD-47 no paid Apple account)

Read with ADR 0043. The first release ships one `.pkg` that is ad hoc signed with the hardened runtime and not notarized. Every binary carries an ad hoc signature in place of Developer ID; the hardened runtime, secure timestamp where available, no `get-task-allow`, no DYLD or library-validation exceptions and arm64-only rules stand. The release publishes SHA-256 checksums with the reproducible-build attestations (ADR 0027) and build-from-source steps. macOS blocks the first launch; the install guide tells the owner to download in a browser, check the checksum, and use System Settings, Privacy and Security, Open Anyway once, and never to turn Gatekeeper off.

The single package is also the source of the code directory hashes recorded at install for peer admission (ADR 0006, ADR 0007, spike F1/SP-15). The statement that community builds need the official Team ID and Developer ID profile is void: a fork or build from source is a different app with its own signature, and whether it can reach the genuine app's keys is tested by F1/SP-14 (ADR 0009).

## Amendment (2026-12-09, PD-48, PD-50, PD-56)

Read with ADR 0044, ADR 0045 and ADR 0046. The single package now installs `bin/kexatd`, `bin/kexat-parse` and `bin/kexat` (Rust, ad hoc signed command-line tools) and `Kexat.app` (Swift). `bin/vault-nmhost` is not shipped: the browser extension and its native messaging host are out of the first release (PD-48, ADR 0046) and stay on the roadmap. `bin/age` is not shipped: backups use the `age` crate inside the core, and the pinned Go reference binary is used only as a test cross-check (ADR 0045, ADR 0015 amendment). The one-train, root-owned, same-build packaging rule and the install location are unchanged. The code directory hashes recorded at install from the single package now feed peer admission over the local socket (ADR 0044, spike F1/SP-16, which replaces F1/SP-15). How a build number is bound to an ad hoc signed command-line tool, for the version rules of ADR 0007, is decided with F1/SP-16 at M0.

## Amendment (2026-12-11): the courier and the browser bridge in the package

- **The courier (ADR 0050, proposed 2026-12-11).** The package also installs the courier: a Rust binary, ad hoc signed and root-owned like the others, with its own LaunchDaemon and its own role account (name recommended in ADR 0050, for example `_kexat-courier`).
- **The browser bridge (ADR 0052, proposed 2026-12-11, built last).** Once the website work ships, the package installs the native messaging host and its Chrome manifest, both root-owned, in the system-wide location (technical lead's ruling, recorded as PRD PD-78, which maintainers may revisit). The amendment of 2026-12-09 that leaves out `bin/vault-nmhost` is read through this: the Swift `vault-nmhost` of the XPC design is not shipped; the host of ADR 0052 (recommended there: a small Rust binary, name set with the fill work) is.
- **The extension is not in the package.** Owners load it unpacked from the source tree (PD-65 (b)), with the stated limit of ADR 0052 that its files can be changed by programs of the owner account.
- **Update notices.** Where the amendment of 2026-12-07 says the core fetches the signed manifest, read: the courier fetches it for the core as a job with no secret (ADR 0041 amendment of 2026-12-11).

## Amendment (2026-12-12): ADR 0050 and ADR 0052 accepted

- On 2026-12-12 the maintainers accepted ADR 0050 and ADR 0052 (PRD PD-93), each keeping its pending conditions (its spikes, or design-only status, or open questions). Accepted with them, as tied to them: the amendment of 2026-12-11 "the courier and the browser bridge in the package" above; nothing in it that depends on a spike is claimed until it passes. Every other amendment above keeps its own status.

## Amendment (2026-12-21): agent-first 0.1 scope (ADR 0059, Proposed)

ADR 0059 item 13 (PRD OQ-125) proposes that 0.1 has no Swift app, so the 0.1 package installs no owner app and no LaunchAgent for it, and the owner uses the `kexat` command in a terminal. Item 12 (OQ-124) proposes that the install is run once in the owner's terminal with the administrator password typed by the owner. The single signed package, root ownership and the release train are not changed. The original decision stays in force for 0.2 and later, and for 0.1 too until ADR 0059 is accepted and OQ-124 and OQ-125 are ruled.

ADR 0059 item 21 (PRD OQ-128) proposes one exception to the reading "no LaunchAgent in 0.1" above. The 0.1 backup copier is the `kexat` binary run as a LaunchAgent in the owner's session. Its plist is root-owned in `/Library/LaunchAgents`, so an agent cannot edit it, and it launches the root-owned `kexat` binary of the install root, never a path an owner-account program can rewrite (the weakness named in F3 RT-8 above). It handles ciphertext only. The package installs this plist and no other LaunchAgent; the app's LaunchAgent stays absent in 0.1. Spike SA/S-14 gates it (PRD OQ-129). Item 19 (OQ-118, OQ-125) proposes that the root install step, where the owner types the administrator password, is the one owner discriminator in 0.1: setup, restore, update, `verify_backup`, uninstall, remove-everything, the backup place and the write-limit values run only from the root install or uninstall tool. Item 23 (OQ-125) proposes that the administrator password is needed at install and at every update, not once at install; this corrects the wording of the amendment above that the install needs it once. The original decision stays in force for 0.2, and for 0.1 too until ADR 0059 is accepted and OQ-118, OQ-125, OQ-128 and OQ-129 are ruled.
