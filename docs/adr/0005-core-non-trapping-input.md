# ADR 0005: Non-trapping input handling in the core

## Status

Accepted 2026-12-07 (decision panel F2, finding F2 RT-2). Amended 2026-12-09 (PD-50, PD-54, see Amendment): the rules carry over to the Rust core.

## Date

2026-12-07

## Context and problem

Even with the helper, the core processes agent-influenced bytes: the helper's replies (attacker-controlled if the helper is compromised), fixed-layout reads of ssh-agent bind and userauth bytes, response scrubbing and `Link` rewriting on upstream responses that an agent can shape through echo endpoints, and socket framing for ssh-agent and the day-two gateway. Swift has no recoverable trap, and under PD-04 one trap locks Kexat.

## Requirements and constraints

- PD-04, T-007, SEC-01, AG-04; F2 RT-2 (high, must add mitigation); fuzzing with a zero crash budget (SA section 8).

## Options considered

1. **Non-trapping discipline in the core plus whole-handler fuzzing (chosen).**
2. **Contain panics (Rust `catch_unwind`):** available only under a Rust core, rejected with ADR 0003.
3. **Move all byte handling into the helper:** not possible for scrubbing, which needs the secret value (F2 RT-2 evidence).
4. **Accept traps:** fails PD-04.

## Trade-off analysis

The discipline costs review effort and some verbosity (every agent-influenced number goes through overflow-reporting arithmetic), but it is the only option that works in Swift for code that must hold the secret. Fuzzing the core's whole request handler, not only the helper's parsers, is needed because the helper reply decoder is part of the attack surface.

## Security and operational implications

- One bounds-checked reader type that returns errors instead of trapping, used on every core-side byte path (helper reply decoder, SSH fixed-layout reads, scrubber, `Link` rewrite, socket framing).
- Overflow-reporting arithmetic (`addingReportingOverflow` and similar) on every agent-influenced number.
- Lint ban on `!`, `try!`, unchecked subscripts and `fatalError` on those paths.
- The helper reply format is a flat length-prefixed schema with fixed caps; unknown tags are refused.
- Fuzzing gate with a zero crash budget; where and how it runs is an open item (F2 RT-10 notes the gate may not be runnable as written).
- A trap in the core is treated as a security bug (SA 10).

## Evidence

- Decision panel F2 (findings RT-2, RT-10), as summarised in this ADR; [SYSTEM_ARCHITECTURE 3.1, 4.3, 8, 10](../architecture/SYSTEM_ARCHITECTURE.md); [SECURITY_ARCHITECTURE 6, 7](../security/SECURITY_ARCHITECTURE.md)

## Decision

Adopt the five rules above as binding for the core, enforce them by lint in CI, and fuzz the whole request handler including the helper-reply decoder. A malformed input yields a refusal, never a trap.

## Consequences and accepted compromises

- Slower development of byte-handling code; reviewers must reject any `!` or unchecked arithmetic on those paths.
- The rule reduces but does not remove trap risk elsewhere in the core.

## Revisit conditions

- A reachable trap or an agent that can repeatedly crash the core is found: move that handling into the helper and re-audit.
- Fuzzing proves unrunnable as specified (F2 RT-10): redefine the gate before build.

## Amendment (2026-12-09, PD-50, PD-54)

Read with ADR 0044. The core is now Rust, and the five rules apply in their Rust form, unchanged in intent: one bounds-checked reader that returns typed errors; checked arithmetic (`checked_*` or `overflowing_*`) and `TryFrom` conversions on every agent-influenced number; no `unwrap`, `expect`, `panic!`, `unreachable!` or unchecked slice indexing on those paths, enforced in CI by Clippy lints (for example `unwrap_used`, `expect_used`, `panic`, `indexing_slicing`, `arithmetic_side_effects`); the flat, capped helper reply schema; and a fuzzing gate with a zero crash budget, run with `cargo-fuzz` overnight for 24 hours (PD-54). A panic in the core is a trap under PD-04 and is treated as a security bug. Option 2 (`catch_unwind`) is now technically available but is not adopted as a replacement for these rules; the panic strategy of release builds is set at M0 (ADR 0044) and does not relax them. Option 3 and option 4 stay rejected for the reasons above.
