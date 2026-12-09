# ADR 0007: Peer admission by build floor plus wire-protocol version

## Status

Accepted (F3 ruling, F4 ruling). Admission shape proposed (SA-D5); pending spikes F3/S4, F3/S7. Amended 2026-12-07 (REL-03, OPE-02, OPE-11, see Amendment). Amended 2026-12-08 (PD-47, see Amendment): code identity pinned without a Team ID, pending F1/SP-15.

## Date

2026-12-07

## Context and problem

After an update, running agent processes keep an old shim, CLI or native host. F3's first rule (peer build must equal the core's build) and F1 and F4's rule (peer at or above a floor) conflicted. MCP clients do not reliably restart a stdio server that exits (R3 V2 is a protocol SHOULD; secondary Claude Code issue reports say stdio servers are not reconnected automatically).

## Requirements and constraints

- PD-04, PD-26, SEC-20, F3 RT-2 (high, must change), F4 RT-10, F1 6.5 (downgrade protection), R2 C2.

## Options considered

1. **Floor plus protocol range, same rule on every listener (chosen).**
2. **Exact build equality (F3 first draft):** every update silently removes the vault tools from running agent sessions; little security value because shim and CLI are not principals.
3. **No version check:** allows downgrade to old genuine builds with known bugs.

## Trade-off analysis

Equality buys protection only against old builds with known bugs, which a floor already covers (F3 RT-2). The floor rises only on a security fix in the app, shim, CLI or host, so ordinary updates keep running agent sessions alive. A separate core floor protects the database against opening by an older core. The cost is two stored floors and a wire-protocol version to manage.

## Security and operational implications

- Admission requires: Developer ID code identity, hardened runtime without `get-task-allow`, owner uid, build at or above the effective peer floor, and `proto` within the core's supported range for that listener; otherwise `client_outdated` and close.
- Peer floor: compiled into each core release and stored as a MAC-protected trust anchor in the database; effective floor is the maximum. Pre-unlock checks use only the compiled-in floor (F1 RT-4).
- Core floor: lowest core build allowed to open the database; set to the running build at each unlock and raised to the writer build on restore; an older core relocks with "install build N or later". Bad releases are fixed forward.
- Security fixes in the app also bump the keychain access-group version (ADR 0009).

## Evidence

- [F3 10.2 RT-2](../architecture/decisions/F3-process-topology-install-update.md); [F1 6.5, RT-1, RT-4](../architecture/decisions/F1-key-custody-unlock-approval.md); [F4 10.2 RT-10](../architecture/decisions/F4-agent-surface-protocols.md); [SYSTEM_ARCHITECTURE 4.1, 6.17, Appendix B](../architecture/SYSTEM_ARCHITECTURE.md); [R2 8.2 C2](../research/tech/R2-secure-enclave-approvals-keys.md)
- Claude Code MCP reconnect reports (secondary): claudeissues.com mirrors of issues 43177, 43847 and 82746, per F3 RT-2 (secondary sources).
- Code Signing Requirement Language: https://developer.apple.com/library/archive/documentation/Security/Conceptual/CodeSigningGuide/RequirementLang/RequirementLang.html (`info [key] >= "value"` verified for `CFBundleShortVersionString`; same form for `CFBundleVersion` is inferred, F1/SP-5).

## Decision

Apply one admission rule on all three listeners: code identity, build at or above the peer floor, and wire-protocol version inside the core's supported range. Keep a separate core floor for the database. "Same build" is only the packaging rule. The owner app may be held to a stricter rule because postinstall restarts it.

## Consequences and accepted compromises

- Old shims in long-running agent sessions get `client_outdated` when the floor rises and the user must restart the agent session.
- Two floors and a protocol range must be tested across updates (F3/S7: a still-running build N shim keeps working after N+1 when N is above the floor).

## Revisit conditions

- F3/S4 shows the version clause fails for command-line tools: use the accept-time signing-information check.
- Spike F3/S7 shows running shims break across an ordinary update: tighten protocol compatibility rules.

## Amendment (2026-12-07)

CTO ruling on design review, REL-03 and OPE-02. The core floor is no longer raised to the running build at the start of every unlock when that build carries a schema or format migration. It is raised only after the migration is promoted as a new generation and verified (SA 5.7 item 5). Until then the previous build can still open the previous generation, which is kept until the first post-migration backup is acknowledged (SA 5.3.1 step 5). The migration and support-window rules are in ADR 0035.

Second change, OPE-11 (recorded by the design-review closure check). Each listener supports the current and the previous wire-protocol version; a protocol bump needs a deprecation release first. The extension-to-host link follows the same range policy (OPE-08). A mixed-version install matrix (N-1 shim, host and app against the N core, and the reverse) runs in T2 for every release (SA 4.1, 4.8.1).

## Amendment (2026-12-08, PD-47 no paid Apple account)

Read with ADR 0043. The admission item "Developer ID code identity" is replaced by the code identity pinned without a Team ID (for example the code directory hash recorded at install from the single package, ADR 0002), as proven by spike F1/SP-15. The other admission items (hardened runtime without `get-task-allow`, owner uid, peer floor, protocol range) stand. Pass for F1/SP-15: 0 admissions of a non-genuine peer in 20 attempts each (re-signed or modified copy, library injection), and genuine peers admitted after an update. If it fails, dependent work stops and the founder chooses between paying and a stated weaker guard.
