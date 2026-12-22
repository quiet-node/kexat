# ADR 0020: Blind HTTP egress: requests built from parts, URLSession primary, Network.framework fallback with helper-decoded framing

## Status

Accepted 2026-12-07 (decision panel F2; findings F4 RT-1, RT-15, RT-16). Fallback shape proposed (SA-D3); pending spikes F2/S-6 (re-scoped) and SA/S-3. Amended 2026-12-07 (REL-09, SEC-07, SEC-11, see Amendment). Amendment of 2026-12-09 (PD-50) is Proposed: the HTTP and TLS client of the Rust core is unsettled and is decided at M0. Amended 2026-12-11 (see Amendment): response-header removal list restored from decision panel F4. Amended 2026-12-11 (see Amendment; its content is Proposed): scrubbing at every base64 alignment and in hex. Amended 2026-12-11 (see Amendment): egress moves to the courier of ADR 0050, proposed with ADR 0050 on 2026-12-11 and accepted with it on 2026-12-12, pending SA/S-10 and the re-scoped F2/S-6 and SA/S-3; guards unchanged. Amended 2026-12-11 (see Amendment, the courier after the third round): the courier also performs the update check, so the HTTP and TLS client is the courier's only; a reply in flight at a seal or a core restart is withheld with a fixed code; the courier cap has a per-session share. Amended 2026-12-12 (see Amendment, ADR 0050 accepted): ADR 0050 accepted (PRD PD-93), keeping its pending conditions; accepted with it: the amendments of 2026-12-11 "egress moves to the courier (ADR 0050)" and "the courier after the third round"; the amendment of 2026-12-09 on the HTTP and TLS client and the amendment "scrubbing at every base64 alignment and in hex" stay Proposed; the destination of a record an agent created with the starting-level setting on is the host frozen at its creation (PRD PD-88). Amended 2026-12-13 (see Amendment, the courier's client; Proposed with ADR 0057 and accepted only with it): the HTTP and TLS client is the one ADR 0057 names, replacing the candidate list of the amendment of 2026-12-09 and the URLSession condition of the Decision; HTTP/1.1 only; guards unchanged. Amended 2026-12-22 (see Amendment, the cut rule and the injected header line; Proposed with ADR 0057 and accepted only with it): both scrub passes scrub before they cut, the courier drops a constant 48 KiB at its cap, the injected header line is capped at 8,192 bytes, and a request that carries `Range` or `If-Range` and a reply that is a byte range are refused; no guard is loosened. Amended 2026-12-22 (see Amendment, the characters at the ends of a base64 form; Proposed with the amendment "scrubbing at every base64 alignment and in hex" and accepted only with it): the last base64 character that mixes in a following byte is left out of the search, and the mixed characters at both ends are replaced with the match. Amended 2026-12-22 (see Amendment, older ADRs read for release 0.1; Proposed, pending PRD OQ-151): who parses and who checks a request in 0.1.

## Date

2026-12-07

## Context and problem

PD-25: API keys are sent in one login header by Kexat, only for the owner's recorded site, and nothing is called blind until tested on a real Mac and results are published. The core must hold the key for injection and scrubbing, build requests that cannot be steered by agent bytes, and keep upstream-shaped framing away from the process holding the VMK. Apple documents `Authorization` as a reserved header the URL Loading System may overwrite (finding F2 RT-3).

## Requirements and constraints

- PD-25, PD-10, FR-22, NFR-10, AC-02, AC-15, AC-57.
- Decisions recorded in this ADR. C-4: the recorded site in PD-25 is one exact API host chosen by the owner, with no subdomains. C-5: signed-request API keys (AWS SigV4 and similar) are hand-over on day one.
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

- Decision panels F2 (findings RT-3, RT-4, spike F2/S-6) and F4 (findings RT-1, RT-15, RT-16, RT-17), as summarised in this ADR; [R3](../research/tech/R3-agent-interface-api-proxy.md); [SYSTEM_ARCHITECTURE 4.9, SA-D3, SA/S-3](../architecture/SYSTEM_ARCHITECTURE.md)
- NSURLRequest reserved HTTP headers (fetched 2026-12-07): https://developer.apple.com/tutorials/data/documentation/foundation/nsurlrequest.json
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

Design-review changes for concerns REL-09, SEC-07 and SEC-11. Normative text in SA 4.9 and SEC 4.8 and 7.

