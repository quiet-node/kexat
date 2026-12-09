# F4: Agent-facing surface and protocols

**Status:** proposed, 2026-12-06. **Decision owner:** Principal Software Architect (fork F4). **Scope:** every channel an agent, a browser or an SSH client uses to reach the vault: MCP server, CLI, the `http_request` tool, the loopback and Unix-socket HTTP gateway, the SSH agent, browser fill and passkeys, session identity, and the refusal vocabulary agents see. Design phase only. Nothing here was built or run.

**Inputs:** [PRD](../../product/PRD.md) (PD-01 to PD-28 in section 0), [DISCOVERY](../../discovery/DISCOVERY.md) (D-01 to D-18), research [R1](../../research/tech/R1-macos-isolation-ipc.md), [R2](../../research/tech/R2-secure-enclave-approvals-keys.md), [R3](../../research/tech/R3-agent-interface-api-proxy.md), [R4](../../research/tech/R4-ssh-browser-fill.md) (section 8 of each overrides earlier sections), [CTO worklog](../../CTO_WORKLOG.md) (C-1 to C-6, E-1 to E-4; E-1 is the working assumption: Apple silicon, Touch ID, macOS 15 or later).

**Naming:** the product has no name yet (OQ-13). This document writes the CLI as `vault`, the core's private directory as `<vault-dir>` (owned by the core's system account, PD-26), and vault-specific HTTP headers as `Vault-*`. All of these are placeholders.

## 1. Problem and requirements

Agents are the primary users (D-01). Any agent that can call a tool must be able to use the vault, with no dependence on one provider or framework (D-08, AG-01, AG-02, INT-01). Every rule is enforced by the vault, never by the agent (D-14, AG-03, AG-04). The surface must therefore be reachable by Claude Code, Codex, local-model agents and custom agents, under their default sandboxes, and must give a tricked agent nothing it could not get by honest use.

### 1.1 Requirements this decision must satisfy

| Area | Requirement | Source |
|---|---|---|
| Reach | Any tool-calling agent can use the vault; no per-agent configuration; setup by the agent includes connecting itself | D-06, D-08, AG-01, AG-02, AG-05, AG-11, FR-32 |
| Lookup | No list. Agent asks by place of use and gets only name and guard level of Free and Ask secrets. Never, nothing, and an unconfirmed agent-supplied place give an identical answer | PD-10, FR-44, FR-16, FR-17, AG-12 |
| Blind API use | Vault attaches the key in one login header, only for the owner's recorded host (exact host, C-4); vault decides the real destination | D-17, PD-25, FR-07, FR-22, INT-04, INT-05, C-4, C-5 |
| SSH | Vault signs login only, refused unless the server's host key matches one the owner recorded; no commit signing; no forwarding | D-17, PD-25, FR-23, INT-06, PD-08 |
| Browser | Extension fills and submits username, password and authenticator code on the recorded site; reply never contains the value; every filled login labelled; vault generates new passwords; passkey private keys stay in the vault, each sign-in needs Touch ID | PD-22, FR-20, FR-21, FR-26, P-06, INT-02, SEC-08, SEC-09 |
| Ask | Popup with fresh Touch ID; waits 5 minutes; "no answer" distinct from "denied"; one popup vault-wide; cut-off at 3; re-call with the same request id joins (C-3); queued request expires after 15 minutes unshown and does not count (C-2) | D-05, PD-02, PD-07, FR-11, FR-13, FR-15, FR-18, FR-43, C-2, C-3 |
| Approval | A signature from a Secure Enclave key over the vault's own request description, never an agent-answerable prompt | PD-23, SEC-20 |
| Session | One run of one agent; programs it starts belong to it; approval scoped to session and one hour; no safety limit may depend on sessions | PD-02, PD-03, FR-14, AG-07 |
| Changes | Agents change only values; agent-typed value needs Touch ID even on Free; generated value follows the guard level; agent-supplied places unused until owner confirms | PD-08, PD-09, FR-27, FR-28, FR-29 |
| Hand-over | Owner-set switch only; Ask needs a hand-over-specific approval; labelled and logged | D-18, PD-11, FR-24, FR-25 |
| Refusals | Clear reason; distinguishable: denied, no answer, vault locked, nothing here, no second step; Mac without Touch ID told Ask cannot work | P-02, PD-04, PD-05, PD-07, PD-17, AG-13, DEP-05, FR-40, FR-41, FR-48 |
| Second steps | Vault says what it filled and that it holds no second step; never reads email or solves CAPTCHAs | PD-17, FR-48 |
| Lock | Every request, Free included, refused while locked after start | PD-04, FR-40 |
| Free paths that need Touch ID | Passkey sign-in and agent-typed values are popups under PD-07 and are refused during a cut-off | C-1 |
| Future | Request format admits cloud agents and multiple users later without rework | D-09, NFR-05, NFR-06 |
| Trust store | Vault never adds a certificate to system trust | PD-25, SEC-21 |
| Honesty | Nothing called blind until tested on the real Mac; no claim stronger than PRD section 11 | NFR-08, NFR-10 |

### 1.2 Facts from research that shape the answer

1. A stdio MCP server is a child of the agent and runs outside Claude Code's sandbox; it is the only face that works under default agent sandboxes (R3 F3, F13, F14). Sandboxes are not a boundary in either direction (R3 C12).
2. MCP has two live protocol eras: the `initialize` handshake (2025-11-25 and earlier) and the stateless 2026-07-28 revision with `server/discover` and per-request `_meta` (R3 F1, F8, V1; changelog re-checked 2026-12-06).
3. Codex kills a tool call at 60 seconds by default; Claude Code moves an MCP call to the background after 2 minutes; the Ask popup waits 5 minutes (R3 F10, F11, V8, V9).
4. MCP gives a server no way to authenticate its client (R3 F5). Unix-socket peer pid and audit token are racy: they name the last process that did I/O, looked up by pid at query time (R1 F-14, 8.1 row 24, A8). This supersedes the `LOCAL_PEERTOKEN` identity plan in R3 4.2 and R4 S10 and 3.4. The reliable facts are uid (`getpeereid`, XPC euid) and, over XPC only, a code-signing requirement checked by the system per message (R1 F-12, F-21, 8.3).
5. A launchd daemon cannot use the Secure Enclave or Touch ID; approvals are signed in the owner-session app and verified by the core (R1 8.2 A1, TN3137).
6. Chromium reads the user-level native-messaging manifest first, and the extension ID can be cloned, so the browser channel is reachable by any same-user process (R4 B1 correction, 8.3 C-1).
7. An agent with CDP can read any filled field and can serve its own page under the real origin (R4 C1). PD-22 already accepts this.

## 2. Options

The surface has one main shape decision and four sub-decisions. Each option below is viable unless marked otherwise.

### Option A (recommended): signed shim and CLI over XPC, tool-based blind HTTP first, data-plane gateway second, core-served SSH socket, MV3 extension over native messaging

- One signed binary with two faces: `vault mcp` (stdio MCP server, the shim) and the CLI. Both reach the core over XPC on a "request" Mach service whose listener requires the vault team's signing identity for the shim and CLI (R1 8.3 items 2 and 3).
- Blind HTTP: the MCP `http_request` tool (and `vault http`) first; the HTTP gateway (`/h/<host>/` path scheme) second, as a data plane only. No control-plane operation is reachable over HTTP.
- SSH: the core speaks RFC 9987 plus `session-bind@openssh.com` on a Unix socket in `<vault-dir>/run/`, with OpenSSH's sign-time checks ported (R4 recommendation 1, rules 1 to 11).
- Browser: MV3 extension, native-messaging host (a tiny vault binary) on a separate "fill" Mach service, core pushes fill commands over a long-lived port with async request and reply messages.
- Approvals: only `request_access` raises a popup on behalf of an agent. Data-plane calls (gateway, SSH, `http_request`, fill) never wait; they answer `approval_required` at once.

### Option B: local HTTP control plane

A Streamable HTTP MCP endpoint plus a REST API on loopback, used by every agent and the extension, with the same gateway for SDK traffic. No shim. Viable for clients with HTTP MCP support, but: no process tie for sessions (R3 F7), 60-second default request timeouts in Claude Code HTTP and Codex (R3 F10, F11), no peer identity on TCP (R1 3.3), DNS rebinding and CSRF exposure on every operation including approvals requests (R3 F4, F21), and blocked by default agent sandboxes (R3 F13, F14).

### Option C: transparent CONNECT proxy with a per-session CA for blind HTTP

Same as A for MCP, CLI, SSH and browser, but blind HTTP goes through `HTTPS_PROXY` plus CA environment variables (Infisical Agent Vault pattern, R3 F26). Covers hardcoded-host tools in theory. In practice Go before 1.27 and Go 1.27 modules declaring an older `go` line ignore `SSL_CERT_FILE` on macOS, Apple's curl behaviour is unknown, Node needs an unstable flag, agent harnesses set their own proxy variables, and the CA key becomes a high-value target (R3 F15 to F19, V13). Viable only as a later compatibility mode.

### Option D: R3/R4 as written: Unix sockets for every face, identity by peer token

Shim, CLI, SSH and extension host all reach the core over Unix sockets, and the core identifies callers by `LOCAL_PEERTOKEN` and per-session sockets created by a launcher (R3 4.1, 4.2; R4 recommendation 2). Viable for function, but the identity it relies on is racy by source (R1 F-14, A8), it gives up the per-message code-signing filter that keeps non-vault programs off the request protocol and keeps the approval class separate, and it needs a launcher component for per-session SSH sockets.

### Sub-decision options

| Sub-decision | Options considered | Chosen |
|---|---|---|
| SSH implementation | S1 custom agent in the core with full bind enforcement (R4 3.1 A); S2 stock OpenSSH `ssh-agent` under the core account with `ssh-add -h` and `SSH_ASKPASS` (R4 C-4); S3 `vault ssh` wrapper where the core is the SSH client (R4 3.1 C); S4 plain agent with no bind (R4 3.1 B, cannot meet PD-25) | S1, with S2 as a differential test oracle |
| SSH session attribution | per-session sockets created by a launcher (R4 3.4 A); one shared socket plus an advisory ancestry label (R4 3.4 B) | one shared socket, advisory label |
| Browser transport | native messaging (R4 3.2 A); localhost HTTP or WebSocket (R4 3.2 B); core drives CDP (R4 3.2 C); vault-run login (R4 3.2 D, deferred) | native messaging |
| Passkeys | main-world `navigator.credentials` override with native fallback (R4 3.3 A); `chrome.webAuthenticationProxy` (R4 3.3 B); CDP virtual authenticator (R4 3.3 C, rejected: key crosses to agent side); macOS credential provider (R4 3.3 D, no evidence Chromium honours it) | override for `get()` only; `create()` passes through to the native implementation |

## 3. Comparison

| Criterion | A (recommended) | B (local HTTP control plane) | C (CONNECT + CA) | D (Unix sockets, peer token) |
|---|---|---|---|---|
| Security | Per-message code-signing filter on the request and fill classes; no approval or admin path over HTTP; gateway is data plane only with token, Host and Origin checks; no CA | Every operation exposed to browser CSRF and DNS rebinding defences; no peer identity; more attack surface | Adds a CA key that can mint certificates for every host trusted by opted-in tools; domain fronting risk if SNI and Host are not cross-checked (R3 F15) | Same reach as A, but identity facts are racy and any same-user process speaks the request protocol with any binary |
| Correctness of PD rules | All PD-07, PD-10, PD-25 rules enforced in one core path; approvals only through `request_access` | Same core rules, but sessions have no process tie (PD-03 weaker) | Same as A; blindness depends on each tool honouring env vars, so a "blind" claim is fragile (PD-25, NFR-10) | Same as A |
| Reliability | Works under default sandboxes via the shim; 50-second wait cap fits every known client timeout | Breaks on 60-second HTTP defaults and default sandboxes | Highest breakage: per-tool, per-runtime certificate failures that agents then "fix" by disabling verification | Same as A for reach; sandboxes may block sockets for CLI (also true in A) |
| Performance | One local hop; streaming gateway; negligible next to the API call | Similar | TLS termination and re-encryption per connection | Similar |
| Operational and maintenance cost | Two MCP eras to maintain in one shim; one egress engine shared by tool and gateway; SSH parser to fuzz | One HTTP API, but CSRF and rebinding tests forever | CA issuance and rotation, env injection, per-tool compatibility matrix | Launcher for SSH sockets; socket ACLs per face |
| Complexity | Moderate: three Mach services, two sockets, one TCP listener | Lower code, higher security reasoning | Highest | Moderate, plus a launcher |
| Reversibility | High: the gateway and CONNECT mode can be added or removed without touching the tool contract; envelope is transport-agnostic | Hard to retract an HTTP control API once agents depend on it | Medium | Medium; moving from sockets to XPC later changes every client binary |

