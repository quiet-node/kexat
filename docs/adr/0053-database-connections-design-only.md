# ADR 0053: Database and other non-web connections: design-only, after the first release

## Status

Accepted 2026-12-12 as design only (maintainers; PRD PD-93); proposed 2026-12-11. It folds in the maintainers' decisions of 2026-12-11 (PRD PD-60, PD-70, PD-76). Nothing in it is built in the first release. Design only: no spike gates it, because nothing in this ADR is built, tested or claimed in the first release; each per-type ADR names its own spike. No claim that depends on a spike is made until it passes. Databases are later, on demand (PD-60, PD-70). It is the one home of the reasoning that the design-only section of ADR 0050 summarises, and it reads with ADR 0050. A database password is a labelled hand-over under PD-11 (ADR 0024) until a database pathway exists (PRD PD-76; the maintainers did not object when asked on 2026-12-11). AGENTS.md section 3 rule 10 lists this item as design-only (changed on 2026-12-11 at the maintainers' direction). Amended 2026-12-12 (see Amendment, acceptance).

## Date

2026-12-11

## Context and problem

Kind 2 of PD-60 covers bearer secrets sent over web requests: the agent writes the whole request without the key, and the courier of ADR 0050 adds the key into the one recorded header and sends it to the recorded host. That works for many services with one design because one format, an HTTP request with a header slot, covers all of them, and Kexat needs to know nothing about any particular service (PD-60).

Agents also use databases, message brokers, directory servers and other services that speak their own protocol over their own connection. The maintainers decided on 2026-12-11 that for kind 2 the first release covers web requests only, that databases and other connection types are not in it, and that the reasoning is kept in a design-only record so it is not lost; they are added on demand, one type at a time, with fresh research then (PD-60). This ADR records that reasoning, in the manner of the day-two gateway (ADR 0021), and checks it against the official documentation of the two most common open-source databases.

## Requirements and constraints

- PD-60 (web requests only for kind 2 in the first release; databases and other connection types design-only), PD-59 (the vault never contacts an outside server; the courier is the least trusted component and holds one value for one approved job), PD-61 (claim wording), PD-11 (hand-over), PD-25 (nothing called blind until tested), PD-46 (zero budget).
- Every guard of ADR 0020 and ADR 0050 for web requests, and of ADR 0011, ADR 0019, ADR 0022 and the peer admission rules, unchanged (AGENTS.md section 3 rule 3).
- No custom cryptography (AGENTS.md section 3 rule 1); every parser of upstream bytes is a new parse surface under ADR 0004 and ADR 0005; every new crate needs its own ADR (section 3 rule 5); a new process boundary needs an ADR (rule 9).
- AGENTS.md section 3 rule 10: design-only items stay closed until a confirmed decision.

## Options considered

1. **Design-only now; add database types after the first release on demand, one type at a time, each through its own ADR with fresh research (chosen by the maintainers, PD-60).**
2. **A database login module in the courier for the most common types in the first release.** Each type is a new protocol implementation and parser in the process that holds the value, with its own spike, corpus and fuzz targets; rejected for the first release by PD-60.
3. **A generic "connection" pathway that injects the secret into an arbitrary byte stream.** Not possible in general: where the login is a challenge and response, there is no fixed place in the stream for the secret, and where it is a cleartext field, finding that field is a parser for that protocol. Rejected.
4. **Hand-over only (the first-release state).** The agent or the program it starts receives the password (ADR 0024). Kept as the only path until a per-type ADR is accepted; it is a disclosure (PD-35 (c)).

## Trade-off analysis

The web pathway is cheap per service because the secret sits in a fixed, recorded place (one header, after a recorded prefix) that the agent cannot see but can leave empty, and the courier needs only one HTTP and TLS client for every service. A database login has neither property.

