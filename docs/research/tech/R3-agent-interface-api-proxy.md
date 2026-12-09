# R3: Agent interface (MCP, CLI) and credential-injecting API proxy

**Note (2026-12-09):** the product is named Kexat (PD-56); "the vault" in this record means the product unless it names the vault file or database. The core is written in Rust (PD-50, ADR 0044), so the `URLSession` findings on blind HTTP egress no longer pick the engine: the HTTP and TLS client for the Rust core is an open decision recorded as Proposed in an amendment to ADR 0020, with spike F2/S-6 re-scoped. The agent-facing CLI and MCP shim are named `kexat`.

Research date: 2026-12-06. Scope: how agents reach the vault, and how an API key can be used by an agent without the agent reading it, with no certificate added to the system trust store (PD-25). Design phase only: nothing was installed or run except read-only fetches of public documents and source files, and `curl --version` on this Mac.

Labels used below: VERIFIED means I fetched the primary source on 2026-12-06 and it says what the finding claims. UNVERIFIED means recalled, inferred, or only seen in a secondary source. Confidence is high, medium or low. "Checked" always means 2026-12-06.

## 1 Questions

1. What is the current MCP specification, what do its transports, tools, elicitation and authorization say, how can a local MCP server know who its client is, and does a stdio MCP server run as a child of the agent?
2. Which minimal set of interfaces (MCP, CLI, local HTTP) covers Claude Code, Codex CLI, local-model agents and custom agents (D-08)?
3. How can an API key be injected into an outgoing HTTPS request without a certificate in the system trust store? Compare (a) explicit base-URL rewrite to a loopback or unix-socket endpoint, (b) CONNECT proxy with a per-process CA, (c) an MCP `http_request` tool, (d) git credential helper and `gh`.
4. For each option: which tools work, leak paths (echoed tokens, redirects, error messages, logs), host binding, DNS rebinding and browser CSRF against localhost.
5. What do existing products actually do (Secretless Broker, Aembit, Infisical, Vault Agent, 1Password, Bitwarden, Claude Code sandbox, 2025 to 2026 agent credential proxies)?
6. Where does the Ask wait (5 minutes, PD-07) collide with how agents call tools?

## 2 Findings

### 2.1 MCP specification and client identity

**F1. The current MCP revision is 2026-07-28 and it changed Streamable HTTP and the handshake.** The changelog lists: protocol-level sessions and the `Mcp-Session-Id` header removed; the `initialize` handshake removed (every request carries protocol version and client capabilities in `_meta`); `server/discover` added; server-initiated requests (elicitation, sampling, roots) replaced by a Multi Round-Trip Requests pattern (`InputRequiredResult`); tasks moved to an extension; HTTP+SSE reclassified as Deprecated; OAuth Dynamic Client Registration deprecated in favour of Client ID Metadata Documents; Roots, Sampling and Logging deprecated. The previous revision is 2025-11-25. Evidence: https://modelcontextprotocol.io/specification/2026-07-28/changelog.md (the `latest` URL redirected to 2026-07-28). Confidence high. VERIFIED.

**F2. Two standard transports: stdio and Streamable HTTP. Custom transports over unix sockets are allowed and should reuse stdio framing.** stdio: "the client launches the MCP server as a subprocess", newline-delimited JSON-RPC on stdin/stdout, server logs to stderr. Streamable HTTP: one endpoint, each message is an HTTP POST. Custom transports "that run over a reliable bidirectional byte stream (e.g., Unix domain sockets or TCP) SHOULD reuse the stdio framing". Evidence: https://modelcontextprotocol.io/specification/2026-07-28/basic/transports.md and https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/stdio.md . Confidence high. VERIFIED.

**F3. A stdio MCP server is a child of the client, so it runs as the same macOS user as the agent.** This follows from F2 (subprocess launch). Claude Code states that local MCP servers, hooks and file tools "run outside" its Bash sandbox. Evidence: stdio page above; https://code.claude.com/docs/en/sandboxing.md ("The sandbox covers shell commands only. Claude's file tools, MCP servers, and hooks run outside it"). Confidence high for Claude Code. For Codex I did not find an equivalent statement: UNVERIFIED (see open item T6).

**F4. The local Streamable HTTP rules are: MUST validate `Origin` (403 if invalid), SHOULD bind 127.0.0.1, SHOULD authenticate.** Evidence: https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/streamable-http.md , section "Security & Endpoint". The spec itself names DNS rebinding as the threat. Confidence high. VERIFIED.

**F5. The spec gives a server no way to authenticate its client. Client identity is self-asserted.** For stdio the authorization spec says implementations "SHOULD NOT follow this specification, and instead retrieve credentials from the environment". `clientInfo` in `_meta` is something clients "SHOULD" send, with no verification. HTTP authorization is OAuth 2.1 based (protected resource metadata, CIMD or DCR registration), which identifies an OAuth client, not an agent process. Evidence: https://modelcontextprotocol.io/specification/2026-07-28/basic/authorization.md ; changelog item 2 (clientInfo SHOULD). Confidence high. VERIFIED.

**F6. Elicitation must not be used to carry secrets, and it is answered by the client UI, which is the agent's own surface.** "Servers MUST NOT use form mode elicitation to request sensitive information such as passwords, API keys, access tokens". URL mode exists for out-of-band sensitive steps. Evidence: https://modelcontextprotocol.io/specification/2026-07-28/client/elicitation.md . Consequence: an approval must never be an elicitation, because the agent harness renders and can answer it. Approvals stay in Kexat's own Touch ID window (PD-23). Confidence high. VERIFIED (the consequence is my inference).

**F7. 2026-07-28 removes MCP sessions, so PD-03's "agent session" cannot come from MCP.** With no `initialize`, no `Mcp-Session-Id` and stateless requests, there is no protocol object that equals "one run of one agent". A stdio server's process lifetime (one shim per agent run, because the agent spawns and reaps it) is the only natural session. A local HTTP MCP endpoint has no process tie at all. Evidence: changelog items 1 and 2 (F1), stdio shutdown rules. Confidence medium (inference from verified spec text). Also note Claude Code can still reuse or lazily restart stdio servers, so shim lifetime is not guaranteed to equal agent lifetime: see T3.

**F8. Real clients span both protocol eras.** Claude Code runs two client runtimes (v1 on MCP TypeScript SDK 1.x, v2 on SDK 2.0 adding revision 2026-07-28), asks stdio servers for the new revision by default and falls back; `MCP_PROTOCOL_NEGOTIATION` controls it. [corrected in verification] Precisely: the v2 runtime is the default on Claude Code v2.1.232 or later in sessions that fetch feature flags, and on v2.1.274 or later in sessions that do not; `MCP_SDK_GENERATION` (`v1` or `v2`) forces a runtime; with `MCP_PROTOCOL_NEGOTIATION` unset, Claude Code "can skip asking a stdio server for 7 days", so a shim may be held on the legacy handshake for a week after one failed probe; Anthropic can also pin a server to the earlier protocol by feature flag. Evidence: https://code.claude.com/docs/en/mcp.md . Confidence high for Claude Code, UNVERIFIED for others. The shim must speak both the old `initialize` handshake and the new stateless form.

### 2.2 Agent clients: what they support and how they time out

**F9. Claude Code supports stdio, HTTP (Streamable), SSE and WebSocket MCP servers. It has no unix-socket MCP transport.** Entries with `url` and no `type` are treated as stdio errors. Evidence: https://code.claude.com/docs/en/mcp.md . Confidence high. VERIFIED.