## 4. Failure modes and edge cases

### 4.1 Option A

| Failure or edge case | Effect | Handling in the contract |
|---|---|---|
| Client pins the shim to the legacy MCP handshake for 7 days after one failed probe (Claude Code, R3 F8, V6) | New-era features (tasks) unavailable | Shim serves both eras fully; tasks are an optimisation, polling is the floor |
| Client restarts or lazily starts the shim (R3 V2, V9) | Shim lifetime is not one agent run | Session is keyed to the agent root process, not the shim (section 6.6) |
| Agent launched through a wrapper (`npx`, a script) | Shim's parent is the wrapper, not the agent | Setup registers the shim binary directly (no wrapper); spike S1 checks each client |
| Agent hits the 60-second tool timeout during an Ask wait | Call killed | `request_access` blocks at most 50 seconds, then returns `awaiting_owner`; re-call joins (C-3) |
| Codex or Claude Code sandbox blocks the CLI's Mach lookup or the gateway socket | CLI and gateway unusable from sandboxed shell | MCP tools cover everything; CLI prints the exact setting to change; vault never edits sandbox settings (R3 4.5) |
| Hostile same-user process runs the genuine shim or CLI | It is a client like any other | Expected (PD-03, R1 S6); limits that hold are guard levels, recorded places, Touch ID signature and the vault-wide cut-off |
| Gateway TCP port squatted after a core restart (R3 C3) | Stale client sends its vault token and request body to the squatter | Tokens die at core restart (PD-04 makes restart a fresh start), so the squatter gets a dead token and the agent's own payload, never a vault secret; Unix socket preferred; clients fetch the URL every run |
| Upstream echoes the key | Key reaches the agent | Response scrubbing of exact, base64, base64url and percent-encoded forms; transformed echoes are not caught (stated limit) |
| Upstream redirect to another host | Credential could follow | Gateway and tool never follow redirects; only same-host URLs are rewritten to gateway form |
| Absolute same-host URLs in response bodies (pagination) | SDK follows them directly with the placeholder token | Fails safe (upstream rejects the placeholder); `Link` and `Location` are rewritten, bodies are not |
| Request from a browser-hosted local agent (sends `Origin`) | Gateway refuses it | Stated limit; such agents use MCP or CLI (R3 C9) |
| Timing difference between "nothing" and "Never" | PD-10 oracle | One code path; spike S7 measures |
| SSH client that never sends `session-bind` (some libssh2, Go, IDE clients) | Signing refused | Fail closed by design; spike S4 lists which clients work |
| SSH first login while an Ask popup is open | `LoginGraceTime` (120 s default) expires (R4 S7) | SSH path never raises popups; the agent calls `request_access` first |
| SSH refusal reason cannot travel in the agent protocol (only `SSH_AGENT_FAILURE`) | AG-13 unmet on the SSH channel itself | Reason recorded per session and returned by the `session` tool and `vault why` |
| A same-user process writes a user-level native-messaging manifest or clones the extension ID | It receives fill commands, including values | Accepted under PD-22: the same values are readable from the page; nothing behind the channel is broader than the guard level already allows |
| Two browser channels connected (two browsers, or a fake host) | Fill could go to the wrong one | Core asks every channel to locate the page; exactly one tab across all channels must match or the fill is refused |
| Service worker killed during a 5-minute passkey popup (R4 C-6) | Lost reply | Async port messages only; no single long event; spike S6 |
| Conditional passkey `get()` on page load | Unbidden popups would count toward the cut-off | Vault answers only modal `get()`; conditional requests pass to the native implementation |
| Silent conditional passkey `create()` (R4 P1 correction) | Credential created without the owner | Vault never handles `create()`; passes through to the native implementation |
| Ego Lite does not load the extension or run native messaging (E-4) | No fill path in the founder's browser | Build gated on spike S5; fallback Chrome for agent logins |

### 4.2 Option B

Approval requests killed at 60 seconds on HTTP MCP by default; no session tie; a CSRF or Host-check bug turns any web page into a vault client for every operation; default sandboxes block loopback for both Claude Code and Codex.

### 4.3 Option C

Silent fallback to unverified TLS by an agent "fixing" certificate errors; Go and Apple curl tools fail; CA key theft from the core account mints certificates for every opted-in tool; collision with Claude Code's own `tlsTerminate` proxy variables (R3 F15); name constraints untested (R3 T11).

### 4.4 Option D

Peer token names the wrong process after descriptor passing or a fast exit and pid reuse (R1 A8); any same-user program, signed or not, speaks the request protocol; per-session SSH sockets need a launcher that clients bypass by keeping their own `SSH_AUTH_SOCK`.

## 5. Evidence

| Claim used here | Source | Status |
|---|---|---|
| MCP 2026-07-28 removes `initialize` and sessions; requires `server/discover`; per-request `_meta` keys `io.modelcontextprotocol/protocolVersion`, `clientCapabilities`, `clientInfo`; `resultType` required; `UnsupportedProtocolVersion` is `-32022`; servers needing cross-call state use server-minted handles in tool arguments | https://modelcontextprotocol.io/specification/2026-07-28/changelog.md (re-checked 2026-12-06); R3 F1, V1 | VERIFIED |
| Tasks moved to extension `io.modelcontextprotocol/tasks` (Beta, destination Core); `CreateTaskResult` with `resultType: "task"`, `taskId`, `ttlMs`, `pollIntervalMs`; statuses `working`, `input_required`, `completed`, `failed`, `cancelled`; poll with `tasks/get`; `tasks/cancel` is cooperative; "Never return a task to a client that did not declare support" | https://modelcontextprotocol.io/extensions/tasks/overview.md and https://modelcontextprotocol.io/extensions/overview.md (fetched 2026-12-06) | VERIFIED |
| Extensions on initialize-era versions travel in `capabilities.extensions` but are not in those schemas | https://modelcontextprotocol.io/extensions/overview.md | VERIFIED |
| Claude Code runs both MCP eras, can skip probing a stdio server for 7 days; stdio has no per-request timer; HTTP 60 s; auto-background after 120 s; tasks on 2026-07-28 from v2.1.304 with conditions | R3 F8, F10, V6, V8, C8; https://code.claude.com/docs/en/mcp.md, https://code.claude.com/docs/en/env-vars.md | VERIFIED in R3 section 8 (tasks version from R3 C8, not re-fetched here) |
| Codex default tool timeout 60 s; lazy stdio start | R3 F11, V9; https://developers.openai.com/codex/config-reference.md | VERIFIED |
| Elicitation must not carry secrets and is answered by the client | R3 F6, V5 | VERIFIED |
| Unix peer pid and token are last-I/O and racy; `getpeereid` uid reliable | R1 F-14, 8.1 rows 24 and 25, A8; XNU `uipc_usrreq.c` | VERIFIED |
| A socket-only service may be served directly with a uid check by `getpeereid` instead of a user-side bridge | R1 4.2 item 3 (alternative stated there); chosen here for the SSH and gateway sockets because the bridge would verify nothing more | design choice |
| XPC per-listener code-signing requirement; never set twice; one Mach service per class; check euid equals owner; log asid | R1 F-12, 8.3 items 2 and 3, A4 | VERIFIED |
| Core can read peer start time and parent pid across uids; attribution is advisory and spoofable | R1 8.1 row 13, A5 | VERIFIED |
| No agent-runnable vault binary writes to caller-chosen paths | R1 8.2 A2, 8.3 item 5 | VERIFIED (doc); same-team write behaviour UNVERIFIED (R1 T-18) |
| Minimum app version floor against downgrade to old signed builds | R2 8.2 C2 | design recommendation |
| Approval statement fields (action, secret, place, session, expiry, display digest) | R2 4.5, C4, C5 | design recommendation |
| Gateway leaks: redirects keep `Authorization` across scheme change in Go; host parsing confusions; absolute URLs; PD-10 oracle; polling is not replay | R3 V24, C4, C5, C7, C8 | VERIFIED (Go source); others are design findings |
| Port squatting on loopback | R3 C3 | design finding |
| Chrome Local Network Access prompt is partial cover only | R3 F21, V17; https://developer.chrome.com/blog/local-network-access | VERIFIED for Chrome; Safari and Firefox UNVERIFIED |
| Whether Node `fetch`, Deno or Electron renderers send `Origin` to loopback by default | none | UNVERIFIED (spike S2) |
| RFC 9987 is the agent protocol; `session-bind@openssh.com` fields; OpenSSH sign-time checks; fail-open lessons from 9.3, 9.6, 10.5 | R4 S1 to S4, 8.3 C-2; https://www.rfc-editor.org/rfc/rfc9987.txt; https://raw.githubusercontent.com/openssh/openssh-portable/master/PROTOCOL.agent; `ssh-agent.c` | VERIFIED |
| `ssh` binds before listing identities and ignores a failed bind | R4 S3; `sshconnect2.c` | VERIFIED |
| ProxyJump runs a child `ssh -W`, so each hop binds separately | R4 S6 correction; `ssh.c` | VERIFIED as mechanism; runtime UNVERIFIED (R4 T3) |
| `LoginGraceTime` default 120 s | R4 S7; `sshd_config.5` | VERIFIED |
| Host-key records need a trust source; `known_hosts` is agent-writable; GitHub publishes fingerprints | R4 8.3 C-3; https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/githubs-ssh-key-fingerprints | VERIFIED for GitHub; other providers UNVERIFIED |
| SHA-1 RSA refusal via `SSH_AGENT_RSA_SHA2_*` flags | R4 recommendation 1 rule 11; RFC 9987 5.6.1, 8.3 | flags VERIFIED; refusal policy is a design choice |
| Native messaging limits (1 MB host to browser), origin as first argument, user-level manifest wins, extension ID clonable via `key` | R4 B1, 8.2 rows 13, 14, 31 | VERIFIED |
| Service worker 30 s idle, open native port keeps it alive, single event over 5 minutes kills it | R4 B4, 8.2 row 15 | VERIFIED |
| CDP can read filled fields and fake origins | R4 C1, 8.2 row 19 | VERIFIED (commands exist); which reach Ego's agent channel UNVERIFIED (R4 T4) |
| WebAuthn get requires UP; conditional create MUST set UP and UV false unless performed explicitly | R4 P1 and correction; https://raw.githubusercontent.com/w3c/webauthn/main/index.bs | VERIFIED from spec source |
| Extensions provide passkeys only by replacing `navigator.credentials` | R4 P2; Bitwarden contributing docs | VERIFIED |
| TOTP defaults and otpauth format | R4 T1, T2; RFC 6238, RFC 4226 | VERIFIED |
| Ego Lite loads extensions and runs native messaging | R4 B6 | UNVERIFIED (spike S5, E-4) |
| Public Suffix List as the registrable-domain source for fill matching | not researched in R1 to R6 | UNVERIFIED as a dependency choice; standard practice in browsers from memory |

## 6. Recommendation and interface contract

**Decision: Option A.** Build the MCP shim and CLI over XPC first, with `http_request` as the first blind HTTP path; build the gateway second; ship the core-served SSH agent; gate browser fill on the Ego Lite spike.

### 6.1 Topology

| Face | Process | Reaches core by | Core-side check |
|---|---|---|---|
| MCP shim (`vault mcp`) | child of the agent, owner uid | XPC Mach service `request` | code-signing requirement: vault team, shim or CLI identifier, version not below the floor (R2 C2); euid equals owner uid; asid logged |
| CLI (`vault ...`) | same binary, any owner process | XPC `request` | same |
| Native-messaging host | started by the browser, owner uid | XPC Mach service `fill` | requirement: native host identifier; euid equals owner |
| Vault app (popups, owner actions) | owner session | XPC Mach service `owner` | requirement: app identifier. Not agent-facing; listed only to show that no agent face can reach it |
| SSH agent | core | Unix socket `<vault-dir>/run/ssh-agent.sock` | directory writable only by the core account; `getpeereid` uid equals owner at accept, else close |
| Gateway, Unix | core | Unix socket `<vault-dir>/run/gateway.sock` | same uid check, plus gateway token |
| Gateway, TCP | core | `127.0.0.1:<random port per core start>` | gateway token, Host, Origin and fetch-metadata checks |