- **Egress limits (REL-09).** At most 8 in-flight requests per session and 32 vault-wide, then `vault_busy`; request body at most 1 MiB; total deadline 55 seconds from send to last byte, below the 60-second default tool timeout of common MCP clients, and a 20-second idle timeout after the first byte. The egress path's memory is bounded by these caps (SA 4.9.1, 9.2).
- **Injected header allowlist (review SEC-07).** The injected header name is `Authorization`, a name matching `^X-[A-Za-z0-9-]{1,48}$` other than `X-Forwarded-*`, `X-Real-IP` and `X-Original-*`, or a name on a reviewed per-release list of vendor API-key headers. Framing and hop-by-hop headers, `Host`, `Cookie`, `Referer`, `User-Agent`, `Origin`, `Forwarded` and `Via` are always refused. The prefix is printable ASCII, at most 32 bytes. Checked when the place is recorded and at every injection; owner changes use the `set_injection` owner action (SEC 4.4, 4.8).
- **Identity encoding on the primary engine (review SEC-11).** URLSession parses upstream response framing inside the core. The core refuses any response whose `Content-Encoding` is not identity as `unscannable_response`, matching the fallback engine, and disables HTTP/3 where the API allows (UNVERIFIED that Alt-Svc upgrades can be fully disabled). A hostile-response corpus joins F2/S-6. The residual "Apple's HTTP stack parses upstream bytes inside the core" is stated in SEC 13.1.

## Amendment (2026-12-09, PD-50): HTTP and TLS client in the Rust core (Proposed)

Status of this amendment: **Proposed**, unsettled. It is decided at M0 by its own ADR (ADR 0044). Until then nothing in this amendment is a design to build on.

- **What changes.** URLSession and Network.framework are Apple frameworks a Swift core could call directly. The Rust core (ADR 0044) cannot use them without FFI, and the cryptography set of ADR 0045 rejected `ring` and `aws-lc-rs`, so `rustls` would need another crypto provider.
- **What stands.** Every rule above that does not name an Apple framework: requests built from parts by the core, `https` only, the method and header rules, the injected header allowlist, egress limits, `Accept-Encoding: identity` and refusal of other encodings as `unscannable_response`, no redirects, no connection shared across sessions or secrets, the pre-request private-address check, scrubbing, the 1 MiB caps and time limits, and nothing called blind until the re-scoped F2/S-6 passes and results are published (PD-25).
- **Options for M0.** (a) `rustls` with a crypto provider built on RustCrypto crates; the maturity and audit status of such providers are UNVERIFIED, and how `rustls` would use the macOS system trust store that the primary path requires is UNVERIFIED. (b) Apple's TLS (Network.framework or the Security framework) through a small FFI layer inside the one reviewed unsafe crate (ADR 0044); macOS-only, so Linux and Windows would need their own choice. In either option the existing fallback shape needs only a TLS byte stream: the core serialises HTTP/1.1 request bytes and the helper's `http_resp` job decodes the response framing. Whether a third-party HTTP library may parse upstream framing inside the core instead falls under the reopened parsing-rule scope (ADR 0004 amendment, IND-06).
- **Spikes.** F2/S-6 is re-scoped to the chosen client: byte-exact injection of the recorded header for `Authorization` Bearer and Basic and the allowlisted headers, over HTTP/1.1 (and HTTP/2 only if the client supports it), repeated requests, after a 401, redirects refused, identity encoding enforced, the egress limits and the hostile-response corpus, on macOS 15, 26 and 27. SA/S-3 is decided together with it. Criteria are in [IMPLEMENTATION_PLAN section 2](../architecture/IMPLEMENTATION_PLAN.md).

## Amendment (2026-12-11): response headers removed

This amendment makes no new decision. The rule below was accepted with decision panel F4 (section 6.5.1) on 2026-12-07, and its only text was in the panel file removed from the tree on 2026-12-09 (commit 928a9b3), while SA 4.9 and 6.4 kept saying only that the core filters response headers. It is restored here in meaning and stands under the 2026-12-09 amendment whichever client M0 chooses.

- **Response headers removed.** Before any response reaches the agent, on the primary engine and on the fallback engine, the core removes `Set-Cookie` (a credential the upstream minted from the injected key) and any `Vault-*` header sent by the upstream.
- **Scrubbing covers headers.** The scrubbing above runs over the remaining response headers as well as the body, before any byte reaches the agent.
- **Not restored for the first release.** The panel's rewriting of a same-host `Location` and of `Link` URLs into gateway form belongs to the gateway, which is day two (ADR 0021); `http_request` returns a 3xx with its `Location` as `redirect_location` and follows nothing.

