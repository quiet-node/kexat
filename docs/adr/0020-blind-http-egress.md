# ADR 0020: Blind HTTP egress: requests built from parts, URLSession primary, Network.framework fallback with helper-decoded framing

## Status

Accepted 2026-12-07 (decision panel F2; findings F4 RT-1, RT-15, RT-16). Fallback shape proposed (SA-D3); pending spikes F2/S-6 (re-scoped) and SA/S-3. Amended 2026-12-07 (REL-09, SEC-07, SEC-11, see Amendment). Amendment of 2026-12-09 (PD-50) is Proposed: the HTTP and TLS client of the Rust core is unsettled and is decided at M0. Amended 2026-12-11 (see Amendment): response-header removal list restored from decision panel F4. Amended 2026-12-11 (see Amendment; its content is Proposed): scrubbing at every base64 alignment and in hex. Amended 2026-12-11 (see Amendment): egress moves to the courier of ADR 0050, proposed with ADR 0050 on 2026-12-11 and accepted with it on 2026-12-12, pending SA/S-10 and the re-scoped F2/S-6 and SA/S-3; guards unchanged. Amended 2026-12-11 (see Amendment, the courier after the third round): the courier also performs the update check, so the HTTP and TLS client is the courier's only; a reply in flight at a seal or a core restart is withheld with a fixed code; the courier cap has a per-session share. Amended 2026-12-12 (see Amendment, ADR 0050 accepted): ADR 0050 accepted (PRD PD-93), keeping its pending conditions; accepted with it: the amendments of 2026-12-11 "egress moves to the courier (ADR 0050)" and "the courier after the third round"; the amendment of 2026-12-09 on the HTTP and TLS client and the amendment "scrubbing at every base64 alignment and in hex" stay Proposed; the destination of a record an agent created with the starting-level setting on is the host frozen at its creation (PRD PD-88). Amended 2026-12-13 (see Amendment, the courier's client; Proposed with ADR 0057 and accepted only with it): the HTTP and TLS client is the one ADR 0057 names, replacing the candidate list of the amendment of 2026-12-09 and the URLSession condition of the Decision; HTTP/1.1 only; guards unchanged. Amended 2026-12-22 (see Amendment, the cut rule and the injected header line; Proposed with ADR 0057 and accepted only with it): both scrub passes scrub before they cut, the courier drops a constant 48 KiB at its cap, the injected header line is capped at 8,192 bytes, and a request that carries `Range` or `If-Range` and a reply that is a byte range are refused; no guard is loosened. Amended 2026-12-22 (see Amendment, the characters at the ends of a base64 form; Proposed with the amendment "scrubbing at every base64 alignment and in hex" and accepted only with it): the last base64 character that mixes in a following byte is left out of the search, and the mixed characters at both ends are replaced with the match. Amended 2026-12-22 (see Amendment, older ADRs read for release 0.1; Proposed, pending PRD OQ-151, for the request writer the acceptance of ADR 0057 and, for each part that rests on another pending amendment, the acceptance of that amendment): who parses and who checks a request in 0.1. Amended 2026-12-22 (see Amendment, the methods an agent may use; Proposed): six methods, compared byte for byte. Amended 2026-12-22 (see Amendment, the header names; Proposed): the first four vendor API-key headers, the exact refused names, and an agent `Accept-Encoding` dropped. Amended 2026-12-22 (see Amendment, the exact forms the scrubber searches for; Proposed, pending PRD OQ-154, and accepted only with the two amendments on base64 and hex): the percent and JSON-escaped forms defined, the marker, and a shortest API key of 8 bytes. Amended 2026-12-24 (see Amendment, the timing case of F4/S2 in a guest; accepted by the maintainers, PRD PD-134): a guest value of the timing case is never a pass; the case is measured on the owner's Mac and blocks the release, not the build. Amended 2026-12-24 (see Amendment, when a timing difference is raised; accepted by the CTO session with its approval comment on the pull request that adds it, Proposed until then): a measurable difference is raised to maintainers as soon as any run shows it, and the scrubber may be built and merged before the timing part is measured but is not accepted for release before that. Amended 2026-12-24 (see Amendment, two more timing cases of the scrubber, and who raises a difference; accepted by the CTO session with its approval comment on the pull request that adds it, Proposed until then): the timing case also covers the percent and JSON-escaped forms, and a run whose equivalence test does not pass is always raised, by the session that records it.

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

