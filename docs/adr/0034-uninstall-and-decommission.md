# ADR 0034: Uninstall and decommission: root-owned uninstall tool with keep-data and remove-everything modes

## Status

Accepted 2026-12-07 (design review OPE-01). PRD acceptance criterion: accepted 2026-12-07 (PD-41; FR-50, AC-60). Amended 2026-12-07 (PD-41, see Amendment). Amended 2026-12-09 (PD-48, PD-50, see Amendment): tool name `kexat-uninstall`; no extension or native messaging manifests in the first release. Pending a CI virtual-machine test of install, uninstall and re-install (SA/S-8). Amended 2026-12-11 (see Amendment, courier and browser bridge): the uninstall tool also removes the courier and the native messaging host and manifest; the app tells the owner to remove the unpacked extension. Amended 2026-12-12 (see Amendment, ADR 0050 and ADR 0052 accepted): ADR 0050 and ADR 0052 accepted (PRD PD-93), keeping their pending conditions; accepted with them: the amendment of 2026-12-11 "courier and browser bridge". Amended 2026-12-21 (see Amendment, agent-first 0.1 scope; accepted with ADR 0059 on 2026-12-21): no Mac app and no Touch ID confirmation in 0.1; remove-everything runs only from the root uninstall tool, with the administrator password typed by the owner.

## Date

2026-12-07

## Context and problem

The install leaves root-owned LaunchDaemons and a LaunchAgent, two hidden role accounts, a core-owned `data/` directory the owner cannot delete by design (PD-26, DEP-11, AC-56), Secure Enclave keys in the owner's keychain, per-browser native messaging manifests the app repairs at launch, MCP client registrations and a browser extension. A macOS `.pkg` has no native uninstall. Without a designed flow the owner cannot remove the product without root, deleting the app does nothing because the daemons are `KeepAlive`, leftover role accounts with stale `GeneratedUID` markers break the next install (F3 RT-7), and the owner has no way to dispose of a vault they no longer want.

## Requirements and constraints

- PD-06 (removing data needs Touch ID), PD-15 and FR-47 (no secure-deletion promise), PD-24, PD-26, DEP-11, AC-56; OPE-01 (high).
- No agent-reachable path may start an uninstall or name what it removes.

## Options considered

1. **Root-owned uninstall tool shipped in the `.pkg`, two owner-chosen modes, app clean-up first (chosen).**
2. **Documented manual steps:** error-prone, needs many root commands, leaves accounts behind.
3. **Separate signed uninstall `.pkg` only:** works, but needs a second download and still needs the app-side clean-up; kept as an equivalent way to run the same tool.

## Trade-off analysis

One root-owned tool with no path arguments keeps the root surface small and matches the install path (one administrator prompt). Two modes cover the two real needs: reinstall or move on while keeping the vault, and dispose of the vault. Removing the key material first means the remaining ciphertext cannot be opened on this Mac even if the SSD keeps deleted blocks, which is the honest substitute for secure deletion.

## Security and operational implications

- `bin/kexat-uninstall` is root-owned and run by the owner with `sudo`, using the exact command the Kexat window shows: one administrator prompt, only the two flags `--keep-data` and `--remove-everything`, no flag that names a path, nothing an agent can parameterise. It refuses `--remove-everything` unless the core has completed the crypto-erase or `data/` no longer holds a `CURRENT` (SA 6.19).
- **Keep data:** removes daemons, plists, the app and helper binaries; keeps `data/`, the `.accounts` marker and both role accounts so a re-install finds the vault, locked.
- **Remove everything:** first confirmed in the Kexat window as the owner action `uninstall_remove_all` with Touch ID, whose statement names the vault id and this mode (SEC 4.4). The core deletes the key slots (`slot_d.bin`, `slot_l.bin`) and the app deletes the Secure Enclave keys before any file removal (crypto-erase), then the tool removes `data/`, `.accounts`, both role accounts, plists and package receipts (`pkgutil --forget`). The confirmation states plainly that cloud and drive backups remain and stay readable with the recovery key.
- Before the root step the app (not root) removes its Secure Enclave keys (remove-everything only), native messaging manifests and MCP registrations, and shows a checklist of anything it could not remove (for example the extension in each browser).
- A clean re-install after either mode must succeed; this is a release-gate test.

## Evidence

- Design review concerns OPE-01, OPE-06 and F3 red-team finding RT-7 (plain ids; open concerns in [RISK_REGISTER](../architecture/RISK_REGISTER.md)); [SYSTEM_ARCHITECTURE SA-D15](../architecture/SYSTEM_ARCHITECTURE.md).