**F10. Claude Code has no per-request timer for stdio MCP servers. HTTP servers time out per request at 60 seconds unless raised.** `MCP_TOOL_TIMEOUT` default is about 28 hours; `CLAUDE_CODE_MCP_TOOL_IDLE_TIMEOUT` aborts a call that sends no response and no progress notification for 30 minutes (stdio) or 5 minutes (network servers). Evidence: https://code.claude.com/docs/en/env-vars.md . Consequence: a 5-minute Touch ID wait fits a stdio shim, and does not fit a local HTTP MCP server at defaults. Confidence high. VERIFIED.

**F11. Codex CLI supports stdio and Streamable HTTP MCP servers. Its default per-tool timeout is 60 seconds.** Config key `mcp_servers.<id>.tool_timeout_sec` "Override the default 60s per-tool timeout". Evidence: https://developers.openai.com/codex/mcp.md and https://developers.openai.com/codex/config-reference.md . Consequence: a tool call that blocks for the 5-minute Ask popup (PD-07) is killed at 60 seconds by default. Whether progress notifications reset Codex's timer: UNVERIFIED (T5). Confidence high on the default.

**F12. Local-model agent apps support MCP, mostly over stdio.** LM Studio (0.3.17 and later) supports local and remote MCP servers via `mcp.json`: https://lmstudio.ai/docs/app/mcp (VERIFIED). OpenCode documents local and remote MCP servers: https://opencode.ai/docs/mcp-servers/ (page loaded; details not extracted, medium). Goose and Cline support: only from a search summary, UNVERIFIED. Ollama itself does not speak MCP; a client wraps it (secondary source, UNVERIFIED).

### 2.3 Agent sandboxes decide which interfaces are reachable

**F13. Claude Code's Bash sandbox is off by default. When on, on macOS it blocks every unix socket and routes all network through its own proxy.** `sandbox.network.allowUnixSockets` is "unset, so the macOS sandbox blocks every Unix socket"; `allowLocalBinding` must be true to connect to localhost ports; the only route out is a proxy on the machine that checks hosts against `allowedDomains`. [corrected in verification] Project-level settings CAN set `allowUnixSockets`, `allowAllUnixSockets` and `allowLocalBinding` (scope "Any file, with limits on project and local settings"); only when the sandbox is admin-required (unsandboxed retry disabled in managed settings or `--settings`) does Claude Code ignore repository settings that loosen it. `tlsTerminate` and `mask` entries are the ones a repository cannot set (user or managed only). Also, when a command fails in the sandbox Claude may retry it with `dangerouslyDisableSandbox`, which runs with no prompt in `bypassPermissions` mode, so the sandbox is not a boundary Kexat can count on in either direction. Evidence: https://code.claude.com/docs/en/sandboxing.md and https://code.claude.com/docs/en/settings-reference.md . Consequence: with the sandbox on, a CLI or loopback gateway is unreachable from the agent's shell until the owner edits user or managed settings; the MCP shim still works (F3). Confidence high. VERIFIED.

**F14. Codex's default sandbox has network off. Its optional network proxy blocks loopback and unix sockets unless allowlisted.** `allow_local_binding = false` "blocks loopback, link-local" destinations; `unix_sockets` unset means none allowed; `features.network_proxy` is experimental and off by default. Evidence: https://developers.openai.com/codex/config-reference.md and https://developers.openai.com/codex/agent-approvals-security.md . Same consequence as F13. Confidence high on the docs; actual Seatbelt behaviour for a Kexat socket: UNVERIFIED (T6).

**F15. Claude Code ships its own credential substitution: "mask" with a sentinel value and a TLS-terminating sandbox proxy.** The agent's command sees a per-session placeholder; the proxy swaps in the real value on outbound requests to `injectHosts`. It needs `network.tlsTerminate`, which is "experimental" and generates "an ephemeral certificate authority for the session". On macOS file masks fall back to deny. The docs also state that without TLS inspection the allowlist is hostname-based and "domain fronting or similar techniques" can reach non-allowed hosts. Evidence: https://code.claude.com/docs/en/sandboxing.md (sections Mask credentials, Security limitations) and settings-reference `sandbox.network.tlsTerminate`. Confidence high. VERIFIED. The docs do not say where the real values are stored, so the strength of that store: UNVERIFIED. Implication: a per-process-CA proxy is a pattern Anthropic itself ships as experimental, which supports feasibility and also shows it is not mature. It also means a vault proxy that sets `HTTPS_PROXY` inside a Claude sandbox collides with Claude's own proxy variables.

### 2.4 TLS trust inputs on macOS (decides option b)

