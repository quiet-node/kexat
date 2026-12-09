# F2: Language and runtime for core, helpers and app

**Decision owner:** Principal Software Architect (fork F2). **Date:** 2026-12-06. **Status:** recommended, gated by the spikes in section 8. **Phase:** design only; nothing was built, installed or run. Facts were checked on 2026-12-06 against the research files (section 8 of each overrides earlier sections), the macOS 27.0 SDK headers on the CTO's Mac (read only), and the web sources named in section 5. Anything not confirmed is marked UNVERIFIED.

**Decision in one paragraph.** Write everything that runs on the Mac in Swift: the core daemon, a new sandboxed parser helper, the agent-facing clients (MCP shim and CLI in one binary, ssh-agent bridge, native messaging host) and the approval app. Use Apple frameworks first and allow only two third-party code bases on day one: SQLCipher and the Argon2 reference implementation, both vendored as source and built by us. Every byte stream that an agent can write or reach is parsed only inside the parser helper, a short-lived process that runs with no file, network or process access. The core treats the helper's answer as a hint and re-checks every security invariant itself with simple byte comparisons. The helper's pipe protocol is the language seam: if the Swift parser spike fails, the helper alone moves to Rust (option C), not the core.

## 1. Problem and requirements

### 1.1 The question

Which language and runtime should each process use, and which parsing must be moved out of the core into a sandboxed helper? The process split itself is fixed by earlier decisions and research:

| Process | Runs as | Fixed by | Holds secrets |
|---|---|---|---|
| Core daemon: storage, policy, log, egress, SSH signing, TOTP, WebAuthn signing, backup | Its own system account, called `_vault` here | PD-26, DEP-11, R1 4.2 | Yes, all of them |
| Approval app: Touch ID, Secure Enclave approval key, vault window, popups | Owner's login session | PD-23, PD-05, R6 F-03 (TN3137) | Only the approval key (in the Secure Enclave) and, during unlock, the unwrapped vault key |
| Agent-facing clients: MCP shim plus CLI, ssh-agent bridge, native messaging host | Owner's account, same as the agents | R3 4.1, R4 recommendation 1 to 3, R1 4.2 item 3 | No |
| Parser helper (new in this decision) | `_vault`, sandboxed, no file access | R1 8.2 and 8.3 item 9, this document | Only the bytes of the one job it is given |

### 1.2 Requirements that decide the language

| ID | Requirement | Source |
|---|---|---|
| L-1 | The core parses hostile input from any program in the owner's account: ssh-agent messages and sign data, browser fill and WebAuthn requests, Bitwarden exports, backup files in a cloud folder, agent-supplied URLs and values. A parser bug must not expose the vault files or keys. | D-14, AG-04, SEC-01, PD-26, FR-20, FR-21, FR-23, FR-34, FR-37 |
| L-2 | Enforcement may not depend on any process the agent can run. Parsing done in an owner-account shim or bridge does not count, because any same-user process can run the genuine signed client with any input. | D-14, PD-03, R1 4.1 |
| L-3 | A crash of the core locks the vault until the owner gives a fresh Touch ID, so any crash an agent can trigger blocks every agent, Free included. | PD-04, FR-40 |
| L-4 | Secret values are used without being returned to agents; values in memory should exist for as short a time and in as few copies as the platform allows. | D-17, AG-09, SEC-02 |
| L-5 | The core needs: XPC listeners with code-signing requirements, peer code identity (`SecCodeCreateWithXPCMessage`), P-256 signature verification for approvals, an HTTPS client using the system trust store with no added certificate, SQLCipher, HKDF and AEAD, Ed25519, ECDSA and RSA signing and verification, Argon2id and PBKDF2 for Bitwarden import, an age backup container, TOTP. | PD-23, PD-25, SEC-21, FR-22, FR-23, FR-34, FR-35, R1 4.2, R5 R1 to R10 |
| L-6 | The app needs Secure Enclave keys with `biometryCurrentSet`, LocalAuthentication, SwiftUI or AppKit, XPC client with the core's signing requirement. | PD-05, PD-23, INT-08, INT-11, R6 R-2 and R-4 |
| L-7 | The MCP shim must speak both MCP protocol eras (2025-11-25 `initialize` handshake and the stateless 2026-07-28 form). | AG-01, D-08, R3 F8 |
| L-8 | Few dependencies and little third-party code run at build time, because the release pipeline is the single point of total compromise. | R6 F-19, S-3, R-8 |
| L-9 | Every dependency must allow the paid licence under the CLA. | PD-28, NFR-09, R6 F-22, R-9 |
| L-10 | Mac only now; Linux must not be blocked by the choice. | PD-27, DEP-01, NFR-06 |
| L-11 | No custom cryptography. | Task rule, R6 R-3, R5 R4 |

### 1.3 Founder decisions that create technical problems here

- **PD-04 with any memory-safe language.** Swift traps and Rust panics both end the process when a bounds or overflow check fails. In Swift a trap cannot be caught. Under PD-04 a trap in the core is not just a crash: it locks the vault until the owner returns. So a single reachable parser bug is a denial of service against every agent. This is the main reason the parser helper is required, not optional.
- **PD-26 with PD-23 and PD-05.** The core cannot hold Touch ID protected keys (R6 F-03, TN3137), so every Secure Enclave and LocalAuthentication call lives in the app, and the core and app talk over XPC with code-signing requirements. This narrows the "native Apple API" argument for the core: the core uses XPC, Security (code identity), CryptoKit, URLSession and SQLCipher, but not LocalAuthentication or the Secure Enclave.
- **E-1 (macOS 15 floor) with a post-quantum age backup.** CryptoKit's `XWingMLKEM768X25519` and `MLKEM768` are `@available(macOS 26.0)` in the macOS 27.0 SDK (`CryptoKit.swiftinterface`, lines 753 to 757 and 911 to 912, read 2026-12-06). On macOS 15 a Swift core cannot build the `mlkem768x25519` age recipient that R5 R6 recommends without adding a third-party ML-KEM. This is the one founder-level item in this decision (section 7.3).

## 2. Options

| Option | Core and helper | Agent-facing clients | App | Notes |
|---|---|---|---|---|
| **A. Swift everywhere** | Swift | Swift | Swift (SwiftUI with AppKit) | R6 R-1, with a sandboxed Swift parser helper added. |
| **B. Rust core plus Swift app** | Rust | Rust | Swift | R6 C-4's strongest alternative. Core reaches XPC and Security through FFI. |
| **C. Swift core plus Rust parser helper** | Core Swift, helper Rust | Swift | Swift | The helper talks to the core over a pipe, so it needs no Apple API; Rust is used only where hostile bytes are parsed. |
| **D. Go core plus Swift app** | Go | Go | Swift | Go has real strengths: reference age implementation, `x/crypto/ssh/agent`, Tier 1 MCP SDK, no build scripts. |
| Not viable: Rust or Go everywhere | | | | The approval app needs Secure Enclave, LocalAuthentication and a trustworthy native popup (R6 3.2). Electron, Tauri and Rust UI toolkits were rejected there. |

## 3. Comparison

### 3.1 Summary table

