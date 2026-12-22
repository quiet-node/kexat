# ADR 0049: Core-verified update copy: the installed core checks the update package against the signed manifest before the Installer opens it

## Status

Proposed 2026-12-11. Amends the reading of ADR 0041 (update notices) and SA 3.11 for updates only; ADR 0041 and ADR 0043 carry dated amendments that point here. Pending spike F3/S15 (IMPLEMENTATION_PLAN section 2.3, Group E) and, if only its Gatekeeper criterion fails, PRD OQ-66. Nothing is built for it until this ADR is accepted, and no claim is made until F3/S15 passes. Until then the owner's hand check of the SHA-256 checksum stays the only check in force. Amended 2026-12-11 (see Amendment, which process fetches): the signed manifest is fetched by the courier of ADR 0050 as a job with no secret; the package bytes still come from the owner's browser download through the app; the verification stays in the core. Amended 2026-12-21 (see Amendment, agent-first 0.1 scope; its 0.1 update path was accepted as ADR 0059 item 23 on 2026-12-21, while this ADR stays Proposed): in 0.1 the root step `kexat update <file>` takes the place of the app, and the core-owned copy and the hash check stay in the core.

## Date

2026-12-11

## Context and problem

Since PD-47 (ADR 0043) the release `.pkg` is unsigned (ADR 0043; the binaries in it are ad hoc signed) and not notarized, with no Team ID. ADR 0041 as amended has the core verify the Ed25519 signature on the update manifest, which carries the expected file name, size and SHA-256 checksum (`file_sha256`), and the app tells the owner to check the downloaded file against that checksum before opening it. The core never sees the downloaded file (ADR 0041 amendment of 2026-12-09, "Missing checksum"), so the hand comparison is the only check between a downloaded file and a postinstall that runs as root.

That check reads a file in a folder of the owner's account, such as the download folder, which any process of the owner's account can write. A same-user process, a prompt-injected agent included, can replace the file after the owner's correct checksum check and before the Installer opens it, or between Open Anyway and Install. It can also change the owner's own tools for the check (for example a shell alias for `shasum`). The diligent owner who checks correctly still installs the attacker's package and gives its postinstall root. TM T-107 (Critical, open) and T-119 cover a look-alike file and a swapped release asset; no document named this time-of-check to time-of-use swap. ADR 0043 reads the loss of notarization and Developer ID as a first-launch matter. A Developer ID signature was checked by the Installer when it opened the package, so it bound the publisher identity at the time of use; that the Installer checks it at open time is recalled Apple behaviour and UNVERIFIED in this ADR. Either way, the unsigned package (its binaries are ad hoc signed) has no such binding.

## Requirements and constraints