**F16. Go before 1.27 ignores `SSL_CERT_FILE` on macOS; Go 1.27 honours it by default.** `crypto/x509` `loadSystemRoots` on darwin uses the platform verifier unless `SSL_CERT_FILE` or `SSL_CERT_DIR` is set; the Go 1.27 release notes say a new GODEBUG `x509sslcertoverrideplatform` (default 1) "will cause roots to be loaded from disk when these environment variables are set", with removal planned in Go 1.31. Latest stable is go1.27.4 and go1.26.11 is also current. [corrected in verification] "Go 1.27 honours it by default" holds only when the program's main module `go.mod` declares `go 1.27` or later: `internal/godebugs/table.go` lists the setting as `Changed: 27, Old: "0"`, and GODEBUG defaults follow the `go.mod` go line, so a tool built with the 1.27 toolchain from a module that still says `go 1.26` keeps ignoring `SSL_CERT_FILE` on macOS. An explicit `GODEBUG=x509sslcertoverrideplatform=1` in the child environment would force it for any 1.27+ build; binaries built before 1.27 cannot be made to honour it. When the env var is honoured, roots are loaded from the file only (`loadOnDiskRoots`), so the file must include the normal public roots as well as the Kexat CA. Evidence: https://raw.githubusercontent.com/golang/go/master/src/crypto/x509/root.go , https://raw.githubusercontent.com/golang/go/master/doc/godebug.md , https://go.dev/dl/?mode=json . The pre-1.27 statement is inferred from the 1.27 note (the setting was "added" in 1.27) and from Claude Code's own warning that Go CLIs such as `gh`, `gcloud` and `terraform` "may fail TLS verification" under Seatbelt (https://code.claude.com/docs/en/sandboxing.md). Confidence high for source behaviour, medium for how many installed `gh` binaries are built with Go 1.27 or later (probably few today: UNVERIFIED).

**F17. Node honours `NODE_EXTRA_CA_CERTS` (adds to the public roots, read at startup) and only routes through `HTTPS_PROXY` when `NODE_USE_ENV_PROXY=1` (Node 22.21 and 24 and later, stability "Active Development").** Evidence: https://raw.githubusercontent.com/nodejs/node/main/doc/api/cli.md . Neither applies when a TLS client passes an explicit `ca` option. Confidence high. VERIFIED.

**F18. Python `requests` honours `REQUESTS_CA_BUNDLE` (falls back to `CURL_CA_BUNDLE`) and replaces, not extends, the trust list. It ignores the environment on some code paths.** Evidence: https://requests.readthedocs.io/en/latest/user/advanced/ ("Self-signed SSL certificates specified in REQUESTS_CA_BUNDLE will not be taken into account" when using the prepared-request flow). Confidence high. VERIFIED.

**F19. curl's env-var CA support applies to builds with a file-based CA store. Apple's `/usr/bin/curl` on this Mac is built with SecureTransport plus LibreSSL.** `curl --version` here: `curl 8.7.1 ... (SecureTransport) LibreSSL/3.3.6`. curl.se says env vars `CURL_CA_BUNDLE`, `SSL_CERT_FILE` apply to curl "without a native CA store". Whether Apple's build honours them: UNVERIFIED (T8). Evidence: https://curl.se/docs/sslcerts.html and local `curl --version`.

**F20. No per-process trust exists at the OS level on macOS.** Trust settings are per user or per system, so "trusted only by that tool" is achievable only through each tool's own env or flag, which F16 to F19 show is uneven. This is inference from the above, not a cited Apple statement. Confidence medium.

### 2.5 Browser, localhost and process identity

**F21. Chrome ships a Local Network Access permission prompt (Chrome 142) against CSRF on private networks. It is Chrome-only and user-grantable, so it is partial cover.** Evidence: https://developer.chrome.com/blog/local-network-access ; spec draft 2026-08-07 at https://wicg.github.io/local-network-access/ . Confidence medium (browser coverage of Safari and Firefox not checked: UNVERIFIED). Do not rely on it. Kexat's own defences (Host check, no `Origin`, token in a header that forces a preflight, no CORS headers) work in every browser. This matters because the same agents drive a browser on the same Mac.

**F22. macOS exposes the peer's identity on unix sockets: `LOCAL_PEERCRED`, `LOCAL_PEERPID`, `LOCAL_PEEREPID`, `LOCAL_PEERUUID` and `LOCAL_PEERTOKEN` (audit token).** Evidence: https://raw.githubusercontent.com/apple-oss-distributions/xnu/main/bsd/sys/un.h . The audit token includes a PID version, which defeats PID reuse. This tells the core which process connected. It does not prove the process is "an agent": any same-user process can launch the shim or connect to the socket (see F5, PD-03). Whether a core running under a separate non-root account can read the parent chain and code signature of the owner's processes: UNVERIFIED (T4).

**F23. 1Password's agent integration identifies the client by OS code signing against an allowlist of partner apps, then mints per-session keys.** "1Password identifies Claude using the operating system's code-signing facilities", requires the signing identity to be on 1Password's allowlist and published by Anthropic's team; each agent session is enrolled individually with cryptographic session credentials; each credential release is approved in the desktop app; fills only go to pages matching the item's saved sites. Evidence: https://support.1password.com/1password-claude-security/ . This is allowlisting of specific partner apps, which D-06 (no per-agent configuration, any agent) cannot copy. Confidence high. VERIFIED.

### 2.6 Prior art: what each product actually does

**F24. CyberArk Secretless Broker (Apache-2.0, repo not archived, last push 2026-09-16, 399 stars).** A local connection broker. The client connects to the broker over a local socket or port without credentials; "Service Connectors" implement the protocol handshake (PostgreSQL, MySQL, SSH and ssh-agent (beta), HTTP with basic auth, Conjur or AWS authorization (beta)); credentials come from Conjur, keychain, files or env. This is option (a) in its original form. It has no concept of an agent, an approval or a guard level. Evidence: https://raw.githubusercontent.com/cyberark/secretless-broker/main/README.md ; GitHub API for repo metadata. Confidence high. VERIFIED.

**F25. Fly.io `tokenizer` (Apache-2.0, last push 2026-11-30).** An HTTP proxy. The client speaks plain `http://` to the proxy (the proxy upgrades to HTTPS upstream, so no CA is needed); secrets are sealed with NaCl sealed boxes to the proxy's public key and carry `allowed_hosts` (and org or app) restrictions plus a client-auth digest; the proxy injects the secret into a header or query parameter. This is option (a) with host binding inside the secret. Evidence: https://raw.githubusercontent.com/superfly/tokenizer/main/README.md and docs/UserGuide.md. Confidence high. VERIFIED.

**F26. Infisical Agent Vault (open source standalone, repo says new setups should use the Infisical-hosted product; last push 2026-12-02; licence flagged NOASSERTION by GitHub).** [corrected in verification] The README states the repo is under the MIT (Expat) licence except an `ee` directory that needs an Infisical licence; GitHub's NOASSERTION reflects that mix. An HTTPS MITM proxy. `agent-vault run -- <cmd>` sets `HTTPS_PROXY`, `HTTP_PROXY`, `NODE_USE_ENV_PROXY=1` and the CA variables `SSL_CERT_FILE`, `NODE_EXTRA_CA_CERTS`, `REQUESTS_CA_BUNDLE`, `CURL_CA_BUNDLE`, `GIT_SSL_CAINFO`, `DENO_CERT` pointing at its root CA (source: `cmd/run.go`). Agents hold a placeholder such as `__anthropic_api_key__`; the agent's session token travels in `Proxy-Authorization` and is not forwarded. Its "netguard" checks the resolved IP at dial time and blocks private, loopback, link-local and metadata ranges (the anti-rebinding measure). Unmatched hosts are forwarded as plain proxy traffic by default; a deny mode exists. The README says it is meant to run on a separate machine from the agent, which is the opposite of this product's single-Mac setup. Evidence: https://raw.githubusercontent.com/Infisical/agent-vault/main/README.md , `docs/learn/security.mdx` and `cmd/run.go` from the repo tarball (fetched 2026-12-06). Confidence high. VERIFIED. Go-based tools on macOS are not addressed in what I read.

**F27. Docker Sandboxes uses a host proxy that swaps a placeholder for the real key. A reported flaw (CVE-2026-136998, Endor Labs write-up) let a third-party "kit" repoint the injection to an attacker's host, because approval was remembered "by service name instead of by the kit that was reviewed".** Reported fixed in Docker Sandboxes v0.55.0, 2026-11-30. Evidence: https://www.endorlabs.com/learn/cve-2026-136998-docker-sandboxes (vendor blog; I did not check NVD or a Docker advisory). Confidence medium. [corrected in verification] Confirmed against the CVE.org record (https://cveawg.mitre.org/api/cve/CVE-2026-136998, CNA Docker, published 2026-12-01): affected Docker Sandboxes 0.43.0 up to but not including 0.55.0; the host proxy "recorded approved credential destinations but did not enforce them during proxy substitution for third-party kits". Confidence high. Lesson used below: bind injection to the owner-recorded host per request, never to a name that other configuration can repoint.

**F28. Other 2026 projects use the same placeholder plus MITM pattern: OneCLI (Rust gateway, agents authenticate with `Proxy-Authorization`), paude-proxy, credproxy.** Only a dev.to article (OneCLI) and GitHub search snippets were readable; the GitHub pages returned navigation chrome, not content. Treat as leads: confidence low, UNVERIFIED in detail. Evidence: https://dev.to/jonathanfishner/how-onecli-secures-ai-agent-api-keys-without-code-changes-44hk .

**F29. Aembit is a cloud-managed workload identity product.** "Aembit Edge" runs beside workloads (for example in Kubernetes), intercepts outbound requests, gets a credential from Aembit Cloud after policy checks, and injects it just in time. Not a local personal vault. Evidence: https://docs.aembit.io/get-started/concepts/ . Confidence medium.

**F30. HashiCorp Vault Proxy is an API proxy for Vault's own API with an auto-auth token. It does not inject third-party API keys.** Evidence: https://developer.hashicorp.com/vault/docs/agent-and-proxy/proxy . That Vault Agent templates render secrets to files or environment for the application to read (so it is not blind) is from memory: UNVERIFIED this run. Confidence medium. Not prior art for blind use.

**F31. 1Password CLI `op run` loads secrets into a subprocess environment; Shell Plugins authorize a terminal session by biometrics for 10 minutes of inactivity or 12 hours maximum.** Both hand the value to the program being run (not blind to that program). The session is tied to a terminal window or tab, a precedent for PD-03 style session scoping. Evidence: https://developer.1password.com/docs/cli/secrets-environment-variables/ and https://developer.1password.com/docs/cli/shell-plugins/security/ . Confidence high. VERIFIED.

**F32. Bitwarden's MCP server is a counter-example, not prior art.** It lets the model read vault items, passwords and TOTP codes into its context, takes `BW_SESSION` from the environment, and its README tells users to use it only locally and with self-hosted or local models for sensitive data. Evidence: https://raw.githubusercontent.com/bitwarden/mcp-server/main/README.md (GPL-3.0). Confidence high. VERIFIED.

**F33. Claude Code's built-in WebFetch and other tools are not covered by its sandbox or domain rules for the shell.** A blind path must not assume the agent's other tools respect it. Evidence: https://code.claude.com/docs/en/sandboxing.md ("Built-in file and web tools ... follow permission rules instead"). Confidence high. VERIFIED.

### 2.7 git and gh

**F34. `git credential fill` prints the username and password to stdout, so a credential helper makes the value available to any process that can run the helper or `git credential fill`.** Evidence: https://git-scm.com/docs/git-credential (fill "will attempt to add username and password attributes ... printed to stdout"). Custom helpers "produce a list of attributes on stdout": https://git-scm.com/docs/gitcredentials . Consequence: a vault credential helper for GitHub HTTPS is hand-over (PD-11), unless the helper itself refuses callers, which it cannot judge (F5). Confidence high. VERIFIED.

**F35. `gh` takes its token from `GH_TOKEN` or `GITHUB_TOKEN` and treats any other host as GitHub Enterprise Server needing `GH_ENTERPRISE_TOKEN`.** [corrected in verification] `GH_TOKEN` applies to `github.com`, subdomains of `ghe.com`, and `github.localhost`; every other host is treated as GitHub Enterprise Server. Evidence: https://cli.github.com/manual/gh_help_environment . So `gh` with a vault token in env is hand-over. Pointing `gh` at a loopback base URL (via `GH_HOST`) with a dummy token is plausible but UNVERIFIED, and `gh` is a Go program (F16).

**F36. Whether git smart-HTTP can run through a path-prefixed loopback gateway that injects `Authorization` is untested.** UNVERIFIED (T9). The blind GitHub route that PD-25 already allows is SSH login signing; REST API calls can use option (a) for any client with a base-URL setting.

## 3 Options compared

Common requirement for every option: injection happens only for the owner-recorded host (PD-25), one login header, nothing added to the system trust store.

### Option (a): agent sends plain HTTP to a loopback or unix-socket gateway that names the upstream; Kexat makes the TLS call

How it looks: the agent sets a base URL such as `http://127.0.0.1:PORT/h/api.example.com/v1` (or a per-host port) and sends a vault session token where the SDK expects the API key. The gateway (in the core) checks the token, finds the secret by exact upstream host, removes any agent-supplied credential header, sets the recorded header, calls upstream over HTTPS with system roots, and streams the response back.

- Pros: needs no CA and no env-var trust plumbing. Works with anything that has a base-URL or host setting, including `curl`, Python, Node and Go regardless of how they verify TLS. Kexat controls the whole upstream connection, so redirect, host and DNS policy are all in one place. Same model as Secretless and Fly tokenizer (F24, F25), which are verified.
- Cons: only works where the client can be pointed at a different base URL; tools with a hardcoded host (many CLIs) cannot be covered. The agent must be told the URL pattern (skill or instructions). Another loopback TCP listener exists, with browser-facing risk (below). Request bodies pass through the vault (fine, needed anyway).
- Security: strongest control over host binding because Kexat dials and sets SNI and `Host` itself. Leaks and mitigations:
  - Response echo (an API that reflects the key in a body, header or error): scan response headers and body for the exact injected value and for its base64 and URL-encoded forms, and replace or fail. Cannot catch every transform; say so.
  - Redirects: do not follow cross-origin redirects, and never carry the credential to another host. Follow only same-origin (same scheme, host, port) redirects, or none. Go's client keeps `Authorization` on redirects to subdomains (https://raw.githubusercontent.com/golang/go/master/src/net/http/client.go, comments near `shouldCopyHeaderOnRedirect`), so a default HTTP client is not enough. The agent follows any `Location` it receives directly with no credential, which fails safe.
  - Host matching: exact host only, no wildcards, HTTPS only, port 443 unless recorded. The agent chooses the upstream name in the URL, so refuse any host with no recorded secret (do not pass it through as Agent Vault does by default).
  - DNS: resolve and pin the IP at dial time and refuse loopback, private, link-local and metadata addresses, as Infisical's netguard does (F26), unless the owner recorded such a host.
  - Request-side: drop any `Authorization`, `Proxy-Authorization`, `Cookie` or recorded-header value the agent sends, set `Host` and SNI from the recorded host, forbid `Connection` tricks and request smuggling by using a maintained HTTP library.
  - Logging: log method, host, path, status, bytes, never header values or bodies. Placeholder-only on the agent side means agent logs never contain the key.
  - Browser CSRF and DNS rebinding against the gateway: bind 127.0.0.1 (and also support a unix socket for clients that can use one); require exact `Host`; reject any request that carries an `Origin` header or `Sec-Fetch-Site` other than none; require the session token in a header that forces a CORS preflight and answer `OPTIONS` with no CORS headers; token is 256-bit random, per session, expires with the session or one hour (PD-02); random port per core start. Chrome LNA (F21) is extra, not the defence.
- Reliability: simple, streams SSE and chunked bodies; HTTP/1.1 to the agent, HTTP/2 upstream.
- Performance: one loopback hop; negligible next to the API call.
- Operational cost: one listener and one HTTP egress engine in the core (the same engine serves option c). Approval should be a separate earlier step (see 4.4) so a Touch ID popup is not held open inside an SDK call.

### Option (b): HTTP CONNECT proxy with a per-process CA, trusted via env vars

- Pros: transparent to the agent code: `HTTPS_PROXY` plus the CA variables, no base URL change. Covers tools that hardcode hosts, if they trust the env var. Verified prior art: Infisical Agent Vault sets exactly this env set (F26); Claude Code's experimental `tlsTerminate` uses an ephemeral CA (F15).
- Cons (all verified above unless noted): Go before 1.27 on macOS ignores `SSL_CERT_FILE` (F16), so `gh`, `terraform` and `gcloud` builds on older Go fail; Go 1.27 and `requests` replace the trust list, so the file must also contain the public roots (F16, F18); Node needs `NODE_USE_ENV_PROXY=1` and an unstable flag path (F17); Apple's curl behaviour unknown (F19); Java, .NET, Electron and certificate-pinning clients are not covered (UNVERIFIED); agent harnesses already set their own proxy variables (F15), so Kexat's proxy must chain or lose.
- Security: Kexat's CA key is a high-value target (it can mint a certificate for any host for every client that trusts it); mitigate with an X.509 name-constrained CA limited to recorded hosts (enforced by Go, OpenSSL and Apple's verifier: UNVERIFIED) and a key in the core's account. Host binding needs the `Host` header and SNI checked against the CONNECT target, otherwise domain fronting works (the Claude docs warn about this when TLS is not terminated, F15). Leaks: the same response, redirect and logging issues as (a), plus the proxy sees all other traffic of the tool.
- Reliability: highest breakage risk, because failure is per tool and per runtime version and shows up as certificate errors the agent then tries to "fix" (for example by disabling verification, which Kexat cannot prevent).
- Performance: TLS termination and re-encryption per connection; fine.
- Operational cost: highest: CA generation and rotation, per-host leaf issuance, env injection into every spawned process, a per-tool compatibility matrix to maintain.