**The login is specific to each database type, and often computed.** PostgreSQL 19 documents three password methods. `scram-sha-256` "performs SCRAM-SHA-256 authentication, as described in RFC 7677. It is a challenge-response scheme that prevents password sniffing on untrusted connections"; `md5` "uses a custom less secure challenge-response mechanism", and its support "is deprecated and will be removed in a future release"; `password` "sends the password in clear-text" (VERIFIED, https://www.postgresql.org/docs/current/auth-password.html, 2026-12-11). The SCRAM exchange runs over five protocol messages: the server lists its mechanisms (`SCRAM-SHA-256-PLUS` and `SCRAM-SHA-256` when built with SSL support), the client sends the `client-first-message`, the server answers with the `server-first-message`, the client sends the `client-final-message`, and the server sends the `server-final-message` followed by AuthenticationOk (VERIFIED, https://www.postgresql.org/docs/current/sasl-authentication.html, 2026-12-11). In SCRAM the server "appends its own nonce to the client-specified one", and the client proof is `ClientKey XOR HMAC(StoredKey, AuthMessage)`, with `ClientKey := HMAC(SaltedPassword, "Client Key")` and the AuthMessage "computed by concatenating messages from the authentication exchange", the server's first message included (VERIFIED, RFC 5802 sections 3 and 5, https://www.rfc-editor.org/rfc/rfc5802, 2026-12-11). The proof therefore depends on the secret and on a value the server chooses during the exchange: the agent cannot prepare it in advance, and some component that holds the secret must compute it live. MySQL 8.4 uses `caching_sha2_password` by default; when the server's cache holds the account, "the server uses a challenge-response mechanism that does not use cleartext password transmission"; otherwise the client must use a secure connection, over which "the password is sent as cleartext but cannot be snooped because the connection is secure", or an RSA key pair exchange (VERIFIED, https://dev.mysql.com/doc/refman/8.4/en/caching-sha2-pluggable-authentication.html, 2026-12-11). So "a database login is a challenge and response" holds for the preferred methods of both, not for every method: some send the password in clear text inside an encrypted connection. Either way the exchange is a protocol of its own for each database type, and other types (Redis, MongoDB, LDAP, message brokers) are UNVERIFIED here.

**After login the component holds the connection.** Once the login succeeds, a component could pass the rest of the session's bytes between the agent and the server without understanding them. But the encrypted connection is the one that component opened: it holds the TLS session, every query and result crosses it, and the agent drives the session through it. The agent cannot read the password, but the component becomes a long-lived relay for a whole session, not a one-request job, and the agent can still do with the session anything the account allows (T-038 applies as for web keys: blind is not safe).

**Cost per type.** Each type adds: a protocol implementation and parser for the login and the session framing in the component that holds the value, possibly a new crate (an ADR under ADR 0044), a hostile-input corpus and fuzz targets (`F2/S-1`), a spike that sends the exchange byte for byte against a real server, a place-of-use record (host and port, and whatever else the type needs, as an amendment to ADR 0051), a change to the courier's compromise bound (it would hold a value and a session for longer than one request), and tests before anything is called blind (PD-25). Services that already offer a web request interface (for example a database vendor's HTTP data API) would be covered by the courier of ADR 0050 once it is built, with no new code, if a single injected header and prefix suffices for them (the HTTP Basic encoding is still pending, ADR 0051).

## Security and operational implications

- **First release.** No database or other non-web connection pathway exists. A database password is stored as any other secret and reaches an agent only through a labelled hand-over the owner switched on (PD-11, ADR 0024), with the hand-over labels and logging unchanged.
- **Which component computes a login, when a type is added, is open.** The candidates include the courier of ADR 0050 (it already holds one value and the network), a separate per-type component, and the core computing only the login proof while another component holds the connection, a signing shape like kind 1 (compare the signing schemes beyond SSH that PRD PD-70 leaves for later, on demand). That last candidate has a known flaw: the agent relays the server's messages, so it can choose the salt and the iteration count, which the server sends in its first message (RFC 5802; the iteration count field UNVERIFIED in this change), down to an iteration count of 1, and with the client proof and the AuthMessage it can test password guesses offline, a cheap dictionary oracle that a per-type ADR choosing that shape must close; the core itself never opens the connection (PD-59). Each per-type ADR decides it.
- **Guards.** Nothing here changes any guard. Every guard of ADR 0020 and ADR 0050 stays as written for web requests; ADR 0011, ADR 0019, ADR 0022 and peer admission are unchanged. A per-type ADR must carry the exact recorded host (C-4) and port, no redirection to another host, the private-address check, and refusal indistinguishability (PD-10), and say how each applies to its protocol.
- **Courier scope.** Under PD-59 the courier serves bearer secrets for one approved request, and since 2026-12-11 also the update check, a job that carries no secret (ADR 0050). A per-type ADR that puts database logins into the courier widens that scope and its compromise bound, and must say so.
- **Claims.** SEC 11 carries no database claim, and none is added on acceptance of this ADR. The `kexat run` hand-over row of SEC 11.1 already covers a database password handed to a program the agent starts.