| Criterion | A. Swift everywhere | B. Rust core, Swift app | C. Swift core, Rust helper | D. Go core, Swift app |
|---|---|---|---|---|
| **Security: memory safety of hostile parsers** | Safe by default; bounds and overflow checks trap. `-strict-memory-safety` (SE-0458, Swift 6.2) flags every unsafe construct; `Span` and `RawSpan` give checked views of bytes and are available back to macOS 10.14.4 in the SDK. Parsers for ssh-agent wire, OpenSSH keys, age header and CBOR encoding are written by us. | Safe by default; `#![forbid(unsafe_code)]` per crate. Reviewed crates exist for the same formats (`ssh-encoding`, `ssh-key`, `age`, `serde_json`, `ciborium`), UNVERIFIED which are audited. | Same as B for parsers. | Safe (garbage collected). `x/crypto/ssh` and reference age exist. |
| **Security: secret hygiene** | No `zeroize` crate, but `~Copyable` types with `deinit` (SE-0390, Swift 5.9) give a non-copyable secret buffer we wipe with `memset_s`. CryptoKit-style key storage is wiped on deinit (swift-crypto `SecureBytes`). Copy-on-write `Data`, `String` and `Array` leave stray copies whenever a secret is passed to Foundation. | `zeroize` and `secrecy`, with stated limits: moves, stack spills and reallocation leave copies (R6 F-09). HTTP and JSON libraries copy secrets into their own buffers too. | Core as A. | Garbage collector moves and keeps copies; no reliable wipe. Weakest. |
| **Security: access to XPC, Security, CryptoKit** | Native. `NSXPCListener.setConnectionCodeSigningRequirement`, `SecCodeCreateWithXPCMessage`, CryptoKit, URLSession. No FFI. | XPC and `SecCode` through unsafe FFI to C APIs (`xpc_connection_set_peer_code_signing_requirement`, macOS 12), with blocks, dispatch queues and manual object lifetimes. `security-framework` has no Secure Enclave or LAContext coverage (R6 F-08), but the core does not need them. | Core native. Helper needs none. | cgo for XPC and Security. Weakest. |
| **Security: build-time code execution** | SwiftPM plugins (sandboxed by default on macOS, R6 F-20) and macros (sandbox status UNVERIFIED). Policy: no third-party plugins or macros, so zero third-party build-time code. | Every crate may run `build.rs` or a proc-macro on the build machine (arrayref, 2026-08-20, R6 F-19). `rmcp` uses proc-macros and tokio. Needs `cargo-vet`, `cargo-deny`, vendoring, offline builds. | Same as B but only for the helper's crate tree, which is small if limited to parsing crates. Needs a separate unsigned build job so crate build code never touches signing credentials. | No build scripts. cgo runs a C compiler on our code only. Best on this row. |
| **Correctness** | We write roughly 2,000 to 3,000 lines of parsing and format code (estimate): ssh-agent wire, session-bind and userauth data, OpenSSH private keys, age header and STREAM, minimal MCP, CBOR encoder. More code to get right. | Libraries cover most formats. Less code written by us, more code reviewed by us. | Parsing from libraries; core logic in Swift. | Libraries cover most formats. |
| **Reliability** | A trap kills the process and cannot be caught; acceptable only because parsing runs in the helper (L-3). | `catch_unwind` can contain a panic per request if built with unwinding. | As A for the core; helper panics only kill the helper. | Panics recoverable. |
| **Performance** | Ample. Swift runtime is in the OS. | Ample. | Ample; one extra process spawn per parse job, as in A. | Ample. |
| **Binary size** | Small: Swift runtime and Foundation are part of macOS. Not a deciding factor. | A few MB static per binary (UNVERIFIED exact). Not deciding. | Small plus one Rust binary. | Larger static binaries. Not deciding. |
| **MCP SDK** | Official Swift SDK is Tier 3 (experimental) and supports 2025-11-25 only, not 2026-07-28. It fails L-7, so the shim's MCP layer is written by hand (tools only, both eras). | Official Rust SDK (`rmcp`) is Tier 1 and supports 2026-07-28 and 2025-11-25. | As A. | Official Go SDK is Tier 1. |
| **SQLCipher** | Vendored C amalgamation built by us with `SQLITE_TEMP_STORE=3` and the CommonCrypto provider. Zetetic's official Swift package is a prebuilt binary `.xcframework` fetched from a release zip, with no way to set C defines, so it is not used. | `rusqlite` with bundled SQLCipher, built by `build.rs` through the `cc` crate. Same C code. | As A. | cgo with SQLCipher. |
| **age and HPKE** | No Swift age library known (UNVERIFIED). We implement the age format on CryptoKit primitives. X25519 recipients work on macOS 15; the post-quantum recipient needs macOS 26 for CryptoKit X-Wing (section 1.3). Interop checked against reference age and its test vectors. | `age` crate (rage) with post-quantum support from rage 0.13 (R5 F10), any OS floor. | As A (backup encryption is in the core). | Reference `filippo.io/age`. Best on this row. |
| **Argon2id (Bitwarden import, PD-16)** | Not in CryptoKit. A `KDF.Argon2id` pull request to swift-crypto exists and is not confirmed merged (UNVERIFIED). Vendor the reference C implementation (CC0 or Apache-2.0) into the helper. | `argon2` crate (RustCrypto). | `argon2` crate in the helper. | `x/crypto/argon2`. |
| **Operational and maintenance cost** | One toolchain (Xcode), one package manager, one signing flow, one advisory feed for two C libraries. Lowest. | Two toolchains, two package managers, FFI glue, two advisory feeds, `cargo-vet` audit load on a tiny team. Highest. | Two toolchains, but the Rust part is one process behind a pipe. Medium. | Two toolchains plus cgo. High. |
| **Complexity** | Lowest number of moving parts. | XPC and code-signing in unsafe FFI at the most security-critical boundary. | One extra build job and language. | cgo boundary. |
| **Reversibility** | High: the helper protocol lets the parser move to Rust (C) without touching the core; the vault format, request format and policy rules are specified in documents with test vectors so a later Rust or Linux core is possible (R6 R-1). | Low once built: core and FFI glue are the bulk of the code. | High: the helper can move back to Swift or stay. | Low. |
| **AGPL contributor pool** | Swift contributors for a Mac-only app are a natural pool; security-focused Swift open source is smaller (UNVERIFIED, no survey fetched). | Rust attracts security-minded contributors (UNVERIFIED); a two-language repo splits reviewers. | Mostly Swift; Rust contributors can own the helper. | Large Go pool (UNVERIFIED). |
| **Future Linux** | Not blocked: Swift runs on Linux and swift-crypto mirrors CryptoKit there (R6 F-07). Every Apple-bound part (XPC, Security, Secure Enclave) needs replacing in any language. | Most portable core (Rust Tier 1 on Linux, R6 F-06). | As A. | Very portable. |
| **Licences (PD-28)** | Apple frameworks as System Libraries pending the lawyer (R6 F-23); SQLCipher BSD-style; Argon2 reference CC0 or Apache-2.0. All allowed. | Crate licences mostly MIT or Apache-2.0; checked by `cargo-deny`. | As B for the helper. | Mostly BSD. |

### 3.2 What actually separates A from B

Four facts decide it. The rest of the table is close.

1. **The most security-critical code in the core is the XPC boundary.** R1 4.2 puts peer identity entirely on XPC code-signing requirements, one Mach service per peer class, owner-uid checks and `SecCodeCreateWithXPCMessage`. In Swift this is a handful of native calls. In Rust it is unsafe FFI to C XPC APIs with manual object lifetimes, written by us, at exactly the boundary that keeps agents away from owner actions. B moves unsafe code from the parsers (where Rust shines) to the IPC boundary (where it hurts most).
2. **Parsing risk in A is contained by the helper, not by the language.** With the helper (section 6.3), a Swift parser bug becomes a crash of a sandboxed process that holds one job's bytes, and the core re-checks every invariant. The remaining Swift risk is logic bugs in our hand-written parsers, which Rust libraries would reduce but not remove (the core must still re-check). Spike S-1 measures this risk directly.
3. **Build-time supply chain.** A Rust core with `rmcp`, `age`, `rusqlite`, an HTTP client, `ssh-key` and `argon2` pulls a large crate tree that runs code at build time (count UNVERIFIED; measured in S-5). A has zero third-party build-time code by policy. For the highest-value target on the machine this matters more than library convenience.
4. **Rust's real wins are narrow and fixable in Swift.** MCP (Tier 1 SDK), age with post-quantum recipients, Argon2id and ssh-agent parsing libraries. MCP is handled by a small hand-written tools-only shim checked by the official conformance suite (S-4); age is a specified format with test vectors (S-7); Argon2id is one vendored C file set in the helper; ssh-agent parsing is a simple length-prefixed format with OpenSSH's own code as the reference (R4 S4).