Rules that bind every face:

- No agent face can submit an approval signature or an owner action, whatever the message says (R1 4.2 item 2).
- No agent-runnable vault binary writes to a caller-chosen path, extracts archives or runs an updater (R1 A2). The CLI has no `--output` flag; hand-over prints to stdout.
- The core parses all agent input as hostile. Whether parsing runs in a separate sandboxed helper (R1 8.2) is for the system architecture; this contract does not depend on it.
- Socket and directory paths stay under 104 bytes (R4 S10).

### 6.2 Common request and reply envelope

Every operation, on every face, maps to one transport-agnostic envelope, so a remote transport for cloud agents (D-09, NFR-05) adds a face without changing operations.

Request fields: `v` (contract version, `1`), `op`, `args`, and fields the core fills itself, never the client: `session` (section 6.6), `face` (`mcp`, `cli`, `gateway`, `ssh`, `browser`), `received_at`. A future multi-user or remote face adds a `principal` set by the core from that face's own authentication; no field the client sends is ever trusted for identity.

Reply fields: `ok` (boolean), `code` (from the vocabulary in 6.9; `ok` replies carry a status code such as `granted` or `awaiting_owner`), `message` (vault-written English, safe to show the model), `request_id` when a request exists, `retry_after_s` when polling is expected, and operation-specific fields.

### 6.3 Order of checks (PD-10 safe)

Every operation runs the same sequence, and no step before step 5 may depend on vault contents in a way the agent can observe.

1. **Transport.** Code-signing requirement and owner uid (XPC, Unix sockets); bind present and valid (SSH); Host, Origin, fetch-metadata and token (gateway). Failure gives a transport-level error that says nothing about secrets.
2. **Syntax.** Schema, place syntax, host normalisation (6.5.3). Purely syntactic; independent of what the vault holds.
3. **Lock.** Vault locked after start (PD-04): `vault_locked`, Free included.
4. **Visibility.** Resolve the target by opaque handle or by place plus kind. No match, a Never secret, a secret whose place is agent-supplied and unconfirmed, an unknown handle and a handle for a Never secret all produce the single result "not visible". The handler builds the `nothing_available` reply from that single result; only the log records which case it was (FR-31). Same body, status, headers and code path; no popup, no cut-off count (PD-07).
5. **Place.** For a visible secret addressed by handle, the place of this use (page site, gateway host, bound SSH host key) must match the recorded place: else `wrong_place`. This reveals nothing new, because the agent already holds the handle.
6. **Level and grants.** Free proceeds, except Free operations that need Touch ID (passkey sign-in, agent-typed value), which are popups under C-1. Ask needs a current grant for this session and purpose; data-plane operations answer `approval_required` at once; only `request_access` creates a popup.
7. **Execute.** Upstream, browser or signing errors.

### 6.4 MCP server (the shim)

#### 6.4.1 Protocol eras

- **Detection.** If the first message is `initialize`, the shim runs the legacy era for this process and answers with the highest version it supports that does not exceed the client's (2025-11-25, 2025-06-18, 2025-03-26). If the first message is `server/discover` or any request carrying `_meta["io.modelcontextprotocol/protocolVersion"]`, it runs 2026-07-28.
- **2026-07-28 duties.** Implement `server/discover` (supported versions, capabilities including `extensions["io.modelcontextprotocol/tasks"]`, `ttlMs`, `cacheScope: "private"`); put `resultType` on every result; return `-32022` (UnsupportedProtocolVersion) for unknown versions; put `serverInfo` in result `_meta`; emit `notifications/message` only when the request carried `logLevel`.
- **Legacy duties.** `initialize`, `notifications/initialized`, `ping`, `tools/list`, `tools/call`, `notifications/progress` when the client sent a `progressToken`. No legacy experimental tasks: the polling floor covers that era.
- **Both eras.** `tools/list` is static and in a fixed order. No resources, prompts, sampling, roots or elicitation. The shim never uses elicitation or `input_required` for approvals (R3 F6). Logs go to stderr only and never contain values.
- **State.** The shim keeps no MCP session state. On start it registers with the core (6.6) and from then on forwards each tool call as one envelope.

#### 6.4.2 Tools

> **Superseded by SA 4.5 to 4.12.** The normative tool contract is [SYSTEM_ARCHITECTURE](../SYSTEM_ARCHITECTURE.md) section 4.5 ("Merged tool contract"), with the check order in 4.4, egress limits in 4.9 and codes in 4.12. This section is kept as the decision record only; where it differs, SA wins (FND-09).

All tools return `structuredContent` (the reply envelope) and a one-line `content` text equal to `message`. Refusals set `isError: true`. `awaiting_owner` and `queued` are not refusals. JSON-RPC errors are reserved for protocol faults (bad JSON, unknown tool, schema violation as `-32602`).

| Tool | Inputs | Output on success | Notes |
|---|---|---|---|
| `find_secrets` | `place` (URL, host, or `ssh://[user@]host[:port]`); `kind` optional filter (`login`, `api_key`, `ssh`, `passkey`) | `matches`: list of `{ref, name, level}` where `level` is `Free` or `Ask`; empty list with the fixed PD-10 message when nothing is visible | The only discovery path (PD-10). `ref` is an opaque, random handle bound to one secret and one place; it is an addressing token, not information about the secret. Kind is an input filter so the output stays name plus level |
| `session` | none | `session` label (reported, see 6.6), `vault` state (`locked`, `approvals_paused`, `touch_id`: `available`, `unavailable`, `absent`), current grants `{ref, name, purpose, expires_at}`, pending requests, `recent_refusals` (code, time, face, ref or place as the agent gave it), `env` for shell use: `SSH_AUTH_SOCK`, `VAULT_GATEWAY_URL`, `VAULT_GATEWAY_SOCKET`, `VAULT_GATEWAY_TOKEN` | How an agent learns SSH refusal reasons and gateway settings. Refusals listed here use the same codes the agent would have seen, so PD-10 holds |
| `request_access` | `ref`; `purpose` (`use`, `handover`, `change_typed`, `change_generated`); `reason` (string, at most 280 characters, shown as untrusted, AG-06); `request_id` optional (to rejoin) | `granted` with `expires_at`; or `awaiting_owner` / `queued` with `request_id` and `retry_after_s`; or a refusal | The only tool that waits. Free plus `use`, Free plus `change_generated`, and Free plus `handover` (switch on) return `granted` at once. `change_typed` always needs Touch ID (PD-08). `handover` refused with `handover_not_enabled` if the switch is off (PD-11). A `change_*` grant is single use |
| `http_request` | `method`; `url` (`https://host/path?query`); `headers` optional; `body` (UTF-8) or `body_base64` optional; `ref` optional (needed only if two secrets cover the host); `max_response_bytes` optional (default 256 KiB, cap 1 MiB) | `status`, `headers` (filtered), `body` or `body_base64`, `truncated`, `scrubbed`, `redirect_location` when status is 3xx | Same egress engine and rules as the gateway (6.5). Never waits |
| `fill` | `mode` (`login`, `code`, `new_password`, `signup`); `page_url` (required); `ref` optional; `submit` (default true for `login` and `code`, false for `new_password` and `signup`); for `signup`: `name`, `username` | `filled` (field roles, never values), `submitted`, `second_step` (`code_held` or `none_held`), `label` (`agent can see this`), `change_id` for `new_password` and `signup` | See 6.8 |
| `confirm_change` | `change_id`; `site_accepted` (boolean) | `confirmed` or `discarded` | Promotes or drops a pending generated password (R4 G2). Agent-supplied and untrusted; worst case the owner restores a version (PD-21) |
| `create_secret` | `place`; `name`; `kind` (`login` or `api_key`); for `login`: `username`, and `password` or `generate: true`, optional `totp_uri`; for `api_key`: `value`, `header` (suggested), `prefix` (suggested, for example `Bearer `) | Always the same: `pending_owner`, a `ref`, and the message "Saved. It cannot be used until the owner confirms it in the vault window." | Every agent-created secret has an agent-supplied place, so every one is pending (PD-08) and starts at Ask (PD-09). The reply never varies with whether the place is already covered, including by a Never secret. Typed values set the label (PD-09). Header and prefix are suggestions the owner confirms with the place (PD-08: place of use is owner-only) |
| `set_value` | `ref`; `value` or `generate: {length, charset}` | `changed` with new version number | Needs a single-use `change_typed` or `change_generated` grant (PD-08); never on Never (answers `nothing_available`). Previous version kept (PD-21) |
| `reveal` | `ref` | `value`, `label_set: true` | Hand-over (PD-11). Needs the owner switch; on Ask needs a `handover` grant; logged and labelled |

No delete, no guard-level, place, label or hand-over-switch operation exists on any agent face (FR-29, AG-10).

#### 6.4.3 Waiting for the owner: tasks and polling (C-2, C-3, PD-07)

- **Request identity.** The core mints `request_id` (128-bit random) when a popup request is created. It is the join key on every face. A re-call of `request_access` with the same `request_id` from the same session joins the open request; it is not a replay and does not open a second popup or add to the cut-off (C-3). A `request_id` from another session gets `nothing_available`.
- **States.** `queued` (accepted, popup not yet shown, another popup on screen), `awaiting_owner` (popup shown, 5-minute clock running, PD-07), then terminal: `granted`, `denied`, `no_answer`, `touch_id_unavailable`, `approvals_paused`, `vault_locked`. A queued request never shown expires after 15 minutes as `no_answer` and does not count toward the cut-off (C-2). A terminal result can be re-read with the same `request_id` (no new popup, so this is not a replay): a `granted` result while the grant is live, a refusal for 5 minutes after it ended. This covers a client that was killed just as the owner answered. After that, the `request_id` gets `nothing_available` and the agent must ask again (PD-07 no replay). Only an owner yes on a shown popup resets the cut-off count.
- **Tasks (2026-07-28 era only).** If and only if the request's `_meta` client capabilities declare `io.modelcontextprotocol/tasks`, `request_access` returns `CreateTaskResult` with `taskId` equal to the `request_id`, status `working`, `ttlMs` of 1,260,000 (15 minutes queue plus 5 minutes shown plus one minute margin) and `pollIntervalMs` of 2,000. `tasks/get` returns `working` until terminal, then `completed` with the same tool result a synchronous call would give (refusals included, as `isError` tool results). `failed` is used only for JSON-RPC faults. `tasks/cancel` is acknowledged; a popup already on screen stays until it ends, because the owner may be mid-Touch ID, and its outcome still counts. `input_required` is never used.
- **Polling floor (both eras).** Without tasks, `request_access` blocks at most 50 seconds, sending `notifications/progress` every 10 seconds when a `progressToken` was given, then returns `awaiting_owner` or `queued` with `request_id` and `retry_after_s: 2`. 50 seconds sits under Codex's 60-second default and Claude Code's 2-minute auto-background (R3 F11, V8).
- **Session end.** If the session ends while its request is open, the popup is withdrawn. It counts toward the cut-off (PD-07 counts every popup that ends without a yes), so starting and abandoning requests cannot be used to dodge the count.

### 6.5 Blind HTTP: `http_request` first, gateway second

#### 6.5.1 Shared egress engine (both faces)

