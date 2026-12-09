# ADR 0018: Agent surface: one vault binary as MCP shim and CLI, hand-written MCP for both eras

## Status

Accepted (F4 ruling, F2 6.1). Pending spikes F4/S1, F2/S-4.

## Date

2026-12-07

## Context and problem

AI agents are the primary users (NFR-02, AG-01). They reach the vault through MCP servers and shell commands. MCP has two protocol eras: initialize-era revisions and 2026-07-28, which removes `initialize` and sessions and requires `server/discover`. Claude Code runs both; MCP stdio servers are children of the agent and run outside Claude Code's sandbox (R3 V10).

## Requirements and constraints

- AG-01, AG-02, AG-11, AG-13, INT-01, NFR-01, D-16 (agent does most of the setup), PD-07 (5-minute Ask wait versus 60-second client defaults).
- F2 L-7: the shim must support both eras; the official Swift SDK supports 2025-11-25 only.

## Options considered

| Option | Summary | Outcome |
|---|---|---|
| A | Signed shim and CLI over XPC; tool-based blind HTTP first; gateway second; core-served SSH; MV3 extension over native messaging | **Chosen** |
| B | Local HTTP control plane | No process tie for sessions, 60-second timeouts in Claude Code HTTP and Codex, DNS rebinding and CSRF, blocked by default sandboxes |
| C | Transparent CONNECT proxy with a per-session CA | Uneven toolchain coverage; CA key becomes a high-value secret; revisit as optional compatibility mode |
| D | Unix sockets for every face, identity by peer token | Peer-token identity is racy; drops the per-message code-signing filter |

Also rejected: elicitation or `input_required` for approvals (answered by the agent's own client) and MCP OAuth for local access (authenticates an OAuth client, not an agent process).

## Trade-off analysis

One signed binary with two faces keeps a single build and one XPC client path. XPC gives the stronger filter. A hand-written tools-only MCP layer (under about 1,000 lines target) avoids a Tier 3 SDK that fails the two-era requirement, at the cost of maintaining it across MCP revisions and passing the official conformance suite. Only `request_access` raises a popup on behalf of an agent; data-plane calls never wait and answer `approval_required` at once, which keeps tool calls under client timeouts (the 50-second cap, confirmed for Codex's 60-second default on 2026-12-07).

## Security and operational implications

- Tools: `find_secrets`, `session`, `request_access`, `http_request`, `fill`, `confirm_change`, `create_secret`, `set_value`, `reveal`. All return the envelope as `structuredContent` plus one `content` line; refusals set `isError`.
- `session` returns no gateway token (F4 RT-14). Tokens come only from `vault env`, so they stay out of model context.
- `set_value` with a typed value starts its own Touch ID request bound to the value digest (ADR 0011); `request_access` with purpose `change_typed` is removed.
- CLI contract: JSON envelope on stdout, fixed exit codes, values never in argv, no flag writes to a path; `vault mcp` starts the shim.
- The shim holds no secrets and is registered by absolute path (never `npx` or a script). The core does not trust it (R1 S6).
- The check order (SA 4.4) is identical across faces and keeps PD-10: nothing before the visibility step depends on vault contents in a way the agent can observe.
- Refusal and status vocabulary is fixed and vault-written; messages never contain values, usernames, notes or custom fields.

## Evidence

- [F4 sections 2, 5, 6.2 to 6.4, 6.9, 6.10, 6.12, 10](../architecture/decisions/F4-agent-surface-protocols.md); [F2 6.1, 8 S-4](../architecture/decisions/F2-language-runtime.md); [R3](../research/tech/R3-agent-interface-api-proxy.md); [SYSTEM_ARCHITECTURE 3.5, 4.4 to 4.6, 4.12](../architecture/SYSTEM_ARCHITECTURE.md)
- Codex per-tool timeout 60 s: https://developers.openai.com/codex/config-reference.md (CONFIRMED 2026-12-07 per F4 10.1).
- MCP conformance suite: https://github.com/modelcontextprotocol/conformance ; SDKs: https://modelcontextprotocol.io/docs/sdk ; extensions: https://modelcontextprotocol.io/extensions/overview.md
- Claude Code MCP docs: https://code.claude.com/docs/en/mcp (cited by F4 section 5).
- MCP 2026-07-28 details (`server/discover`, `-32022`, tasks extension in Beta) are per F4 section 5 and R3 F8; re-verify before build because the Tasks extension is Beta.

## Decision

Ship one signed `vault` binary: `vault mcp` is a hand-written, tools-only MCP stdio server supporting both protocol eras, and every other subcommand is the CLI. Both speak the common envelope to the core over `<id>.agent`. Blind HTTP on day one is `http_request` and `vault http` only (ADR 0020).

## Consequences and accepted compromises

- Hardcoded-host CLIs (`gh`, `aws`, `gcloud`) are hand-over under PD-11 until a later compatibility mode exists.
- Browser-hosted agents that send `Origin` cannot use the day-two gateway.
- The MCP layer is ours to maintain; the Tasks extension is Beta.

## Revisit conditions

- MCP Tasks leaves Beta or changes revision: re-check the task flow.
- A new MCP revision changes stdio, discovery or result shapes, or Claude Code or Codex drop the legacy era: drop legacy support.
- F4/S1 shows a major client runs MCP servers inside its sandbox or cannot reach the Mach service: reconsider shim transport.
- F2/S-4 fails: adopt the Swift SDK if it reaches Tier 2 with 2026-07-28, else write the shim in Rust with `rmcp`.
- Go 1.27 or later becomes the norm for `gh`, `terraform` and `gcloud`: evaluate Option C as opt-in.