Proposed, pending PRD OQ-151; it takes effect only when maintainers accept it. The injected header bullet also depends on PRD OQ-143. A part that rests on another amendment still pending takes effect only with that amendment. It applies to 0.1 only, restates ADR 0059 and its amendments, and decides nothing of its own. The item numbers below are those of ADR 0059.

- **Who parses the request (items 12 and 27).** There is no parser helper. The `kexat` process parses the agent's URL and headers. The core carries the path and query, and the headers, as two length-capped opaque fields, and checks only the fixed fields, the method, the field lengths and the body cap.
- **Who checks it (item 27).** The courier's request writer (ADR 0057) alone checks the path and query grammar and the headers, once per job, before it opens a connection. The injected header rule is one of these checks. A request that breaks one of these rules is refused, never repaired: an agent header on the dropped-header list is refused instead of dropped.
- **Injected header rule at save (items 19 and 27).** As ADR 0059 was accepted, this rule is not checked when a record is saved. The ADR 0059 amendment pending PRD OQ-143 adds a check at save and keeps the one at send. `set_injection` is absent.
- **Destination (items 9 and 27).** The host, port, scheme and private flag are fixed when the record is saved. An agent request that carries the private flag is refused with `invalid_request`.
- **Gate (item 18).** SA/S-12 takes the place of SA/S-10 for 0.1. SA/S-30 gates the three request checks of item 27 (ADR 0059 amendment pending PRD OQ-146).

The match against the recorded host, the ban on redirects, the scrubbing of replies and the size caps are not changed by this amendment. The request writer depends on the acceptance of ADR 0057. The text above stays in force for 0.2.

## Amendment (2026-12-22): the methods an agent may use

The content of this amendment is Proposed. The Decision names a method allowlist and gives only two methods it refuses.

- **Rule.** The method is exactly one of `GET`, `HEAD`, `POST`, `PUT`, `PATCH`, `DELETE`, compared byte for byte in upper case. Every other value, including lower case, `OPTIONS`, `TRACE`, `CONNECT` and extension methods, is refused by the core with `invalid_request` before a courier starts. Nothing is converted to upper case.
- **Replies and the update check.** A `HEAD` reply has no body. The update check always uses `GET`.
- **Relation to ADR 0057.** The writer of ADR 0057 accepts any method that is an RFC 9110 token. The list here is narrower and is checked first, in the core.
- **Evidence.** VERIFIED at rfc-editor.org, 2026-12-22: a method name is case-sensitive (RFC 9110 section 9.1); a client must not send sensitive fields in a `TRACE` request (RFC 9110 section 9.3.8); `PATCH` is defined by RFC 5789.
- **Tests.** The F4/S2 cases send each of the six methods, each in lower case, `OPTIONS`, `TRACE`, `CONNECT`, an unknown token and an empty method, and check that no courier starts for a refused one.
- **Unchanged.** `TRACE` and `CONNECT` stay refused.

## Amendment (2026-12-22): the header names

The content of this amendment is Proposed. The amendment of 2026-12-07 allows a name on a reviewed per-release list of vendor API-key headers and gives no entry. This amendment fills that list and widens nothing else.

- **Vendor list.** The whole name is compared, ASCII case-insensitive.

  | Header name | API | Source (VERIFIED 2026-12-22) |
  |---|---|---|
  | `api-key` | Azure OpenAI | https://learn.microsoft.com/en-us/azure/ai-foundry/openai/reference |
  | `apikey` | Supabase | https://supabase.com/docs/guides/api/api-keys |
  | `xi-api-key` | ElevenLabs | https://elevenlabs.io/docs/api-reference/authentication |
  | `Ocp-Apim-Subscription-Key` | Azure AI services | https://learn.microsoft.com/en-us/azure/ai-services/authentication |