- **Destination.** HTTPS only; port 443 unless the owner recorded another; the vault resolves DNS itself, pins the address for the connection, and refuses loopback, private, link-local and cloud metadata ranges unless the owner recorded the host as private (R3 option a, F26). TLS with system roots, SNI and `Host` from the recorded host. Nothing is added to system trust (PD-25, SEC-21).
- **Injection.** Exactly one header, as recorded by the owner (name plus optional prefix), replacing any agent value (PD-25). Keys that need any other placement (query parameter, signature such as AWS SigV4) are hand-over only (C-5, R3 C6) and answer `unsupported` here.
- **Request headers removed.** `Authorization`, `Proxy-Authorization`, `Cookie`, the recorded header name, every `Vault-*` header, hop-by-hop headers (`Connection`, `Keep-Alive`, `TE`, `Trailer`, `Upgrade`, `Proxy-Connection`), and `Forwarded` and `X-Forwarded-*`. `Accept-Encoding` is forced to `identity` so responses can be scanned. WebSocket upgrades: `unsupported` on day one.
- **Redirects.** Never followed (R3 V24). A 3xx goes back to the agent with `Location` rewritten only if it points to the same recorded host over HTTPS (relative paths included); any other `Location` passes unchanged, and the agent's own client following it carries only the placeholder token, which fails safe.
- **`Link` header.** Same-host absolute URLs are rewritten to gateway form (R3 C5). Bodies are never rewritten.
- **Response headers removed.** `Set-Cookie` (a credential minted from the key), any upstream `Vault-*` header.
- **Scrubbing.** Before any byte reaches the agent, the engine scans headers and body for the injected value in raw, standard base64, base64url (padded and unpadded), percent-encoded and JSON-escaped forms. Matches are replaced with `[vault-redacted]`, the reply carries `scrubbed: true` (tool) or `Vault-Scrubbed: 1` (gateway), and the event is logged. Streaming and server-sent events are scanned with a carry-over window one byte shorter than the longest encoded form, so a value split across chunks is still caught; `Content-Length` is dropped and chunked encoding used when a replacement changes the length. A response with a `Content-Encoding` the engine cannot decode is refused as `upstream_error` (`unscannable_response`). Stated limit: a value the upstream transforms in any other way (hashed, split, reversed) is not caught (R3 section 5 risk 6).
- **Logging.** Method, host, path, status, byte counts, scrub events. Never header values or bodies.
- **Limits.** Request body 32 MiB; upstream connect 10 s; first byte 60 s; gateway responses stream without a size cap; tool responses truncate at `max_response_bytes`. These are starting values for spike S2.

#### 6.5.2 Gateway: transport and authentication

- **Listeners.** Unix socket `<vault-dir>/run/gateway.sock` (preferred: no squatting, because only the core account can create entries there) and TCP `127.0.0.1:<port>`, a fresh random port at each core start. The core refuses to serve TCP if the bind fails and picks another port. No `::1`, no other interface.
- **Discovery.** Agents get the URL, socket path and token from the `session` tool or `vault env` on every run; they never cache a port across runs (R3 C3).
- **Token.** 256-bit random from the OS generator, prefix `vgw_`, minted per session without a popup, valid until the session ends or the core restarts. It authorises the session; grants for Ask secrets are separate. The client sends it either in `Vault-Token` or in the recorded credential header in place of the real key, so unmodified SDKs work by setting `base_url` and `api_key` (R3 option a). The gateway validates it, strips it, and injects the real value. Free secrets still need the token: it is the CSRF and DNS-rebinding defence, not a permission.
- **Browser defences.** `Host` must be exactly `127.0.0.1:<port>` or `localhost:<port>` (TCP) or absent or `localhost` (Unix socket); any `Origin` header present means refusal; `Sec-Fetch-Site` other than `none` means refusal; `OPTIONS` gets 403 with no CORS headers; the token's header forces a preflight in browsers. Chrome Local Network Access is extra, not relied on (R3 F21). Stated limit: browser-hosted and Electron-renderer agents that send `Origin` cannot use the gateway and must use MCP or the CLI (R3 C9).
- **Other local accounts.** The Unix socket checks uid; TCP cannot, so it relies on the token, which lives only in the owner's processes.

#### 6.5.3 Gateway path scheme and host normalisation

Request target form: `/h/<host>[:<port>]/<path>[?<query>]` maps to `https://<host>[:<port>]/<path>[?<query>]`.

Routing works on the raw request target, before any library normalises it. The host segment is accepted only if all of these hold; otherwise the reply is `bad_host` (step 2 of 6.3, independent of vault contents):