## 4. Failure modes and edge cases per option

### 4.1 Option A: Swift everywhere

- **Trap in the core locks the vault (PD-04).** Any reachable precondition failure, overflow or out-of-range index in code the core runs on agent input kills the core and locks the vault for all agents. Mitigation: all byte parsing in the helper; core-side checks on XPC fields are fixed-size comparisons, fuzzed; Swift 6 language mode; no force unwraps on input paths (lint rule).
- **Hand-written parser logic bugs.** For example accepting trailing bytes after a userauth request, or misreading an mpint. Mitigation: port OpenSSH's checks rule by rule (R4 recommendation 1), core re-check by byte comparison, fuzzing, interop tests against stock OpenSSH.
- **Stray copies of secrets.** Converting a secret to `String` to set an HTTP header, or decoding JSON into `String`, leaves copies we cannot wipe. Mitigation: a `~Copyable` secret buffer; secrets enter Foundation only at the last call (header value, signing input); measured in S-2. The core runs in its own account, so an agent cannot read its memory without root (R1 F-07 and F-08); stray copies matter mainly for crash reports and root attackers.
- **Hand-written MCP shim drifts from the spec.** A new MCP revision or a client that probes differently breaks agents. Mitigation: tools-only surface, conformance suite in CI, both eras supported (R3 F8). Revisit if the Swift SDK reaches Tier 1.
- **URLSession cannot express an egress rule.** Cross-origin redirects can be refused in the task delegate. Dial-time IP pinning (R3 4.3) has no obvious URLSession hook (UNVERIFIED). Mitigation: S-6; if it fails, either accept the gap with a written rationale or move egress to Network.framework with a small HTTP/1.1 client, which is more parsing code in the core.
- **age implementation mismatch.** A byte-level difference from reference age makes backups unreadable by other tools or, worse, by us after an OS update. Mitigation: S-7 with reference test vectors and two-way interop. Backup encryption and restore decryption stay in the core, never in the helper, because they need the plaintext vault and the recovery-derived identity.
- **macOS 15 floor.** On 15 there is no CryptoKit ML-KEM or X-Wing. The post-quantum backup recipient needs macOS 26 or a third-party ML-KEM (section 7.3).
- **`sandbox_init` disappears.** The header in the macOS 27.0 SDK says "This header is deprecated and may be removed in a future release" and marks `sandbox_init` `API_DEPRECATED` since macOS 10.8; the `kSBXProfile*` constants are no longer declared there (only mentioned in a comment). OpenSSH still calls it with `kSBXProfilePureComputation` (sandbox-darwin.c). Mitigation: S-3, and the fallback in 6.3.

### 4.2 Option B: Rust core plus Swift app

- **Unsafe FFI at the XPC boundary.** A lifetime or retain bug in the XPC glue is a memory-safety bug in the process holding every secret, at the point that decides peer class. One wrong call order (R1 F-12 records that setting a requirement twice is an error) is easy to make through FFI.
- **Crate compromise at build time.** A malicious version of any transitive crate runs code on the build machine (R6 F-19), where release signing must never be. Requires `cargo-vet` audits for every version bump on a tiny team.
- **Two-language drift.** XPC message schemas defined twice (Swift app, Rust core) can disagree; one side's validation can be weaker.
- **tokio and async runtime inside a security daemon.** Larger code and dependency surface for a workload that is a few requests per minute.
- **Panics with `panic = "abort"`** behave like Swift traps (PD-04 lock). Unwinding must be kept on and every request wrapped.

### 4.3 Option C: Swift core plus Rust parser helper

- **Helper build path is a second supply chain.** Must build in a job with no signing secrets, from vendored, `cargo-vet` reviewed crates; the signed release job only consumes the built artifact and its attestation.
- **Two implementations of the pipe schema.** Mitigated by a written schema and shared test vectors.
- **Core still needs encoders and re-checks in Swift.** C reduces parsing risk but does not remove Swift code from the trusted path.

### 4.4 Option D: Go core plus Swift app

- **No reliable secret wipe.** The garbage collector copies and retains buffers.
- **cgo at the XPC and Security boundary**, with the same lifetime risks as B plus Go's scheduler interacting with dispatch queues (UNVERIFIED in detail).
- **Larger runtime in a long-lived daemon** with no compensating security gain over B.

### 4.5 Edge cases common to all options

- A compromised helper can only answer through its one output channel. It can lie about parsed fields. Each lie must hit a core re-check or be harmless. Known residual: an import helper can place a secret value into an item name, and names are readable by agents (PD-10). Mitigation: the core marks every imported name as owner-unreviewed until the owner sorts it (PD-14 post-setup task list), and the owner is warned that names are agent-readable (FR-44).
- The helper runs as `_vault`, the same account as the core (the core is not root and cannot switch accounts). Unix permissions therefore do not separate them. Protection rests on the sandbox profile, resource limits, Hardened Runtime and the absence of inherited descriptors. A compromised helper can still send signals to the core (denial of service only).
- A 1024 MiB Argon2 allocation (Bitwarden maximum, R5 F1 correction) must succeed inside the helper's limits.
- Backup restore opens a database file that came from a folder any agent can write. The inner SQLite file is opened only after the manifest HMAC verifies with a key derived from the typed recovery key (R5 R6).

## 5. Evidence

