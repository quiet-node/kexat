# ADR 0026: Extension distribution through the Chrome Web Store with verified uploads and reproducible builds

## Status

Superseded by 0046 ([ADR 0046](0046-browser-extension-out-of-first-release.md), 2026-12-09, PD-48): there is no browser extension in the first release, so nothing is distributed through the Chrome Web Store; the Store path is on the roadmap. Previously: pending confirmation (register entry PRD OQ-36, now closed as moot by PD-48); amended 2026-12-07 (DP-11 toolchain, see Amendment). Amended 2026-12-11 (see Amendment, pointer to ADR 0052): the Chrome extension returns in the first release loaded unpacked from the source tree, with no store listing; this ADR stays superseded. Amended 2026-12-12 (see Amendment, ADR 0052 accepted): ADR 0052 accepted (PRD PD-93), keeping its pending conditions; this ADR stays superseded.

## Date

2026-12-07

## Context and problem

The browser extension runs content scripts in all frames at `document_start` and a main-world script on every page, so it is the largest supply-chain surface (F4 RT-9). On macOS, Chrome installs from outside the store must still use the Chrome Web Store update URL, so updates arrive through a Google-held channel outside the signed `.pkg` train and the build floor.

## Requirements and constraints

- FR-20, FR-21, INT-02, PD-22, PD-34 (e), OQ-36, SEC-21 (supply chain); F4 RT-9 (high), SEC 8.

## Options considered

1. **Chrome Web Store with mandatory verified CRX uploads, upload key held offline, reproducible builds with published hashes (chosen).**
2. **Own signed package only:** Chrome on macOS requires the Web Store update URL for non-store installs (F4 RT-9, Chrome docs fetched 2026-12-07).
3. **Install into the owner's personal browser profile:** rejected; the agent's profile only.

## Trade-off analysis

The Store is the only practical Chrome update path, so Kexat accepts a Google-held channel and reduces its blast radius with verified uploads, an offline upload key, a minimal host-permission list and reproducible builds. A hijacked publisher account remains a total compromise of the browser channel.

## Security and operational implications

- Verified CRX uploads mandatory; upload key held offline or on the release Mac that runs no agents (SEC 8).
- Extension builds reproducibly in the same pipeline and hashes are published.
- Installed only in the agent's browser or profile, with host permissions limited to what fill needs.
- Publisher-account hijack incident reports were not re-checked (F4 RT-9, UNVERIFIED).
- Ego Lite path per spike F4/S5 and PD-34 (e); the Store path is not a settled fact for Ego Lite.

## Evidence

- F4 red-team finding RT-9 (plain id); [SECURITY_ARCHITECTURE 8](../security/SECURITY_ARCHITECTURE.md); [SYSTEM_ARCHITECTURE 3.7](../architecture/SYSTEM_ARCHITECTURE.md); [PRD OQ-36](../product/PRD.md); [R4 B1, B6](../research/tech/R4-ssh-browser-fill.md)
- Chrome Web Store verified uploads and the update-URL requirement on macOS: Chrome developer documentation fetched 2026-12-07 by the F4 red team (exact URL not recorded; UNVERIFIED here).

## Decision

Distribute the extension through the Chrome Web Store with verified uploads, an offline upload key, reproducible builds and published hashes, installed only in the agent's browser profile. Proceed on this recommendation, pending confirmation in PRD OQ-36.

## Consequences and accepted compromises

- A Google-held update channel outside the release train.
- Store review and policy changes can delay or block releases.

## Revisit conditions

- OQ-36 rejects the Store channel: owner installs a signed package manually on non-managed Macs and the update channel is reconsidered.
- Chrome changes the extension install rules on macOS.

## Amendment (2026-12-07): extension toolchain (DP-11)

DP-11. The extension is written in plain JavaScript with no npm, no bundler and no third-party build-time code. Packaging is deterministic, so the reproducible-build and published-hash controls above apply to a packaging step only. This also satisfies ADR 0003 (no third-party build-time code).

## Amendment (2026-12-09, PD-48): superseded by ADR 0046

PRD PD-48 and [ADR 0046](0046-browser-extension-out-of-first-release.md) put the browser extension out of the first release. No extension is built, packaged, uploaded or installed, there is no Chrome Web Store upload key to hold, and PRD OQ-36 closes as moot for the first release. Distribution through the Chrome Web Store, with the controls above and the DP-11 toolchain, is on the roadmap; a later release that brings the extension back confirms or replaces this design through a new ADR, under the dependency rules of ADR 0044 in place of ADR 0003.

## Amendment (2026-12-11): pointer to ADR 0052

- ADR 0052 (proposed 2026-12-11, pending SA/S-11) puts a Kexat extension for Chrome in the first release, loaded unpacked from the source tree with no fee and no store listing (PD-65 (b)). This ADR stays superseded: the Chrome Web Store path is a later item, on demand (PD-70), and T-103 returns only with a store listing. The DP-11 toolchain rule (plain JavaScript, no npm, no bundler) carries over through ADR 0052. Stated limit, from ADR 0052: the unpacked extension's files sit where programs of the owner account can change them.

## Amendment (2026-12-12): ADR 0052 accepted

- On 2026-12-12 the maintainers accepted ADR 0052 (PRD PD-93), keeping its pending conditions. This ADR stays superseded; its design is the starting point of ADR 0052, not its decision, and the pointer amendment of 2026-12-11 above is read with that acceptance.