## Evidence

- Maintainers' direction of 2026-12-11, recorded as PRD PD-60.
- [ADR 0050](0050-vault-and-courier-split.md) (its design-only section), [ADR 0020](0020-blind-http-egress.md), [ADR 0021](0021-gateway-unix-socket-day-two.md), [ADR 0024](0024-handover-child-injection.md), [ADR 0044](0044-rust-core-swift-app-local-socket.md), [ADR 0051](0051-vault-record-structure.md); [SECURITY_ARCHITECTURE 11.1](../security/SECURITY_ARCHITECTURE.md); [THREAT_MODEL T-038](../security/THREAT_MODEL.md).
- PostgreSQL 19 password authentication methods: https://www.postgresql.org/docs/current/auth-password.html, VERIFIED 2026-12-11.
- PostgreSQL 19 SASL and SCRAM message flow: https://www.postgresql.org/docs/current/sasl-authentication.html, VERIFIED 2026-12-11.
- SCRAM server nonce and client proof: RFC 5802, https://www.rfc-editor.org/rfc/rfc5802, VERIFIED 2026-12-11.
- MySQL 8.4 `caching_sha2_password`: https://dev.mysql.com/doc/refman/8.4/en/caching-sha2-pluggable-authentication.html, VERIFIED 2026-12-11.
- Login mechanisms of other databases and connection types: UNVERIFIED; researched fresh in each per-type ADR.

## Decision

Databases and other non-web connection types are not in the first release. They are design-only. They are added after the first release on demand, one type at a time, each through its own ADR with fresh research at that time, which decides which component performs the login, what the record holds, which guards apply and how, and which spike proves it. Services that offer a web request interface would be covered by the courier of ADR 0050 once it is built, if a single injected header and prefix suffices for them. Until a per-type ADR is accepted, a database password is a labelled hand-over under PD-11.

## Consequences and accepted compromises

- Agents that use databases receive the password through a labelled hand-over, which is a disclosure (PD-35 (c)); owners are told to give such agents least-privilege database accounts.
- No protocol code, parser or crate for any database is in the first release, so no such surface exists in the courier or the core.
- AGENTS.md section 3 rule 10 lists this item as design-only (changed on 2026-12-11 at the maintainers' direction).
- PRD requirements that change with this ADR, through PRD section 21: FR-22 and FR-24 (stating that database passwords are hand-over only in the first release) and the MVP scope and non-goals (sections 18 and 19).
- RISK_REGISTER R-81 records the hand-over exposure and the pressure to add types quickly.

## Revisit conditions

- Owners or agents need a specific database or connection type: write its ADR, with fresh research on its login mechanism and a spike.
- A database type offers a login that fits the web pathway (a bearer token in a header over HTTP): it is served by the courier with no new ADR; path or method scoping stays a roadmap item (PD-70).
- A per-type ADR would put protocol parsing into the core: stop; that contradicts PD-59 and ADR 0004.

## Amendment (2026-12-12): acceptance

- The maintainers accepted this ADR as design only on 2026-12-12 (PRD PD-93). Nothing in it is built, tested or claimed in the first release; each per-type ADR names its own spike. Where the text above said "Proposed" or "until it is accepted", read: accepted on 2026-12-12, design only. Further changes go in dated amendments.
