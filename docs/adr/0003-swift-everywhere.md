# ADR 0003: Swift everywhere, no third-party build-time code, dependency allowlist

## Status

Superseded by 0044 (2026-12-09, PRD PD-50). Previously accepted 2026-12-07 (decision panel F2); amended 2026-12-07 (DP-3, DP-11, DP-12, see Amendment). The text below is kept as the record of the earlier decision. The current language, transport and dependency rules are in ADR 0044, and the cryptography set is in ADR 0045.

## Date

2026-12-07

## Context and problem

The core, helper, shim, CLI, native messaging host and app need an implementation language. The core holds the vault key and is the only enforcement point, so memory safety, secret hygiene, native access to XPC and the Security framework, and supply-chain exposure at build time all weigh heavily. A trap in the core locks the vault for every agent (PD-04).

## Requirements and constraints

- PD-04 (a trap locks the vault), PD-23 (Secure Enclave, LocalAuthentication, native popup), PD-26, NFR-02, NFR-09 (AGPL, licence allowlist).
- R6 R-1, R-8, R-9: smallest toolchain, no unreviewed third-party code, licence allowlist.
- G6 in SA 1.2: one release train, Swift everywhere, two vendored C code bases plus one pinned Go tool, no third-party build-time code.

## Options considered

| Option | Core and helper | Notes |
|---|---|---|
| A (chosen) | Swift | Sandboxed Swift parser helper added (ADR 0004) |
| B | Rust core, Swift app | XPC and `SecCode` through unsafe FFI; crate tree runs `build.rs` and proc-macros on the build machine |
| C | Swift core, Rust parser helper | Held in reserve if F2/S-1 fails |
| D | Go core, Swift app | No reliable secret wipe; cgo at the XPC boundary |

Not viable: Rust or Go everywhere (the approval app needs Secure Enclave and LocalAuthentication). Also rejected: Swift MCP SDK (Tier 3, 2025-11-25 only), parsing inside the core with no helper, App Sandbox entitlement for the helper.

## Trade-off analysis

Four facts decided it: the most security-critical code is the XPC boundary, which is native in Swift and unsafe FFI in Rust; parsing risk is contained by the helper rather than by the language; Swift has zero third-party build-time code by policy while a Rust core pulls a large crate tree that runs code at build time; Rust's real advantages (MCP SDK, age, Argon2id, ssh-agent libraries) are narrow and fixable (hand-written MCP shim, reference age binary, vendored Argon2 C). The price is that we write and own roughly 2,000 to 3,000 lines of parser and format code (estimate) and maintain the MCP layer across revisions.

## Security and operational implications

- Swift 6 language mode; `-strict-memory-safety` for core and helper; `unsafe` confined to one small reviewed module (secret buffer, `memset_s`, `mlock`, sandbox call).
- No third-party SwiftPM plugins or macros. Third-party allowlist on day one: SQLCipher (vendored C), Argon2 reference (vendored C, helper only), age (pinned Go binary, see ADR 0015), Sparkle (app only, stripped, see ADR 0025). Each entry has a named owner, pinned revision, written reason, second reviewer and licence check.
- Secret hygiene: `~Copyable` buffers with `mlock` and `memset_s`; Foundation sinks leave stray copies, documented by spike F2/S-2.
- The Argon2 reference runs only in the helper. SQLCipher opens only the vault's own file or a payload whose HMAC already verified.
- The OS-floor question (CryptoKit ML-KEM needs macOS 26) is moot because the post-quantum backup recipient comes from the Go reference binary (SA Appendix B, ADR 0015, ADR 0031).

## Evidence

- Decision panel F2 (language and runtime), as summarised in this ADR; [R6](../research/tech/R6-stack-supplychain-priorart.md); [SYSTEM_ARCHITECTURE 1.2 G6, 3, 4.3](../architecture/SYSTEM_ARCHITECTURE.md); [SECURITY_ARCHITECTURE 8](../security/SECURITY_ARCHITECTURE.md)
- SE-0390 noncopyable types: https://github.com/swiftlang/swift-evolution/blob/main/proposals/0390-noncopyable-structs-and-enums.md
- SE-0458 strict memory safety: https://github.com/swiftlang/swift-evolution/blob/main/proposals/0458-strict-memory-safety.md
- MCP SDK tiers: https://modelcontextprotocol.io/community/sdk-tiers.md ; Swift SDK: https://github.com/modelcontextprotocol/swift-sdk
- SQLCipher.swift ships a prebuilt xcframework with no way to set C defines: https://raw.githubusercontent.com/sqlcipher/SQLCipher.swift/master/Package.swift
- Contributor-pool claims behind this decision are UNVERIFIED (no survey fetched).

## Decision

Implement every component in Swift 6 with the Apple frameworks (XPC, Security, CryptoKit, URLSession, LocalAuthentication, SwiftUI and AppKit for the app). Parsing of agent-reachable bytes happens in the sandboxed helper (ADR 0004), and the core treats helper replies as hostile (ADR 0005). Write the MCP layer by hand (ADR 0018). Accept no third-party build-time code and enforce the allowlist in CI. RSA SSH keys from Bitwarden are imported owner-only (ADR 0022).

## Consequences and accepted compromises

- We own the parsers and format code and must keep them correct (ssh-agent, OpenSSH keys, MCP tools layer, CBOR encoder).
- URLSession runs in the core, so Apple's HTTP and TLS stack parses upstream responses inside the process that holds the vault key (ADR 0020).
- A trap in the core still locks the vault; reduced by ADR 0005, not removed.
- Two C code bases are memory-unsafe.

## Revisit conditions

- F2/S-1 fails: move the helper to Rust (option C).
- F2/S-6 fails and only a Rust HTTP stack meets the egress rules: reconsider B for the core.
- Linux or Windows enters scope: reassess; the format documents and vectors permit a second implementation.
- Swift MCP SDK reaches Tier 1 on the current revision: replace the hand-written layer.
- A reachable core-side trap is found: move that handling into the helper.
- After the first public year, if outside contributors stall on Swift or Apple tooling: reassess option C for the helper.

## Amendment (2026-12-07): allowlist and test-only dependency (DP-3, DP-11, DP-12)

Decisions on the implementation plan decision points.

- **DP-3.** Sparkle is removed from the third-party allowlist. The allowlist on day one is SQLCipher (vendored C), the Argon2 reference (vendored C, helper only) and age (pinned Go source, ADR 0015). Update notices use CryptoKit Ed25519 in the core (ADR 0041).
- **DP-12.** swift-crypto may be added as a test-only dependency, so that modules touching cryptography also run tier 1 tests on Linux. It is never linked into a shipped binary, and CI checks that no product target depends on it. It carries an allowlist entry (owner, pinned revision, reason, second reviewer, licence check) like any other dependency.
- **DP-11.** The browser extension is plain JavaScript with no npm, no bundler and no third-party build-time code; packaging is deterministic (ADR 0026).