### Option (c): MCP tool `http_request` performed by the vault

- Pros: works in every MCP client, including sandboxed ones (F3, F13, F14); no listener; the agent cannot talk to upstream except through the vault; easy to enforce "one request in, one response out" and per-call logging. Same egress engine as (a).
- Cons: the response body enters the model's context (token cost and echo exposure); the agent cannot use it from code it writes (a Stripe or OpenAI SDK call in a script needs (a)); large or streaming bodies are awkward; each call is a model turn. Subject to the client's tool timeout (F10, F11).
- Security: identical to (a) for host binding, redirects and echo. No browser exposure.
- Reliability: depends on the client's MCP support; otherwise high. Performance: bounded by response size in context. Operational cost: low once the egress engine exists.

### Option (d): git credential helper and `gh` for GitHub

- Credential helper or `GH_TOKEN`: hand-over, not blind (F34, F35). Any process can run `git credential fill` and read the token.
- Blind alternatives: git over SSH with vault signing (PD-25); REST API calls through (a) or (c); git smart-HTTP through a gateway prefix (untested, F36); `gh` through a loopback `GH_HOST` (untested, F35).
- Pros of the helper: zero friction, works with every git client. Cons: label "agent can see this" (PD-09, PD-11) applies. Security: token is in git's memory and in the agent's reach by a one-line command. Operational cost: low, but it must not be advertised as blind.

