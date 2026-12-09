# ADR 0029: Session identity: reported attribution, session root rule

## Status

Accepted (F4 6.6, F4 RT-13).

## Date

2026-12-07

## Context and problem

PD-03 defines a session as one run of one agent and says no safety limit may depend on sessions. FR-12 and AG-07 say the popup shows who is asking "as verified by the vault", but the vault can verify only that a genuine vault binary running as the owner asked. Common hosts break the simple definition: `CLAUDE_CODE_SHELL_PREFIX` wraps stdio MCP startup, an MCP subprocess keeps its session id across `/clear`, and desktop or IDE hosts run many conversations in one process (F4 RT-13).

## Requirements and constraints

- PD-03, PD-02, FR-12, AG-07, FR-13, AG-06; R1 A5 (attribution is advisory and spoofable).

## Options considered

1. **Session keyed to a root process (pid, start time) with reported labels, nearest ancestor that is not a shell or known wrapper (chosen).**
2. **Per-session sockets from a launcher:** a component for a label that carries no safety weight.
3. **Session keyed to the shim:** shim lifetime is not an agent run (R3 V2, V9).

## Trade-off analysis

Honest labelling beats false precision: the popup says "Reported by macOS" and "The agent calls itself", and the PRD records that a session is "one agent host process" for hosts that run several conversations. Anything stronger would require a launcher whose label no safety property depends on.

## Security and operational implications

- Verified: genuine vault binary class, owner euid, audit session id (shown only if not console), SSH destination host key via bind signature, tool destination host. Reported: agent program path, signing identity, start time and ancestry (racy, stageable by a hostile agent). Claimed: MCP `clientInfo` and the agent's reason (untrusted, quoted).
- Root rules: MCP root is the shim's parent (best effort past wrappers); `vault run -- <command>` registers itself as root; CLI, SSH and gateway callers join the nearest live registered root, else a one-shot session that can use Free secrets only; `request_access` and `vault env` refuse one-shot sessions with `session_required`. Sessions end when the root exits or the core restarts, which removes grants and popups.
- Stated limit: any same-user process can start a shim, run the CLI inside an agent's tree, or read a token from the environment.

## Evidence

- [F4 6.6, 10 RT-13](../architecture/decisions/F4-agent-surface-protocols.md); [R1 4.1, S6, A5, F-21](../research/tech/R1-macos-isolation-ipc.md); [R3 V2, V9](../research/tech/R3-agent-interface-api-proxy.md); [SYSTEM_ARCHITECTURE 5.1 (Session), 7.4](../architecture/SYSTEM_ARCHITECTURE.md); [PRD PD-03](../product/PRD.md)
- `CLAUDE_CODE_SHELL_PREFIX` and `/clear` behaviour: fetched 2026-12-07 by the F4 red team (secondary; not re-fetched here).

## Decision

Identify sessions by the root process rules above and present all agent identity in popups as reported or claimed. Never make a safety property depend on session labels.

## Consequences and accepted compromises

- Approvals in a hostile process tree can be reused by anything in that tree for up to an hour.
- Hosts with many conversations in one process share grants.
- FR-12 and AG-07 wording must change to "reported by macOS" (founder conflict recorded in F4 section 7).

## Revisit conditions

- Real need for per-agent attribution appears: add per-session SSH sockets and a launcher.
- F4/S3 shows the core cannot read the reported facts: simplify the popup to "a vault client on this Mac".
