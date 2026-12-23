# ADR 0001: Core as a root-installed LaunchDaemon under a namespaced role account

## Status

Accepted 2026-12-07 (decision panel F3, finding F3 RT-7, PD-24). Final unless spikes F3/S1, F3/S3 or F3/S5 fail. Amended 2026-12-08 (PD-47, see Amendment): ad hoc signed, not notarized; no Team ID in the spawn constraint. Amended 2026-12-09 (PD-50, PD-56, see Amendment): Rust core `kexatd` reached over Unix sockets, no Mach services; role account `_kexat`. Amended 2026-12-21 (see Amendment, agent-first 0.1 scope; accepted with ADR 0059 on 2026-12-21): 0.1 has two role accounts, `_kexat` and `_kexat-courier`, and no parser helper account; the core unlocks by itself from a key file at every start.

## Date

2026-12-07

## Context and problem

PD-26 requires the Kexat core to run under its own macOS account so that an agent running as the owner cannot read, change or delete the vault's files. The core must also stay alive when nobody is logged in to the GUI, serve ssh-agent and XPC clients, and come back `locked` after every start (PD-04). The question is how the core is installed and under which identity it runs.

## Requirements and constraints

- PD-26 (separate system account), DEP-11, AC-56: an owner-account program cannot read, change or delete vault files.
- PD-04, FR-40: every start of the core is locked until a fresh Touch ID.
- PD-24: the owner installs a signed, notarized `.pkg` in a browser no agent drives.
- NFR-03: no vendor server. E-1: Apple silicon, macOS 15 or later.
- Constraint from research: `UserName` in a launchd plist applies only in the privileged system domain (R1 F-01), and `SMAppService` approves a launch but does not create accounts (R1 F-02, F-03).

## Options considered

1. **Option A (chosen):** a legacy LaunchDaemon plist in `/Library/LaunchDaemons` with `UserName` and `GroupName` set to a role account created by the package's postinstall script running as root.
2. **Option D, `SMAppService` in-bundle daemon (R1 option II):** the owner drags the app into `/Applications` and approves a bundled daemon in System Settings. A separate root step still has to create the account, and the daemon plist and binary sit in a writable bundle.
3. **Core in the owner's session (LaunchAgent or inside the app):** rejected by decision panel F1 as overturning PD-26.
4. **Generic account name `_vault`:** the original F3 text. Replaced by a namespaced name after F3 RT-7.

## Trade-off analysis

Option A is the only option that gives a root-owned binary and plist, a separate uid, and no per-update dependence on System Settings approval. Option D conflicts with PD-24 and puts the core's launch plist in a writable bundle (F3 RT-4). The cost of A is that the package postinstall runs as root, so the package is root-equivalent and the signing keys are the single point of total compromise (see ADR 0027). A generic `_vault` name risks colliding with, or being pre-created by, another account (F3 RT-7), so the name carries a vendor tag and the package records each account's `GeneratedUID`.

## Security and operational implications

- Core account: `_kexat` (originally `_<vendor>vault`), UID in 450 to 499, hidden, no shell, home `/var/empty`, no password (SA 3.1).
- `SpawnConstraint` pins Team ID and signing identifier; whether launchd honours it for a legacy plist is UNVERIFIED (F3/S5).
- Postinstall keeps an existing account only if its `GeneratedUID` matches the root-owned `.accounts` marker, otherwise it fails with a clear message; it re-chowns `data/` and `run/` on every install to cover Migration Assistant copies (F3 RT-7, SA 3.11).
- Any exit is restarted by launchd and returns `locked` (SA section 8).
- Stated limit (E-5): root or the owner's admin password defeats PD-26.
- Open items: the exact BTM behaviour for a package-installed legacy daemon and the number of admin approvals are UNVERIFIED (F3/S1, F3/S12). Whether Full Disk Access can read the role account's 0600 files is UNVERIFIED (F3/S3, T-01); ADR 0008 keeps the restart lock cryptographic either way.

## Evidence

