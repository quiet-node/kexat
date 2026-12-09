# ADR 0041: Update notices from a core-fetched, Ed25519-signed manifest; no Sparkle

## Status

Accepted (CTO ruling DP-3, 2026-12-07; IND-08, FND-08). Supersedes ADR 0025. Amended 2026-12-08 (PD-47, see Amendment): checksum replaces Team ID in the notice; not notarized.

## Date

2026-12-07

## Context and problem

ADR 0025 kept Sparkle inside the owner app to announce updates, with its installer components stripped and a core-fetched signed manifest as the fallback (SA-D8). Two problems remained. Sparkle parsed its XML feed inside the app that can use the Secure Enclave approval keys, and whether it checks the feed signature before parsing was UNVERIFIED (FND-08, T-112). Proving that `Autoupdate`, `Updater.app` and Sparkle's XPC services were absent needed spike F3/S6, and Sparkle's root-installer advisories (versions below 2.9.6, and a 2026 `.pkg` replay advisory) made it a dependency to watch for a component the product never uses to install. The independent review asked for the manifest to become the primary path (IND-08). The CTO ruled at DP-3 to drop Sparkle entirely.

## Requirements and constraints

- PD-24, PD-26, DEP-10, DEP-11, AC-38, AC-55, AC-56; PD-04; C-6; F3 RT-4 (high), RT-5, RT-9.
- F2 parsing rule as scoped by DP-1: every hand-written parser of agent- or upstream-supplied structured data, the update manifest included, runs in the parser helper.

## Options considered

1. **Core fetches a small Ed25519-signed manifest from one fixed URL, verifies the signature over the raw bytes, has the helper parse it, and pushes the notice to the app (chosen, DP-3).**
2. **Sparkle in the app, informational only, installer components stripped (ADR 0025, now superseded):** vetted feed client, but an XML parser in the process that can use the approval keys and a third-party dependency with root-installer history.
3. **The app fetches the signed manifest (IND-08 variant):** keeps the network fetch and the parser input in the app that holds the Secure Enclave key access.
4. **Sparkle installs the `.pkg` (option C), split train (option B), root auto-updater (option E):** rejected in ADR 0002 and ADR 0025; unchanged.

## Trade-off analysis

Option 1 removes a dependency, the app's only network fetch, and the in-app feed parser. The bytes are authenticated before any code interprets them, and the interpretation runs in the helper, so a forged or malformed manifest never reaches a parser in the core or the app. The cost is a small amount of project-owned code (fetch, fixed-offset split, signature check, high-water mark, notice) that Sparkle used to provide. Option 3 keeps hostile input next to the approval keys for no gain.

## Security and operational implications

- **Fetch.** The core fetches one fixed HTTPS URL compiled into the core, at start and then about once a day, with URLSession (system TLS and HTTP framing, allowed in the core by DP-1). No cookies, no cache, no redirect to another host, a response cap of a few KiB and a per-request deadline. The request carries no vault id, count or other vault data (AC-38).
- **Signature first.** The response is a fixed-length Ed25519 signature followed by the manifest bytes. The core splits it at the fixed offset and verifies the signature with CryptoKit against the public key compiled into the core, over the raw manifest bytes, before anything parses them. A failed check discards the bytes and logs an operational event; nothing reaches the helper or the app.
- **Parse in the helper.** Only verified bytes go to the helper's `manifest` job, which returns fixed fields: format version, build number, issue time, security flag, expected file name and size. The core re-checks by comparison only: the build is newer than the running build and not older than the newest build accepted before; the issue time is not older than the newest one accepted before; the file name equals the name the core builds from the build number, byte for byte.
- **Notice.** The core pushes `notice{kind: update_available}` with those fields to the app. The app renders it from a fixed template, never shows or opens a URL from the manifest, and opens the download page compiled into the app. Each notice names the expected file name, size and signer Team ID (compiled into the app) and tells the owner to type the administrator password only after opening the Installer's lock icon and seeing `<TEAMID>`. Security releases are marked as such. The product never raises any other admin prompt; non-security changes are batched so prompts stay rare (F3 RT-4, carried over from ADR 0025).
- **Freshness.** The vault window warns when the newest valid manifest is older than 45 days, and the core never accepts a manifest older than the last one accepted (F3 RT-9, carried over from ADR 0025).
- **Key.** The manifest signing key is an Ed25519 key held offline on the release Mac with the other release keys (ADR 0027). Changing it ships in a signed `.pkg`.
- **Downgrade.** Unchanged: ADR 0007 floors; an older core relocks after unlock; the manifest high-water mark stops a replayed older notice.

## Evidence

- [CTO_WORKLOG, CTO rulings on blueprint decision points, DP-1 and DP-3](../CTO_WORKLOG.md); [review/independent.md IND-08](../architecture/review/independent.md); [DESIGN_REVIEW 2.4, FND-08](../architecture/DESIGN_REVIEW.md).
- [F3 sections 10.2 RT-4, RT-5, 10.3 RT-9](../architecture/decisions/F3-process-topology-install-update.md) (the RT-5 alternative is this design); [SYSTEM_ARCHITECTURE 3.11, 4.3, 6.17](../architecture/SYSTEM_ARCHITECTURE.md); [SECURITY_ARCHITECTURE 9](../security/SECURITY_ARCHITECTURE.md).
- Sparkle advisories GHSA-3x7w, GHSA-4v99 (fixed 2.9.6), GHSA-gcjm (fixed 2.11) per F3 section 5 and TECHNICAL_RESEARCH section 2; not re-fetched in this task.

## Decision

Do not ship Sparkle. The core fetches a small Ed25519-signed update manifest from one fixed URL, verifies the signature over the raw bytes before anything parses it, has the parser helper parse it, and pushes an informational notice to the app. Every update remains a signed, notarized `.pkg` the owner downloads from the compiled-in download page and installs through the macOS Installer after verifying `<TEAMID>`.

## Consequences and accepted compromises

- Every update costs the owner an admin password; patch latency depends on the owner (unchanged).
- A screen-controlling agent can still click through a fake installer (PD-23 caveat, unchanged).
- A frozen or blocked manifest host can hide a security release for up to 45 days before the warning (unchanged).
- The core makes one outbound request to a project-run host; the network allowlist test (RG-13) names it.
- Spike F3/S6 is retired; its ID is not reused.

## Revisit conditions

- The manifest signing key is compromised or must be rotated outside a release.
- Update friction or the phishing risk is measured as real: reopen option E only in a no-argument form with external review (as ADR 0025).

## Amendment (2026-12-08, PD-47 no paid Apple account)

Read with ADR 0043. Every update stays an Ed25519 signed manifest and a `.pkg` the owner downloads from the compiled-in download page and installs through the macOS Installer, but the `.pkg` is ad hoc signed and not notarized, with no Team ID. The notice no longer names a signer Team ID and no longer tells the owner to look for `<TEAMID>` in the Installer. The manifest gains one fixed field, `file_sha256` (32 bytes), parsed by the helper under the same caps and typed errors as the other fields; the notice names the expected file name, size and SHA-256 checksum, and the owner checks the downloaded file against it before opening it. This is an S2 change to a parser of external bytes: the hostile-input corpus and the TM rows are updated with it. After install, the installer-recorded code directory hash pinned for peer admission (spike F1/SP-15) replaces any Developer ID or Team ID check on the updated binaries. The owner opens the update once through Open Anyway if macOS blocks it, and is told never to turn Gatekeeper off.
