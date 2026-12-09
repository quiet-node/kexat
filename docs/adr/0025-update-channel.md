# ADR 0025: Update channel: Sparkle informational only, stripped, compiled-in URL, admin-prompt anti-phishing

## Status

Superseded by [ADR 0041](0041-update-notice-signed-manifest.md) (DP-3, 2026-12-07). Previously: accepted (F3 decision panel, F3 RT-4, RT-5, RT-9), stripping and fallback proposed (SA-D8), pending spike F3/S6, which is now retired. Amended 2026-12-08 (PD-47, see Amendment): Team ID and notarization text void. Amended 2026-12-09 (PD-50, see Amendment).

## Date

2026-12-07

## Context and problem

Updates must reach owners, but a root-owned core cannot be updated by an owner-account updater without a path for an agent to inject code. Sparkle's privileged installer has had high-severity advisories. Each update asks for an administrator password in the macOS Installer, which F3 RT-4 identified as a root-phishing channel: an agent can open an attacker-signed `.pkg` right after the genuine notice.

## Requirements and constraints

- PD-24, PD-26, DEP-10, DEP-11, AC-55, AC-56; PD-04; F3 RT-4 (high), RT-5, RT-9.

## Options considered

1. **Sparkle announces only; every update is a `.pkg` installed through the macOS Installer (chosen).**
2. **Sparkle installs the `.pkg` (option C):** privileged installer process runs; advisories GHSA-3x7w and GHSA-4v99 (fixed 2.9.6), GHSA-gcjm (replay downgrade, fixed 2.11).
3. **Split train with Sparkle updating an owner-writable app (option B)** and **root auto-updater (option E):** see ADR 0002.
4. **Drop Sparkle for a core-fetched signed manifest** (SA-D8 fallback): core fetches a small manifest from a fixed URL, verifies an Ed25519 signature with CryptoKit and pushes "build X available" to the app.

## Trade-off analysis

Keeping Sparkle gives a vetted feed client and freshness UI without its installer, but only if its `Autoupdate`, `Updater.app` and XPC services can be stripped and shown absent (F3/S6). The core-fetched manifest is the decided fallback. The anti-phishing controls cannot stop a screen-controlling agent; they reduce the "agent opens a fake pkg" path.

## Security and operational implications

- Sparkle 2.10.1 or later (2.11 when stable): informational items only (`<sparkle:informationalUpdate>`), `SURequireSignedFeed`, `SUVerifyUpdateBeforeExtraction`, EdDSA key offline, `SURequireFeedBundleIdentifier` from 2.11. Whether `SURequireSignedFeed` covers informational items with no enclosure, and whether the feed signature is verified before XML parsing, are UNVERIFIED (F3/S6).
- The app ignores every URL in the feed and opens a download page compiled into the app. Each notice names the expected file name, size and signer Team ID and tells the owner to type the administrator password only after opening the Installer's lock icon and seeing `<TEAMID>`. The product never raises any other admin prompt; non-security changes are batched so prompts stay rare.
- The app warns when the newest signed feed item is older than 45 days and never accepts a feed older than the last one seen.
- Whether informational and critical flags combine is UNVERIFIED.
- Downgrade: ADR 0007 floors; older core relocks after unlock.

## Evidence

- F3 red-team findings RT-4, RT-5, RT-9 (plain ids; spike criteria in [IMPLEMENTATION_PLAN section 2](../architecture/IMPLEMENTATION_PLAN.md)); [R6 F-12, V-10, V-12](../research/tech/R6-stack-supplychain-priorart.md); [SYSTEM_ARCHITECTURE 3.11, 6.17, SA-D8](../architecture/SYSTEM_ARCHITECTURE.md); [SECURITY_ARCHITECTURE 9](../security/SECURITY_ARCHITECTURE.md)
- Sparkle: https://sparkle-project.org/documentation/publishing/ (informational updates; critical updates cannot be skipped), https://sparkle-project.org/documentation/package-updates/ (read 2026-12-06 for the F3 panel).
- Advisories: GHSA-3x7w, GHSA-4v99 (fixed 2.9.6), GHSA-gcjm (2.11), VERIFIED 2026-12-06 for the F3 panel; not re-fetched since.

## Decision

Use Sparkle only to announce updates from an EdDSA-signed feed, strip its installer components from the shipped framework (proven by F3/S6, else use the signed-manifest fallback), compile in the download page URL, and ship every update as a signed, notarized `.pkg` the owner installs through the macOS Installer after verifying `<TEAMID>`.

## Consequences and accepted compromises

- Every update costs the owner an admin password; patch latency depends on the owner.
- A screen-controlling agent can still click through (PD-23 caveat).
- Feed freeze can hide a critical release for up to 45 days before the warning.

## Revisit conditions

- F3/S6 fails: core-fetched signed manifest.
- Update friction or the phishing risk is measured as real: reopen Option E only in a no-argument form with external review.
- Any new Sparkle advisory affecting feed parsing or informational updates.

## Amendment (2026-12-07): superseded by ADR 0041

DP-3 (IND-08, FND-08), held by ADR 0041, drops Sparkle entirely. Option 4 above, the core-fetched signed manifest, becomes the only update-notice path, with the signature verified over the raw bytes in the core and the manifest parsed in the parser helper (DP-1, ADR 0004 amendment). The anti-phishing notice text, the compiled-in download page, the 45-day freshness warning and the rule never to accept an older notice carry over unchanged into [ADR 0041](0041-update-notice-signed-manifest.md). The Sparkle settings, the stripping requirement and spike F3/S6 no longer apply. The text above is kept as the record of the earlier decision.

## Amendment (2026-12-08, PD-47 no paid Apple account)

Read with ADR 0043 and the PD-47 amendment of ADR 0041. This ADR stays superseded. Its notice fields naming a signer Team ID, its `<TEAMID>` check in the Installer and its signed, notarized `.pkg` no longer apply to any release; ADR 0041 carries the current text.

## Amendment (2026-12-09, PD-50)

This ADR stays superseded. The CryptoKit signature check named in option 4 is now done in the Rust core with the cryptography set of ADR 0045 (ADR 0041 amendment), and the Sparkle XPC services named above never existed in the design that replaced this one. No text here is current design.