### Summary table

| | (a) base-URL gateway | (b) CONNECT + CA | (c) MCP `http_request` | (d) git helper / gh |
|---|---|---|---|---|
| Needs trust-store change | no | no, but per-tool CA plumbing | no | no |
| Works with hardcoded-host CLIs | no | yes if the tool trusts the env CA | no | git yes, gh no |
| Works inside agent sandboxes by default | no (needs owner config) | no | yes | no |
| Blind to the agent | yes | yes | yes (response in context) | no (hand-over) |
| Tool coverage risk on macOS | low | high (Go, Apple curl, pinning) | low | n/a |
| Browser attack surface | loopback listener | loopback listener | none | none |

## 4 Recommendation for this product

### 4.1 Interface set (D-08)

Ship one signed binary with three faces, all talking to the core over a unix socket in the core's own account (PD-26):

1. **MCP stdio shim (primary).** Started by the agent as its child. Covers Claude Code, Codex, LM Studio, OpenCode, Goose-like agents (F9, F11, F12). It is the only interface that works under the agents' default sandboxes (F13, F14). Support both MCP eras (F8). Tools: look up place of use (PD-10), request access, use a secret blind (`http_request`, option c), SSH signing, change a value (PD-08), release a hand-over value (PD-11).
2. **CLI, same binary.** For agents with a shell and no MCP, scripts, and humans. Mirrors the MCP tools one for one. Works where the sandbox allows the socket.
3. **Loopback gateway (data plane only).** Option (a) for SDK and script traffic. No control-plane or admin API over HTTP: grants, approvals and configuration stay on the unix socket and in the Kexat window.

Rejected as an interface: a general local HTTP API, and a local Streamable HTTP MCP endpoint. Reasons: no process tie for sessions (F7), 60-second per-request default in Claude Code (F10), 60-second tool default in Codex (F11), DNS rebinding and CSRF surface (F4, F21), and no gain in client coverage over stdio.

### 4.2 Identity and sessions (PD-03)

The core takes the peer's audit token from the unix socket (F22), walks the process ancestry to the agent program, and names it in the popup with its start time. `clientInfo` and any HTTP header are never trusted (F5). The session is the shim's lifetime (F7); the gateway session token is minted when access is granted and dies with it. State plainly in the docs, as PD-03 already does, that any same-user process can start a shim or connect.

### 4.3 Blind API keys (PD-25)

Option (a) as the primary path and option (c) as the universal fallback, both backed by one egress engine with the rules in section 3 (exact host, HTTPS only, replace not append, no cross-origin redirects, dial-time IP pinning, echo redaction, no value logging, refuse unknown hosts). Mark every other tool and every hardcoded-host CLI as hand-over under PD-11, not blind. Do not ship (b) in the first release. Reasons: Go's behaviour on macOS before 1.27 (F16), unknown Apple curl behaviour (F19), CA key custody, collision with agent harness proxies (F15), and a per-tool breakage matrix that would make a "blind" claim fragile. Revisit (b) after tests T7 and T8 as an optional compatibility mode for Node, Python and Go 1.27 tools.

### 4.4 Approvals and timeouts (PD-07)

Never use MCP elicitation for approval (F6, PD-23). Use a two-phase flow: the agent first requests access (MCP tool or `vault request`), which raises the Touch ID popup; only after it is granted does it use the gateway or `http_request`. A gateway call with no grant fails in milliseconds with a clear JSON error naming the request step. Within the request call, block at most about 50 seconds, sending MCP progress notifications, then return `awaiting_owner` with a request id so the agent calls again (idempotent). This fits Codex's 60-second default (F11), Claude Code's 60-second HTTP default (F10) and any client; the 5-minute popup (PD-07) continues in the vault regardless. Optionally, setup also raises Codex's `tool_timeout_sec`, but nothing may depend on it.

### 4.5 Setup and sandboxes

Registering the shim is a per-client config step done by the agent in setup (D-16): `claude mcp add`, `codex mcp add`, LM Studio `mcp.json`. To use the CLI or gateway under a Claude or Codex sandbox the Kexat socket or loopback must be allowed in the client's sandbox settings (F13, F14) [corrected in verification: for Claude Code a repository's `.claude/settings.json` can also do this unless the sandbox is admin-required, which means an agent that can write that file can widen its own sandbox]; the product should detect a blocked socket and say what to change, rather than editing sandbox settings silently, because an agent that can edit its own sandbox settings defeats them.

### 4.6 Rejected alternatives

- Per-process CA proxy as the default (b): see 4.3.
- Vault credential helper for git HTTPS as "blind": it is hand-over (F34).
- Local HTTP MCP endpoint: see 4.1.
- MCP OAuth for local access: it authenticates an OAuth client, not an agent process (F5), and adds an authorization server for no gain.
- Copying 1Password's partner allowlist: breaks D-06 and D-08 (F23).
- Bitwarden-style MCP that returns values to the model (F32).
- Relying on Claude Code's own masking (F15) instead of a vault gateway: it is Claude-specific, experimental, and does not give approvals, guard levels or a single vault across agents.

## 5 Systemic risks

1. **Identity cannot be strong.** A same-user agent can start the shim, connect to the socket, or read the gateway token from its own environment (F5, F22). Sessions only separate honest agents (PD-03). Any safety property that depends on knowing "which agent" is invalid.
2. **Blind coverage is narrow on macOS.** Option (a) covers only clients with a base-URL setting; option (b) is uneven (F16 to F19). The marketing claim must be limited to what T1 to T9 prove (PD-25).
3. **Agent sandboxes block the very channels the CLI and gateway use.** Under default sandboxes only the MCP shim works (F13, F14). If a major agent runs MCP servers inside its sandbox, the whole interface fails (Codex: T6).
4. **Tool timeouts versus Touch ID waits.** Codex's 60-second default and Claude Code's 60-second HTTP default (F10, F11) conflict with PD-07 unless the two-phase flow is used.
5. **MCP churn.** 2026-07-28 removed sessions, the handshake and server-initiated requests, deprecated SSE, DCR, Roots, Sampling and Logging (F1). Clients are mixed (F8). A shim built on one era breaks on the other.
6. **A legitimate host can still leak or mint credentials.** An API that echoes the key, or a key that can create other keys (OQ-07 objection), defeats blindness; host binding and response redaction cannot fix this. Scope guidance for owners is part of the product.
7. **Confused deputy.** Blind use lets a tricked agent spend the key on anything the key allows at the recorded host. Blind is not safe; guard levels (D-03) are the control.
8. **Loopback listener in a browser-heavy environment.** The same agents drive a browser (PD-22). A mistake in Host, Origin or token handling turns a web page into a vault client. Needs adversarial testing (T2).
9. **Competing platform features.** Claude Code already ships credential masking with TLS termination (F15). Its value is limited by being Claude-only and experimental, but harness vendors can add base-URL or proxy credential features and narrow the product's niche. Where the real masked values are stored: UNVERIFIED.

