# ADR 0018: Agent surface: one Kexat binary as MCP shim and CLI, hand-written MCP for both eras

## Status

Accepted 2026-12-07 (decision panels F4 and F2). Pending spikes F4/S1, F2/S-4. Amended 2026-12-09 (PD-48, PD-50, PD-56, see Amendment): Rust `kexat` binary over the agent socket; no `fill` tool. Amended 2026-12-11 (see Amendment, website login tools and courier codes): a fill tool and a signup tool return with ADR 0052; `http_request` is sent by the courier, with fixed codes for busy and for a withheld reply. Amended 2026-12-12 (see Amendment, ADR 0050 and ADR 0052 accepted): ADR 0050 and ADR 0052 accepted (PRD PD-93), keeping their pending conditions; accepted with them: the amendment of 2026-12-11 "website login tools and courier codes". Amended 2026-12-21 (see Amendment, agent-first 0.1 scope; accepted with ADR 0059 on 2026-12-21): in 0.1 `kexat` may hold a secret value for one call; website passwords and TOTP codes are returned to agents, API keys stay blind; the one binary is unchanged. Amended 2026-12-28 (Proposed): the import set hash binds the rows `kexat` sends, not every row the owner saw.

## Date

2026-12-07

## Context and problem

AI agents are the primary users (NFR-02, AG-01). They reach Kexat through MCP servers and shell commands. MCP has two protocol eras: initialize-era revisions and 2026-07-28, which removes `initialize` and sessions and requires `server/discover`. Claude Code runs both; MCP stdio servers are children of the agent and run outside Claude Code's sandbox (R3 V10).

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
- `session` returns no gateway token (finding F4 RT-14). Tokens come only from `kexat env`, so they stay out of model context.
- `set_value` with a typed value starts its own Touch ID request bound to the value digest (ADR 0011); `request_access` with purpose `change_typed` is removed.
- CLI contract: JSON envelope on stdout, fixed exit codes, values never in argv, no flag writes to a path; `kexat mcp` starts the shim.
- The shim holds no secrets and is registered by absolute path (never `npx` or a script). The core does not trust it (R1 S6).
- The check order (SA 4.4) is identical across faces and keeps PD-10: nothing before the visibility step depends on vault contents in a way the agent can observe.
- Refusal and status vocabulary is fixed and Kexat-written; messages never contain values, usernames, notes or custom fields.

## Evidence

- Decision panels F4 and F2 (spike F2/S-4), as summarised in this ADR; [R3](../research/tech/R3-agent-interface-api-proxy.md); [SYSTEM_ARCHITECTURE 3.5, 4.4 to 4.6, 4.12](../architecture/SYSTEM_ARCHITECTURE.md)
- Codex per-tool timeout 60 s: https://developers.openai.com/codex/config-reference.md (CONFIRMED 2026-12-07).
- MCP conformance suite: https://github.com/modelcontextprotocol/conformance ; SDKs: https://modelcontextprotocol.io/docs/sdk ; extensions: https://modelcontextprotocol.io/extensions/overview.md
- Claude Code MCP docs: https://code.claude.com/docs/en/mcp (cited during decision panel F4).
- MCP 2026-07-28 details (`server/discover`, `-32022`, tasks extension in Beta) are per decision panel F4 and R3 F8; re-verify before build because the Tasks extension is Beta.

## Decision

Ship one signed `kexat` binary: `kexat mcp` is a hand-written, tools-only MCP stdio server supporting both protocol eras, and every other subcommand is the CLI. Both speak the common envelope to the core over `<id>.agent`. Blind HTTP on day one is `http_request` and `kexat http` only (ADR 0020).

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

## Amendment (2026-12-09, PD-48, PD-50, PD-56)

Read with ADR 0044 and ADR 0046.

- **Binary and language.** `kexat` is a Rust binary; `kexat mcp` is the shim and every other subcommand is the CLI. The MCP layer stays hand-written and tools-only, now in Rust. Using an MCP SDK (for example `rmcp`) or a JSON library is a new runtime dependency and needs its own ADR at M0 (ADR 0044). The revisit condition "F2/S-4 fails: adopt the Swift SDK ... else write the shim in Rust with `rmcp`" is replaced by: F2/S-4 fails, then decide the MCP layer in that M0 ADR.
- **Transport.** The shim and CLI speak the common envelope to the core over the agent socket (ADR 0044), not over the `<id>.agent` Mach service. Option D was rejected above because socket peer identity is racy (R1 F-14); ADR 0044 accepts sockets with peer checks pending spike F1/SP-16. The core still does not trust the shim (R1 S6), and the agent socket never accepts a signature or an owner action (INV-03). Spike F4/S1 now checks that major MCP clients and agent sandboxes can reach the agent socket; R1 notes a sandbox may block Unix sockets.
- **Tools.** `fill` is not in the first release: website fill and the browser extension are out (PD-48, ADR 0046). The first-release tools are `find_secrets`, `session`, `request_access`, `http_request`, `confirm_change`, `create_secret`, `set_value` and `reveal`. Option A's "MV3 extension over native messaging" is on the roadmap only.