- Decision panels F3 (process topology, findings RT-4, RT-7) and F1 (rejected options), as summarised in this ADR; spike criteria in [IMPLEMENTATION_PLAN section 2](../architecture/IMPLEMENTATION_PLAN.md).
- [R1 F-01 to F-03, F-07, F-08](../research/tech/R1-macos-isolation-ipc.md); [R6 F-05](../research/tech/R6-stack-supplychain-priorart.md)
- [SYSTEM_ARCHITECTURE 3.1, 3.11, 11](../architecture/SYSTEM_ARCHITECTURE.md); [PRD PD-24](../product/PRD.md)
- Local `sysadminctl` usage text on macOS 27.0.1 (role accounts need a `_` prefix and UID 450 to 499), read 2026-12-06. `sysadminctl -roleAccount` behaviour under Installer is UNVERIFIED (F3/S1).
- `man launchd.plist`, primary reference for `UserName` and `SpawnConstraint` (VERIFIED (local) per R1).

## Decision

The core `kexatd` is installed by the signed, notarized `.pkg` as a legacy LaunchDaemon (`/Library/LaunchDaemons/<id>.kexatd.plist`) running as the namespaced role account `_kexat`, with `KeepAlive`, three `MachServices` (ADR 0006) and a `SpawnConstraint`. The postinstall script creates or validates the account and applies the `GeneratedUID` marker rule. `SMAppService` is not used.

## Consequences and accepted compromises

- Every install and update needs an administrator password (see ADR 0025 for the phishing controls). PD-26's "one administrator approval" holds for install only.
- Admin owners weaken the boundary; documentation recommends a standard-user owner with a separate admin account, as an option.
- The admin group can rename entries in `/Applications` (denial of service); this is one reason the app lives in the root-owned tree (ADR 0002).
- Migration Assistant copies of `data/` cannot unlock (slot D is bound to the old Secure Enclave) and fall into restore (F3/S2).

## Revisit conditions

- F3/S1 shows more than one approval or a Background Items toggle that defeats the flow, or Apple deprecates or gates legacy LaunchDaemon plists: reconsider `SMAppService` and raise the PD-26 wording in PRD section 21.
- F3/S3 shows Full Disk Access reads the role account's files: no topology change; ADR 0008 already makes the restart lock cryptographic.
- Multiple users (NFR-06): the enrolled owner uid becomes a mapping from uid to vault.

## Amendment (2026-12-08, PD-47 no paid Apple account)

Read with ADR 0043. In the first release the `.pkg` is ad hoc signed with the hardened runtime and not notarized, and no Team ID exists. The statements above that the `.pkg` is notarized, and that `SpawnConstraint` pins a Team ID, no longer hold. The `SpawnConstraint` pins the signing identifier and, if spike F1/SP-15 shows it works, the code directory hash recorded at install from the single package (ADR 0002). Whether launchd honours a `SpawnConstraint` for an ad hoc signed legacy plist is UNVERIFIED (F3/S5, F1/SP-15). If F1/SP-15 fails, dependent work stops and the maintainers choose between paying and a stated weaker guard (ADR 0043).

## Amendment (2026-12-09, PD-50, PD-56)

Read with ADR 0044 and PRD PD-56. The core is the Rust daemon `kexatd`, installed as described above under the role account `_kexat` (the namespaced name this ADR asked for). It no longer vends Mach services: "three `MachServices` (ADR 0006)" in the Decision is replaced by the core's Unix-socket listeners (ADR 0044; paths in SA 4.1), so the plist carries `KeepAlive` and the `SpawnConstraint` but no `MachServices` key. Spike F1/SP-15 named in the PD-47 amendment is replaced by F1/SP-16 (ADR 0044), which covers peer admission over the socket only. Whether launchd honours a `SpawnConstraint` that pins the code directory hash of an ad hoc signed legacy daemon stays with F3/S5; no spike now carries the code directory hash part of the former F1/SP-15 for launchd, and it stays open until a spike in [IMPLEMENTATION_PLAN section 2](../architecture/IMPLEMENTATION_PLAN.md) names it. The account, install and restart rules above are unchanged.

## Amendment (2026-12-21): agent-first 0.1 scope (ADR 0059, Proposed)

ADR 0059 item 12 (PRD OQ-124) proposes that 0.1 has two role accounts, the vault `_kexat` and the courier `_kexat-courier`, with no parser helper account. Item 2 (OQ-116) proposes that the core unlocks by itself at boot and after every restart, crash and update, from a key file of mode 0600 owned by `_kexat`, kept in the generation directory `g<n>/` in place of `slot_d.bin`, so it is readable by `_kexat` and, as any file is, by root. The account, install and restart rules above otherwise stay as written. The original decision stays in force for 0.2, and for 0.1 too until ADR 0059 is accepted and OQ-116 and OQ-124 are ruled.