## 6 Open items needing a hands-on test on a real Mac

Describe only; none was run.

- **T1. Base-URL coverage matrix.** For the Anthropic, OpenAI and Stripe SDKs (Python and Node), `curl`, `httpx`, `requests`, `fetch`, Go `net/http` and `gh api`, check whether each can be pointed at `http://127.0.0.1:PORT/h/<host>/...` with a placeholder key, and whether SSE and large bodies stream. Record which need code changes.
- **T2. Browser attack tests on the gateway.** From a page in Chrome, Safari and the agents' own browser: simple POST, `text/plain` POST, fetch with custom header, DNS rebinding with a short-TTL name, `Host` spoofing, and a request carrying `Origin`. Expected result: all refused with no side effect.
- **T3. Shim lifetime.** Start and exit sessions in Claude Code, Codex and LM Studio. Does the stdio server die when the agent exits, get reused across runs, restart lazily (Claude Code can skip or lazily start stdio servers), or get spawned twice? This decides whether "session = shim lifetime" holds.
- **T4. Core identifying the agent.** With the core under a separate non-root account (PD-26): can it read `LOCAL_PEERTOKEN`, the parent chain, executable path and code-signing identity of the owner's processes (`proc_pidpath`, `sysctl` kinfo, `SecCodeCopyGuestWithAttributes` with an audit token)? What can it learn for an agent started by a wrapper script, `npx` or a Python venv?
- **T5. Timeouts.** Block a tool for 55 s, 90 s and 6 minutes in Claude Code (stdio), Codex and LM Studio, with and without progress notifications. Confirm the 50-second `awaiting_owner` design works and whether progress resets Codex's timer.
- **T6. Sandbox reach.** Under Codex's default workspace-write sandbox and Claude Code's sandbox on macOS: does a stdio MCP server start outside the sandbox? Can sandboxed commands reach a unix socket in the core's directory, and a loopback port, with and without `allowUnixSockets`, `allowLocalBinding`, and Codex's `unix_sockets` and `allow_local_binding`?
- **T7. Go and TLS env on this Mac.** Build or find `gh` and `terraform` with Go 1.26 and Go 1.27, point `SSL_CERT_FILE` at a test CA file, and see whether the verification uses it. Also check what the Homebrew `gh` currently ships with.
- **T8. Apple curl and others.** Test `/usr/bin/curl` (SecureTransport) and Homebrew curl with `CURL_CA_BUNDLE` and `SSL_CERT_FILE`; Node with and without `NODE_USE_ENV_PROXY`; Python `requests`, `httpx`, `aiohttp`; a Rust `reqwest` client. This feeds the optional option (b).
- **T9. git and gh through the gateway.** Clone and push over HTTPS through a path-prefixed loopback URL with injected `Authorization`; `gh` with `GH_HOST` pointing at the gateway and a dummy `GH_ENTERPRISE_TOKEN`. Record whether GitHub accepts the injected scheme and whether `gh` insists on TLS.
- **T10. Echo and redirect behaviour.** Against a test server, return the request headers in the body, in an error message, in a `Location` redirect to another origin and to a subdomain; verify the egress engine redacts, refuses and never forwards the credential.
- **T11. Name constraints (only if option b is revisited).** Does a name-constrained CA limited to one host get enforced by Go, Node, OpenSSL, Python and Apple's verifier?
- **T12. Claude Code masking comparison.** Where does Claude Code store the real masked values, and is that store readable by an unsandboxed agent? Decides how to position against F15.

## 7 Sources

Checked 2026-12-06 unless noted.

MCP specification (revision 2026-07-28):
- https://modelcontextprotocol.io/specification/2026-07-28/changelog.md
- https://modelcontextprotocol.io/specification/2026-07-28/basic/transports.md
- https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/stdio.md
- https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/streamable-http.md
- https://modelcontextprotocol.io/specification/2026-07-28/basic/authorization.md
- https://modelcontextprotocol.io/specification/2026-07-28/client/elicitation.md
- https://modelcontextprotocol.io/specification/2026-07-28/basic/security_best_practices.md

Agent clients and sandboxes:
- https://code.claude.com/docs/en/mcp.md
- https://code.claude.com/docs/en/sandboxing.md
- https://code.claude.com/docs/en/settings-reference.md
- https://code.claude.com/docs/en/env-vars.md
- https://code.claude.com/docs/en/network-config.md
- https://developers.openai.com/codex/mcp.md
- https://developers.openai.com/codex/config-reference.md
- https://developers.openai.com/codex/agent-approvals-security.md
- https://developers.openai.com/codex/sandboxing.md
- https://lmstudio.ai/docs/app/mcp
- https://opencode.ai/docs/mcp-servers/

TLS trust, platform and web security:
- https://raw.githubusercontent.com/golang/go/master/src/crypto/x509/root.go
- https://raw.githubusercontent.com/golang/go/master/src/crypto/x509/root_darwin.go
- https://raw.githubusercontent.com/golang/go/master/doc/godebug.md
- https://raw.githubusercontent.com/golang/go/master/src/net/http/client.go
- https://go.dev/dl/?mode=json
- https://raw.githubusercontent.com/nodejs/node/main/doc/api/cli.md
- https://requests.readthedocs.io/en/latest/user/advanced/
- https://curl.se/docs/sslcerts.html
- https://raw.githubusercontent.com/apple-oss-distributions/xnu/main/bsd/sys/un.h
- https://developer.chrome.com/blog/local-network-access
- https://wicg.github.io/local-network-access/
- https://git-scm.com/docs/git-credential
- https://git-scm.com/docs/gitcredentials
- https://cli.github.com/manual/gh_help_environment

Prior art:
- https://raw.githubusercontent.com/cyberark/secretless-broker/main/README.md
- https://raw.githubusercontent.com/superfly/tokenizer/main/README.md and docs/UserGuide.md
- https://raw.githubusercontent.com/Infisical/agent-vault/main/README.md ; repo tarball `docs/learn/security.mdx` and `cmd/run.go`
- https://www.endorlabs.com/learn/cve-2026-136998-docker-sandboxes (vendor blog, not cross-checked)
- https://dev.to/jonathanfishner/how-onecli-secures-ai-agent-api-keys-without-code-changes-44hk (secondary)
- https://github.com/bbrowning/paude-proxy and https://github.com/technopoetic/credproxy (page content not readable; leads only)
- https://docs.aembit.io/get-started/concepts/
- https://developer.hashicorp.com/vault/docs/agent-and-proxy/proxy
- https://support.1password.com/1password-claude-security/
- https://developer.1password.com/docs/cli/secrets-environment-variables/
- https://developer.1password.com/docs/cli/shell-plugins/security/
- https://raw.githubusercontent.com/bitwarden/mcp-server/main/README.md
- GitHub repo metadata via https://api.github.com/repos/<owner>/<repo> (archived flag, last push, licence, stars)

## 8 Independent verification (2026-12-06)

Reviewer: independent fact-check and red team. Every row below was re-fetched from the primary source on 2026-12-06. Nothing was installed or run on the machine; `curl` was used only to download public documents into a scratch folder for reading. Verdicts: CONFIRMED (source says what the finding says), CORRECTED (fix applied inline above and marked "[corrected in verification]"), UNVERIFIED (could not confirm from a primary source).

### 8.1 Checked claims