1. Absolute-form (`GET https://...`) and authority-form (`CONNECT`) targets are refused.
2. The segment contains only lowercase ASCII letters, digits, `-` and `.`, plus an optional `:` and 1 to 5 digits. Uppercase, `%`, `@`, `\`, `[`, `]`, whitespace and any non-ASCII byte are refused, never normalised. IDN hosts must be written as A-labels (`xn--`) and match only an A-label the owner recorded.
3. No empty label, no leading or trailing dot, no label over 63 characters, total length at most 253.
4. Not an IPv4 or IPv6 literal unless the owner recorded that literal.
5. A port is accepted only if it equals the recorded port; `:443` is refused when the record has no port, so there is one spelling per host.
6. The rest of the path is passed byte for byte; a path containing `/../`, `/./` or an encoded slash (`%2f`, `%2F`) in its first segment is refused, so traversal cannot change the host segment.
7. The canonical host is then compared exactly to the recorded hosts (C-4: one exact API host, no subdomains, no wildcards).

If two visible secrets cover the host, the client selects one with the `Vault-Secret: <ref>` header; without it the reply is `ambiguous_secret` with the names (names are already visible through `find_secrets`).

#### 6.5.4 Gateway replies

Every reply the vault writes itself (as opposed to an upstream response) carries `Vault-Reply: 1` and a JSON body with the envelope, so an upstream 403 is never mistaken for a vault refusal. Upstream responses never carry `Vault-Reply`.

| Case | Status | `code` |
|---|---|---|
| Host, Origin, fetch-metadata or `OPTIONS` check failed | 403 | `forbidden_request` |
| Missing or invalid token | 401 | `invalid_token` |
| Bad host segment or target form | 400 | `bad_host` |
| Vault locked | 503 | `vault_locked` |
| No secret, Never secret, unconfirmed agent-supplied place (identical) | 404 | `nothing_available` |
| Two visible secrets, no selector | 409 | `ambiguous_secret` |
| Ask secret, no current grant for this session | 403 | `approval_required` |
| Key must travel other than one header | 501 | `unsupported` |
| DNS, blocked address, TLS or connect failure, unscannable response | 502 | `upstream_error` (with `detail`) |
| Upstream timeout | 504 | `upstream_error` |

The `nothing_available` reply has the same bytes (apart from `Date`) for all three cases.

### 6.6 Session identity (PD-03): verified and reported

#### 6.6.1 What the core verifies and what it only reports

| Fact | How the core gets it | Status | Shown in popup as |
|---|---|---|---|
| The caller is a genuine vault binary of the request or fill class, at or above the version floor | XPC listener code-signing requirement, checked by the system per message (R1 F-12, R2 C2) | Verified | not shown (true of every request) |
| The caller runs as the owner's macOS account | XPC euid; `getpeereid` on Unix sockets (R1 F-14) | Verified | not shown |
| Audit session (console or SSH login) | XPC asid | Verified, connection time | shown only if not the console session |
| SSH destination host key | `session-bind` signature verified by the core (R4 S2) | Verified | "server key recorded for `<host>`" |
| Gateway and tool destination host | parsed and dialled by the core | Verified | the recorded host |
| Agent program path, signing identity, start time, ancestry | pid from XPC or socket (racy), then `kern.proc.pid` start time and parent, `proc_pidpath`, `SecCodeCopyGuestWithAttributes` (R1 8.1 row 13, F-21) | Reported: a hostile agent can stage it (R1 A5) | "Reported by macOS: `<program>`, started `<time>`" in a visually secondary style |
| MCP `clientInfo` | client-sent | Claimed by the agent | "The agent calls itself `<name>`" |
| Reason | client-sent | Claimed, untrusted (AG-06) | quoted and marked untrusted |

**Conflict to record, not overturn.** FR-12 and AG-07 say the popup shows who is asking "as verified by the vault". The vault can verify only that a genuine vault binary running as the owner asked. It cannot verify which agent program is behind that binary (R1 4.1, S6, A5). This document keeps PD-03's popup content but labels the program and start time as "reported", and recommends the PRD wording change from "verified" to "reported by macOS". Section 11 of the PRD already says no safety limit depends on this.

#### 6.6.2 Session rules

- **Session root.** A session is identified by its root process: the pair (pid, start time) as reported by the kernel. Start time defeats pid reuse for labelling purposes.
- **MCP.** On start, the shim registers with the core; the root is the shim's parent. A restarted or lazily started shim under the same parent joins the same session, so shim lifetime does not matter (R3 V2, V9). Setup registers the shim binary directly, never through `npx` or a script, so the parent is the agent (spike S1).
- **`vault run -- <command>`.** For agents with no MCP: the CLI starts the command as its child and registers itself as the root. The session lasts until that child exits.
- **CLI, SSH socket, gateway Unix socket.** The core walks the caller's ancestors and joins the nearest live registered root. If none is found, the call is a one-shot session: it can use Free secrets directly, but `request_access` and gateway-token minting (`vault env`) are refused with `session_required` before any popup is created. Otherwise a one-shot caller could raise a popup it can never rejoin or use, and the abandoned popup would count toward the cut-off.
- **Gateway TCP.** The session is the one the token was minted for.
- **End.** A session ends when its root process exits (checked on each request and by a periodic sweep comparing pid and start time) or at core restart. Ending removes grants, the gateway token and open popups. Grants expire separately: each lasts at most one hour (PD-02), and the session, its token and its Free access continue after a grant expires.
- **Stated limit.** Any same-user process can start a shim, run the CLI inside an agent's process tree, or read a token from the agent's environment. Sessions keep honest agents' approvals apart and end approvals at exit; nothing more (PD-03, R1 S6).

### 6.7 SSH agent

#### 6.7.1 Protocol surface

- **Socket.** One shared socket, `<vault-dir>/run/ssh-agent.sock`. Agents set `SSH_AUTH_SOCK` to it (value from the `session` tool or `vault env`). One socket instead of per-session sockets because sessions are labels, not a boundary, and a launcher would be a component with no requirement behind it.
- **Messages served.** `SSH_AGENTC_REQUEST_IDENTITIES`, `SSH_AGENTC_SIGN_REQUEST`, `SSH_AGENTC_EXTENSION` with `session-bind@openssh.com` and RFC 9987 `query`. Every other message (add or remove identity, lock, unlock, smartcard, constrained add) gets `SSH_AGENT_FAILURE`. Keys enter the vault only through import or generation in the vault window, never from an SSH client.
- **Identity list.** Empty on a connection with no valid bind. After a bind, only keys that are visible to agents (Free, or Ask with a current `use` grant for this session), whose recorded hosts include the bound host key. Never keys never appear (PD-10). This also avoids servers' limit on offered keys (R4 recommendation 1).
- **Popups.** The SSH path never raises a popup. For an Ask key the agent calls `request_access` first; otherwise the key is not listed and the login fails. This avoids the `LoginGraceTime` race (R4 S7) and keeps one approval path.

#### 6.7.2 Sign-time refusal rules (port of OpenSSH, R4 recommendation 1 and 8.3 C-2)

The core returns `SSH_AGENT_FAILURE` and records the reason for the session when any rule fails.

1. No valid bind on this connection: refuse (fail closed).
2. Exactly one bind per connection, with `is_forwarding` false. A forwarding bind, a second bind, a failed bind, or a bind with a host-key type the core cannot verify poisons the connection: every later list or sign request on it fails.
3. Binds are processed identically whether the vault is locked or not (the OpenSSH 10.5 lesson; PD-04 makes the vault locked at every start). A connection never becomes usable without a valid recorded bind.
4. The bound host key must be in the owner's recorded host keys for this key.
5. The data must parse strictly as `SSH_MSG_USERAUTH_REQUEST`: `sig_follows` = 1, service `ssh-connection`, method `publickey` or `publickey-hostbound-v00@openssh.com`, request key equal to the signing key, matching algorithm, no trailing bytes. Anything else, including sshsig, is refused (PD-25: no commit signing).
6. The session identifier inside the data must equal the bound session identifier.
7. If the method is host-bound, the embedded host key must equal the bound host key.
8. If the owner recorded a user name for the host, the request's user must match; the user name is length-capped.
9. RSA keys sign only with `SSH_AGENT_RSA_SHA2_256` or `SSH_AGENT_RSA_SHA2_512` flags; SHA-1 RSA is refused. DSA keys are not imported.
10. Caps from OpenSSH: message length 256 KiB, session identifier length and count, user name length. At most 8 sign requests per connection (a login needs one or a few; R4 C-8 side-channel note).
11. Guard level and grant (6.3 step 6): Free signs; Ask signs only with a current `use` grant for this session; the vault must be unlocked.

New keys the vault generates (PD-15 replacement keys) are Ed25519. Imported Ed25519, ECDSA (P-256, P-384, P-521) and RSA keys are accepted. Signing uses a vetted, side-channel resistant library chosen by the language decision (RFC 9987 section 10); no hand-written signature code. The stock OpenSSH `ssh-agent` with `ssh-add -h` constraints is used as a differential test oracle for the parser and checks (R4 C-4), and the parser is fuzzed.

#### 6.7.3 Host-key trust source (R4 C-3)

Recording a host key is an owner action with Touch ID in the vault window (PD-06, PD-08). The record states where the key came from, and the vault shows that source wherever the host appears:

| Source | Strength | Notes |
|---|---|---|
| Built-in list of provider keys shipped in the signed app (GitHub first) | Strong | Taken at build time from the provider's published page (GitHub: VERIFIED; others UNVERIFIED until checked at build time); updated with releases |
| Host certificate authority public key the owner enters | Strong | Any host key signed by that CA for the recorded name is accepted |
| Fingerprint the owner obtained out of band (server console, provider dashboard) and typed or pasted in the vault window | Strong if the owner's source is right | |
| "Seen on first connection": the key from a verified bind on a pending host, confirmed by the owner | Weak, labelled "not independently verified" | Needed for personal servers whose owners never see a fingerprint. Because a signature is bound to its session identifier, a first-connection attacker gains no reusable signature; the risk is that the owner approves a host the agent chose. Stated plainly in the confirm screen |

The owner's `known_hosts` file is never a trust source, because agents can write it; it may be shown as a hint only.

ProxyJump: each hop is a separate `ssh` process with its own bind, so each jump host needs its own recorded key and must be allowed for the key used there (R4 S6). Agent forwarding is refused (rule 2).

### 6.8 Browser fill and passkeys

#### 6.8.1 Components and channel

- **Extension.** MV3; content scripts in the isolated world at `document_start` in all frames; one small main-world script for the passkey override; service worker relays to the native host; nothing secret is ever stored in `chrome.storage` (R4 C1 consequences).
- **Native host.** A tiny vault binary that the browser starts; it connects to the core's `fill` Mach service and relays JSON both ways. It keeps no state and no secrets.
- **Manifests.** Written at the user level for each supported browser during setup. A root-owned system manifest adds nothing because the user-level one wins (R4 B1 correction). Stated limit: any same-user process can replace the manifest or clone the extension ID; whatever reaches the channel is never broader than what the guard level already lets an agent obtain, and PD-22 already labels every filled login.
- **Messaging.** One long-lived `connectNative` port per browser profile, opened by the service worker at startup. Every exchange is an asynchronous message with an `id` and a later reply carrying the same `id`; no single event waits for a popup (R4 C-6). Host-to-browser messages stay under 1 MB.

#### 6.8.2 Port messages

| Direction | Message | Fields |
|---|---|---|
| extension to core | `hello` | browser product and version, extension version, profile hint (all unauthenticated) |
| core to extension | `locate` | `id`, `page_url` |
| extension to core | `locate_result` | `id`, candidate tabs: `{tab_id, top_url, focused}` whose top-level origin equals the origin of `page_url` |
| core to extension | `fill` | `id`, `tab_id`, `expected_origin`, fields by role (`username`, `password`, `one_time_code`, `new_password`) with values, `submit` |
| extension to core | `fill_result` | `id`, filled roles, `submitted`, `error` (`no_fields`, `origin_changed`, `tab_gone`) |
| extension to core | `passkey_get` | `id`, origin and frame URL taken from the browser's `sender` (never from page script), `rpId`, `challenge`, `allowCredentials`, `userVerification`, `mediation`, `timeout` |
| core to extension | `passkey_result` | `id`, assertion or `not_allowed` |

Fill results are accepted only for an outstanding `id`; nothing the host says can widen a request (R1 S9).

#### 6.8.3 Fill flow and rules

1. The agent calls `fill` (MCP) or `vault fill`. Steps 1 to 6 of 6.3 run first; for `login`, `code` and `new_password` the target is the visible login whose recorded site matches `page_url`.
2. The core sends `locate` to every connected channel. Across all channels, exactly one tab must have a top-level origin equal to that of `page_url`; if several, the one whose full URL (without fragment) equals `page_url`; if still not exactly one, the reply is `ambiguous_page`; if none, `no_matching_page`; if no channel is connected, `browser_not_connected`.
3. Site match: the tab's top-level origin must be HTTPS and its registrable domain (Public Suffix List) must equal the recorded site's, unless the owner restricted the record to an exact host. The frame receiving the values must be same-origin with the top level. Mismatch: `wrong_place`. This rule protects against web pages, not against an agent that controls the browser (R4 B3, C1).
4. The core computes the TOTP code at fill time (RFC 6238 defaults or the stored parameters; if under 3 seconds remain in the step, it waits for the next step; never the same code twice in a step).
5. The extension fills in the isolated world, dispatches input events, re-checks the origin immediately before writing values (`origin_changed` otherwise), and submits if asked.
6. The reply never contains a value (FR-20). It always says the login carries the "agent can see this" label (PD-22). For `login`, `second_step` is `code_held` if a TOTP seed exists, otherwise `none_held`, with the PD-17 message: "The vault filled the username and password. It holds no second step for this site. If the site asks for a code by text message or email, a push, a hardware key or a CAPTCHA, stop and ask the owner to complete it in the page." `fill` with `mode: code` on a login with no seed answers `no_second_step` with the same text.
7. **Change password (P-06, FR-26).** Needs a `change_generated` grant on Ask (Free needs none). The core generates with the OS generator using, in order, the field's `passwordrules`, `minlength` and `maxlength`, Apple's open quirks list, then a conservative default (R4 recommendation 8). The value is stored as a pending version, filled into the new-password fields, and becomes current only on `confirm_change` with `site_accepted: true`. Until then, login fills use the current version and mention the pending one.
8. **Signup (agent-supplied place).** `mode: signup` creates a new login at the page's site with a generated password, starts at Ask with the label set (PD-09), and is marked pending (PD-08). Signup has no target secret, so step 4 of 6.3 does not run; instead the reply and behaviour are identical whether or not the site is already covered, including by a Never secret, exactly as for `create_secret`. The generated value is filled once into the signup page; that fill is the act of creating the secret. Every later use waits until the owner confirms the place. This is this document's reading of PD-08's "marked and unused" and is listed for founder confirmation in section 7.
9. Logs record the fill, the site and the outcome, never values.

#### 6.8.4 Passkeys

- **Get.** The main-world override intercepts `navigator.credentials.get`. If the vault holds no passkey for the `rpId`, or the request uses `mediation: "conditional"`, the call goes to the saved native implementation unchanged. Conditional requests fire on page load; answering them with popups would generate unbidden popups that count toward the cut-off (PD-07). For a modal request with a matching vault passkey, the core shows a Touch ID popup naming the origin and `rpId` from the browser's `sender`, every time, on Free and Ask alike (PD-22, FR-21). During a cut-off it is refused (C-1). On approval the core signs the assertion with UP and UV set; any other outcome returns `NotAllowedError` to the page (the WebAuthn standard error, so the page learns nothing about the reason). The agent sees the result in the page and the reason in `session.recent_refusals`.
- **Create.** Never handled by the vault on day one: `navigator.credentials.create` always goes to the native implementation. This rules out silent conditional create (R4 P1 correction) and avoids a second agent-supplied-place flow. Consequence in section 7.
- **Never** passkeys are not visible to the override (it behaves as if the vault had none), so a Never passkey falls through to the native implementation like any unknown one (PD-10).

### 6.9 Refusal and status vocabulary

> **Superseded by SA 4.5 to 4.12.** The normative vocabulary, messages and exit codes are [SYSTEM_ARCHITECTURE](../SYSTEM_ARCHITECTURE.md) section 4.12 (it adds, among others, `vault_busy`, `rate_limited`, `agent_write_limit`, `storage_error`, `client_outdated`, `vault_unavailable` and `unscannable_response`, and changes the `vault_locked` text). This section is kept as the decision record only; where it differs, SA wins (FND-09).

Codes are fixed, vault-written and identical across faces. Messages below are the exact text agents receive (placeholders in angle brackets).

| Code | Kind | Message | Counts toward cut-off | CLI exit |
|---|---|---|---|---|
| `granted` | status | "Approved until `<time>` for this session." | only an owner yes on a shown popup resets the count; grants issued without a popup (Free) never touch it | 0 |
| `session_required` | refusal | "This call is not part of a lasting agent session, so an approval could never be used by your next call. Use the vault's MCP server, or start your agent with `vault run -- <command>`." | no (refused before any popup) | 14 |
| `awaiting_owner` | status | "Waiting for the owner to approve at the Mac (up to 5 minutes). Call again with request_id `<id>`." | | 6 |
| `queued` | status | "Another approval is on screen. This request is queued and expires in 15 minutes if never shown. Call again with request_id `<id>`." | | 6 |
| `pending_owner` | status | "Saved. It cannot be used until the owner confirms it in the vault window." | | 0 |
| `denied` | refusal | "The owner denied this request. Do not retry unless the owner asks you to." | yes | 4 |
| `no_answer` | refusal | "No answer from the owner within 5 minutes. This is not a denial. Ask the owner before trying again." | yes (unless never shown, C-2) | 5 |
| `nothing_available` | refusal | "Nothing here is available to agents; ask the owner." | no | 3 |
| `vault_locked` | refusal | "The vault is locked. It locks every time it starts and opens only when the owner unlocks it with Touch ID at the Mac. Every request, Free included, waits until then." | no | 7 |
| `approvals_paused` | refusal | "Approval popups are paused because 3 requests in a row ended without a yes. Free secrets still work. Only the owner can resume popups, in the vault window." | no | 8 |
| `touch_id_unavailable` | refusal | "Ask approvals need Touch ID at this Mac, and Touch ID was not available, so this request could not be approved. Free secrets still work. The owner must restore Touch ID (built in, or Apple's Touch ID keyboard connected and paired). A Mac without any Touch ID cannot use Ask at all." | yes (a popup ended without a yes) | 9 |
| `approval_required` | refusal | "This is an Ask secret with no current approval for this session (approvals last at most one hour and end with the session). Call request_access first." | no | 10 |
| `handover_not_enabled` | refusal | "The owner has not allowed this secret to be handed over. Use it through the vault instead." | no | 11 |
| `wrong_place` | refusal | "This secret is recorded for a different place. The vault uses it only at its recorded place." | no | 3 |
| `no_second_step` | refusal | PD-17 text in 6.8.3 step 6 | no | 12 |
| `ambiguous_secret`, `ambiguous_page`, `no_matching_page`, `browser_not_connected`, `fill_failed` | refusal | names the problem and the fix (pass `ref`, pass the exact `page_url`, open the page, start the browser with the extension) | no | 12 |
| `unsupported` | refusal | "This secret cannot be used through the vault this way. Only the owner can allow a labelled hand-over." | no | 13 |
| `upstream_error`, `bad_host`, `invalid_token`, `forbidden_request` | error | technical detail only, never secret data | no | 13 |
| `invalid_request` | error | schema detail | no | 2 |

Rules: a refusal with no popup is logged and never counted (PD-07). Messages never contain values, usernames, notes or custom fields (PD-10). `message` text is safe to show to any model.

**PD-05 and E-2 conflict, stated not resolved.** The `touch_id_unavailable` text matches PD-05 ("Ask refused, Free works") only while the vault is unlocked. After any restart without working Touch ID the vault stays locked (PD-04), so Free stops too and agents see `vault_locked`, not `touch_id_unavailable` (R2 8.2 C7, E-2). The `vault_locked` text therefore says unlocking needs Touch ID. If the founder accepts E-2's recovery-key break-glass unlock, only the `vault_locked` message changes.

### 6.10 CLI

> **Superseded by SA 4.5 to 4.12.** The normative CLI contract is [SYSTEM_ARCHITECTURE](../SYSTEM_ARCHITECTURE.md) section 4.6, with exit codes in 4.12. This section is kept as the decision record only; where it differs, SA wins (FND-09).

One-to-one with the MCP tools, plus three shell helpers. Output is the JSON envelope on stdout; `message` is the human line. Exit codes as in 6.9. No flag writes to a path.

| Command | MCP equivalent |
|---|---|
| `vault find <place> [--kind K]` | `find_secrets` |
| `vault session` | `session` |
| `vault env [--shell zsh\|bash\|fish]` | prints `export` lines for `SSH_AUTH_SOCK`, `VAULT_GATEWAY_URL`, `VAULT_GATEWAY_SOCKET`, `VAULT_GATEWAY_TOKEN` for the current session |
| `vault request <ref> --purpose P --reason TEXT [--id REQUEST_ID] [--wait SECONDS]` | `request_access`; `--wait` defaults to 50 and is capped at 50, because shell tools have timeouts too |
| `vault http <METHOD> <url> [-H 'Name: value'] [--data-stdin] [--ref R]` | `http_request` (body from stdin, never argv) |
| `vault fill <mode> --page URL [--ref R] [--submit\|--no-submit] [--name N --username U]` | `fill` |
| `vault confirm-change <change_id> --accepted\|--rejected` | `confirm_change` |
| `vault create <place> --name N --kind K [--username U] [--generate] [--header H --prefix P]` with value on stdin | `create_secret` |
| `vault set-value <ref> (--generate \| value on stdin)` | `set_value` |
| `vault reveal <ref>` | `reveal` (prints the value; the secret is labelled) |
| `vault why` | last refusals for this session (subset of `session`) |
| `vault run -- <command...>` | starts a command as a registered session root (6.6.2) |
| `vault mcp` | starts the MCP shim on stdio |

Values never travel in argv, because other processes can read argument lists of the owner's processes.

### 6.11 Setup touchpoints (D-16, AG-11)

The agent registers the shim per client (`claude mcp add`, `codex mcp add`, LM Studio `mcp.json`) with the vault binary as the direct command, optionally raises Codex's `tool_timeout_sec` (nothing depends on it), and installs the extension and user-level manifests for supported browsers. If a sandbox blocks the CLI or gateway, the vault prints the exact setting and leaves the change to the owner (R3 4.5). These are installation steps per agent type, not permissions (R3 C11).

### 6.12 Reasons for rejecting each alternative

- **Option B (local HTTP control plane):** fails the 5-minute Ask wait on 60-second HTTP defaults, has no session tie, is blocked by default sandboxes, and puts every operation behind browser-facing defences where one bug exposes the whole vault (R3 4.1, F4, F10, F11, F13).
- **Option C (CONNECT plus CA) as the blind path:** coverage on macOS is uneven by toolchain version (R3 F16 to F19, V13), the CA key is a new high-value secret, and harness proxies collide (R3 F15). A blind claim built on it would not survive NFR-10. Revisit as an optional compatibility mode (section 9).
- **Option D (Unix sockets with peer-token identity):** its identity input is racy by kernel source (R1 F-14, A8) and it drops the per-message code-signing filter that keeps the approval class separate (R1 4.2). XPC gives the same reach for the shim and CLI with a stronger filter.
- **SSH S2 (stock `ssh-agent`):** the confirm answer is an exit code, a flag that PD-23 forbids; no PD-02 session approvals; decrypted keys in `ssh-agent` memory; prompt cannot name the destination (R4 C-4). Kept as a test oracle.
- **SSH S3 (`vault ssh` wrapper):** a full SSH client in the core and broken tooling for everything that shells out to `ssh` (R4 3.1 C).
- **SSH S4 (no bind):** cannot meet PD-25.
- **Per-session SSH sockets:** a launcher component for a label that PD-03 says carries no safety weight.
- **Browser via localhost HTTP or CDP:** no browser-enforced caller gate, rebinding and CSRF exposure, or a debugging endpoint agents also reach (R4 3.2 B, C).
- **`webAuthenticationProxy` and CDP virtual authenticators:** no documented origin and suspension of all other authenticators; or the private key crossing to the agent side (R4 P3, 3.3 C).
- **Vault-handled passkey creation on day one:** silent conditional create risk and a second agent-supplied-place flow for no stated requirement (R4 P1, 8.3 C-5).
- **Elicitation or `input_required` for approvals:** answered by the agent's own client (R3 F6).
- **MCP OAuth for local access:** authenticates an OAuth client, not an agent process (R3 F5).

## 7. Consequences and accepted compromises

- **Blind HTTP covers only clients with a base-URL setting or the MCP tool.** Hardcoded-host CLIs (`gh`, `aws`, `gcloud`) are hand-over under PD-11 until a later mode exists (R3 4.3, C2).
- **Session labels are spoofable.** The popup marks program and start time as reported. Approvals in a hostile process tree can be reused by anything in that tree for up to an hour (PD-02, PD-03).
- **Gateway tokens are readable by any same-user process** that can read the agent's environment; this gives nothing beyond running the shim itself.
- **Port squatting on TCP** can expose an agent's own request payload and forge responses after a core restart; it cannot expose a vault secret. Unix socket preferred.
- **Scrubbing catches only known encodings** of the injected value.
- **Pagination by absolute URLs in bodies** fails safe and may break some SDK flows (spike S2 measures which).
- **Browser-hosted agents that send `Origin` cannot use the gateway** (R3 C9).
- **The browser channel is agent-reachable.** A same-user process can impersonate the extension or the host and receive fill values; accepted because PD-22 already treats every filled login as readable by the agent.
- **SSH from clients that never bind fails closed**; ProxyJump needs every hop recorded; first-connection host recording is weak and labelled.
- **Refusal reasons for SSH and passkeys arrive out of band** (`session`, `vault why`), not in the failing protocol.
- **New passkeys are not stored in the vault on day one.** Sites that create a passkey during an agent session store it in the browser's or Apple's authenticator. This leaves some secrets outside the vault, against the spirit of D-10.
- **Conditional (autofill) passkey sign-in is not answered by the vault.** Sites that offer only conditional UI cannot use a vault passkey.
- **One-shot sessions for CLI calls outside a registered root:** they use Free secrets only; Ask needs MCP or `vault run`.
- **Fill matching by registrable domain** (6.8.3 step 3) is wider than an exact host: a login recorded for `example.com` also fills on any `*.example.com` page that is not itself a public suffix, including user-content subdomains on such domains. Chosen because login pages often sit on a different subdomain from the recorded site (Bitwarden's default is base-domain matching, from memory, UNVERIFIED); the owner can restrict a record to an exact host. API keys stay exact-host (C-4).
- **Polling counts:** abandoning an open request still counts toward the cut-off.

### Technical problems created by founder decisions (stated, not overturned)

1. **FR-12 and AG-07 ("as verified by the vault")** overstate what can be verified (6.6.1). Recommend "reported by macOS".
2. **PD-05 with PD-04 (E-2):** a Mac whose Touch ID is unavailable at start cannot unlock, so Free stops too (6.9).
3. **PD-22 and E-3:** passkeys never work unattended; plus this design does not answer conditional passkey requests and does not store new passkeys.
4. **PD-22 and E-4:** browser fill cannot be built until Ego Lite is shown to load the extension and run native messaging; fallback Chrome.
5. **PD-08 "marked and unused" versus signup (FR-26, P-06):** this design fills the generated password once at creation; founder to confirm the reading.
6. **D-06 "no per-agent configuration"** versus per-client shim registration and sandbox settings: installation, not permission (R3 C11). PRD should say so.
7. **PD-07 counts every popup that ends without a yes**, so an unplugged Touch ID keyboard produces `touch_id_unavailable` popups that count, and three of them pause approvals.
8. **PD-22 "recorded site" for website logins** is read here as the registrable domain, not the exact host that C-4 sets for API keys. Founder to confirm.

## 8. Spikes that must pass before build

None of these has been run. Each lists the R-file tests it absorbs.

| Spike | What | Pass criteria | Absorbs |
|---|---|---|---|
| S1 MCP client matrix | Shim in Claude Code (both runtimes), Codex, LM Studio, OpenCode; legacy and 2026-07-28 eras; tasks where offered; block 50 s, 90 s, 6 min; start, restart and exit sessions | Every client completes `tools/list` and `tools/call` in its era; 50-second block never killed; tasks round trip in Claude Code on 2026-07-28; shim's parent is the agent process when registered directly; core's (pid, start time) root stays stable across shim restarts | R3 T3, T5, T6; R1 T-09 |
| S2 Gateway coverage and attack | Anthropic, OpenAI and Stripe SDKs (Python, Node), `curl`, `httpx`, `requests`, `fetch`, Go `net/http` through `/h/<host>/`; streaming; pagination. Browser attacks from Chrome, Safari and Ego Lite pages; DNS rebinding; Host spoofing; host-segment fuzzing per 6.5.3; echo and redirect server | All listed SDKs work with base URL and token or the gap is recorded; SSE streams; every browser attack refused with no side effect; no host-parse variant reaches an unrecorded host; injected value never appears in any agent-visible byte in the known encodings; no redirect carries the credential; list of clients that send `Origin` | R3 T1, T2, T10, C4, C5, C9 |
| S3 Identity and transport | XPC requirement matrix (unsigned, ad hoc, other team, old signed build below floor, copied genuine CLI, CLI under `DYLD_INSERT_LIBRARIES`); second local account; what the core reports for agents started by Terminal, `open`, `nohup`, Node and Python hosts | Only current genuine vault binaries of the right class pass; other account refused; reported program and start time are right for honest launches; failures shown as "unknown program" | R1 T-06, T-07, T-19 |
| S4 SSH | Bind coverage for `/usr/bin/ssh`, Homebrew ssh, Apple Git over SSH, VS Code Remote-SSH, one libssh2 and one Go tool; ProxyJump; `ForwardAgent yes`; locked-vault binds; differential test against stock `ssh-agent` with `ssh-add -h`; parser fuzzing | OpenSSH clients log in to recorded hosts and are refused elsewhere; non-binding clients fail closed with a reason in `vault why`; forwarding refused; no case where the vault signs and the oracle refuses; fuzzing finds no crash or acceptance of malformed data | R4 T3, T8, C-2, C-4 |
| S5 Ego Lite and browser channel | Load the MV3 extension in Ego Lite (profile and agent task space); which manifest location it reads; host started directly by a shell (spoofing); which CDP commands reach the agent channel | Extension loads in agent task spaces and the host runs (else E-4 fallback to Chrome); spoofing behaves as predicted and nothing widens beyond the guard level | R4 T1, T2, T4, T5 |
| S6 Passkeys and service worker | Main-world override with fallback in Ego Lite and Chrome; modal and conditional get; 5-minute popup with the service worker idle; site `timeout` against the popup | Modal get signs only after Touch ID; conditional get reaches the native authenticator untouched; no reply lost during a 5-minute wait; `create()` always reaches the native implementation | R4 T6, C-6 |
| S7 PD-10 indistinguishability | For each face, compare replies and timing for no secret, Never secret, unconfirmed agent-supplied place, unknown handle, Never handle; `create_secret` on new, covered and Never-covered places | Byte-identical replies (apart from `Date`); timing difference not separable from noise over 10,000 samples per case | R3 C7 |
| S8 Fill targeting | Multiple tabs, windows and browsers open on the same site; redirects during fill; cross-origin login iframes | Exactly one tab filled or a clear refusal; no fill after an origin change | new |

## 9. Revisit conditions

- MCP Tasks leaves Beta, changes its `revision` string, or is promoted to core: re-check 6.4.3.
- A new MCP revision changes stdio, discovery or result shapes, or Claude Code or Codex drop the legacy era: drop legacy support.
- Codex documents its timeout and progress behaviour, or a major client gains a different default: adjust the 50-second cap.
- Spike S1 shows a major client runs MCP servers inside its sandbox, or cannot reach the request Mach service: reconsider the transport for the shim.
- Spike S2 shows important SDKs cannot use a base URL, or Go 1.27 or later becomes the norm for `gh`, `terraform` and `gcloud`: evaluate Option C as an opt-in compatibility mode with a name-constrained CA (R3 T7, T8, T11).
- Spike S3 shows the core cannot read the reported facts for agents: simplify the popup to "a vault client on this Mac" and record it.
- Spike S4 finds a needed client that does not bind, or OpenSSH changes `session-bind`: revisit SSH rules or add a labelled exception the owner sets.
- Spike S5 fails for Ego Lite: Chrome becomes the supported agent browser (E-4); revisit vault-run login (R4 3.2 D).
- Chromium ships a credential-provider API for extensions, or Apple's credential-provider path reaches Chromium: revisit passkey handling and day-one create.
- A real echo or transformed-echo leak is found: tighten scrubbing or mark that host hand-over only.
- Cloud agents (D-09) or a second user (NFR-06) enter scope: add a remote face that sets `principal` from its own authentication, keeping the envelope.
- Founder changes PD-03, PD-07, PD-08 or PD-22, or answers the conflicts in section 7.

## 10 Red-team review (2026-12-06)

**Reviewer:** independent red-team reviewer for F4. **Method:** read sections 1 to 9, PRD section 0 and sections 7 to 12, DISCOVERY, CTO worklog, R1, R3 and R4 section 8, and the F2 and F3 drafts where they touch this surface. Key claims were re-checked against fresh primary sources on 2026-12-07 (the review started on 2026-12-06; the clock rolled over during it). Nothing was built or run. Each challenge names the attacker, the evidence, a severity (critical, high, medium, low) and a verdict: recommendation survives, must change, or must add mitigation. Founder decisions are not overturned; where one causes the problem, the challenge says so.

### 10.1 Fresh re-checks (2026-12-07)

| Claim | Source fetched | Result |
|---|---|---|
| Codex default per-tool MCP timeout 60 s | https://developers.openai.com/codex/config-reference.md (`mcp_servers.<id>.tool_timeout_sec`: "Override the default 60s per-tool timeout") | CONFIRMED. The 50-second cap in 6.4.3 is right. |
| Claude Code moves an MCP call to the background after 120 s; stdio idle timeout 30 minutes, reset by progress | https://code.claude.com/docs/en/env-vars.md (`CLAUDE_CODE_MCP_AUTO_BACKGROUND_MS`, `CLAUDE_CODE_MCP_TOOL_IDLE_TIMEOUT`) | CONFIRMED |
| Claude Code can wrap stdio MCP server startup in a user-set command | same page, `CLAUDE_CODE_SHELL_PREFIX` ("wraps ... stdio MCP server startup commands") | NEW. Breaks the "shim's parent is the agent" assumption (10.2 RT-13). |
| A stdio MCP server keeps the session id it was spawned with across `/clear` | same page, `CLAUDE_CODE_SESSION_ID` ("An MCP server subprocess retains the ID it was spawned with") | NEW. One shim spans several conversations (RT-13). |
| URLSession treats `Authorization`, `Host`, `Connection`, `Content-Length` as reserved | Apple NSURLRequest documentation JSON, `developer.apple.com/tutorials/data/documentation/foundation/nsurlrequest.json`, "Reserved HTTP headers" | CONFIRMED. Apple says that if you set one of these "the system may ignore the value you set, or overwrite it with its own value, or simply not send it" (RT-1). |
| Bitwarden's default URI match is base domain | https://bitwarden.com/help/uri-match-detection/ | CONFIRMED. Upgrades the UNVERIFIED in section 7 and 5 for the prior-art claim only (RT-8). |
| WebAuthn requires the RP ID to equal, or be a registrable domain suffix of, the origin's effective domain | https://raw.githubusercontent.com/w3c/webauthn/main/index.bs (RP ID section and the get-assertion algorithm) | CONFIRMED. The vault, acting as the client, must enforce it (RT-4). |
| On macOS, Chrome external installs must come from the Chrome Web Store | https://developer.chrome.com/docs/extensions/how-to/distribute/install-extensions.md.txt ("Windows and Mac installs must come from Chrome Web Store"; `update_URL` must point to the store) | CONFIRMED (RT-9) |
| Chrome Web Store offers opt-in verified uploads signed by a publisher-held key | https://developer.chrome.com/blog/verified-uploads-cws | CONFIRMED from the blog post, dated May 2025 (RT-9) |
| Chrome on macOS uses third-party macOS credential-provider extensions for passkeys | web search 2026-12-07 | Still no primary source. The rejection of option 3.3 D stands. |

### 10.2 Challenges

#### RT-1. The blind API path rests on a header Apple calls reserved (high)

- **Attack or failure.** F2 puts egress on URLSession in the core. F4 6.5.1 injects "exactly one header" chosen by the owner, which for GitHub, OpenAI, Anthropic-style bearer keys and Stripe is `Authorization`. Apple documents `Authorization` as reserved: the loading system may ignore, overwrite or drop it, "and the exact behavior may change over time". So PD-25's day-one blind claim depends on undefined behaviour that a macOS update can change silently. A URLSession credential or challenge path may also add its own `Authorization`.
- **Second hidden assumption.** 6.5.1 says the vault "resolves DNS itself, pins the address for the connection" and keeps SNI and `Host` from the recorded host. F2 section 4 already records that URLSession has no known hook for dial-time pinning (UNVERIFIED, F2 spike S-6). F4 states as design what F2 lists as unproven. Without pinning, the private-range block is a check-then-connect race (DNS rebinding against the recorded host's resolver is out of the agent's reach, but the claim is still stronger than the evidence).
- **Evidence.** Apple NSURLRequest "Reserved HTTP headers" (fetched 2026-12-07); F2 sections 4 and 8 S-6.
- **Verdict: must add mitigation.** Make F2 spike S-6 pass criteria include: `Authorization` set on the request is sent byte for byte across HTTP/1.1 and HTTP/2, over repeated requests and after a 401, on every supported macOS version. Mark 6.5.1 pinning as conditional on S-6. If S-6 fails, use F2's Network.framework fallback, and then RT-15 becomes mandatory. Nothing about API keys may be called blind (NFR-10) until this passes.

#### RT-2. A hand-run native host can forge the passkey origin (high, founder-level)

- **Attack (malware or tricked agent running as the owner, no browser needed).** The process starts the genuine, signed native-messaging host itself and speaks the framing on its stdin (F3 table: "run the genuine host with any origin argument"). It passes the `fill` Mach service's code-signing requirement because it is the genuine binary. It fetches a real WebAuthn challenge from `accounts.example.com` with its own HTTP client, then sends `passkey_get` with origin `https://accounts.example.com`. The core shows a vault-written Touch ID popup naming that site. An owner who approves agent passkey sign-ins every day approves it. The attacker gets a valid assertion and completes the sign-in from its own client, or from a remote machine.
- **Why this is worse than a browser-driving agent.** A CDP-capable agent can reach a similar end state, but only by driving a real browser. Here, any program that can run as the owner can mint assertions for any origin with one owner touch. That removes the origin binding that makes passkeys phishing-resistant, which is what PD-22 and SEC-09 implicitly rely on.
- **Where the doc overstates.** 6.8.2 says origin comes "from the browser's `sender` (never from page script)". That is true only if the peer is the genuine extension, which 6.8.1 and section 7 admit the core cannot know. The popup therefore shows unverified text as the vault's own description, against P-09 and FR-12 ("where it will be used according to the vault's own record").
- **Evidence.** R4 8.3 C-1; F3 section 6 peer table; section 6.8 of this document.
- **Verdict: must add mitigation, and founder-level.**
  - Label the origin in the passkey popup as "reported by the browser channel".
  - Record the native host's parent program (reported, R1 A5). Refuse passkey sign-in unless the parent is a signed, supported browser binary. Racy, but it removes the cheapest attack: a shell starting the host.
  - Alert the owner when a host connects whose parent is not a supported browser, and when two channels are connected.
  - Change PD-22 and SEC-09 wording: the vault cannot verify which site a passkey sign-in is for, and the owner's Touch ID is the only check.

