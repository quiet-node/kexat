# ADR 0021: Gateway on a Unix socket only, day two

## Status

Accepted (F3 ruling, F4 ruling).

## Date

2026-12-07

## Context and problem

Some SDKs and tools can only be pointed at a base URL, so the MCP tool and CLI do not cover them. F4's first draft specified a loopback TCP gateway on day one; F3 rejected TCP because a port can be squatted after any restart (restarts are routine under PD-04), TCP gives no peer uid, and every browser can reach loopback.

## Requirements and constraints

- FR-22, INT-04, INT-05; PD-25; PD-10 (no oracle on the gateway); F3 section 6, F4 RT-10, RT-14.

## Options considered

1. **Unix-socket gateway, day two (chosen).**
2. **Loopback TCP gateway, day one (F4 first draft):** port squatting, no peer identity, forged responses become prompt injection into the agent, browsers can reach it.
3. **No gateway:** leaves base-URL SDKs uncovered.
4. **Per-SDK Unix-socket shims:** revisit item if needed.

## Trade-off analysis

A Unix socket in a directory the core owns gives `getpeereid` uid checks and a node ACL for the owner uid, at the cost that browser-hosted and `Origin`-sending clients cannot use it. Deferring to day two keeps the first release smaller; TCP remains only a revisit item.

## Security and operational implications

- Socket `run/gateway.sock`, mode 0600 owned by the core account plus an ACL granting connect to the enrolled owner uid; `getpeereid` must equal the owner uid at accept.
- Per-session `vgw_` token minted by the core, returned only by `vault env`, sent in `Vault-Token` or in place of the key in the recorded header.
- Requests with `Origin` or `Sec-Fetch-Site` other than `none` are refused (defence in depth). Request heads parsed in a per-connection helper job; bodies and responses stream in the core.
- The gateway shares the egress engine with `http_request`.

## Evidence

- [F3 section 6, 10.2](../architecture/decisions/F3-process-topology-install-update.md); [F4 6.5, 10 RT-10, RT-14](../architecture/decisions/F4-agent-surface-protocols.md); [R3 F4, F21, C3](../research/tech/R3-agent-interface-api-proxy.md); [R1 F-14, A8](../research/tech/R1-macos-isolation-ipc.md); [SYSTEM_ARCHITECTURE 3.9, 4.10](../architecture/SYSTEM_ARCHITECTURE.md)
- Chrome Local Network Access (partial cover only): https://developer.chrome.com/blog/local-network-access (per F4 section 5).

## Decision

Do not ship a gateway on day one. When it ships (day two), it is served by the core on `run/gateway.sock` only, with the ACL, token and helper-parsed heads above. There is no loopback TCP listener on any day.

## Consequences and accepted compromises

- SDKs needing a base URL are not covered on day one.
- Tokens are readable by any same-user process that can read the agent's environment (gives nothing beyond running the shim).

## Revisit conditions

- Agent surface spike F4/S2 or R3 T1 shows real need for TCP: reopen it only with the F3 RT conditions and an owner opt-in.
- Per-session attribution is needed: add per-session SSH sockets and a launcher.