| # | Claim (finding) | Verdict | Primary source checked | Note |
|---|---|---|---|---|
| V1 | MCP current revision is 2026-07-28; previous 2025-11-25; sessions and `Mcp-Session-Id` removed; `initialize` removed; `server/discover` added; MRTR with `InputRequiredResult` replaces server-initiated requests; tasks moved to extension `io.modelcontextprotocol/tasks`; HTTP+SSE, DCR, Roots, Sampling, Logging deprecated; `clientInfo` SHOULD (F1, F5) | CONFIRMED | https://modelcontextprotocol.io/specification/2026-07-28/changelog.md | Also removed: `ping`, `logging/setLevel`, SSE resumability (`Last-Event-ID`). A broken HTTP response stream loses the in-flight request. |
| V2 | stdio = client launches server as subprocess; custom transports over Unix sockets SHOULD reuse stdio framing (F2) | CONFIRMED | .../2026-07-28/basic/transports.md and .../transports/stdio.md | stdio page adds: client SHOULD restart a server that exits unexpectedly. So shim lifetime is not one-to-one with agent lifetime (supports F7 caveat). |
| V3 | Streamable HTTP: MUST validate `Origin`, 403 if present and invalid; SHOULD bind 127.0.0.1; SHOULD authenticate; DNS rebinding named (F4) | CONFIRMED | .../transports/streamable-http.md, "Security & Endpoint" | Note the MUST covers an Origin that is present; a request with no Origin is not addressed, which is why Kexat needs its own Host and token checks. |
| V4 | Authorization is OPTIONAL; stdio implementations SHOULD NOT follow it and retrieve credentials from the environment (F5) | CONFIRMED | .../2026-07-28/basic/authorization.md | |
| V5 | Servers MUST NOT use form-mode elicitation for passwords, API keys, tokens; URL mode for sensitive data (F6) | CONFIRMED | .../2026-07-28/client/elicitation.md | In 2026-07-28 elicitation is carried inside `InputRequiredResult`, answered by the client. Conclusion "approval must never be an elicitation" stands. |
| V6 | Claude Code two runtimes (SDK 1.x and 2.0 with 2026-07-28); `MCP_PROTOCOL_NEGOTIATION` (F8) | CORRECTED | https://code.claude.com/docs/en/mcp.md | v2 default from v2.1.232 (flag-fetching sessions) or v2.1.274 (others); unset negotiation can skip probing a stdio server for 7 days; `MCP_SDK_GENERATION` forces a runtime. |
| V7 | Claude Code transports stdio, HTTP, SSE (deprecated), WebSocket; no Unix-socket transport; `url` without `type` is skipped (F9) | CONFIRMED | https://code.claude.com/docs/en/mcp.md | |
| V8 | Claude Code: `MCP_TOOL_TIMEOUT` about 28 hours; HTTP, SSE, claude.ai connector requests time out at 60 s by default; stdio and WebSocket have no per-request timer; idle timeout 5 min network, 30 min stdio (F10) | CONFIRMED | https://code.claude.com/docs/en/env-vars.md | Missed by researcher: a main-conversation MCP call still running after 2 minutes is moved to a background task (`CLAUDE_CODE_MCP_AUTO_BACKGROUND_MS`, default 120000). Not a failure, but the agent continues working while the popup is open. |
| V9 | Codex `tool_timeout_sec` default 60 s (F11) | CONFIRMED | https://developers.openai.com/codex/mcp.md and config-reference.md | Codex also starts stdio servers lazily by default (`features.mcp_lazy_stdio_startup`), relevant to T3. |
| V10 | Claude Code sandbox off by default; local MCP servers run outside it; macOS blocks every Unix socket unless listed; `allowLocalBinding` needed for localhost (F3, F13) | CONFIRMED with one CORRECTION | https://code.claude.com/docs/en/sandboxing.md and settings-reference.md | "Project-level settings cannot set these" was wrong: repository settings can set `allowUnixSockets`, `allowAllUnixSockets`, `allowLocalBinding` unless the sandbox is admin-required. Fixed inline in F13 and 4.5. |
| V11 | Codex default network off; `allow_local_binding=false` blocks loopback, link-local and private; `unix_sockets` unset allows none; `network_proxy` experimental, off by default (F14) | CONFIRMED | https://developers.openai.com/codex/agent-approvals-security.md and config-reference.md | Whether Codex runs stdio MCP servers inside its Seatbelt profile is still not stated in the docs: UNVERIFIED (T6). |
| V12 | Claude Code `mask` credentials: per-session sentinel, `injectHosts`, needs experimental `tlsTerminate`, which generates an ephemeral CA per session; macOS file masks fall back to deny; domain-fronting warning (F15) | CONFIRMED | sandboxing.md "Mask credentials", "Security limitations"; settings-reference `sandbox.network.tlsTerminate` | `mask`, `tlsTerminate` are honoured only from user, managed or `--settings`, not repository files. Where real values live: for env-var masks they are the variables in Claude Code's own environment (inference, not stated); still UNVERIFIED for files. |
| V13 | Go before 1.27 ignores `SSL_CERT_FILE` on macOS; Go 1.27 honours it by default via `x509sslcertoverrideplatform=1`; removal planned in 1.31; go1.27.4 and go1.26.11 current; on-disk roots replace system roots (F16) | CORRECTED | golang/go `src/crypto/x509/root.go`, `doc/godebug.md`, `src/internal/godebugs/table.go`, https://go.dev/dl/?mode=json | Default depends on the main module's `go.mod` go line (`Changed: 27, Old: "0"`), not only the toolchain. Narrows option (b) further. |
| V14 | Node `NODE_EXTRA_CA_CERTS` extends roots, read at startup, ignored with explicit `ca`; `NODE_USE_ENV_PROXY` added v24.0.0 and v22.21.0, stability 1.1 Active Development (F17) | CONFIRMED | nodejs/node `doc/api/cli.md` | |
| V15 | `requests` honours `REQUESTS_CA_BUNDLE`, falls back to `CURL_CA_BUNDLE`, and ignores env on the prepared-request path (F18) | CONFIRMED | https://requests.readthedocs.io/en/latest/user/advanced/ | |
| V16 | curl env CA vars apply to builds without a native CA store (F19) | CONFIRMED (doc); Apple build behaviour UNVERIFIED | https://curl.se/docs/sslcerts.html | |
| V17 | Chrome Local Network Access prompt ships in Chrome 142 and covers loopback (F21) | CONFIRMED | https://developer.chrome.com/blog/local-network-access (updated 2025-09-29) | Post defines loopback (127.0.0.0/8, ::1) as covered. Safari and Firefox: UNVERIFIED. |
| V18 | xnu exposes `LOCAL_PEERCRED`, `LOCAL_PEERPID`, `LOCAL_PEEREPID`, `LOCAL_PEERUUID`, `LOCAL_PEERTOKEN` (F22) | CONFIRMED | apple-oss-distributions/xnu `bsd/sys/un.h` | Also `LOCAL_PEEREUUID`. These exist only on Unix sockets; a loopback TCP gateway gets no peer identity. |
| V19 | 1Password identifies Claude by OS code signing against a partner allowlist; per-session credentials; human approves every release; fills only on matching sites (F23) | CONFIRMED | https://support.1password.com/1password-claude-security/ | Article names the Claude desktop app only, not Claude Code. |
| V20 | Secretless Broker Apache-2.0, not archived, last push 2026-09-16, 399 stars (F24) | CONFIRMED | GitHub API `repos/cyberark/secretless-broker` | |
| V21 | Fly tokenizer Apache-2.0, last push 2026-11-30; client speaks plain HTTP to proxy; sealed secrets with `allowed_hosts` (F25) | CONFIRMED | superfly/tokenizer README; GitHub API | Detail missed: the client sets the proxy and requests `http://api.stripe.com` (forward-proxy form), and the README says this "assumes ... a secure transport (a VPN)" between client and proxy. Also ships SigV4 and JWT-bearer processors, not only header injection. |
| V22 | Infisical agent-vault sets `HTTPS_PROXY`, `NODE_USE_ENV_PROXY` and six CA variables; meant for a separate machine; new setups should use hosted product (F26) | CONFIRMED with licence CORRECTION | agent-vault `cmd/run.go`, README; GitHub API | Licence is MIT except `ee` directory. |
| V23 | CVE-2026-136998 Docker Sandboxes injection-destination flaw, fixed in 0.55.0 (F27) | CONFIRMED (upgraded from medium) | CVE.org record via https://cveawg.mitre.org/api/cve/CVE-2026-136998 | CNA Docker, published 2026-12-01, affected 0.43.0 to before 0.55.0. |
| V24 | Go's HTTP client copies `Authorization` on redirect to the same host or a subdomain (F36 context, option a) | CONFIRMED | golang/go `src/net/http/client.go` `shouldCopyHeaderOnRedirect` | It also keeps the header when only the scheme changes on the same host (https to http), so the "same scheme, host, port" rule in option (a) is required, not optional. |
| V25 | `git credential fill` prints username and password to stdout (F34) | CONFIRMED | https://git-scm.com/docs/git-credential | |
| V26 | `gh` token env vars and host rules (F35) | CORRECTED | https://cli.github.com/manual/gh_help_environment | `GH_TOKEN` also covers `ghe.com` subdomains and `github.localhost`. |
| V27 | LM Studio supports MCP from 0.3.17 (F12) | CONFIRMED | https://lmstudio.ai/docs/app/mcp | LM Studio tool timeout: UNVERIFIED. |