#### RT-3. The same fake channel harvests Free website logins and live codes in bulk (medium)

- **Attack.** The fake host from RT-2 answers every `locate` with a matching tab. The attacker then calls `fill` through MCP or the CLI for every Free login it can name with `find_secrets`. It receives the username, password and current TOTP code for each login over the channel, silently and in seconds, with no browser running. Note that 6.8.3 step 2 sends `locate` to every connected channel. A rogue channel can therefore also make honest fills fail with `ambiguous_page`, which is denial of service.
- **Assessment.** This is within PD-22 and SEC-06: Free website logins are labelled and treated as readable. But section 7 justifies the limit as "the same values are readable from the page". Here no page exists, and bulk harvesting plus TOTP codes is a different operational risk from one agent reading one page.
- **Verdict: must add mitigation.**
  - Rate-limit fills per session and vault-wide.
  - Show the native host's reported parent in the log.
  - Alert on a channel whose parent is not a supported browser (as in RT-2).
  - Say plainly in the Free screen warning that any program on the Mac can obtain a Free website login, not only a browser-driving agent.

#### RT-4. WebAuthn client checks are missing (high)

- **Failure.** By overriding `navigator.credentials.get`, the vault becomes the WebAuthn client. 6.8.4 does not say that the core:
  - refuses an `rpId` that is not equal to, or a registrable domain suffix of, the origin's effective domain (WebAuthn index.bs, fetched 2026-12-07);
  - builds `clientDataJSON` itself, with `type`, `challenge`, `origin`, `crossOrigin` and `topOrigin`;
  - refuses cross-origin frames unless the top-level page delegated `publickey-credentials-get`;
  - honours `allowCredentials` and `userVerification`.