## Decision

Ship a root-owned `kexat-uninstall` tool in the package with keep-data and remove-everything modes. Remove-everything is confirmed with Touch ID and crypto-erases the key material first. The app removes its owner-account artefacts before the root step and lists what it could not remove.

## Consequences and accepted compromises

- Uninstall costs one administrator prompt, like install.
- Backups outside the Mac are not touched; the owner deletes them themselves.
- The product still makes no secure-deletion claim (PD-15); crypto-erase is the stated substitute.
- New acceptance criterion needed in the PRD (proposed AC-60): after uninstall no Kexat process, plist, role account or keychain key remains, and a clean re-install succeeds.

## Revisit conditions

- macOS gains a supported uninstall mechanism for packages.
- The CI virtual-machine test shows role-account removal is unreliable.

## Amendment (2026-12-07, PD-41)

On 2026-12-07 PRD OQ-43 was decided as PRD PD-41, which adds FR-50 and AC-60 for uninstall and FR-51 and AC-61 for the opt-in local diagnostics export. The proposed AC-60 in the consequences above is now in the PRD. The T2 install, uninstall and re-install test (SA/S-8) is still pending.

## Amendment (2026-12-09, PD-48, PD-50)

- **Names (PD-50, PD-56).** The tool is `kexat-uninstall` and the window is the Kexat window; the earlier `vault-uninstall` and vault-window names are replaced in place. The daemon is `kexatd` and the role accounts carry the `_kexat` prefix (ADR 0044). The two flags, the single administrator prompt and the refusal rule for `--remove-everything` are unchanged.
- **No extension (PD-48, ADR 0046).** The first release installs no browser extension and no native messaging host, so there are no per-browser native messaging manifests to remove and no extension to list in the checklist. Before the root step the app removes its Secure Enclave keys (remove-everything only) and the MCP registrations, and lists anything it could not remove.
- **Runtime (PD-50).** The crypto-erase is unchanged: the Rust core deletes the key slots and the Swift app deletes the Secure Enclave keys before any file is removed. The Touch ID confirmation of `uninstall_remove_all` reaches the core over the local Unix socket of ADR 0044 instead of XPC.

## Amendment (2026-12-11): courier and browser bridge

- The uninstall tool also removes the courier's LaunchDaemon and binary, and with `--remove-everything` its role account; Keep data keeps the courier role account with the others (ADR 0050). Where the text above says both role accounts, read the three role accounts. It also removes, once the website work ships, the native messaging host and its system-wide manifest, both root-owned and installed by the package (ADR 0052; technical lead's ruling, recorded as PRD PD-78, which maintainers may revisit). The app's checklist tells the owner to remove the unpacked Kexat extension from Chrome, which the tool cannot remove. The "No extension" item of the amendment of 2026-12-09 is read through this.

## Amendment (2026-12-12): ADR 0050 and ADR 0052 accepted

- On 2026-12-12 the maintainers accepted ADR 0050 and ADR 0052 (PRD PD-93), each keeping its pending conditions (its spikes, or design-only status, or open questions). Accepted with them, as tied to them: the amendment of 2026-12-11 "courier and browser bridge" above; nothing in it that depends on a spike is claimed until it passes. Every other amendment above keeps its own status.

## Amendment (2026-12-21): agent-first 0.1 scope (ADR 0059, Proposed)

ADR 0059 items 13 and 17 (PRD OQ-115, OQ-125) propose that 0.1 has no Mac app and no Touch ID, so the Touch ID confirmation of remove-everything and the app's removal of its own artefacts are not part of 0.1. In 0.1 the owner can stop the vault service as administrator, or uninstall; this is an available action, not a claimed containment control (SEC 11.3). The original decision stays in force for 0.2, and for 0.1 too until ADR 0059 is accepted and OQ-115 and OQ-125 are ruled.

Remove-everything in 0.1. ADR 0059 item 19 (PRD OQ-125) sets that remove-everything runs only from the root uninstall tool, with the administrator password the owner types in person, by absolute path (`/usr/bin/sudo "/Library/Application Support/Kexat/bin/kexat-uninstall" --remove-everything` from `zsh -f`, followed by `/usr/bin/sudo -k`). It is not an agent command and has no Touch ID confirmation; the Touch ID confirmation returns in 0.2. Restore from a backup runs only from the root install tool in the same way (`/usr/bin/sudo "/Library/Application Support/Kexat/bin/kexat" ...`).