- **Left out.** `x-api-key` and `x-goog-api-key` already pass the `X-` rule. `PRIVATE-TOKEN` is not needed, because GitLab also takes `Authorization: Bearer` (https://docs.gitlab.com/api/rest/authentication, VERIFIED 2026-12-22). `DD-API-KEY` is left out because some Datadog endpoints also need `DD-APPLICATION-KEY` (https://docs.datadoghq.com/api/latest, VERIFIED 2026-12-22), and one record injects one header.
- **Reviewer.** The security review role is the named reviewer of every entry (SEC 4.8).
- **Hop-by-hop headers.** Wherever this ADR and SA 4.9.1 say "hop-by-hop", they mean exactly `Connection`, `Keep-Alive`, `Proxy-Connection`, `Proxy-Authenticate`, `Proxy-Authorization`, `TE`, `Trailer`, `Trailers`, `Transfer-Encoding` and `Upgrade` (RFC 9110 section 7.6.1 and RFC 2616 section 13.5.1; `Trailer`, the field that RFC 9110 section 6.6.2 defines, is added here beside the `Trailers` of RFC 2616; VERIFIED at rfc-editor.org, 2026-12-22).
- **Always refused as the injected header.** The ten names above, `Content-Length`, `Host`, `Expect`, `Cookie`, `Referer`, `User-Agent`, `Origin`, `Forwarded`, `Via`, `X-Forwarded-*`, `X-Real-IP` and `X-Original-*`.
- **Letter case.** Every name in this amendment, whether listed, refused or dropped, is compared ASCII case-insensitive, the prefixes included.
- **Agent `Accept-Encoding`.** It joins the dropped-header list of SA 4.9.1, because the courier sets `Accept-Encoding: identity` itself. Where the core drops the headers on that list, it is dropped. In release 0.1 the courier's writer refuses the job, as ADR 0059 item 27 says for every name on that list.
- **Not settled.** The pages show the header names, not how each API behaves in use.
- **Tests.** The F4/S2 header cases add each vendor name in mixed case, each name with one character more and one fewer, each refused name and an agent `Accept-Encoding: gzip` (dropped where the core drops headers, the job refused in 0.1), both also in mixed case.
- **Unchanged.** One injected header per request, the `X-` rule, the prefix rule, and the check both when the place is recorded and at every injection.

## Amendment (2026-12-22): the exact forms the scrubber searches for

The content of this amendment is Proposed, pending PRD OQ-154. It takes effect only when maintainers accept it, together with the amendment of 2026-12-11 "scrubbing at every base64 alignment and in hex" and the amendment of 2026-12-22 "the characters at the ends of a base64 form". It does not depend on ADR 0057.

- **The gap.** This ADR and SA 4.9.4 name a percent form and a JSON-escaped form without defining them. One byte has several valid spellings in each: `/` can come back as `/`, `%2F` or `%2f` in the first, and as `/`, `\/` or `\u002f` in the second. A scrubber that looks for one spelling misses the others.
- **What is searched for.** Two texts: the value, and the full injected header line exactly as the courier writes it, without its CRLF. Each text gives these 11 patterns, 22 in all.

  | Form | Patterns | Definition |
  |---|---|---|
  | Raw | 1 | The bytes of the text |
  | Hex | 2 | Two digits for each byte, all lower case or all upper case |
  | Base64 | 6 | The standard and the URL alphabet, each at offset k = 0, 1 and 2: encode k zero bytes followed by the n bytes of the text, and keep the characters from index 0, 2 or 3 (for k = 0, 1, 2) up to, not including, index floor(8(k + n) / 6) |
  | Percent | 1 | Each byte as itself, or as `%` and two hex digits of either case; a space also as `+` |
  | JSON-escaped | 1 | Each byte as itself, or as `\u00` and two hex digits of either case; `"`, `\`, `/` and tab also as `\"`, `\\`, `\/` and `\t` |

- **Mixed spellings.** In the percent and JSON-escaped forms the spelling may change from one byte to the next.
- **Where.** The body, and every response header as `name: value`, `redirect_location` included.
- **Carry-over window.** The window across chunks stays, and so does its early flush, with one more rule for the characters next to a base64 match. Two things are held back besides the trailing bytes that can begin a form. First, the one byte before those trailing bytes, or the last byte received when no trailing byte can begin a form, whenever that byte is a character of either base64 alphabet: a form may start right after it. Second, after a base64 match, nothing from the match on is sent until the next byte, and any padding that follows, has arrived. The end of the body or of a header value ends every wait.
- **Matching.** All matches are found on the bytes as received, and only then are bytes replaced, so that one replacement cannot hide another match. Matching time grows linearly with the length of the reply, for a value that repeats itself too. The pattern tables hold the value, so they live in the secret buffer type and are wiped with it. The scrubber skips no value because of its length.
- **Marker.** The bytes to replace are the matches and, for a base64 form, also the neighbouring characters and the padding that the amendment on the ends of a base64 form names. Each joined stretch of them is replaced with `[hidden]`, and `scrubbed: true` is set. The marker is 8 bytes, so with the shortest key below a replacement never makes a reply longer.
- **Response headers.** When the bytes to replace include any part of a response header's name or of the `: ` after it, the whole header is removed instead, and `scrubbed: true` is set.
- **Shortest API key.** An `api_key` value under 8 bytes is refused when it is saved (`invalid_request`) and again before it is injected (`forbidden_request`). A shorter value matches ordinary text, and is found quickly by guessing (see Stated limit). The amendment on the ends of a base64 form sets no minimum length; this one does, and its search and replacement rules stand.
- **Where the length is checked.** For a new record the check needs no lookup of vault contents and runs at step 3 of SA 4.4. For a change to an existing record, and before injection, it runs in the core only after every check of steps 5 to 7 that applies has passed, and for a typed new value before its popup opens. A Never or unknown secret therefore still gets `nothing_available`, and an Ask secret with no grant still gets `approval_required` before injection. The refusal before injection tells only an agent that may already use the key that it is under 8 bytes. In an import, a row that would be saved as an API key with a value under 8 bytes starts unchecked, cannot be checked, and shows the reason; the other rows are not affected.
- **Longest form.** No spelling is longer than 6 bytes for one byte of the text. A text of at most 8,192 bytes, the cap that ADR 0057 proposes for the injected header line, therefore has no form longer than 49,152 bytes. The cut rule itself stays with ADR 0057 and PRD OQ-112.
- **Stated limit.** Transformed echoes are not caught. Among them: one form inside another, base64 broken into lines, hex of mixed case, base32, UTF-16, HTML entities, a compressed, hashed, reversed or split echo, and the decoded form of a value that is itself encoded, such as the `user:password` inside a Basic credential. A JSON-escaped echo is also missed when it writes a non-ASCII character of the value as a `\u` escape of its code point, or a control character other than tab in a short form such as `\n`.
- **Stated limit: guessing.** The marker confirms a right guess. On a host that reflects the request, an agent can send many guesses and see which one is replaced, and the length of the reply shows the length of the echoed form. The 8-byte minimum does not stop this for a predictable key: by estimate, a key of 8 digits is found within about 100 requests with a 1 MiB body. That figure is not a bound: a base64 pattern leaves out up to 4 bits of the value at each end, so a match can also confirm a guess that is wrong in those bits, which lowers the work for a short key.
- **Timing.** The search is not constant time. The rule to compare secrets and MACs in constant time with `subtle` stays as it is for every check of a presented value against a secret; this is a search for patterns in a reply, and maintainers are asked to accept it as such (PRD OQ-154). An agent can still choose what a reflecting host echoes, so a search that takes longer the more of a pattern matches could show how much of a guess is right. Whether an agent can measure this is UNVERIFIED; F4/S2 has a timing case for it, and a measurable difference is raised to maintainers before the scrubber is accepted. The wait for held-back bytes adds no signal of its own, because the agent gets nothing until both passes have ended (SA 6.4 step 9). A reply can still be cut; what a cut discloses stays with PRD OQ-112.
- **Evidence.** VERIFIED at rfc-editor.org, 2026-12-22: percent encoding takes hex digits of either case (RFC 3986 section 2.1); a JSON string may escape any character, and has the two-character escapes above (RFC 8259 section 7). VERIFIED by calculation with generated throwaway values, 2026-12-22: a model of these patterns for the value alone, 8 to 47 bytes long, missed none of 26,700 generated echoes. The 11 patterns of the injected header line were not modelled and are untested; F4/S2 must cover them. How often real services echo in these forms is UNVERIFIED.
- **Tests.** The F4/S2 echo cases run for both texts, the value and the full injected header line, so that all 22 patterns are covered. They cover each form split at every chunk boundary, for a base64 form also right before and right after each neighbouring character and inside the padding, with the bytes of each chunk sent before the next one arrives; values of every length modulo three, each followed by the byte `0xFF`; a value that holds `/`, `+` and `=`; mixed spellings and both hex cases within one echo; a repetitive value against a long reply; the longest form; a base64 echo with a byte before and after the value, where no neighbouring character remains; API keys of 7 and 8 bytes; a header line echoed as a response header; an import with one short key; and a short value sent to a Never `api_key` ref and to an unknown ref, with identical replies. A timing case has a reflecting host echo wrong guesses of equal length that share no byte, the first half, and all but the last byte with the value (that byte differing in its high four bits, so that no base64 pattern matches), in the raw form and in one base64 form; it uses the two one-sided tests and the sample count rule of section 6.7 of the testing strategy, with a margin that F4/S2 fixes and records from the noise of its own setup before it measures the guesses. F4/S2 runs in a guest, so the result is recorded as a measurement, not as a pass, until PRD OQ-107 is ruled.
- **Dependents.** The texts that the amendment on the ends of a base64 form lists as owed (the testing strategy, the F4/S2 row and TM T-037) now carry its cases, marked Proposed. The two API key rows of SEC section 11 carry the guessing limit; their claim wording is unchanged.
- **Unchanged.** Both scrub passes and the removed response headers. This amendment adds spellings to the search and removes none.

## Amendment (2026-12-24, PD-134): the timing case of F4/S2 in a guest

Accepted by the maintainers (PRD PD-134); it takes effect with the merge of the pull request that adds it. Everything above stays as written and is read with this amendment.

- **Guest value.** The amendment of 2026-12-22 on the exact forms the scrubber searches for records the guest result of the F4/S2 timing case as a measurement until PRD OQ-107 is ruled. PD-134 rules it: the result is recorded as a guest value and never as a pass, and the timing part stays open until it is measured on the owner's Mac. The open part blocks the release, not the build.
- **Unchanged.** The case itself, its guesses, its two one-sided tests and its margin rule stay as written, and so does the status of the amendment that defines them.

**Security implications.** No guard is loosened and no security claim is added.

**Evidence.** The owner's decision in chat on 2026-12-24 (PRD PD-134). UNVERIFIED in the repository, since the chat is not in it.

## Amendment (2026-12-24): when a timing difference of the scrubber is raised

Proposed until the CTO session accepts it under PRD PD-112, with an approval comment that names the head commit of the pull request that adds this section; accepted with that comment. Everything above stays as written and is read with this amendment.

- **The order.** The amendment of 2026-12-22 on the exact forms the scrubber searches for has a measurable timing difference raised to maintainers before the scrubber is accepted. PRD PD-134 (c) and (d) let the scrubber be built and merged before the first timing value that counts. Read together: building and merging the scrubber does not accept it. It is not accepted before the timing part of F4/S2 has passed on the owner's Mac, on the release candidate, and until then the open part blocks the release.
- **When it is raised.** A measurable difference is raised to maintainers as soon as any run shows it, a guest run included, and does not wait for the release candidate. A guest run that shows no difference proves nothing and is not a pass.
- **Unchanged.** The timing case, its tests and its margin rule, and every condition of PD-134.

**Security implications.** No guard is loosened and no security claim is added.

**Evidence.** The text of PRD PD-134, of the amendment of 2026-12-22 named here and of the amendment of 2026-12-24 on the timing case of F4/S2. No outside fact is used.

## Amendment (2026-12-24): two more timing cases of the scrubber, and who raises a difference

Proposed until the CTO session accepts it under PRD PD-112, with an approval comment that names the head commit of the pull request that adds this section; accepted with that comment. Everything above stays as written and is read with this amendment. Accepting it does not accept the amendment of 2026-12-22 on the exact forms, which stays with PRD OQ-154.

- **Two more forms.** The timing case of F4/S2 also runs its wrong guesses in the percent form, with every byte written as `%` and two hex digits, and in the JSON-escaped form, with every byte written as `\u00` and two hex digits. These two patterns accept several spellings of each byte, so the search may take another path for them than for the raw form and the base64 form. Written this way, a guess cannot begin a match of the raw pattern at the same time. The guesses, the tests, the sample count and the margin rule are those of the case as it stands.
- **Who raises it.** The session that records a run raises what the amendment above asks to be raised, to maintainers through PRD section 21.
- **A test that does not pass.** A run whose equivalence test does not pass is never a pass, and it is always raised, a guest run included, also when it shows no clear difference. A guest run whose test passes is still not a pass (PRD PD-134).

**Security implications.** The amendment adds two test cases and one more reason to raise a result. No guard is loosened. SECURITY_ARCHITECTURE section 11.1 and 11.3.1 name one more limit beside the API key claim, that the length of a scrubbed reply shows the length of the echoed form, which the amendment of 2026-12-22 on the exact forms already states.

**Evidence.** The text of the amendments of 2026-12-22 and 2026-12-24 named here and of TESTING_STRATEGY section 6.7. No outside fact is used. That the two forms take another path in the search is an expectation, UNVERIFIED until the scrubber is built.