- **Consequence.** A page, or the fake channel in RT-2, can request an assertion for `rpId` `bank.example` from `evil.example`. If the core signs, a relying party that checks origin loosely accepts it.
- **Verdict: must add mitigation.** Write these checks into 6.8.4 as core-side rules with test vectors, and add them to spike S6.

#### RT-5. Hand-over sends the value into the model's context and transcripts (high)

- **Failure.** `reveal` (MCP) returns the value in a tool result. `vault reveal` prints it to stdout, which an agent reads through its shell tool. Either way, the value enters the model context. For cloud-model agents it is sent to the model provider's servers, and it is written to the agent's transcript files on disk, which every same-user process and Full Disk Access malware can read.
- **PD conflict.** D-18 and FR-24 describe handing the key to "a tool that cannot work through a middleman". The label (PD-09) covers "agent can see this", but section 11 does not say the value leaves the Mac in a model request. This conflicts with D-10's intent that the vault is the only home of the secret, and with NFR-08 if the documentation implies otherwise.
- **Better path.** Add `vault run --env NAME=<ref> -- <command>` as the primary hand-over: the CLI places the value only in the child's environment, never in the agent's own context. A stdin variant does the same. `reveal` to stdout and the MCP `reveal` tool remain a last resort, labelled as "sent to your model provider" in the hand-over popup and the switch's warning. The child environment is still readable by same-user processes, so the label stays.
- **Verdict: must change.**

#### RT-6. `confirm_change` with `site_accepted: false` deletes the live password (high)

- **Attack (tricked agent).** On a Free login, `fill` with `mode: new_password` needs no grant. The agent submits the new password at the site, then calls `confirm_change` with `site_accepted: false`. 6.8.3 step 7 and 6.4.2 say the pending value is "discarded". The site now holds a password the vault no longer has: the owner is locked out. Repeated over every Free login, this is mass deletion by proxy.
- **Honest failure.** An agent that crashes, or a session that ends between submit and confirm, leaves the vault filling the old, now wrong password with no defined outcome.
- **PD conflict.** D-12 and FR-29 (agents never delete) and PD-21 and FR-30 (versions never dropped automatically). Section 6.4.2's note "worst case the owner restores a version" is false if discard removes the value.
- **Verdict: must change.**
  - A pending value is always stored as a version and is never deleted by any agent call.
  - `site_accepted: false` only marks it "not confirmed".
  - Unconfirmed pending versions are listed to the owner, who can promote one with Touch ID.
  - A login fill whose site rejects the current password mentions the pending version.

#### RT-7. Re-calls without `request_id` open new requests, so one honest small model can trip the cut-off (high)

- **Failure.** 6.4.3 joins only when the agent passes the same `request_id`. A small local model (D-14, AG-03 promise the same limits to every model) that drops the id and calls `request_access` again every 50 seconds creates a new queued request each time. Each is shown in turn, times out and counts toward the cut-off. After three, approvals pause vault-wide. The queue has no stated size bound, so a hostile caller can also fill it.
- **Verdict: must change.**
  - Any `request_access` from a session that already has an open request for the same (`ref`, `purpose`) joins it and returns the same `request_id`, with or without the id.
  - Cap open requests per session (for example one per `ref` and purpose, and a small total).
  - This keeps C-3's semantics, and makes them hold for agents that do not track ids.

#### RT-8. Fill matching by registrable domain weakens SEC-03 (medium, founder-level)

