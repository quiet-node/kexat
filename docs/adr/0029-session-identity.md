# ADR 0029: Session identity: reported attribution, session root rule

## Status

Accepted 2026-12-07 (F4 decision panel, F4 RT-13). Amended 2026-12-09 (PD-50, PD-52, see Amendment). Amended 2026-12-21 (see Amendment, agent-first 0.1 scope; accepted with ADR 0059 on 2026-12-21): no approval popup and no per-session approval in 0.1, because every record is Free; session identity stays reported attribution and the root process rule is unchanged. Amended 2026-12-22 (see Amendment, the session label in the hello; its content is Proposed): the label is an optional, capped, display-only field.

## Date

2026-12-07

## Context and problem

PD-03 defines a session as one run of one agent and says no safety limit may depend on sessions. FR-12 and AG-07 say the popup shows who is asking "as verified by the vault", but Kexat can verify only that a genuine Kexat binary running as the owner asked. Common hosts break the simple definition: `CLAUDE_CODE_SHELL_PREFIX` wraps stdio MCP startup, an MCP subprocess keeps its session id across `/clear`, and desktop or IDE hosts run many conversations in one process (F4 RT-13).

## Requirements and constraints

- PD-03, PD-02, FR-12, AG-07, FR-13, AG-06; R1 A5 (attribution is advisory and spoofable).

## Options considered

1. **Session keyed to a root process (pid, start time) with reported labels, nearest ancestor that is not a shell or known wrapper (chosen).**
2. **Per-session sockets from a launcher:** a component for a label that carries no safety weight.
3. **Session keyed to the shim:** shim lifetime is not an agent run (R3 V2, V9).

## Trade-off analysis

Honest labelling beats false precision: the popup says "Reported by macOS" and "The agent calls itself", and the PRD records that a session is "one agent host process" for hosts that run several conversations. Anything stronger would require a launcher whose label no safety property depends on.

## Security and operational implications

- Verified: genuine Kexat binary class, owner euid, audit session id (shown only if not console), SSH destination host key via bind signature, tool destination host. Reported: agent program path, signing identity, start time and ancestry (racy, stageable by a hostile agent). Claimed: MCP `clientInfo` and the agent's reason (untrusted, quoted).
- Root rules: MCP root is the shim's parent (best effort past wrappers); `kexat run -- <command>` registers itself as root; CLI, SSH and gateway callers join the nearest live registered root, else a one-shot session that can use Free secrets only; `request_access` and `kexat env` refuse one-shot sessions with `session_required`. Sessions end when the root exits or the core restarts, which removes grants and popups.
- Stated limit: any same-user process can start a shim, run the CLI inside an agent's tree, or read a token from the environment.

## Evidence

- F4 red-team finding RT-13 (plain id; spike criteria in [IMPLEMENTATION_PLAN section 2](../architecture/IMPLEMENTATION_PLAN.md)); [R1 4.1, S6, A5, F-21](../research/tech/R1-macos-isolation-ipc.md); [R3 V2, V9](../research/tech/R3-agent-interface-api-proxy.md); [SYSTEM_ARCHITECTURE 5.1 (Session), 7.4](../architecture/SYSTEM_ARCHITECTURE.md); [PRD PD-03](../product/PRD.md)
- `CLAUDE_CODE_SHELL_PREFIX` and `/clear` behaviour: fetched 2026-12-07 by the F4 red team (secondary; not re-fetched here).

## Decision

Identify sessions by the root process rules above and present all agent identity in popups as reported or claimed. Never make a safety property depend on session labels.

## Consequences and accepted compromises

- Approvals in a hostile process tree can be reused by anything in that tree for up to an hour.
- Hosts with many conversations in one process share grants.
- FR-12 and AG-07 wording must change to "reported by macOS" (decided by PD-35 (b)).

## Revisit conditions

- Real need for per-agent attribution appears: add per-session SSH sockets and a launcher.
- F4/S3 shows the core cannot read the reported facts: simplify the popup to "a Kexat client on this Mac".

## Amendment (2026-12-09, PD-50, PD-52)

- **Names and runtime (PD-50).** The CLI is `kexat` (ADR 0044), so the root rules above use `kexat run` and `kexat env`; the earlier `vault` names are replaced in place. The core that applies these rules is the Rust daemon `kexatd`. The facts above that came from the XPC peer are read by the core from the peer of the local Unix socket instead (ADR 0044). The Verified items that rested on the XPC peer, the genuine Kexat binary class and the audit session id, are UNVERIFIED over the socket until F1/SP-16 passes; the owner euid comes from `getpeereid`. Whether the reported facts (program path, signing identity, start time, ancestry) can be read the same way is UNVERIFIED until F4/S3 passes. The SSH and tool destination items and the claimed class are unchanged.
- **Approval reuse (PD-52).** Approval popups appear only for Ask, once per session per secret while the approval lasts (PD-52). The consequence above that approvals in a hostile process tree can be reused by anything in that tree for up to an hour is unchanged and stays stated; how long an approval lives is set by the one-hour limit of PD-02, which PD-52 leaves unchanged, not by this ADR.

## Amendment (2026-12-21): agent-first 0.1 scope (ADR 0059, Proposed)

ADR 0059 item 3 (PRD OQ-117) proposes that 0.1 has no approval popup and no per-session approval of PD-52, because every record is Free. Session identity stays reported attribution, never a safety property, and the root process rule is unchanged. The original decision stays in force for 0.2, and for 0.1 too until ADR 0059 is accepted and OQ-117 is ruled.

## Amendment (2026-12-22): the session label in the hello (ADR 0060, Proposed)

Proposed with ADR 0060 and accepted only with it. In release 0.1 a client may state a session label in the hello: 1 to 64 bytes of printable ASCII, refused and not repaired if it breaks that rule. The label and the client kind are reported attribution, for display and the log only. They grant nothing. Sessions are still identified by the root process rule of this ADR, so several connections of one client belong to one session, and no safety property depends on the label.
