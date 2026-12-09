# ADR 0020: Blind HTTP egress: requests built from parts, URLSession primary, Network.framework fallback with helper-decoded framing

## Status

Accepted (F2 ruling, F4 RT-1, RT-15, RT-16). Fallback shape proposed (SA-D3); pending spikes F2/S-6, SA/S-3. Amended 2026-12-07 (REL-09, review SEC-07, review SEC-11, see Amendment).

## Date

2026-12-07

## Context and problem

PD-25: API keys are sent in one login header by the vault, only for the owner's recorded site, and nothing is called blind until tested on a real Mac and results are published. The core must hold the key for injection and scrubbing, build requests that cannot be steered by agent bytes, and keep upstream-shaped framing away from the process holding the VMK. Apple documents `Authorization` as a reserved header the URL Loading System may overwrite (F2 RT-3).

## Requirements and constraints

- PD-25, PD-10, FR-22, NFR-10, AC-02, AC-15, AC-57, C-4 (recorded site is one exact host), C-5 (signed-request API keys are hand-over).
- F2 RT-4 (URL construction versus canonicaliser), F4 RT-1, RT-15, RT-16, RT-17.

## Options considered

1. **URLSession primary, valid only if F2/S-6 passes (chosen); Network.framework with core-serialised HTTP/1.1 and helper-decoded responses as the pre-decided fallback.**
2. **Transparent CONNECT proxy with a per-session CA (F4 option C):** adds a CA key and uneven coverage; never adds a certificate to system trust (PD-25).
3. **A hand-written HTTP client in the core:** more RT-2 parse surface in the core.
4. **Rust HTTP stack:** reconsider only if F2/S-6 fails and no Swift fallback works (ADR 0003).

## Trade-off analysis

URLSession is OS code every Mac app trusts, but its handling of `Authorization` is documented as unreliable and it has no hook to dial a pinned address. The fallback gives a real dial-time pin and keeps response framing out of the core, but costs one helper spawn per request (about 20 ms p95 target) and a small request serialiser in the core. Residual on the fallback: a compromised helper that sees an echoed key could re-encode it to evade scrubbing, which needs a memory-safety bug in Swift parsing code.

## Security and operational implications

- Core builds every request from parts: `https` only, host and port from the owner record, path and query from the helper after the core's grammar check, method from an allowlist (`TRACE`, `CONNECT` refused), headers from a parsed model. Agent `Authorization`, `Proxy-Authorization`, `Cookie`, the recorded header, `Vault-*`, hop-by-hop, `Forwarded`, `X-Forwarded-*`, `Host`, `Content-Length`, `Transfer-Encoding` and `Expect` are dropped; `Accept-Encoding: identity`; redirects never followed; no connection shared across sessions or secrets.
- Primary path: ephemeral configuration, system trust, no cookies, cache or credential storage; the private-address block is a pre-request check of resolved addresses, claimed only as that.
- Fallback path: dial-time pin, request bytes serialised by the core, `http_resp` helper decodes status, headers, `Content-Length` and chunked framing, `Content-Encoding` other than identity refused as `unscannable_response`, HTTP/1.1 only, one connection per request.
- Scrubbing of raw, base64, base64url, percent and JSON-escaped forms with a carry-over window; `scrubbed: true`. Stated limit: transformed echoes are not caught.
- 60-second first-byte limit and 1 MiB cap stated in the tool description; streaming responses accumulate into a truncated result.
- Nothing is called blind until F2/S-6 passes and results are published.

## Evidence

- [F2 10 RT-3, RT-4, section 8 S-6](../architecture/decisions/F2-language-runtime.md); [F4 10 RT-1, RT-15, RT-16, RT-17](../architecture/decisions/F4-agent-surface-protocols.md); [R3](../research/tech/R3-agent-interface-api-proxy.md); [SYSTEM_ARCHITECTURE 4.9, SA-D3, SA/S-3](../architecture/SYSTEM_ARCHITECTURE.md); [CTO_WORKLOG C-4, C-5](../CTO_WORKLOG.md)
- NSURLRequest reserved HTTP headers (fetched 2026-12-07 per F2 RT-3): https://developer.apple.com/tutorials/data/documentation/foundation/nsurlrequest.json
- Redirect behaviour of Go keeping `Authorization` across a scheme change is VERIFIED (Go source) per R3 V24 and illustrates why redirects are refused.

## Decision

Build every outbound request in the core from parts and send it with URLSession if F2/S-6 passes on macOS 15, 26 and 27, including byte-for-byte `Authorization` Bearer and Basic injection across HTTP/1.1 and HTTP/2, repeated requests, after a 401 and with redirects refused. Otherwise switch to the Network.framework fallback described above (SA 4.9.3). Never follow redirects. Nothing is labelled blind before the results are published.

## Consequences and accepted compromises

- Day-one blind API use covers `http_request` and the CLI only; SDKs that need a base URL wait for the gateway (ADR 0021).
- URLSession runs in the core.
- Scrubbing is limited to known encodings.
- Fallback adds one helper spawn per request and a serialiser to maintain.

## Revisit conditions

- F2/S-6 fails and the fallback also fails SA/S-3: reconsider the core language (ADR 0003) for egress only.
- A real echo or transformed-echo leak is found: tighten scrubbing or mark that host hand-over only.
- Spike S2 shows important SDKs cannot use a base URL: evaluate the CONNECT mode as opt-in.

## Amendment (2026-12-07)

Design-review changes accepted by the CTO, recorded by the design-review closure check. Normative text in SA 4.9 and SEC 4.8 and 7.

- **Egress limits (REL-09).** At most 8 in-flight requests per session and 32 vault-wide, then `vault_busy`; request body at most 1 MiB; total deadline 55 seconds from send to last byte, below the 60-second default tool timeout of common MCP clients, and a 20-second idle timeout after the first byte. The egress path's memory is bounded by these caps (SA 4.9.1, 9.2).
- **Injected header allowlist (review SEC-07).** The injected header name is `Authorization`, a name matching `^X-[A-Za-z0-9-]{1,48}$` other than `X-Forwarded-*`, `X-Real-IP` and `X-Original-*`, or a name on a reviewed per-release list of vendor API-key headers. Framing and hop-by-hop headers, `Host`, `Cookie`, `Referer`, `User-Agent`, `Origin`, `Forwarded` and `Via` are always refused. The prefix is printable ASCII, at most 32 bytes. Checked when the place is recorded and at every injection; owner changes use the `set_injection` owner action (SEC 4.4, 4.8).
- **Identity encoding on the primary engine (review SEC-11).** URLSession parses upstream response framing inside the core. The core refuses any response whose `Content-Encoding` is not identity as `unscannable_response`, matching the fallback engine, and disables HTTP/3 where the API allows (UNVERIFIED that Alt-Svc upgrades can be fully disabled). A hostile-response corpus joins F2/S-6. The residual "Apple's HTTP stack parses upstream bytes inside the core" is stated in SEC 13.1.
