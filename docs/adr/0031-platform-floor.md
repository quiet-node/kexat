# ADR 0031: Platform floor: Apple silicon with Touch ID, macOS 15 or later; post-quantum backups without raising the floor

## Status

Accepted 2026-12-07 (PD-30; formerly PRD OQ-31). Amended 2026-12-07 (PD-30, see Amendment). Amended 2026-12-09 (PD-50, PD-51, see Amendment): Rust age crate for the post-quantum recipient; no XPC peer API. Amended 2026-12-21 (see Amendment, agent-first 0.1 scope; accepted with ADR 0059 on 2026-12-21): no Touch ID is needed in 0.1, so that part of the floor applies from 0.2; Apple silicon and macOS 15 or later stay the floor.

## Date

2026-12-07

## Context and problem

PD-27 limits the first release to the Mac. PRD OQ-31 proposed Apple silicon with Touch ID (built in or Magic Keyboard with Touch ID) and macOS 15 or later. The F2 panel observed that CryptoKit's ML-KEM and X-Wing types start at macOS 26, which would have forced either raising the floor or classical backups.

## Requirements and constraints

- PD-27, PD-05, PD-23, OQ-31, DEP-01, DEP-02; F2 panel finding on CryptoKit ML-KEM; F5 decision panel.

## Options considered

1. **Floor at macOS 15; post-quantum backup recipient from the pinned Go age binary, which does not depend on the OS (chosen).**
2. **Raise the floor to macOS 26 (F2 architect's recommendation):** brings new XPC peer-requirement APIs but excludes owners not yet upgraded.
3. **Classical X25519 backups on macOS 15:** deprecated for encryption by age's author.
4. **Third-party ML-KEM in Swift:** adds a large C dependency.

## Trade-off analysis

The Go reference binary removes the OS dependency for the post-quantum recipient, so the floor is set by other needs. Apple silicon is required for the Secure Enclave with Touch ID on a Magic Keyboard; Intel and macOS 14 or earlier are excluded. The test matrix is macOS 15, 26 and 27, which triples some spikes.

## Security and operational implications

- Builds are arm64 only. A Mac without any Touch ID cannot use Ask (PD-05) and the install steps, documentation and refusal text say so.
- macOS 15 receives security fixes per Apple's security-update list (checked for the F3 panel: macOS 15, 26 and 27 got the 9 Nov 2026 fixes); `SecCodeCreateWithXPCMessage` behaviour on 15 is UNVERIFIED (F3/S4).
- Automatic login must be off, or Touch ID is unavailable after restart (R2 F8, SA 6.2 step 3).

## Evidence

- F2, F3 and F5 panel findings (spike criteria in [IMPLEMENTATION_PLAN section 2](../architecture/IMPLEMENTATION_PLAN.md)); [SYSTEM_ARCHITECTURE 11, Appendix B](../architecture/SYSTEM_ARCHITECTURE.md); [PRD PD-30](../product/PRD.md)
- Apple security updates: https://support.apple.com/en-us/100100 (checked for the F3 panel; not re-fetched here). Touch ID keyboard requirements: https://support.apple.com/en-gb/102356 . macOS compatibility: https://support.apple.com/122867 (secondary source, read for the F2 panel).
- age post-quantum recipient: ADR 0015 evidence (age v1.3.0 and later; confirmed 2026-12-07).

## Decision

Support Apple silicon Macs with Touch ID on macOS 15 or later, arm64 builds only, tested on macOS 15, 26 and 27. Do not raise the floor for post-quantum backups. Proceed on this recommendation, pending confirmation in PRD OQ-31.

## Consequences and accepted compromises

- Intel Macs and Macs without Touch ID are unsupported for Ask.
- Three-OS test matrix.

## Revisit conditions

- macOS 15 leaves Apple's security-update list: raise the floor to macOS 26 (no date asserted).
- The age binary approach fails F5/SP-6: revisit the floor with the F2 finding on CryptoKit ML-KEM.
- PD-30 is reversed.

## Amendment (2026-12-07, PD-30)

On 2026-12-07 PRD OQ-31 was decided as PRD PD-30: the first release requires an Apple silicon Mac with Touch ID (built in, or Apple's Magic Keyboard with Touch ID) running macOS 15 or later; FileVault is advised, with a warning at setup when it is off, and is not required. This narrows PD-27. "Pending confirmation in PRD OQ-31" in the Decision now reads as decided by PD-30, and the revisit condition "PD-30 is reversed" applies only if that decision changes. A Mac that reports no biometric hardware at all gets an immediate, non-counted `touch_id_unavailable` for Ask requests (PD-40, ADR 0019 amendment).

## Amendment (2026-12-09, PD-50, PD-51)

- **Post-quantum recipient (PD-51, ADR 0045).** The core is Rust (ADR 0044) and uses the Rust `age` crate for backups; the pinned Go age reference binary stays only as a cross-check in tests. The reason for this ADR's choice holds: the post-quantum recipient does not depend on the macOS version, so the floor is not raised. The `age` crate 0.13.0 has `pq` and `tagpq` recipient modules (VERIFIED 2026-12-09 at https://docs.rs/age/latest/age/). ADR 0045 records the `mlkem768x25519` stanza tag in the crate source. Whether that recipient interoperates with the Go reference is UNVERIFIED until F5/SP-6 checks it against the Go binary; the revisit condition on F5/SP-6 applies to the crate.
- **No XPC peer API (PD-50).** The app and the core talk over a local Unix socket with peer checks, not XPC (ADR 0044). The new XPC peer-requirement APIs named in option 2 and the `SecCodeCreateWithXPCMessage` question on macOS 15 (F3/S4) no longer bear on the floor; peer admission on macOS 15 is judged by spike F1/SP-16.
- **Unchanged.** Apple silicon with Touch ID, macOS 15 or later, arm64 builds only, and the macOS 15, 26 and 27 test matrix. Linux and Windows are planned (PD-50) but are not part of the first release and do not change this floor.

## Amendment (2026-12-21): agent-first 0.1 scope (ADR 0059, Proposed)

ADR 0059 (PRD OQ-115, OQ-125) proposes that 0.1 uses no Touch ID and no Secure Enclave, so the floor's Touch ID part applies from 0.2: a Mac without working Touch ID can run 0.1. Apple silicon and macOS 15 or later stay the floor for 0.1 and 0.2. The original decision stays in force for 0.2, and for 0.1 too until ADR 0059 is accepted and OQ-115 and OQ-125 are ruled.