## Amendment (2026-12-11): scrubbing at every base64 alignment and in hex

The content of this amendment is **Proposed** (2026-12-11) and waits for maintainers to accept it; the Decision above and the earlier amendments stand until then. It adds scrubbed forms and removes none; the stated limit (transformed echoes are not caught) is unchanged.

- **The gap.** When an upstream base64-encodes a larger blob that contains the injected value (for example a debug endpoint that echoes the whole request), the value starts at a byte offset that need not be a multiple of three, and its base64 form inside that blob is then not the base64 of the value alone. The agent controls the bytes before the injected header (its own header names and values), so it can choose that offset. Hex, in lower and upper case, is a common echo form and is not in the list.
- **Rule.** The scrubber searches for the base64 and base64url forms (padded and unpadded) of the value at all three alignments, that is, the encodings of the value preceded by zero, one or two bytes with the bytes that depend on those prefixes dropped, and for the lower-case and upper-case hex forms. It searches for these forms both of the value alone and of the full injected header line (name, prefix and value).
- **Tests.** Spike F4/S2 adds these echo cases to its corpus: a padding header that moves the injected line to each offset modulo three, behind an endpoint that returns the base64 or base64url of the request headers, and an endpoint that returns the request in hex.

## Amendment (2026-12-11): egress moves to the courier (ADR 0050)

The content of this amendment is **Proposed** (2026-12-11) and waits for maintainers to accept ADR 0050; the Decision above and the earlier amendments stand until then.