| Fact | Source | Status |
|---|---|---|
| Core in a daemon cannot use the data protection keychain, Touch ID items or keychain Secure Enclave keys; approval key lives in the app | R6 F-03 and 8.1 V-2, V-3; R1 8.2 A1; TN3137 https://developer.apple.com/documentation/technotes/tn3137-on-mac-keychains | VERIFIED |
| XPC code-signing requirements per message; one requirement per listener; owner-uid check; audit token not public, `SecCodeCreateWithXPCMessage` resolves by audit token | R1 F-12, F-21, 4.2 items 2 to 5, 8.3 | VERIFIED (SDK headers) |
| Client identity is not principal identity; enforcement cannot rely on owner-account clients | R1 4.1, S6 | VERIFIED |
| Separate the agent-input parsing into a sandboxed helper with no file access, as OpenSSH does | R1 8.2 and 8.3 item 9 | Recommendation of the verifier |
| OpenSSH's macOS privilege-separated child calls `sandbox_init(kSBXProfilePureComputation, SANDBOX_NAMED, ...)` then `setrlimit` FSIZE, NOFILE, NPROC to zero, because the profile still allows sockets | https://raw.githubusercontent.com/openssh/openssh-portable/master/sandbox-darwin.c | VERIFIED (fetched 2026-12-06) |
| `sandbox.h` is deprecated, `sandbox_init` `API_DEPRECATED` since macOS 10.8, `kSBXProfile*` constants not declared in the macOS 27.0 SDK | `/Library/Developer/CommandLineTools/SDKs/MacOSX27.0.sdk/usr/include/sandbox.h` lines 7, 46, 53 | VERIFIED (local read) |
| CryptoKit `XWingMLKEM768X25519` and `MLKEM768` available from macOS 26.0; `XWingMLKEM768X25519.PrivateKey.init(seedRepresentation:publicKey:)` from macOS 26.0 with `publicKey` optional, so a key can be built from a seed alone; `OneTimePrivateKey` from macOS 27.0; `HPKE` from macOS 14.0; `Curve25519` from macOS 10.15 | macOS 27.0 SDK `CryptoKit.swiftinterface` lines 40, 670, 753 to 795, 912 | VERIFIED (local read). Whether CryptoKit's seed format matches age's `mlkem768x25519` seed byte for byte is UNVERIFIED (S-7). |
| `Span` and `RawSpan` available from macOS 10.14.4 | macOS 27.0 SDK `Swift.swiftinterface` lines 23107, 23997 | VERIFIED (local read) |
| Strict memory safety mode, opt-in, Swift 6.2 | SE-0458 https://github.com/swiftlang/swift-evolution/blob/main/proposals/0458-strict-memory-safety.md | VERIFIED |
| Noncopyable structs with `deinit`, Swift 5.9 | SE-0390 https://github.com/swiftlang/swift-evolution/blob/main/proposals/0390-noncopyable-structs-and-enums.md | VERIFIED |
| swift-crypto `SecureBytes` wipes its full capacity with `memset_s` in `deinit` | https://raw.githubusercontent.com/apple/swift-crypto/main/Sources/Crypto/Util/SecureBytes.swift | VERIFIED; that CryptoKit itself behaves identically is UNVERIFIED (API-compatible mirror) |
| `zeroize` limits: moves, stack spills, reallocation | R6 F-09, https://docs.rs/zeroize/latest/zeroize/ | VERIFIED |
| Official MCP SDK tiers: Rust, Go, TypeScript, Python, C#, Ruby Tier 1; Java Tier 2; Swift Tier 3 | https://modelcontextprotocol.io/docs/sdk and https://modelcontextprotocol.io/community/sdk-tiers.md | VERIFIED (fetched 2026-12-06) |
| Swift SDK README names 2025-11-25 as the implemented revision and does not mention 2026-07-28 | https://github.com/modelcontextprotocol/swift-sdk | VERIFIED (README) |
| Rust SDK implements 2026-07-28 and stays compatible with 2025-11-25; uses tokio and the `rmcp-macros` proc-macro crate | https://github.com/modelcontextprotocol/rust-sdk | VERIFIED (README) |
| Real clients span both MCP eras; shim must support both | R3 F1, F8 | VERIFIED |
| Zetetic's SQLCipher.swift package is a `.binaryTarget` xcframework downloaded from a release zip (4.21.0), with no C defines on the library target | https://raw.githubusercontent.com/sqlcipher/SQLCipher.swift/master/Package.swift | VERIFIED (fetched 2026-12-06) |
| SQLCipher needs `SQLITE_TEMP_STORE=3` at build time; pragma alone is not enough | R5 F4 correction | VERIFIED |
| Bitwarden export needs Argon2id (salt hashed, memory in MiB times 1024) and bounded parameters up to 1024 MiB | R5 F1 corrections, R10 | VERIFIED |
| CryptoKit has no Argon2; swift-crypto `KDF.Argon2id` pull request exists, merge not confirmed | https://github.com/apple/swift-crypto/pull/427 (search result only) | UNVERIFIED |
| age format, PQ stanza via HPKE X-Wing; rage supports PQ from 0.13 | R5 F10 and corrections; https://c2sp.org/age | VERIFIED |
| Rust build scripts and proc-macros ran malware at build time (arrayref, 2026-08-20); `cargo audit` missed it | R6 F-19, 8.1 V-17 | VERIFIED |
| SwiftPM plugins sandboxed on macOS; macro sandboxing | R6 F-20 correction; Swift forums threads (https://forums.swift.org/t/macros-sandbox-read-files-and-access-network/73264) | Plugins VERIFIED (doc via search); macros UNVERIFIED |
| ssh-agent protocol (RFC 9987) and OpenSSH sign-time checks to port | R4 S1 to S4, recommendation 1 | VERIFIED |
| No CBOR parsing needed on day one: the vault encodes authenticator data, attestation `none` and COSE keys; WebAuthn input from the extension is JSON | R4 P2, recommendation 6 (CTO inference from the flow) | Inference |
| Swift on Linux, swift-crypto mirrors CryptoKit | R6 F-07 | VERIFIED |
| All Apple silicon Macs run macOS 26 | Apple https://support.apple.com/122867 (search snippet truncated); MacRumors and 9to5Mac lists (secondary) | High confidence, primary page not read in full |
| macOS 15, 26 and 27 still receive security fixes | R1 4.2 item 6 correction, https://support.apple.com/en-us/100100 | VERIFIED |

## 6. Recommendation

### 6.1 Decision

**Option A, Swift everywhere, with a mandatory sandboxed parser helper.**

- Swift 6 language mode for every target. `-strict-memory-safety` on for the core and helper; any `unsafe` confined to one small, separately reviewed module (secret buffer, `memset_s`, `mlock`, the `sandbox_init` call).
- Apple frameworks: XPC (NSXPC or the C session API), Security, CryptoKit, URLSession (ephemeral configuration), Foundation `JSONDecoder` (helper only), SwiftUI and AppKit (app only), LocalAuthentication (app only).
- Third-party code on day one: SQLCipher (vendored C source, our defines) in the core; Argon2 reference implementation (vendored C) in the helper. Sparkle is an install and update panel question (R6 R-6), not this one. Nothing else without a written reason, a second reviewer and a licence check (R6 R-8, R-9).
- No third-party SwiftPM plugins or macros.
- The MCP layer of the shim is written by hand: `initialize` and `server/discover`, `tools/list`, `tools/call`, progress notifications, both eras (R3 F8). No MCP SDK.

### 6.2 Process and language map

| Process | Language | Parses hostile bytes? | Apple APIs |
|---|---|---|---|
| Core (`_vault`) | Swift | No. Only fixed-size XPC field checks and byte comparisons. | XPC listeners, Security (`SecCode`), CryptoKit, URLSession, CommonCrypto (SQLCipher provider, PBKDF2) |
| Parser helper (`_vault`, sandboxed) | Swift (Rust under option C) | Yes, all of it | Foundation JSON only |
| MCP shim and CLI (owner) | Swift | MCP JSON from the agent; untrusted anyway | XPC client with `.privileged` and the core's requirement |
| ssh-agent bridge (owner) | Swift | Length framing only (256 KiB cap) | XPC client |
| Native messaging host (owner) | Swift | Length framing only (Chromium 4-byte prefix) | XPC client |
| Approval app (owner) | Swift (SwiftUI, AppKit) | Owner input only | Secure Enclave via keychain, LocalAuthentication, XPC client |

### 6.3 Privilege separation: what runs in the helper

**Rule.** Every byte stream that came from an agent-reachable or agent-writable source is parsed only in the helper. Agent-facing clients only frame bytes and pass them through; the core never trusts what they decoded (L-2). The core receives the helper's structured result and re-checks each security invariant with simple comparisons against the raw bytes it still holds, never with a second parser. Guard levels, places of use and labels are always assigned by the core.

| Input | Source of the bytes | Parsed in | Core re-check |
|---|---|---|---|
| ssh-agent messages (RFC 9987), `session-bind@openssh.com`, userauth sign data | Any owner-account process via the bridge (FR-23) | Helper | Core verifies the bind signature itself over the session ID and host key bytes; checks the host key bytes equal a recorded host key; checks the sign data starts with the bound session ID and that the embedded host key bytes (when host-bound) equal the bound ones; applies R4's one-bind-per-connection rule. A helper lie produces a refusal, not a wrong-host signature. |
| Bitwarden password-protected export: outer JSON, KDF bounds, Argon2id or PBKDF2, MAC check, AES-CBC decrypt, inner JSON, `otpauth` URIs, OpenSSH private keys, passkey PKCS#8 keys | File in the owner's home, replaceable by agents (FR-34, PD-16) | Helper (whole import job; passphrase passed in) | Core bounds counts and sizes, imports cards, notes and identities at Never and everything else at Ask (FR-45, FR-05), never takes a guard level or place-of-use approval from the helper. |
| Backup restore: age header and stanzas | Cloud folder any agent can write (FR-37, PD-18) | Helper | Core verifies the age header MAC over the exact header bytes, decrypts the STREAM payload itself, verifies the inner manifest HMAC, and only then opens the SQLite payload. |
| Browser fill and WebAuthn requests (options JSON) | Native messaging host, reachable by agents (FR-20, FR-21, R4 B3) | Helper | Core builds `clientDataJSON` and authenticator data from structured fields; the origin reported by the extension side is compared byte-for-byte with the recorded site, and the relying-party ID exactly. This origin check stops web pages, not agents: an agent can forge the origin, because Chromium reads the user-level host manifest first and the extension ID can be cloned (R4 recommendation 3 correction). What holds against an agent is the guard level, the Touch ID that PD-22 requires on every passkey sign-in, and the "agent can see this" label on every fill (PD-22, FR-20). |
| Agent-supplied URL or host for blind API use | MCP `http_request` or CLI (FR-22) | Helper canonicalises (R3 C4) | Core compares the canonical host to the owner-recorded exact host with a strict ASCII grammar (C-4 in the CTO worklog: one exact host, no subdomains). |
| Loopback HTTP gateway requests, if the agent-surface panel ships the gateway | Any local process (R3 option a) | Helper | As above. Upstream responses are handled by URLSession in the core (see 7.1). |
| Agent-supplied secret values (PD-08) | MCP or CLI | Not parsed | Opaque bytes, size cap. |
| XPC messages | Owner-account clients | Apple's XPC decoder in the core | Plist-type fields only (no custom `NSSecureCoding` classes), fixed caps. |

**Helper mechanics.**

- One signed executable, installed with the core in the root-owned location chosen by the install panel (R1 8.3 item 1, R6 R-5 correction).
- The core starts one helper per job with `posix_spawn`, a clean environment and only one socketpair; the helper enters its sandbox and sets `RLIMIT_NOFILE`, `RLIMIT_FSIZE` and `RLIMIT_NPROC` to zero before reading any input (OpenSSH pattern). One job per process, so no state carries over between agents.
- Length-prefixed request and response with fixed caps (256 KiB for SSH, as OpenSSH's `AGENT_MAX_LEN`; a separate cap for imports). The core kills the helper on timeout.
- For SSH, one helper per agent connection, not per message, to keep login latency low.
- The pipe schema is written down with test vectors. That schema is the seam that makes option C a contained change.
- Fallback if `sandbox_init` fails S-3: run the helper as a separate launchd job under a second role account that owns no files, with the same resource limits. This changes the installer, not the language.

### 6.4 Why each alternative is rejected

- **B (Rust core plus Swift app):** moves unsafe code to the XPC and code-signing boundary that decides peer class (R1 4.2), adds a second toolchain and a crate tree that runs code at build time (R6 F-19), and duplicates the XPC schema across two languages. Its parsing advantage is largely captured by the helper and, if needed, by option C at a fraction of the cost. Its MCP and age advantages are narrow (section 3.2).
- **C (Swift core plus Rust helper):** a good design, held in reserve. Not chosen on day one because it adds a second toolchain and a crate supply chain for a component whose parsing code is small, and it does not remove Swift from the trusted path. It becomes the decision if S-1 fails.
- **D (Go core):** no reliable secret wipe, cgo at the XPC boundary, and none of its library advantages (age, ssh agent, MCP) outweigh that. Not a fallback.
- **Swift MCP SDK:** Tier 3 and only 2025-11-25 today; fails L-7.
- **Parsing inside the core with no helper:** fails L-1 and L-3. In Swift any reachable trap locks the vault for every agent (PD-04).
- **App Sandbox entitlement for the helper:** designed for app containers in a user home; a role account has no normal home (UNVERIFIED how it behaves). Not needed if S-3 passes.

## 7. Consequences and accepted compromises

### 7.1 Accepted compromises

- **We write and own our parsers and format code** (ssh-agent, OpenSSH keys, age, MCP tools layer, CBOR encoder). Accepted because the helper contains the damage, the core re-checks invariants, and each format has a reference implementation and test vectors to test against.
- **URLSession runs in the core.** The egress engine must hold the key, so Apple's HTTP and TLS stack parses upstream responses inside the process that holds the vault. Accepted: it is OS code that every Mac app trusts, and the alternative (an HTTP client we write) is worse. Applies whether the blind-API path is MCP `http_request` or the gateway.
- **Stray copies of secrets in Foundation buffers.** A `~Copyable` secret buffer shrinks but cannot remove them. Accepted because the core's memory is out of reach of the owner's account (R1 F-07, F-08); the residual exposure is to root and crash artefacts. S-2 records exactly where copies remain.
- **Helper and core share one account.** The helper's isolation is the sandbox plus resource limits, not Unix permissions. A compromised helper can signal the core (denial of service).
- **A trap in the core still locks the vault (PD-04).** Reduced, not removed. Core input handling is kept small and fuzzed.
- **The MCP shim layer is ours to maintain** across MCP revisions.
- **Two C code bases** (SQLCipher, Argon2) are memory-unsafe. Argon2 runs only in the helper; SQLCipher only ever opens the vault's own file or a payload whose HMAC already verified.

### 7.2 Consequences for other panels

- Agent surface (F4): the shim is Swift and hand-written; XPC to the core; any loopback gateway puts its HTTP parsing in the helper.
- Storage and backup (F5): SQLCipher is vendored and built from source with `SQLITE_TEMP_STORE=3`; age is implemented in Swift; the post-quantum recipient depends on the OS floor.
- Install and update (F3): ship and sign one more executable (the helper) in the root-owned install location; add the helper to the release build's attestation.
- Supply chain: the allowlist has two C entries on day one; CI enforces no third-party plugins or macros.
- Linux later: the core's portable logic (policy, storage, SSH rules, TOTP, WebAuthn) is plain Swift and can run on Linux with swift-crypto; the specification documents and vectors also permit a second implementation in Rust.

### 7.3 Founder-level item (one)

**OS floor and the post-quantum backup.** E-1 sets the floor at macOS 15. CryptoKit's ML-KEM and X-Wing types start at macOS 26. Three ways out:

1. Raise the floor to macOS 26. Under E-1 the vault already requires Apple silicon, and every Apple silicon Mac runs macOS 26 (Apple's compatibility page, secondary confirmation), so this excludes owners who have not upgraded, not hardware. It also brings the macOS 26 XPC peer-requirement APIs (R1 F-12). **Architect's recommendation.**
2. Keep macOS 15 and use the classic X25519 age recipient on day one, moving to the hybrid recipient when the floor rises. Backups written before then stay classical for as long as they exist (R5 R6 reasons for PQ).
3. Keep macOS 15 and add a third-party ML-KEM (for example swift-crypto's extras, which vendor BoringSSL, UNVERIFIED) only for the backup. Adds a large C dependency.

The storage panel decides whether the backup uses the post-quantum recipient at all. If it does, the founder chooses between 1 and 2.

## 8. Spikes that must pass before build

Each spike is a throwaway prototype on a real Mac. None has been run.

| ID | Spike | Pass criteria | If it fails |
|---|---|---|---|
| S-1 | **Swift parsers** (extends R6 T-7). ssh-agent wire protocol with `session-bind`, the R4 sign-time rules (1 to 11), Ed25519, ECDSA P-256 and RSA-SHA2 host keys; Bitwarden import of PBKDF2 and Argon2id exports including passkeys and SSH keys (R5 T-7 vectors); age header parsing. | Interoperates with `/usr/bin/ssh` (OpenSSH 10.3) against a stock `sshd`, including ProxyJump; refuses an unbound connection, a second bind, a forwarding bind and a wrong host; all R5 import vectors decrypt; parsing code compiles under `-strict-memory-safety` with zero `unsafe` outside the audited module; 24 hours of fuzzing per parser with zero crashes and zero hangs (tooling UNVERIFIED on macOS; Linux CI runner acceptable since parsers are platform-neutral); hand-written parsing code under 3,000 lines in total. | Parser bugs that keep recurring, or fuzzing that cannot be run for Swift: **switch the helper to Rust (option C).** Not B. |
| S-2 | **Secret hygiene** (R6 T-9). `~Copyable` secret buffer with `mlock` and `memset_s`; exercise SSH signing, header injection via URLSession, TOTP and import; then dump the core's and helper's memory as root and search for the test secrets. | Secret absent from the core after the operation finishes, except in a documented list of Foundation or URLSession sinks; no copy in any code path we own. | Copies in code we own that `~Copyable` cannot prevent: redesign the buffer handling. Only if a Rust prototype of the same path is shown to leave fewer copies does this count toward C or B. |
| S-3 | **Helper sandbox.** As `_vault`, spawn the helper; enter `sandbox_init` pure computation (or the equivalent named profile) plus zero rlimits. | Helper cannot open any file, create any socket, look up the core's Mach services or spawn a process, on macOS 15 (or the chosen floor), 26 and 27; a 1024 MiB Argon2id run succeeds inside it; spawn to first answer under 20 ms at the 95th percentile. | Use the second role account fallback (6.3). Not a language reversal. |
| S-4 | **Hand-written MCP shim.** Tools-only stdio server in Swift, both eras. | Passes the applicable server tests of the official conformance suite (https://github.com/modelcontextprotocol/conformance) for 2025-11-25 and 2026-07-28; works with Claude Code on both client runtimes (`MCP_SDK_GENERATION` v1 and v2), Codex and LM Studio; under 1,000 lines. | Adopt the Swift SDK if it has reached Tier 2 with 2026-07-28; otherwise write only the shim in Rust with `rmcp` and a minimal C XPC client. Core unaffected. |
| S-5 | **Dependency inventory.** Resolve the full A build and a paper Rust equivalent (`rmcp`, `age`, `rusqlite` with SQLCipher, HTTP client, `ssh-key`, `argon2`) with lock files only, no build. | Option A: at most 2 third-party code bases plus Sparkle if F3 keeps it, zero third-party plugins or macros, all licences on the R6 R-9 list, release build works offline from vendored sources. Record the Rust transitive crate count and the number with `build.rs` or proc-macros. | If A cannot stay within the ceiling, re-run the comparison in section 3 with the measured numbers. |
| S-6 | **URLSession in a role-account daemon.** Ephemeral configuration, system trust store, under `_vault` with no user session. | Request to a recorded host succeeds with system roots and no added certificate (PD-25); cross-origin redirects refused; no cookies, cache or credential storage written; a method to block connection to private and loopback addresses after DNS resolution is found, or its absence is accepted in writing. | Egress on Network.framework with a small HTTP/1.1 client in the core (more code), or accept the gap. **Flip to B only if neither works and a Rust HTTP stack provably does.** |
| S-7 | **age in Swift** (only if F5 picks age). | Passes the age project's published test vectors (location UNVERIFIED; the C2SP test suite is expected) and interoperates both ways with reference age 1.4.0 for X25519 and, on macOS 26, `mlkem768x25519` from an HKDF-derived seed (R5 R6). | Fall back to the X25519 recipient only, implemented in Swift on CryptoKit, and report to F5. Do not move backup encryption into the helper: that would hand the helper the plaintext vault serialization on write and the recovery-derived identity on restore, which breaks the rule in 6.3. |

## 9. Revisit conditions

- **S-1 fails:** move the helper to Rust (option C).
- **S-6 fails and a Rust HTTP stack is the only way to meet the egress rules:** reconsider B for the core.
- **Linux or Windows enters scope:** reassess the core language; the specification documents and vectors allow a Rust core to be written as a second implementation.
- **The Swift MCP SDK reaches Tier 1 with the current revision:** replace the hand-written MCP layer.
- **A memory-safety or trap bug is found in core-side input handling, or an agent can repeatedly crash the core:** move that handling into the helper and re-audit.
- **Apple removes `sandbox_init` or changes the pure computation profile:** move to the second role account fallback.
- **Cargo ships build-script sandboxing, or crates.io adds mandatory provenance:** the build-time argument against Rust weakens; re-score B and C.
- **The OS floor changes (E-1):** re-check CryptoKit availability for X-Wing, ML-KEM and Argon2.
- **Contributor evidence:** if after the first public year outside contributors consistently stall on Swift or Apple tooling, reassess C for the helper first.

## 10 Red-team review (2026-12-06)

**Reviewer:** independent red-team reviewer for F2. **Method:** read sections 1 to 9, the research they cite (R1 and R6 section 8 in full, R3 to R5 where cited), the sibling decisions F1, F3 and F4, and the threat model; re-checked key claims against fresh primary sources (fetched 2026-12-07, listed per challenge). Design phase only: nothing built, installed or run. Sections 1 to 9 are left as written; this section records what must change.

**Summary.** Option A survives the attacks that matter most for a language choice (root, thief, Full Disk Access malware, supply chain, the XPC boundary). It does not survive as written on four points: the helper it depends on is deferred by F3, the core still processes hostile bytes in more places than section 6.2 admits, URLSession is documented as unreliable for exactly the header PD-25 injects, and OpenSSH RSA keys cannot be imported into the Security framework without big-number arithmetic that no allowed code base provides.

### 10.1 Challenges

#### RT-1. The helper that justifies option A is deferred by F3 (critical)

- **Attack.** A hostile agent sends a crafted ssh-agent message, gateway request or URL. Under F3 as written, the core parses it in-process. Any reachable Swift trap ends the core, and PD-04 locks the vault for every agent until the owner returns. Repeating it after each unlock is a standing denial of service against Free, the path agents rely on while the owner is away.
- **Evidence.** F3 section on parsing (line 88): "Deferred: parsed inside the core on day one, with size caps, fuzzing"; F3 rejected list: "Sandboxed parser helper now: deferred until the threat model puts parser compromise in scope." The threat model now rates T-007 (hostile input to core parsers) Medium likelihood, Critical impact, lists the parser helper as E-02 and boundary TB-05, so F3's own revisit trigger has fired. F2 3.2 item 2 and 6.4 reject option B mainly because "parsing risk in A is contained by the helper, not by the language", and F2 itself says parsing in the core "fails L-1 and L-3".
- **Verdict: must change.** Option A is valid only together with the helper. The CTO must make the sandboxed helper a binding cross-panel decision and update F3 (process list, installer, rejected list). If the helper is not shipped on day one, sections 3 and 6 must be re-run, because option B with `panic = "unwind"` and per-request `catch_unwind` then has a real availability advantage under PD-04 that A cannot match. This is a CTO reconciliation item, not a founder item.

#### RT-2. The core is not parse-free, and Swift traps cannot be contained (high)

- **Attack.** Even with the helper, an agent controls bytes the core must process: (a) the helper's own reply, which is fully attacker-controlled once the helper is compromised; (b) the SSH re-checks in 6.3, which need offsets or fixed-layout reads into raw userauth and bind bytes; (c) F4 6.5's response scrubbing (raw, base64, base64url, percent and JSON-escaped forms) and same-host `Link` rewriting on upstream responses, which the agent can shape through echo endpoints on the recorded host; (d) gateway and ssh-agent socket framing, because F3 has the core serving both sockets (RT-6). A single unchecked integer overflow, index or force unwrap on any of these paths traps, and a Swift trap cannot be caught, so each one is a PD-04 lock.
- **Evidence.** F2 6.2 says the core parses hostile bytes: "No. Only fixed-size XPC field checks and byte comparisons." F4 6.5.1 places scrubbing and rewriting in the egress engine, which F2 7.1 puts in the core. Scrubbing needs the secret value, so it cannot move to the helper. Swift has no recoverable trap; Rust's `catch_unwind` can contain a panic per request when built with unwinding (F2 4.2).
- **Verdict: must add mitigation.** Correct 6.2 to list every core-side byte path (helper reply decoder, SSH fixed-layout reads, scrubber, `Link` rewrite, socket framing). For these, require: a single bounds-checked reader type that returns errors instead of trapping; overflow-reporting arithmetic (`addingReportingOverflow` and friends) on every agent-influenced number; a lint ban on `!`, `try!`, unchecked subscripts and `fatalError` in core input paths; the helper reply format a flat length-prefixed schema with fixed caps; and fuzzing of the core's whole request handler, including the helper reply decoder, not only the helper's parsers. Add to S-1: a core crash budget of zero across the fuzz run. This is the one axis where rejected option B is better; it is not enough to overturn A, because B's advantage is availability while A's advantages (XPC without FFI, no build-time third-party code) are security.

#### RT-3. URLSession is documented as unreliable for the injected header (high)

- **Attack.** Not an attacker scenario: a reliability failure of the day-one blind API promise (PD-25 "API keys sent in one login header"). Many APIs take the key in `Authorization` (Bearer or Basic). Apple says the URL Loading System owns that header. A macOS update can silently stop sending it, or send a different value after a challenge or redirect, and the vault's first published "blind" capability breaks on an OS update without a vault release.
- **Evidence.** Apple, NSURLRequest "Reserved HTTP headers" (https://developer.apple.com/tutorials/data/documentation/foundation/nsurlrequest.json, fetched 2026-12-07) lists `Content-Length`, `Authorization`, `Connection`, `Host`, `Proxy-Authenticate`, `Proxy-Authorization`, `WWW-Authenticate` and says "the system may ignore the value you set, or overwrite it with its own value, or simply not send it. Moreover, the exact behavior may change over time." F4 6.5.1 also requires the vault to resolve DNS itself, pin the address and send SNI and `Host` from the recorded host; URLSession has no hook to dial a chosen address while keeping hostname validation, and `Host` is reserved too.
- **Mitigating argument.** The IP-pinning requirement adds little for public hosts: TLS validation against the owner-recorded exact host (C-4) already stops a private address answering for `api.stripe.com`. It matters only for hosts the owner records as private. That part of S-6 can reasonably be "accepted in writing".
- **Verdict: must add mitigation.** S-6 must explicitly test `Authorization: Bearer` and `Basic` injection across redirect refusal, 401 responses and HTTP/2, on macOS 15, 26 and 27. Decide the fallback now rather than after the spike: Network.framework with an HTTP/1.1 client puts response framing, chunked decoding and content decompression in the core (more RT-2 surface) or forces a streaming core-to-helper design. Record that choice in 7.1, and reconcile the IP-pinning wording with F4.

#### RT-4. URL construction can disagree with the canonicaliser (high)

- **Attack.** An agent calls `http_request` with a URL whose path or query smuggles authority characters, for example a path beginning with `@evil.test/` or containing `//`, `\`, `#` or percent-encoded delimiters. The helper canonicalises and reports host `api.example.com`, which matches the record; the core then builds the outbound URL by joining the recorded host with the helper's path, and Foundation's URL parser (the one URLSession uses) reads a different host. The key goes to the wrong host (T-035, Critical impact).
- **Evidence.** F2 6.3 says only that the core "compares the canonical host to the owner-recorded exact host"; it does not say how the outbound URL is built. Foundation's URL parsing is OS code that changes with OS updates (macOS 14 moved URL parsing to a new implementation, UNVERIFIED in detail), so the helper's canonicaliser and URLSession's parser are two parsers that can differ.
- **Verdict: must add mitigation.** The core must build every outbound request from parts: scheme fixed to `https`, host taken from the owner record (never from agent bytes), port from the record, path and query from the helper only after the core checks them against a strict allowlisted byte grammar (path starts with `/`, no `\`, no `#`, no raw `@` before the first `/`). After building, the core reads the host back from the constructed URL with the same Foundation API URLSession will use and refuses unless it equals the record byte for byte. Add these cases to the S-1 fuzz corpus.

#### RT-5. Helper isolation rests on an API Apple marks "No longer supported" (high)

- **Attack.** (a) Apple removes or neuters `sandbox_init` in a macOS update; the helper then runs as `_vault` with full read access to the vault files, and a parser exploit reads everything. (b) Even while the sandbox works, the helper shares the core's uid, so a compromised helper can `kill` the core, which under PD-04 is the vault lock that L-3 exists to prevent (F2 4.5 calls this "denial of service only"). (c) The stated fallback is weaker than it reads: a non-root core cannot `posix_spawn` a process under another uid, so the second-account helper must be a launchd job (for example inetd-style, one process per connection); without a working sandbox profile it can reach the network, so a compromised import helper could send the decrypted Bitwarden export out of the Mac.
- **Evidence.** macOS 27.0 SDK `usr/include/sandbox.h` (read 2026-12-07): "This header is deprecated and may be removed in a future release. Developers who wish to sandbox an app should instead adopt the App Sandbox feature"; `sandbox_init` is `API_DEPRECATED("No longer supported", macos(10.5, 10.8), ...)`; no `kSBXProfile*` constant is declared. App Sandbox was rejected in 6.4 on a reason marked UNVERIFIED.
- **Verdict: must add mitigation.** Make the helper run under its own role account (no files, no home) as the default, with the sandbox on top, so that uid separation blocks signals to the core and file access even if the sandbox fails. F3's signed `.pkg` (C-6) can create a second account in the same administrator approval (UNVERIFIED; check in F3's install spike). Extend S-3: test an App Sandbox-entitled helper next to `sandbox_init`; pass criteria add "cannot signal the core", "cannot reach the network", and "Foundation, CryptoKit and JSON decoding work after sandbox entry" (Foundation may need `cfprefsd` or data files that a pure-computation profile denies; UNVERIFIED). Write down what each fallback loses.

#### RT-6. RSA SSH keys cannot be imported with the allowed code bases (high)

- **Attack.** Not an attacker scenario: a correctness and scope failure. PD-12 imports Bitwarden SSH-key items as agent-usable keys, and F4 6.7.2 accepts imported RSA keys. The OpenSSH private key format stores RSA as `n, e, d, iqmp, p, q` and omits the two CRT exponents. The Security framework, the only allowed RSA signer in A (CryptoKit has no RSA), takes private keys in PKCS#1, which requires them. Computing `d mod (p-1)` and `d mod (q-1)` needs big-number arithmetic on secret values, which Swift's standard library and CryptoKit do not provide.
- **Evidence.** openssh-portable `ssh-rsa.c` (fetched 2026-12-07): `ssh_rsa_deserialize_private` reads `iqmp`, `p`, `q` and calls `ssh_rsa_complete_crt_parameters`, which computes `dmp1` and `dmq1` with `BN_mod` on a constant-time copy of `d`. Apple `SecKeyCopyExternalRepresentation` (fetched 2026-12-07): "The method returns data in the PKCS #1 format for an RSA key." F2 does not mention this path.
- **Verdict: must add mitigation.** Options, in order of preference: (1) check in S-1 whether the Security framework accepts a PKCS#1 key it can complete itself (UNVERIFIED, likely not); (2) compute the CRT exponents in the sandboxed helper with a small, reviewed big-number routine, accepting that this is new arithmetic on secret values (tension with L-11, though not a new cryptographic design); (3) take the RSA completion from a maintained library in the helper, which is option C for that one job and adds a crate supply chain; (4) refuse RSA import on day one and have the vault generate a new Ed25519 key (consistent with PD-15's spirit but a narrowing of PD-12, so founder-level). This is a concrete place where rejected option C is better than A.

#### RT-7. Process map contradicts F3 and the helper has no concurrency limit (medium)

- **Attack.** An agent opens thousands of SSH connections. F2 6.3 starts one helper per connection, so the `_vault` account's process quota fills, helper spawns fail for all other jobs, and the core must degrade without trapping. Separately, F2's map and F3's topology describe different systems.
- **Evidence.** F2 1.1 and 6.2 list an owner-account "ssh-agent bridge"; F3 (Transport, rejected list) has the core serve the ssh-agent socket and the gateway Unix socket directly and rejects "a user-side socket bridge". F4 6.5.2 has the gateway stream responses without a size cap, which F2 does not reconcile with per-job helpers.
- **Verdict: must add mitigation.** Align the process map with F3 (core-served sockets, framing in the core under RT-2 rules). Cap concurrent helpers per peer class and vault-wide, queue the rest, and refuse with a clear error instead of spawning. Describe how gateway requests reach the helper (request head only; bodies and responses stream in the core).

#### RT-8. Import results cannot all be re-checked (medium)

- **Attack.** A crafted export exploits the helper before the MAC check (outer JSON, KDF fields, Argon2 C code). The compromised helper then reports every imported login with an attacker-chosen site, so the owner's passwords get recorded places of use on attacker domains. The core has no second source of truth: only the helper decrypted the file.
- **Evidence.** F2 4.5 states "each lie must hit a core re-check or be harmless" and names only the name-field residual. Places of use from the import are neither re-checkable nor harmless. Note that PD-16 shows the export passphrase on screen, so an agent that can read the screen can forge a valid export with no exploit at all; the helper is not the binding control here.
- **Verdict: must add mitigation.** State the residual in 4.5. Keep the pre-MAC stage in the helper minimal (fixed fields, bounded KDF parameters) and verify the MAC before any inner parsing. Show imported places of use as "imported, not yet confirmed" in the owner's post-setup sorting list (PD-14), so moving an item to Free is the point where the owner sees the site.

#### RT-9. age in Swift is protocol code the vault must get exactly right (medium)

- **Attack.** Not an attacker scenario: a data-loss failure. A subtle STREAM chunking, last-chunk flag or header MAC mistake makes backups unreadable or silently truncatable; recovery is the product's answer to loss (PD-18, PD-19).
- **Evidence.** C2SP CCTV publishes age test vectors with negative cases ("no match", "HMAC failure", "header failure", "payload failure", "armor failure") at https://github.com/C2SP/CCTV/tree/main/age (fetched 2026-12-07); this resolves S-7's "location UNVERIFIED" for the classical format. Whether post-quantum vectors are included is UNVERIFIED. The age spec (https://c2sp.org/age, fetched 2026-12-07) defines `mlkem768x25519` as HPKE SealBase with MLKEM768-X25519 from draft-ietf-hpke-pq-03, HKDF-SHA256, ChaCha20Poly1305, info `age-encryption.org/mlkem768x25519`, a 32-byte identity seed and a 1120-byte encapsulated key, and says the same file SHOULD NOT also be encrypted to non-post-quantum recipients. Whether CryptoKit's `XWingMLKEM768X25519` and HPKE API can express exactly that suite is UNVERIFIED, so raising the floor to macOS 26 does not by itself deliver post-quantum backups.
- **Verdict: must add mitigation.** S-7 must pass every CCTV age vector, including all negative ones, and interoperate both ways with reference age. Every backup write is followed by an independent decrypt-and-compare before the old backup is replaced. Tell F5 about the no-mixing rule. Implementing a specified format on CryptoKit primitives is acceptable under L-11 only with these gates.

#### RT-10. The fuzzing gate may not be runnable as written (medium)

- **Evidence.** Xcode's toolchain is reported not to ship libFuzzer for Swift (`-sanitize=fuzzer` unsupported or `libclang_rt.fuzzer_osx.a` missing), and one project reports libFuzzer failing with the current Swift runtime on macOS and recommends Linux (Swift forums and wasmkit FuzzTesting README, via search 2026-12-07; secondary, UNVERIFIED for the current Xcode). On Linux the helper runs against swift-crypto and the open-source Foundation, not CryptoKit and Apple's Foundation, so a Linux fuzz run is not the shipped code.
- **Verdict: must add mitigation.** Keep parsers free of Foundation and CryptoKit wherever possible (bytes in, structs out), so the fuzzed code equals the shipped code; fuzz the remaining Foundation-dependent parts on macOS with the swift.org toolchain, and record in S-1 which code was fuzzed where.

#### RT-11. Secret-hygiene spike misses the scrubber and crash paths (low)

- **Evidence.** F4's scrubber holds the secret in five encoded forms per request, all as Foundation values. S-2 lists SSH signing, header injection, TOTP and import only.
- **Verdict: must add mitigation.** Add scrubbing to S-2; set `RLIMIT_CORE` to zero in core and helper explicitly; ban `print` and `NSLog` in the core and use `Logger` with private interpolation only.

#### RT-12. Build-time code in the vendored SQLCipher (low)

- **Evidence.** SQLCipher's amalgamation is a generated file; generating it runs SQLite's Tcl build scripts. Vendoring a release tarball's generated file repeats the xz pattern (R6 F-15). "Zero third-party build-time code" holds only if generation is controlled.
- **Verdict: must add mitigation.** Generate the amalgamation from the signed git tag on a machine with no signing credentials, commit it, and have CI regenerate and compare byte for byte.

#### RT-13. Internal inconsistencies with F1 and within F2 (low)

- L-6 requires `biometryCurrentSet`; F1 recommends `biometryAny` with a founder decision pending. F2 should defer to F1.
- Table 1.1 says the app holds "the unwrapped vault key" during unlock; F1's chosen option C2 means the VMK never exists in the owner session.
- 6.2 says the helper uses "Foundation JSON only", but 6.3 has it run PBKDF2, AES-CBC, HMAC and Argon2 for the import, so it also needs CryptoKit or CommonCrypto.
- **Verdict:** correct the text; no design change.

### 10.2 Lines of attack the recommendation survives

- **Root.** Root reads any process memory and replaces any binary. No language changes that; stray Foundation copies only widen a window root already has. Survives.
- **Thief.** A powered-off or locked Mac is protected by F1's key custody and FileVault, not by the language. Survives.
- **Malware with Full Disk Access.** FDA grants file reads, not `task_for_pid` on a hardened `_vault` process (R1 8.1 rows 8 and 9); whether it reads `_vault` 0600 files is T-01 and applies equally to every option. Survives.
- **Agent running as the owner against the Swift clients.** Shim, CLI and native messaging host are signed, Hardened Runtime binaries holding no secrets; the agent can feed them any input but cannot inject code, and the core does not trust them (L-2). Survives.
- **Supply chain.** Zero third-party build-time code (no plugins or macros, two vendored C code bases) is the strongest argument for A and holds against B and C, given R6 F-19 (arrayref build-script malware, confirmed in R6 8.1 V-17). Survives, with RT-12.
- **XPC boundary in B.** B needs unsafe FFI at the boundary that decides peer class (R1 4.2 and 8.3). The argument holds. Survives.
- **Option D.** No reliable secret wipe and cgo at the XPC boundary. Rejection holds.
- **Hand-written MCP layer.** Re-verified: the official SDK list shows Swift at Tier 3 and Rust, Go, TypeScript, Python, C# and Ruby at Tier 1 (https://modelcontextprotocol.io/docs/sdk.md, fetched 2026-12-07); the site's build guides are under the 2026-07-28 revision. Survives.
- **Performance.** One spawn per job and per SSH connection is negligible next to network and Touch ID latency, given the concurrency cap in RT-7. Survives.
- **OS floor and post-quantum item (7.3).** Correctly escalated as the one founder item; RT-9 adds that raising the floor is necessary but not sufficient.

### 10.3 Founder-level items after this review

- 7.3 (OS floor and post-quantum backup) stands as written, with the RT-9 caveat.
- RSA SSH import (RT-6) becomes founder-level only if options 1 to 3 fail and the remaining choice is to refuse RSA import, which narrows PD-12.
- The F2 and F3 conflict over the helper (RT-1) is a CTO decision, not a founder one.

### 10.4 Required changes before F2 is accepted

1. Make the sandboxed parser helper a binding decision and update F3 to match (RT-1).
2. Run the helper under its own role account by default, sandbox on top; extend S-3 (RT-5).
3. Correct 6.2 to list all core-side byte paths and adopt the non-trapping input rules (RT-2).
4. Extend S-6 to the reserved-header cases and choose the HTTP fallback in advance (RT-3).
5. Specify outbound URL construction from parts with a read-back check (RT-4).
6. Add the RSA import path to S-1 and choose among RT-6's options.
7. Align the process map with F3 and cap helper concurrency (RT-7).

**Final verdict: recommendation survives with required changes.** Swift everywhere (option A) remains the right choice on security grounds, but only with the sandboxed helper made mandatory and reconciled with F3, the helper moved to its own account, the core's remaining byte paths hardened against traps, S-3, S-6 and S-1 extended as above, and the RSA import path resolved.