## Amendment (2026-12-11): website login tools and courier codes

- **Website login tools return (ADR 0052, proposed 2026-12-11, built last).** The amendment of 2026-12-09 removed `fill`. The website login fill tool and a signup tool (name open) return to the agent surface for Chrome; neither ever returns a secret. The signup tool takes the site, a username (required) and optionally the site's password rules, and the vault saves the record and its pending version before the fill. Passkey requests start in the page through the extension, not as a tool. Option A's "MV3 extension over native messaging" is in the first release again, through the host of ADR 0052 and not over XPC.
- **`http_request` through the courier (ADR 0050, proposed 2026-12-11).** The core runs every check and the courier sends; the tool's shape is unchanged. Two fixed-text codes are added, each kept out of the PD-10 refusal set: a busy reply past the courier's waiting limit (recommended in ADR 0050, with the name `courier_busy`), and "sent, reply withheld, outcome unknown" for a job in flight at a seal or a core restart (ADR 0048, ADR 0050).
- **No owner action on the agent surface.** The CLI and the MCP server carry no Seal and no other owner action (PD-64, INV-03).

## Amendment (2026-12-12): ADR 0050 and ADR 0052 accepted

- On 2026-12-12 the maintainers accepted ADR 0050 and ADR 0052 (PRD PD-93), each keeping its pending conditions (its spikes, or design-only status, or open questions). Accepted with them, as tied to them: the amendment of 2026-12-11 "website login tools and courier codes" above; nothing in it that depends on a spike is claimed until it passes. Every other amendment above keeps its own status.

## Amendment (2026-12-21): agent-first 0.1 scope (ADR 0059, Proposed)

ADR 0059 items 3, 4, 10, 11 and 12 (PRD OQ-117, OQ-118, OQ-122, OQ-123, OQ-124) propose that in 0.1 agent requests use one strict format read by one decoder with a size cap, a depth cap and a typed error, that only Free records exist, that agents create, change and delete records with no owner review, that website passwords are returned and API keys stay blind, and that a TOTP code, never the seed, is returned. Item 13 (OQ-125) proposes that "the shim holds no secrets" does not hold in 0.1: with no app, `kexat` holds import plaintext, a revealed visible password and a TOTP code, each only in the secret buffer type and only for the one call; and item 13 proposes one hand-written capped JSON decoder in `kexat`, shared by MCP and the import, with no JSON library, following ADR 0056. The one binary is unchanged. The original decision stays in force for 0.2, and for 0.1 too until ADR 0059 is accepted and OQ-117, OQ-118, OQ-122, OQ-123, OQ-124 and OQ-125 are ruled.

Items 24 to 28 (PRD OQ-118, OQ-119, OQ-120, OQ-122, OQ-124, OQ-126, OQ-127) propose these 0.1 agent-surface rules. `set_value`, delete and restore carry `expected_version` and are refused with a fixed `version_conflict` code on mismatch (item 24). A read call `write_headroom` reports the write budget (item 25). The checks of the `fields` job are split (item 27): the core's strict decoder checks the method allowlist and the body cap, and the courier's request writer checks the path and query grammar (ADR 0057 amendment of 2026-12-21). Secret values are never accepted in argv, only from a no-echo prompt or stdin (item 28). The import reads a file opened with `O_NOFOLLOW`, regular file only, size-capped and read once, or stdin (`-`); rows are sent in capped chunks under one import id, held in a staging area in the core, and committed in one transaction on the final message, which is exactly the parsed set shown, bound by its hash; an unfinished stage is dropped at restart (item 26). The original decision stays in force for 0.2, and for 0.1 too until ADR 0059 is accepted and the rows named are ruled.

## Amendment (2026-12-28): what the import set hash binds (Proposed)

Where this ADR speaks of the parsed set that the owner saw, the hash binds the rows that `kexat` sends for the import (ADR 0059, amendment of 2026-12-23 on the import set hash; Proposed, PRD OQ-142 (a)). A row that the checklist only lists is shown to the owner and is not among them. The text above stays as written.