Not re-checked this pass (left at the researcher's label): OpenCode, Goose, Cline MCP details (F12), OneCLI and similar projects (F28), Aembit (F29), HashiCorp Vault Proxy (F30), 1Password CLI (F31), Bitwarden MCP README (F32).

### 8.2 Challenges to the recommendation

**C1. Strongest alternative: MCP `http_request` (option c) as the primary blind path, with the gateway (a) second.** Option (c) is the only blind path that works under every default agent sandbox, has no listener, no browser surface, no port, and gives the core a Unix-socket peer token for every call. The gateway's main advantage is SDK code in scripts. Recommendation: keep both, but build and test (c) first and treat (a) as the second deliverable. The researcher's ranking puts the riskier surface first without a stated reason.

**C2. Second strong alternative, for later: derived short-lived credentials instead of blind use.** For services that support it (GitHub App installation tokens, AWS STS, cloud OAuth token exchange), handing the agent a short-lived, narrowly scoped token is the industry pattern (Aembit, Vault dynamic secrets, Fly's JWT processor) and works with hardcoded-host CLIs without any proxy or CA. It is hand-over under PD-11, so it does not satisfy PD-25 for day one, but it is the better answer than option (b) for `gh`, `aws` and `gcloud`. Record as a post-day-one direction.

**C3. Missed attack: loopback port squatting.** The gateway is on a random TCP port chosen at each core start. If the core crashes or restarts (PD-04 makes restarts routine), any same-user process can bind that port first. Agents and scripts that cached the URL then send request bodies and session tokens to the squatter. Under PD-26 the core is in another account, so it cannot stop an owner-account process from binding. Mitigation: never let agents cache the port; the shim or CLI fetches the current URL from the core over the Unix socket each run; prefer a Unix socket in a core-owned directory for clients that can use one (curl `--unix-socket`, Python `httpx` UDS transport, Node `socketPath`); refuse to start the gateway if the port is taken.

**C4. Missed attack: host parsing confusion in the path-prefix scheme.** `/h/<host>/...` is attacker-chosen text. Variants to reject before lookup: userinfo (`api.example.com@evil.test`), percent-encoded `.` or `/`, trailing dot (`api.example.com.`), mixed case, IDN or Punycode look-alikes, IPv6 literals, explicit ports not recorded, and path traversal that changes the host segment after normalisation. Parse once with a maintained URL library, canonicalise, then exact-compare to the recorded host. Add to T2 and T10.

**C5. Missed failure mode: absolute URLs in responses bypass the gateway.** Paginated APIs return absolute `https://api.example.com/...` links (GitHub `Link` header, Stripe `next_page` URLs, OpenAI file URLs). SDKs follow them directly with the placeholder token. This fails safe (no credential leaves) but breaks pagination and uploads. Decide whether the gateway rewrites same-host absolute URLs in `Link` and `Location` headers back to the gateway form. Add to T1.

**C6. Missed failure mode: signed requests.** AWS SigV4 and other HMAC-signed APIs cannot be served by inserting one header; both Claude Code's masking and Fly tokenizer ship SigV4 re-signing for this reason. Under PD-25 ("one login header") these keys must be labelled hand-over, and the docs must say so.

**C7. PD-10 oracle through the gateway.** The researcher proposes a "clear JSON error naming the request step" and "refuse unknown hosts". If the error or its timing differs between "no secret for this host" and "a Never secret exists for this host", the gateway becomes a probe for Never secrets, which PD-10 forbids. All three cases (nothing, Never, not yet approved agent-supplied place per PD-08) must return the identical answer, and the lookup must take the same path.

**C8. PD-07 and the 50-second `awaiting_owner` loop.** PD-07 says Kexat never replays a request and the agent asks again. A re-call with the same request id while the popup is still open must attach to the existing popup, must not open a second popup (one popup Kexat-wide), and must not count as a new request toward the cut-off. After the 5-minute wait ends, the next call gets "no answer" once; a further call is a new request. Write this into the design so polling is not mistaken for replay. Where the client supports the MCP tasks extension (Claude Code on revision 2026-07-28, v2.1.304 or later, with conditions), a task is the standard way to carry the wait; keep `awaiting_owner` as the portable floor because many clients and legacy-era sessions will not have tasks.

**C9. Gateway rejects browser-hosted agents.** "Reject any request that carries an `Origin` header" also rejects legitimate local agents whose UI runs in a browser or Electron renderer (for example a local web UI driving a local model). D-08 says any agent type that can call a tool must be able to use the vault. Those agents still have MCP or CLI, so this is acceptable, but it must be stated as a known limit rather than discovered. Whether Node `fetch` or Deno send `Origin` by default: UNVERIFIED, add to T1.

**C10. PD-25 "site" versus API host.** PD-25 says Kexat adds the header "only for the owner's recorded site". A website login's place of use (`github.com`) is not the API host (`api.github.com`). The recorded place for an API key must be an exact API host chosen by the owner, never derived from a login URL or widened to subdomains. Confirm that "site" means exact host for API keys.

**C11. D-06 tension.** D-06 says no per-agent configuration. Registering the shim per client and, under sandboxes, allowing the socket per client are per-agent-type setup steps. This is installation, not permission, so it is compatible in spirit, but the PRD should say so explicitly to avoid a later dispute.

**C12. Sandboxes are not a reliable signal either way.** Claude Code lets a repository file widen socket and loopback access, and Claude can retry a blocked command unsandboxed (no prompt in `bypassPermissions` mode). So the claim "only the MCP shim works under default sandboxes" describes friction, not security. No vault property may rest on the agent's sandbox being on or off.

### 8.3 Verdict

The core of R3 holds: version numbers, spec quotes, timeouts and prior-art facts are accurate, and the recommended shape (stdio MCP shim plus CLI over a Unix socket, a data-plane-only egress engine, no CA in system trust, approval outside MCP) is sound and consistent with PD-03, PD-07, PD-23, PD-25 and PD-26. Two factual errors were material: Claude Code repository settings can open the Kexat socket (F13), and Go 1.27's `SSL_CERT_FILE` default depends on the module's `go.mod` (F16). Both strengthen, not weaken, the researcher's conclusions (sandbox is not a boundary; option (b) is not day-one). The main gaps are C3 (port squatting), C4 (host parsing), C7 (PD-10 oracle) and C8 (PD-07 polling semantics), which must be design requirements before the gateway is built.