- **What moves.** The process that sends the request. Under ADR 0050 the core opens no outbound connection for agent requests; the courier, a separate Rust process under its own role account (recommended, ADR 0050), receives one job from the core after every check of SA 4.4 and the log commit, and builds, sends and reads the request. The HTTP and TLS client that the amendment of 2026-12-09 leaves open for M0 is the courier's client, linked into the courier only, unless the answer to PRD OQ-67 keeps the update-manifest fetch in the core. One fresh courier process serves each request, with no connection reuse (PD-69); the pooled connections per (session, secret) of SA 4.9.1 do not survive.
- **What stands, unchanged.** Every guard of this ADR and its amendments: the exact recorded host with no subdomains (C-4), compared byte for byte by the core at SA 4.4 steps 5 and 6 (the courier's own comparison is a second check); requests built from parts; `https` only; the method allowlist; the dropped request headers; the injected header allowlist and prefix rule (SEC 4.8); `Accept-Encoding: identity` and refusal of other encodings as `unscannable_response`; no redirects; removal of `Set-Cookie` and upstream `Vault-*` response headers and scrubbing of every listed form over headers and body, done by the courier and still done by the core over the courier's decoded reply; the egress limits, caps and deadlines; no connection shared across sessions or secrets; the private-address check; and nothing called blind until the tests pass and results are published (PD-25). No guard is loosened.
- **What cannot carry over.** On the fallback engine the core scans the raw upstream bytes (SA 4.9.3, T-037); under ADR 0050 the core sees only the courier's decoded reply, so that scan has no counterpart. ADR 0050 states the residual.
- **What is open.** What a lock, logout, crash or update does to a job already handed to the courier (with PRD OQ-60); and whether the fallback engine of SA 4.9.3 and the `http_resp` helper job survive, since the courier parses upstream framing outside the core. F2/S-6 and SA/S-3 are re-scoped to the courier when ADR 0050 is accepted; until then their rows stand as written.

## Amendment (2026-12-11): the courier after the third round

The content of this amendment is Proposed with ADR 0050 and is accepted only with it.

ADR 0050 was proposed on 2026-12-11, pending SA/S-10 and the re-scoped F2/S-6 and SA/S-3, so the amendment "egress moves to the courier" above stays Proposed with it and is accepted only with it; nothing in it that depends on those spikes is claimed until they pass. The points below were settled the same day and are recorded as PRD PD-71, PD-82 and PD-85.

- **No client in the core.** The courier also performs the update check of ADR 0041 as a job with no secret (maintainers' decision, answering OQ-67). The HTTP and TLS client chosen at M0 (amendment of 2026-12-09) is therefore linked into the courier only; the clauses above that would keep it in the core if OQ-67 kept the fetch there no longer apply.
- **A request in flight at a seal or a core restart** has its reply withheld: the agent gets a fixed code meaning "sent, reply withheld, outcome unknown", distinct from `vault_locked` and outside the PD-10 refusal set, and a courier wipes its value and exits when its connection to the vault ends (technical lead's ruling, which maintainers may revisit, answering OQ-60 for courier jobs; ADR 0048, ADR 0050). Every scrubbing rule above stands: no reply that the core could not scrub reaches an agent.
- **Courier cap.** Vault-wide with a per-session share, in order within a session, in addition to the egress caps of this ADR and never in place of them (technical lead's ruling, which maintainers may revisit; ADR 0050).
- **Guards unchanged.** The exact recorded host, the header allowlist, no redirects, response scrubbing and response-header removal, the egress limits and deadlines, and the private-address check carry over as the amendment above lists them.

## Amendment (2026-12-12): ADR 0050 accepted

- On 2026-12-12 the maintainers accepted ADR 0050 (PRD PD-93), keeping its pending conditions (its spikes, or design-only status, or open questions). Accepted with it, as tied to it: the amendments of 2026-12-11 "egress moves to the courier (ADR 0050)" and "the courier after the third round" above; nothing in them that depends on a spike is claimed until it passes. Every other amendment above keeps its own status; the amendment of 2026-12-09 on the HTTP and TLS client and the amendment "scrubbing at every base64 alignment and in hex" stay Proposed.
- **Destination (PRD PD-88).** The destination comes from the record, never from the request: the owner's record, or, for a record an agent created while the owner's starting-level setting is on, the host the agent recorded, frozen at creation, a labelled exception to courier rule (1) (ADR 0050 amendment of 2026-12-12). A request whose address does not match the recorded host is still refused. Every other guard of this ADR is unchanged. Stated limit: the agent already holds a key it created, so this protects nothing from that agent.

## Amendment (2026-12-13): the courier's client (ADR 0057)

The content of this amendment is Proposed with ADR 0057 and is accepted only with it. The Decision above and the earlier amendments stand until then.

- **What it replaces.** The options for M0 in the amendment of 2026-12-09 ("(a) `rustls` with a crypto provider built on RustCrypto crates" and "(b) Apple's TLS") and its premise that the cryptography set of ADR 0045 bars `ring` and `aws-lc-rs` for this client, which was written while the client was meant for the core: the client is the one ADR 0057 names, linked into the courier only, and its cryptography is admitted by ADR 0057 under the scope of the ADR 0045 rejection (ADR 0045 amendment of 2026-12-13). The URLSession condition of the Decision ("byte-for-byte `Authorization` Bearer and Basic injection across HTTP/1.1 and HTTP/2") is read for the courier's client as byte-for-byte injection over every HTTP version that client speaks.
- **HTTP/1.1 only.** The courier speaks HTTP/1.1 only and offers only `http/1.1` in ALPN; HTTP/2 and HTTP/3 are not used, and no upgrade is followed. F2/S-6 tests HTTP/2 only for a candidate that can speak it, and shows for an HTTP/1.1-only candidate that a server selecting `h2` in ALPN, an HTTP/2 connection preface and a 101 or `Upgrade: h2c` reply are each refused (ADR 0057).
- **The engine.** The fallback shape of this ADR (SA 4.9.3: dial-time pin, serialised HTTP/1.1, response framing decoded outside the core) is the courier's engine, with the framing decoded by the courier's own code; the `http_resp` helper job does not survive (ADR 0004 and ADR 0050 amendments of 2026-12-13).
- **Unchanged.** Every guard above and in the earlier amendments: requests built from parts, `https` only, the method allowlist, the dropped request headers, the injected header allowlist and prefix rule, `Accept-Encoding: identity` and refusal of other encodings as `unscannable_response`, no redirects, the response-header removal and scrubbing, the egress limits, caps and deadlines, no connection shared across sessions or secrets, the private-address check and the dial-time pin, and nothing called blind until the tests pass and results are published (PD-25). No guard is loosened.

## Amendment (2026-12-22): the cut rule and the injected header line (ADR 0057)

The content of this amendment is Proposed with ADR 0057 and is accepted only with it.

- **One cut rule for both scrub passes (PRD OQ-112).** Each pass scrubs all the bytes it holds before any byte is cut off. The courier, when it stops at its 1 MiB cap, then drops a constant 49,152 bytes of decoded body, without condition and without setting `scrubbed`. The core scrubs the courier's whole decoded reply and then truncates at `max_response_bytes`, as SA 6.4 step 9 states.
- **Injected header line.** A job whose injected header line, CRLF included, is longer than 8,192 bytes is refused before name resolution, with a typed error that carries no length. The constant above is six times this cap, the longest that a scrubbed form of the line can be.
- **Replacement.** Each pass finds every match on the bytes as received, then replaces the union of the matches, so that one replacement cannot hide another match. The courier measures its 49,152 bytes on the decoded body before any replacement.
- **Byte ranges.** A job that carries an agent header named `Range` or `If-Range` is refused, not dropped, so that an agent never takes a whole reply for a part. A reply with status 206 or with a `Content-Range` header is refused with a typed error, whatever the agent sent. The dropped request headers of the Decision stay as they are.
- **Unchanged.** The scrubbed forms, both passes, the destination rule, the single recorded header, the refusal of redirects and the stated limit that transformed echoes are not caught.

## Amendment (2026-12-22): the characters at the ends of a base64 form

The content of this amendment is Proposed. It corrects the amendment of 2026-12-11 "scrubbing at every base64 alignment and in hex", which is Proposed too, and is accepted only with it. It does not depend on ADR 0057.

- **The gap.** That amendment drops the characters that depend on the bytes before the value, and keeps the last one. A base64 character carries 6 bits, so when the offset plus the length of the value is not a multiple of three, the last character also carries bits of the byte that follows the value. A search for the form that the value alone gives then misses the whole value. Example: a 16-byte value at offset 0 ends in the middle of a character, and a `"` after it changes that character.
- **Search.** At each of the three alignments the form that is searched for holds only the characters that the value alone fixes: a character that depends on a byte before the value, or on a byte after it, is left out. Padding is not part of the search. A form left empty is not searched. The same holds for the full injected header line. A value of only a few bytes gives forms of only a few characters, which also match unrelated text, so such a reply is scrubbed more than it needs. A value of one byte at offset 1 fixes no whole character: its form is empty and that placement is not searched. This amendment sets no minimum length for a value.
- **Replacement.** A character left out still carries up to 4 bits of the value. The replacement therefore covers the match, the one character next to it at each end where a mixed character was left out, and any padding that follows.
- **Evidence.** VERIFIED by calculation with generated throwaway values, 2026-12-22: of 1,920 values of 16 to 47 bytes placed inside a larger base64 text at the three offsets, the corrected search missed none, and what the search as first written missed depends on the byte that follows the value: 1,280, two thirds, for `A`, `}` or `0xFF`; 640, one third, for `"` or a space; none for `0x01` or a carriage return.
- **Tests.** The F4/S2 echo cases of that amendment run with values of every length modulo three, each followed by the byte `0xFF`, which changes the last character in both cases where that character is mixed (a byte such as `0x01` changes it in neither, so a test with it passes with the fault present), and check that no character of the value's encoding is left at either end.
- **Unchanged.** The hex forms, both passes, and the stated limit that transformed echoes are not caught. A form is only shortened in the search, so everything the earlier rule found is still found, except the one-byte value at offset 1 named under Search.
- **Owed, outside this pull request:** the following byte in the echo cases of section 6.8 of the testing strategy and of the F4/S2 row of the implementation plan, and the alignment forms in TM T-037. They wait for the ruling on this amendment.

## Amendment (2026-12-22): older ADRs read for release 0.1 (Proposed)

Proposed, pending PRD OQ-151; it takes effect only when maintainers accept it. The injected header bullet also depends on PRD OQ-143. It applies to 0.1 only, restates ADR 0059 and its amendments, and decides nothing of its own. The item numbers below are those of ADR 0059.

- **Who parses the request (items 12 and 27).** There is no parser helper. The `kexat` process parses the agent's URL and headers. The core carries the path and query, and the headers, as two length-capped opaque fields, and checks only the fixed fields, the method, the field lengths and the body cap.
- **Who checks it (item 27).** The courier's request writer (ADR 0057) alone checks the path and query grammar and the headers, once per job, before it opens a connection. The injected header rule is one of these checks. A request that breaks one of these rules is refused, never repaired: an agent header on the dropped-header list is refused instead of dropped.
- **Injected header rule at save (items 19 and 27).** As ADR 0059 was accepted, this rule is not checked when a record is saved. The ADR 0059 amendment pending PRD OQ-143 adds a check at save and keeps the one at send. `set_injection` is absent.
- **Destination (items 9 and 27).** The host, port, scheme and private flag are fixed when the record is saved. An agent request that carries the private flag is refused with `invalid_request`.
- **Gate (item 18).** SA/S-12 takes the place of SA/S-10 for 0.1.

The match against the recorded host, the ban on redirects, the scrubbing of replies and the size caps are not changed by this amendment. The request writer depends on the acceptance of ADR 0057. The text above stays in force for 0.2.