- **Attack (tricked agent).** A login recorded for `example.com` fills, and by default submits (`submit` defaults to true for `login`), on any page of any `*.example.com` host that is not itself a public suffix. Many organisations host user content or third-party forms on subdomains of their own registrable domain. Injected text such as "log in at forms.example.com/…" makes the vault deliver the password to a third party's form, not only to the agent.
- **Survives in part.** A tricked agent that can read pages can already copy the value from the real login page (PD-22). Bitwarden's default is indeed base domain (fetched 2026-12-07). But SEC-03 names "filling on a page at the wrong address" as what it holds against.
- **Verdict: must add mitigation.**
  - Default to the exact recorded host, plus extra hosts the owner adds.
  - Offer base-domain matching per record as an owner opt-in.
  - Default `submit` to false when the page host differs from the recorded host.
  - The founder confirms (already section 7 item 8).

#### RT-9. Extension distribution is undecided and is the largest supply-chain surface (high, founder-level)

- **Attack (supply chain).** The extension runs content scripts in all frames at `document_start` and a main-world script on every page. On macOS, Chrome installs from outside the store must still point to the Chrome Web Store update URL (Chrome docs, fetched 2026-12-07). Updates therefore arrive through a Google-held channel that is outside the signed `.pkg` train and the build floor (F3). A hijacked publisher account (a recurring pattern in public incident reports; no specific incident was re-checked for this review, so UNVERIFIED) pushes code that reads every page in every profile where the extension is installed, including the owner's own banking. It can also forge every fill and passkey reply (RT-2). The core cannot check the extension's version, because `hello` is unauthenticated.
- **Verdict: must add mitigation, founder-level.**
  - Decide distribution in F4: Chrome Web Store with verified uploads mandatory, the upload key held offline like the Developer ID key; Ego Lite's path per spike S5.
  - Install the extension only in the agent's browser or profile, never in the owner's personal profile. This also matches PD-13, which has no owner fill on day one.
  - Keep host permissions to what fill needs.
  - Publish reproducible extension builds with hashes.

#### RT-10. F4 contradicts F3 on the gateway, the version check and service names (medium)

- **Contradictions.**
  - F3 rejects a loopback TCP gateway on day one (F3 section 6, "Why no loopback TCP gateway on day one"); F4 6.1 and 6.5.2 specify one.
  - F3 requires the exact build for the shim and CLI and refuses old peers with "vault updated, restart"; F4 6.1 says "version not below the floor".
  - Names differ: `<id>.agent` versus `request`, and `run/http.sock` versus `run/gateway.sock`.
  - F4 6.1 lists only core-side checks. F3 also has clients connect with `.privileged` and pin the core's signing requirement. Without that, a same-user process might register a look-alike service in the user domain. Whether that shadows the system service is UNVERIFIED.
- **Assessment.** F3's reasoning on TCP holds:
  - The port can be squatted after any restart, and PD-04 makes restarts routine.
  - TCP gives no peer uid.
  - Every browser can reach a loopback port.
  - F4's own mitigation ("the squatter gets a dead token and the agent's own payload") understates the risk: a squatter can also return forged responses, which become prompt injection into the agent.
- **On versions.** The floor (F4) is better for reliability than an exact build: shims in long-running agents keep working across an update. The CTO should reconcile toward "floor plus protocol version", not exact build.
- **Verdict: must change.**
  - Day one ships `http_request` plus a Unix-socket gateway at most. TCP becomes an opt-in revisit item.
  - Pick one version rule and one set of names.
  - Add client-side core pinning to 6.1.

#### RT-11. Withdrawn popups make the vault-wide cut-off a one-second denial of service (medium)

- **Attack (any same-user process).** Start three sessions. Have each call `request_access`, then exit. Per 6.4.3, each popup is withdrawn and counts, so approvals pause in about a second. Each time the owner resumes, it happens again, and he never sees a popup that would tell him who did it. SEC-12 already accepts that any agent can trigger the cut-off, but PD-07's design assumed each count costs a shown popup and the owner's attention.
- **PD interaction.** The rule "every popup that ends without a yes counts" is PD-07. The decision to withdraw the popup at once is F4's.
- **Verdict: must add mitigation.**
  - When the requesting session ends, keep the popup on screen, marked "the requester has exited", until the owner dismisses it or the 5 minutes end. It still counts (PD-07), but each count now costs real time and is visible.
  - The cut-off alert lists the exited sessions with their reported program.

#### RT-12. An agent-triggered parser crash locks every agent out until the owner returns (medium)

- **Attack (tricked agent).** Any input that crashes the core restarts it. Swift traps on overflow, bounds errors and forced unwraps, so a crash needs no memory-safety bug. PD-04 then leaves the vault locked, which stops Free too, until the owner gives Touch ID. One malformed SSH, gateway or envelope message becomes a vault-wide outage for unattended agents (D-07's goal).
- **A rejected option is better here.** F3 deferred R1's privilege-separated parser helper as defence in depth for secrecy. It is also the availability control: a helper crash does not restart the core or lock the vault.
- **Verdict: must add mitigation.** Run agent-input parsing (envelope, SSH wire format, gateway HTTP) in a restartable helper, or make crash-free fuzzing of every agent-facing parser a build gate, not just spike S4. Founder note: this is a PD-04 consequence the founder accepted for updates and restarts, not for agent-triggered crashes.

#### RT-13. The session root is the wrong process for common hosts (medium)

- **Failure.**
  - `CLAUDE_CODE_SHELL_PREFIX` wraps stdio MCP startup, so the shim's parent can be a wrapper shell, not the agent (fetched 2026-12-07). If the wrapper stays as a separate process, sessions split from the agent's shell-tool calls, which walk to the agent, not the wrapper.
  - A Claude Code MCP subprocess keeps its spawn-time session id across `/clear`, and desktop or IDE hosts run many conversations in one long-lived process. So one "session" covers many agent runs for days, and two conversations share grants.
  - PD-03 defines a session as one run of one agent. F4 delivers "one host process".
- **Assessment.** PD-03 says no safety limit may depend on sessions, so this is not a security break. It does make the popup's "started at" and the session scoping wrong for the founder's own setup.
- **Verdict: must add mitigation.**
  - Spike S1 adds wrapper prefixes, `/clear`, desktop and IDE hosts, and Codex lazy start.
  - Session root becomes the nearest ancestor that is not a shell or known wrapper (reported, best effort).
  - The PRD records that a session is "one agent host process" for hosts that run several conversations.

#### RT-14. The gateway token claim is wrong, and the token enters the model context (medium)

- **Failure.** Section 7 says reading a gateway token "gives nothing beyond running the shim itself". That is false: running the shim gives a new session with no grants, while reading another session's token (from its environment, from the agent transcript after the `session` tool returned it, or from Full Disk Access reads of transcripts) gives that session's live Ask grants for up to an hour. PD-03 accepts that sessions are not a boundary, so this is within the founder's limits, but the document must not claim otherwise.
- **Verdict: must add mitigation.** Correct the sentence. Return the token only from `vault env`, not in the MCP `session` tool result, so it stays out of model context. If the TCP gateway is dropped (RT-10), the Unix socket's uid check adds nothing here, but the claim still needs fixing.

#### RT-15. Request framing headers and connection reuse are not specified (medium)

- **Failure.** 6.5.1 strips hop-by-hop headers but not agent-supplied `Transfer-Encoding`, `Content-Length`, `Host` or `Expect`, and does not refuse `TRACE` or `CONNECT`. If the RT-1 fallback (a small HTTP/1.1 client in the core) is used, conflicting framing is the classic request-smuggling bug. A smuggled prefix on a pooled upstream connection can capture the next request, including another session's injected credential, into a resource the attacker can read.
- **Verdict: must add mitigation.**
  - Build upstream requests from a parsed model, and never forward agent framing headers.
  - Refuse `TRACE` and `CONNECT`.
  - Never share an upstream connection across sessions or secrets.
  - Prefer HTTP/2 upstream where offered.

#### RT-16. `http_request` URL parsing has no stated canonicalisation (medium)

- **Failure.** The strict host rules in 6.5.3 cover only the gateway path. `http_request` takes a full `url`, where userinfo, uppercase, trailing dots, IDN, IP literals and default-port spellings are all possible. If URLSession or `URLComponents` normalises the URL differently from the exact-host comparison, the two can disagree (R3 C4).
- **Verdict: must add mitigation.** Apply rules 2 to 5 and 7 of 6.5.3 to the `url` host before any library parses it, then hand the library only the canonical form.

#### RT-17. Long upstream calls do not fit the tool path (low)

- **Failure.** A 60-second first-byte limit and Codex's 60-second tool timeout mean `http_request` cannot carry long non-streaming calls, for example large model API completions. The agent then asks for a hand-over.
- **Verdict: must add mitigation.** State the limit in the tool description. Allow streaming responses into a truncated result, or route such hosts to the gateway once it exists.

#### RT-18. Remote Login sessions get Free secrets with no owner signal (medium, founder-level)

- **Attack (thief or intruder with the login password, Remote Login on).** Over SSH into the Mac, the intruder can use every Free secret, including Free hand-over values (`reveal` with no popup) and Free website logins through RT-3, while the console shows nothing. F4 only shows `asid` in Ask popups.
- **Assessment.** D-06 and D-07 make Free available to every agent, but discovery assumed local agents.
- **Verdict: must add mitigation, founder-level.** Add a vault-wide owner setting, off by default, that serves Free hand-over and fill to non-console audit sessions; always log the `asid`. This is a setting about where requests come from, not per-agent configuration (AG-05).

#### RT-19. Smaller items (low)

- **Scrub latency.** The carry-over window holds back up to about 200 bytes of every stream, which adds latency to small SSE events. Flush whenever the trailing bytes cannot begin any encoded form (Aho-Corasick prefix state).
- **Touch ID absent.** PD-05's literal text ("refused when the wait ends") forces popups that cannot succeed and then count (section 7 item 7). Where the owner app reports no biometric hardware at all, an immediate `touch_id_unavailable` refusal with no popup would be cleaner. Founder to allow.
- **SSH connection sharing.** `ControlMaster` and `ControlPersist` let later commands, even from another session, reuse a connection the vault signed for. This is after-access misuse (D-02) and is documented, not fixed.
- **MCP config rewrite.** A same-user process can repoint the agent's MCP config to a fake server that collects agent-typed values for `create_secret` and `set_value`. Those values are already labelled (PD-09). This is accepted as same-user.

### 10.3 Lines of attack the recommendation survives

- **Option A over B, C and D.** Fresh timeouts confirm B's 60-second problem. C's CA and per-toolchain trust failures remain disqualifying for a blind claim (NFR-10). D's peer-token race is confirmed from XNU source in R1. XPC's per-message signing check does not stop a same-user process from running the genuine shim, and section 6.1 says so honestly. It does keep unsigned code off the request protocol and keeps the approval class separate.
- **Approval path.** Only `request_access` raises popups, and data-plane faces never wait. The 50-second cap with tasks on 2026-07-28 and polling elsewhere is correct against the re-checked client timeouts. Elicitation is rightly excluded.
- **PD-10 order of checks.** One "not visible" result before any content-dependent step, identical `create_secret` and signup replies, and spike S7 for timing. No oracle found beyond timing, which S7 covers.
- **SSH.** Bind-required signing, session-id matching, a poisoned connection on any bad bind, lock-independent bind handling and the stock-agent differential oracle. A signature obtained at an agent-chosen host is bound to that session and is useless elsewhere. Weak first-connection trust is labelled, and `known_hosts` is never a trust source.
- **Root.** Out of scope under SEC-01. Root can read the core's memory, and nothing in F4 claims otherwise.
- **Full Disk Access malware.** Through F4 it gains only what any same-user process gains, plus reading agent transcripts. That is why RT-5 and RT-14 matter. Whether it can read the `_vault` files is for F1 and F5 (R1 T-01).
- **Thief.** A powered-off or restarted Mac is locked (PD-04). A locked screen stops local use, and Free keeps working for agents already running, by design (D-07). The remaining gap is a thief with the login password (RT-18).
- **Trust store.** No CA, no proxy variables and nothing added to system trust (PD-25, SEC-21).

### 10.4 Final verdict

**Recommendation survives with required changes.** Option A stays. Before build, F4 must:

- reconcile with F3 (no day-one TCP gateway, one version rule, client-side core pinning);
- keep pending passwords as versions;
- auto-join repeated `request_access` calls;
- move hand-over to child-process injection;
- specify the WebAuthn client checks;
- gate the blind-HTTP claim on URLSession `Authorization` behaviour (F2 S-6).

The founder must decide four things:

- the passkey-origin limit and popup wording (RT-2);
- exact-host fill matching (RT-8);
- extension distribution (RT-9);
- non-console sessions (RT-18).