- PD-24 (the owner downloads the package in a browser no agent drives and opens it), PD-26 and PD-32 (a) (one Installer administrator prompt per install and per update), PD-47 (ad hoc signed, not notarized, no Team ID), PD-04 (locked after an update).
- ADR 0002 (single `.pkg` release train; option E, a root auto-updater, rejected), ADR 0041 (signed manifest, no updater and no installer component of the product's own), ADR 0044 (the app and the core talk only over the local Unix socket; admission through a passed or inherited connection descriptor is refused), ADR 0045 (SHA-256 from `sha2`; no new crate).
- AGENTS.md section 3 rule 3 (never weaken a guard), rule 8 (fail closed on hostile input), rule 9 (process boundaries), section 7.3 (one decoder with caps for every external boundary).
- SEC 11 holds no claim that depends on this until F3/S15 passes.

## Options considered

1. **Keep the owner's hand check as the only check (ADR 0041 as amended):** no new code, but the swap window is open even for an owner who checks correctly, and the check rests on tools in the owner's account.
2. **The app hashes the file the owner picks and compares it with `file_sha256`, then opens the same file:** machine-enforced, but the file still sits in a location the owner's account can write, so the swap between the app's hash and the Installer's read stays open.
3. **The installed core takes a copy of the package into a directory owned by the core account, which the owner account cannot write, hashes its own copy against the signed manifest, and the Installer is opened on that verified copy (chosen).** The owner still downloads the package in a browser (PD-24); the hand check stays as a second check.
4. **The core downloads the package itself from the compiled-in download URL:** removes the owner's download folder from the path, but adds a large new egress from the core and changes how PD-24 reads (the owner no longer downloads the package); rejected for the first release.
5. **The core installs the package (a root auto-updater):** rejected in ADR 0002 (option E) and ADR 0041; unchanged.

## Trade-off analysis

Option 3 moves the check to the file the Installer actually opens and to a place the owner's account cannot change, so a same-user swap after the check no longer reaches the Installer, if the Installer behaves as F3/S15 must show. It keeps the browser download of PD-24, the Installer's own administrator prompt and the rule that the product installs nothing itself. The cost is a new input to the core (the package bytes), a new core-owned directory, and a dependency on Installer and Gatekeeper behaviour that is UNVERIFIED. Option 2 is cheaper but leaves the race in place. Option 4 removes more of the path but adds egress and a PD reading change, which this ADR does not need.

## Security and operational implications

- **Transfer.** When the owner chooses the downloaded file in the Kexat window, the app reads it and sends its bytes to the core over the owner socket, in frames under the existing `kexat-wire` decoder caps (ADR 0044). The file is sent as bytes, not as a descriptor, so the core never opens or reads a file in a folder the owner account can write; ADR 0044 separately refuses admission through a passed or inherited connection descriptor. The total is capped at the size field of the newest verified manifest; more bytes, fewer bytes or a broken transfer fail closed: the copy is deleted and no install is offered. Only the owner face accepts this message; the core accepts it only while a verified manifest names an update newer than the running build.
- **Hash only, never parse.** The core writes the bytes into a fixed directory owned by the core account, which the owner account cannot write, and computes SHA-256 over its own copy with `sha2` (ADR 0045). It sets the quarantine attribute on its copy, so that the copy is meant to meet the same Gatekeeper block as the browser download; whether macOS honours an attribute set this way is UNVERIFIED (F3/S15). It never parses, opens, mounts or runs the package. A mismatch with `file_sha256` fails closed: the copy is deleted and the app says the file does not match the signed notice. Who sent the bytes does not matter: only a package whose hash equals the signed manifest's checksum passes, so a non-genuine sender on an admitted connection (an open case of F1/SP-16) cannot substitute a package.
- **Installer opens the verified copy.** On a match, the core makes the copy readable but not writable by the owner and tells the app; the app opens the Installer on that fixed path, never on the file in the download folder. The core never installs; the owner still types the administrator password into the Installer's own prompt (PD-26, PD-32 (a)).
- **Second check.** The notice still names the expected file name, size and SHA-256 checksum, and the owner still checks them. The hand check becomes a second check, not the only one.
- **Unproven parts, all in F3/S15.** Whether the Installer accepts and opens a package from that directory; whether it reads the file again after the administrator prompt, and from which path; whether every ancestor of the path is unwritable by the owner account; and what Gatekeeper and quarantine do with a copy that the core wrote (it must not silently skip the Open Anyway block that the owner is told to expect, and it must not teach a new override; on recalled Apple behaviour Gatekeeper assesses only files that carry the quarantine attribute, which is why the core sets it). Each is UNVERIFIED. If only the Gatekeeper criterion fails, maintainers decide through PRD OQ-66.
- **Not covered.** The first install: there is no installed core yet, so the first-install check stays manual and a same-user process can swap the file between the check and the open; SEC 11.2 states this. A look-alike package that an agent opens itself, without going through the Kexat window (T-107), and a stolen manifest key that names an attacker's checksum (T-112). A screen-controlling agent (PD-23).
- **Storage.** The copy lives outside the vault generation directories (SA 5.3) and holds no vault data; it is deleted when the core first starts under the newer build or when a newer manifest replaces the notice.

## Evidence

- TM T-107, T-112, T-118, T-119; SEC 9; SA 3.11, 6.17; ADR 0041 amendment of 2026-12-09 ("Missing checksum"); ADR 0043 trade-off analysis.
- Design review 2026-12-11 (platform-4, ops-plan-1; plain ids): the swap after a correct hand check was named by no document. VERIFIED against the documents on 2026-12-11.
- Installer and Gatekeeper behaviour on a package in a directory owned by another account: UNVERIFIED; no primary source fetched. F3/S15 settles it.

## Decision

Proposed: for updates, the installed core verifies the update package against the signed manifest's `file_sha256` on its own copy in a core-owned directory that the owner account cannot write, and the Installer is opened only on that verified copy. The owner's hand check of the checksum stays as a second check. The first install is unchanged and its limit is stated in SEC 11.2.

## Consequences and accepted compromises

- A new input to the core, the package bytes, bounded by the manifest size field, hashed and never parsed; the hostile-input corpus gains oversize, short, broken and mismatching transfers.
- A new core-owned directory in the install layout and a new owner-face message; both are S2 changes.
- The first install keeps the manual check and its swap window, stated in SEC 11.2 and TM T-107.
- If F3/S15 fails, the owner's hand check stays the only check, the swap window stays open for updates too, and this is escalated to maintainers through PRD section 21; no other fallback is pre-approved.

## Revisit conditions

- F3/S15 fails, or a macOS update changes how the Installer or Gatekeeper treats such a copy.
- A paid Apple account restores a Developer ID signature on the package (ADR 0043 revisit).
- The manifest signing key's lifecycle is decided (PRD OQ-54): the core check rests on that key.

## Amendment (2026-12-11): which process fetches

This amendment changes no part of the proposal above except the reading of which process fetches. The proposal stays Proposed and pending F3/S15.

- **The manifest.** The signed update manifest is fetched by the courier of ADR 0050 as a job with no secret (ADR 0041 amendment of 2026-12-11, answering PRD OQ-67). The core verifies its signature as before, so the `file_sha256` this ADR checks against is unchanged.
- **The package.** No Kexat process fetches the package: the owner downloads it in a browser (PD-24), and the app sends its bytes to the core over the owner socket, as above. Option 4 (the core downloads the package) stays rejected, now also because the core has no outbound network reach (PD-59, ADR 0050). A download of the package by the courier is not proposed here and would need its own decision.
- **The verification stays in the core.** The copy in the core-owned directory, the SHA-256 over that copy and the comparison with the signed `file_sha256` all stay in the core. The courier never receives the package and holds no part of the check.

## Amendment (2026-12-21): agent-first 0.1 scope (ADR 0059, Proposed)

ADR 0059 item 23 (PRD OQ-125) proposes the update path for 0.1, which has no Mac app. `kexat update <file>`, a root step: the `kexat` CLI streams the package bytes to the core over the owner socket, which the core serves only to a peer with euid 0 (uid check only; the peer's program is not checked in 0.1) (ADR 0044 amendment of 2026-12-21), which hashes them against the signed manifest's `file_sha256` and writes them to a core-owned directory with mode 0755; the owner opens only that copy in the Installer. The core never parses the package. This is the shape of this ADR without the app: the CLI takes the place of the app, and the core-owned copy, the hash over that copy and the comparison all stay in the core. Spike F3/S15 still gates it, and spike SA/S-15 (ADR 0059 items 18 and 23) also gates the 0.1 update path. The administrator password is needed at install and at every update, not once at install, because every root step runs by absolute path (`/usr/bin/sudo "/Library/Application Support/Kexat/bin/kexat" ...`) from `zsh -f`, followed by `/usr/bin/sudo -k`. Stated limits: a program in the same terminal can pass a root step within the sudo cache timeout without the password (ADR 0059 item 19); anyone who obtains the administrator password, or gets the owner to install a package they altered, reads every secret at once, since there is no Touch ID barrier in 0.1; the first-install swap window stays a stated limit. The original decision stays in force for 0.2, and for 0.1 too until ADR 0059 is accepted and OQ-125 is ruled.
