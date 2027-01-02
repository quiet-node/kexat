# Kexat

A self-hosted secrets vault for macOS, built for AI agents.

Kexat is the agent vault only. The owner keeps their existing password manager for daily use; Kexat holds the secrets that agents need.

## Status

**The design of release 0.1 is complete, and 0.1 is not built yet.** There is only a trial version, Kexat 0.0.1, for made-up secrets only. It saves logins on your Mac, and you use it in Terminal. It has nothing for AI agents and no Touch ID yet: both come later. The repository holds the design documents, the engineering rules and the code of the trial version. Building of release 0.1 may start before all of the design's gate experiments have passed; no real secret goes into Kexat before the experiments that PD-174 (e) of the [PRD](docs/product/PRD.md) lists have passed.

## Install the trial version

Made-up secrets only: the [release page](https://github.com/quiet-node/kexat/releases) lists the protections that are missing. On a Mac with Apple silicon and macOS 15 or later, paste this line into Terminal:

```bash
curl -fsSL https://raw.githubusercontent.com/quiet-node/kexat/main/install.sh | sh
```

Then open a new Terminal window and type `kexat setup`. If it is not found, type `~/.local/bin/kexat setup`.

These are the commands:

- `kexat setup`: make your vault and choose its master password.
- `kexat add`: save a login.
- `kexat list`: show the names and usernames of your logins, without passwords.
- `kexat get <name> [username]`: show the username and password of one login.
- `kexat change <name> [username]`: replace the password of one login, and nothing else.
- `kexat delete <name> [username]`: delete one login.

`change` and `delete` need the username when the login has one.

## Not independently audited, no warranty

This project is not independently audited, comes with no warranty (AGPL-3.0, sections 15 and 16) and is used at the user's own risk.

## Design goals

Kexat is designed so that agents can use a secret without reading it where possible, and so that the owner sets a guard level per secret, with Touch ID approval for the guarded ones.

These are design goals. None is verified yet. The exact claims, each with its limits, and the claims the project does not make are in [section 11 of the security architecture](docs/security/SECURITY_ARCHITECTURE.md). Each claim depends on verification spikes that have not run.

Website login, signup and passkeys are planned for the first release, built last. No claim is made about them until spike SA/S-11 is published.

## Platform and shape

- macOS 15 or later, on Apple silicon with Touch ID.
- A vault that never goes online, a separate courier process that is the only part that goes online, and a small Swift macOS app.

## Where the design lives

- [Product requirements](docs/product/PRD.md)
- [Architecture decision records](docs/adr/README.md)
- [Threat model](docs/security/THREAT_MODEL.md)
- [Engineering rules for contributors and tools](AGENTS.md)

See [SECURITY.md](SECURITY.md) to report a vulnerability and [CONTRIBUTING.md](CONTRIBUTING.md) for contributions.

## Licence

[GNU Affero General Public License, version 3 only](LICENSE) (SPDX `AGPL-3.0-only`).
