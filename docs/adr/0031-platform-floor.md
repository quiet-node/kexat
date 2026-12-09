# ADR 0031: Platform floor: Apple silicon with Touch ID, macOS 15 or later; post-quantum backups without raising the floor

## Status

Accepted 2026-12-07 (founder accepted the CTO recommendation, PD-30; E-1; formerly PRD OQ-31). Amended 2026-12-07 (founder answers, see Amendment).

## Date

2026-12-07

## Context and problem

PD-27 limits the first release to the Mac. E-1 proposes Apple silicon with Touch ID (built in or Magic Keyboard with Touch ID) and macOS 15 or later. F2 7.3 observed that CryptoKit's ML-KEM and X-Wing types start at macOS 26, which would have forced either raising the floor or classical backups.

## Requirements and constraints

- PD-27, PD-05, PD-23, E-1, DEP-01, DEP-02; F2 7.3; F5 ruling.

## Options considered

1. **Floor at macOS 15; post-quantum backup recipient from the pinned Go age binary, which does not depend on the OS (chosen).**
2. **Raise the floor to macOS 26 (F2 architect's recommendation):** brings new XPC peer-requirement APIs but excludes owners not yet upgraded.
3. **Classical X25519 backups on macOS 15:** deprecated for encryption by age's author.
4. **Third-party ML-KEM in Swift:** adds a large C dependency.

## Trade-off analysis

The Go reference binary removes the OS dependency for the post-quantum recipient, so the floor is set by other needs. Apple silicon is required for the Secure Enclave with Touch ID on a Magic Keyboard; Intel and macOS 14 or earlier are excluded. The test matrix is macOS 15, 26 and 27, which triples some spikes.

## Security and operational implications

- Builds are arm64 only. A Mac without any Touch ID cannot use Ask (PD-05) and the install steps, documentation and refusal text say so.
- macOS 15 receives security fixes per Apple's security-update list (checked by F3: macOS 15, 26 and 27 got the 9 Nov 2026 fixes); `SecCodeCreateWithXPCMessage` behaviour on 15 is UNVERIFIED (F3/S4).
- Automatic login must be off, or Touch ID is unavailable after restart (R2 F8, SA 6.2 step 3).

## Evidence

- [F2 7.3](../architecture/decisions/F2-language-runtime.md); [F3 5, 9](../architecture/decisions/F3-process-topology-install-update.md); [F5 6, 9](../architecture/decisions/F5-storage-log-backup.md); [SYSTEM_ARCHITECTURE 11, Appendix B](../architecture/SYSTEM_ARCHITECTURE.md); [CTO_WORKLOG E-1](../CTO_WORKLOG.md)
- Apple security updates: https://support.apple.com/en-us/100100 (per F3 section 5; not re-fetched here). Touch ID keyboard requirements: https://support.apple.com/en-gb/102356 . macOS compatibility: https://support.apple.com/122867 (secondary per F2).
- age post-quantum recipient: ADR 0015 evidence (age v1.3.0 and later; confirmed 2026-12-07).

## Decision

Support Apple silicon Macs with Touch ID on macOS 15 or later, arm64 builds only, tested on macOS 15, 26 and 27. Do not raise the floor for post-quantum backups. Proceed on this recommendation, pending founder confirmation of E-1.

## Consequences and accepted compromises

- Intel Macs and Macs without Touch ID are unsupported for Ask.
- Three-OS test matrix.

## Revisit conditions

- macOS 15 leaves Apple's security-update list: raise the floor to macOS 26 (no date asserted).
- The age binary approach fails F5/SP-6: revisit the floor with F2 7.3.
- Founder rejects E-1.

## Amendment (2026-12-07, founder answers)

On 2026-12-07 the founder accepted the CTO recommendation on PRD OQ-31 (E-1) with no change; the decision is PRD PD-30: the first release requires an Apple silicon Mac with Touch ID (built in, or Apple's Magic Keyboard with Touch ID) running macOS 15 or later; FileVault is advised, with a warning at setup when it is off, and is not required. This narrows PD-27. "Pending founder confirmation of E-1" in the Decision now reads as decided by PD-30, and the revisit condition "Founder rejects E-1" no longer applies. A Mac that reports no biometric hardware at all gets an immediate, non-counted `touch_id_unavailable` for Ask requests (PD-40, ADR 0019 amendment).
