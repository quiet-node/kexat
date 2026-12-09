# ADR 0026: Extension distribution through the Chrome Web Store with verified uploads and reproducible builds

## Status

Pending founder (E-8; register entry PRD OQ-36). Amended 2026-12-07 (DP-11 toolchain, see Amendment).

## Date

2026-12-07

## Context and problem

The browser extension runs content scripts in all frames at `document_start` and a main-world script on every page, so it is the largest supply-chain surface (F4 RT-9). On macOS, Chrome installs from outside the store must still use the Chrome Web Store update URL, so updates arrive through a Google-held channel outside the signed `.pkg` train and the build floor.

## Requirements and constraints

- FR-20, FR-21, INT-02, PD-22, E-4, E-8, SEC-21 (supply chain); F4 RT-9 (high, founder-level), SEC 8.

## Options considered

1. **Chrome Web Store with mandatory verified CRX uploads, upload key held offline, reproducible builds with published hashes (chosen).**
2. **Own signed package only:** Chrome on macOS requires the Web Store update URL for non-store installs (F4 RT-9, Chrome docs fetched 2026-12-07).
3. **Install into the owner's personal browser profile:** rejected; the agent's profile only.

## Trade-off analysis

The Store is the only practical Chrome update path, so the vault accepts a Google-held channel and reduces its blast radius with verified uploads, an offline upload key, a minimal host-permission list and reproducible builds. A hijacked publisher account remains a total compromise of the browser channel.

## Security and operational implications

- Verified CRX uploads mandatory; upload key held offline or on the release Mac that runs no agents (SEC 8).
- Extension builds reproducibly in the same pipeline and hashes are published.
- Installed only in the agent's browser or profile, with host permissions limited to what fill needs.
- Publisher-account hijack incident reports were not re-checked (F4 RT-9, UNVERIFIED).
- Ego Lite path per spike F4/S5 and E-4; the Store path is not a settled fact for Ego Lite.

## Evidence

- [F4 10 RT-9](../architecture/decisions/F4-agent-surface-protocols.md); [SECURITY_ARCHITECTURE 8](../security/SECURITY_ARCHITECTURE.md); [SYSTEM_ARCHITECTURE 3.7](../architecture/SYSTEM_ARCHITECTURE.md); [CTO_WORKLOG E-8](../CTO_WORKLOG.md); [R4 B1, B6](../research/tech/R4-ssh-browser-fill.md)
- Chrome Web Store verified uploads and the update-URL requirement on macOS: Chrome developer documentation fetched 2026-12-07 by the F4 red team (exact URL not recorded in F4; UNVERIFIED here).

## Decision

Distribute the extension through the Chrome Web Store with verified uploads, an offline upload key, reproducible builds and published hashes, installed only in the agent's browser profile. Proceed on this recommendation, pending founder confirmation of E-8.

## Consequences and accepted compromises

- A Google-held update channel outside the release train.
- Store review and policy changes can delay or block releases.

## Revisit conditions

- Founder rejects E-8: owner installs a signed package manually on non-managed Macs and the update channel is reconsidered.
- Chrome changes the extension install rules on macOS.

## Amendment (2026-12-07): extension toolchain (DP-11)

CTO ruling DP-11. The extension is written in plain JavaScript with no npm, no bundler and no third-party build-time code. Packaging is deterministic, so the reproducible-build and published-hash controls above apply to a packaging step only. This also satisfies ADR 0003 (no third-party build-time code).
