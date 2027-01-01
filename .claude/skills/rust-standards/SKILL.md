---
name: rust-standards
description: "Kexat Rust coding rules. Use before writing, changing or reviewing Rust code, Cargo.toml or a Rust test in the vault (kexatd), the kexat CLI and MCP server, the SSH agent, kexat-parse, the courier or the bridge host: unsafe and FFI, unwrap and panics on hostile input, checked arithmetic, size caps and decoders, the clock, error types, crate allowlist, rustdoc, domain types, dead code."
---

# Rust standards

## Overview

The rules that bind Rust code in this repository, each quoted or closely paraphrased from the record that sets it. The record wins over this file: when a rule here looks wrong or too strict, read the cited text and follow it, and never restate a rule more loosely than its source. Secrets, guards, claims and review classes are in the `kexat-security` skill; read it too when the code touches any of them.

Which code these rules bind: "Sections 7.1 to 7.4 bind the Rust core: `kexatd`, `kexat`, the SSH agent, `kexat-parse`, the courier, the native messaging host (bridge host) and every library crate they use." (AGENTS.md section 7 intro) The Swift app is bound by section 7.5; see the `swift-standards` skill.

## When to Use

- Before writing or changing a `.rs` file, a `Cargo.toml`, a build script or a Rust test.
- When reviewing a change that does any of that.
- When the code decodes bytes from outside (a socket, a file, a helper reply, a backup, an import): the hostile-input group applies in full.
- Not for the Swift app (use `swift-standards`).

## Process

1. Find the rule groups below that the change touches.
2. Write the code against them. Short patterns are in [examples.md](examples.md); they are illustrative, not compiled.
3. Before committing, and when reviewing, walk [checklist.md](checklist.md) by reading the changed code.
4. If the code needs to differ from a rule, stop and use the `adr-flow` skill. Do not "fix it quietly" in code (AGENTS.md section 3 rule 2).

### Structure and unsafe (AGENTS.md 7.1)

- "`unsafe` code and FFI are confined to one small reviewed crate (secret buffer locking, the core dump limit, sandbox entry, the read of a peer's user id, the read of the clock, the peer audit-token read, the code-signature check, the read of the access control list of an open file or folder with its release, the read of the own user id, the hidden input of `kexat add`, the one checked call that starts SQLite, in a release only in the core, and, for one test program only and never in a release, the call that sets the memory allocator of SQLite; ADR 0044). Every other crate forbids `unsafe` code. A second `unsafe` or FFI site needs an ADR." (7.1)
- "Pure logic (policy, check order, statement encoding, key hierarchy, backup format, log chain, helper protocol, parsers) in Rust crates with no platform-specific code. Platform code behind the narrow seams in SA section 12." (7.1)
- "All time reads go through the one clock interface (`mach_continuous_time` in release). Do not read system clocks directly for expiry logic." (7.1)
- "Every external boundary (the local socket, files, helper replies) has one decoder with a size cap, a depth cap and a defined error type." (7.1)
- "Pure logic lives in Rust crates with no platform-specific code so T1 runs on Linux and macOS without an Apple Developer team (SA 3.13)." (AGENTS.md section 4, standing rules)

### Hostile input and non-panicking parsing (AGENTS.md 7.3)

"Treat every byte that an agent, a remote server, a file from disk, a backup, an import, the helper or a peer process can influence as hostile. This includes helper replies read by the core (ADR 0004, ADR 0005)." (7.3)

- "**No panics** on anything derived from hostile input: no `unwrap`, `expect`, `panic!`, `unreachable!`, `todo!`, `unimplemented!` or `assert!` that can fire in release. A panic in the core is a vault-wide denial of service." (7.3)
- "**Checked operations are required** on lengths, counts and offsets from input: use `checked_*` arithmetic (release builds can wrap silently on overflow), `try_from` for integer conversions instead of `as` casts, and `get` with explicit bounds checks instead of indexing or slicing by an input-derived value." (7.3)
- "**Cap everything before allocating:** total bytes, nesting depth, element counts, string lengths, loop iterations, decompression ratio. Reject over-cap input with a typed error." (7.3)
- "**Return typed errors; never panic instead.** Parsers are total functions: every input yields a value or a defined error, with no crash and no unbounded time or memory." (7.3)
- "Reject, do not repair: refuse non-canonical encodings, duplicate keys, trailing bytes, unknown critical fields, non-identity content encodings, and invalid UTF-8 where text is required." (7.3)
- "Hand-written parsers of agent- or upstream-supplied structured data run in the parser helper, never in the core (ADR 0004 amendment, DP-1). TLS and HTTP framing never run in the core: they run in the courier (ADR 0050), whose HTTP and TLS client is not settled: ADR 0057 proposes one, and that ADR is only Proposed (ADR 0020). Before adding any other parser to the core, ask." (7.3)
- "Every parser has a corpus including hostile cases and joins the 24-hour cargo-fuzz gate (`F2/S-1`) with zero core, zero helper, zero courier and zero bridge host crashes." (7.3)
- "Refusals that PD-10 requires to be indistinguishable keep fixed-length replies and constant-shape log entries; do not add distinguishing text, timing or side effects." (7.3)

### Other rules (AGENTS.md 7.4)

- "Concurrency: no shared mutable state without a lock or a single owning thread (the actor; ADR 0055); the accept thread does nothing that can block on a peer: it blocks only in `accept()`, makes no other blocking call, and hands each connection off (ADR 0055); every socket call has a total deadline measured on the clock interface and a `vault_unavailable` path." (7.4)
- "Errors: a closed set of typed error codes; no secret or path leaks in descriptions; the error text shown to agents comes from a fixed table." (7.4)
- "Storage and crashes: follow the generation-directory and two-phase commit rules (SA 5.3); never write vault state outside them. Migration is forward-only and staged." (7.4)
- "Comments explain why and cite the ADR or SA section for any non-obvious rule. No dead code, no commented-out code, no TODO without an issue reference." (7.4)
- "Dependencies: none added without section 3 rule 5. Do not vendor or copy code with an unknown licence." (7.4)

### Crates and build-time code (AGENTS.md section 3 rule 5)

- "No third-party build-time code. No build scripts that fetch code and no package postinstall hooks. No generated code from outside this repo, except as ADR 0044 allows: a package on the allowlist may contain source files that a program wrote, when the review record of that exact version names each such file that a build of Kexat compiles, what wrote it and what was checked (amendment of 2026-12-30, which holds the full conditions); exception 1 of the amendment of 2026-12-25 covers two experiments only and never the product. The proc macros and `build.rs` of every dependency are audited."
- "Third-party runtime crates come only from the allowlist in ADR 0044 (the cryptography set of ADR 0045, rusqlite with bundled SQLCipher, libc), each with a pinned version, written reason, second reviewer and licence check; cargo-deny and cargo-vet run in CI. ... Any other crate (for example an async runtime, an HTTP or TLS client, a CBOR library) needs its own ADR. ADR 0055 decided that there is no async runtime, and ADR 0056 that there is no CBOR library. ... Adding to the allowlist is an ADR."
- Cryptography is bound by section 3 rule 1 (no custom cryptography); see `kexat-security`.
- "Test installs use the test identity ... The `DeviceKeys` software implementation exists only in the separate test bundle. A release build fails if its symbols appear." (AGENTS.md section 4, standing rules)

### Engineering standard (harness guidance, not a quoted AGENTS.md rule)

Harness guidance, no record source: no AGENTS.md or ADR text defines these rules. They never relax a rule above, and "no dead code" is also AGENTS.md 7.4.

- Rustdoc on every public item, with an `# Errors` section on each fallible public function and a `# Safety` section on each `unsafe` function, where they apply.
- Strong domain types instead of bare integers and strings (a length, an id and a count are not interchangeable); enums for states, so an impossible state cannot be built.
- State time and space complexity on hot paths.
- No dead code (AGENTS.md 7.4). No abstraction after one use: introduce it at the second real use, not before.

## Common Rationalizations

| Thought | Answer |
|---|---|
| "This `unwrap` cannot fail." | If anything an agent, server, file or peer can influence reaches it, it can fire. 7.3 bans it; return a typed error. |
| "`as u32` is fine, the value is small." | 7.3: `try_from` for integer conversions instead of `as` casts. |
| "Indexing is quicker than `get`." | 7.3: `get` with explicit bounds checks instead of indexing or slicing by an input-derived value. |
| "I will cap the size after parsing." | 7.3: cap before allocating. |
| "The input is almost canonical, I will normalise it." | 7.3: reject, do not repair. |
| "A tiny `unsafe` block is simplest here." | 7.1: one reviewed crate holds `unsafe` and FFI; a second site needs an ADR. |
| "I will read `SystemTime` for this expiry." | 7.1: all time reads go through the one clock interface. |
| "This crate is well known, adding it is fine." | Section 3 rule 5: any crate off the ADR 0044 allowlist needs its own ADR. |
| "I will add a `TODO` for the cap." | 7.4: no TODO without an issue reference; 7.3: the cap is required before allocating, not later. |
| "A helper trait for this one call will be neater." | Engineering standard: no abstraction after one use. |

## Red Flags

- `unwrap(`, `expect(`, `panic!`, `unreachable!`, `todo!`, `unimplemented!` or a release-reachable `assert!` on a path that input can reach.
- `as` between integer types on a value from input; `a + b` or `a * b` on input-derived lengths; `buf[i]` or `buf[a..b]` with an input-derived index.
- `Vec::with_capacity(n)` or `vec![0; n]` with `n` from input before a cap check.
- A parser that "fixes" input instead of refusing it, or that has no corpus.
- `unsafe` or an `extern` block outside the one reviewed crate; a missing `#![forbid(unsafe_code)]` in another crate.
- `std::time::SystemTime::now()` or `Instant::now()` anywhere outside the one clock interface (expiry logic is the main case).
- A new entry in a `[dependencies]` table, a `build.rs`, or a proc macro that is not in the ADR 0044 allowlist.
- `println!`, `eprintln!`, `print!`, `dbg!` in the core, or `{:?}` on anything that may hold a secret.
- A change to `clippy.toml`, `rust-toolchain.toml`, `.cargo/`, `deny.toml` or `supply-chain/`: these are harness paths (AGENTS.md section 12), never bundled with code.
- A change to the `[workspace.lints]` or `[profile]` table of the root `Cargo.toml`: a test accepts listed values only, and AGENTS.md section 12 gives the order of the pull requests. A lowered level needs the approval that the merge rule of section 8 names.
- A test newly ignored or disabled, or a file shrunk or deleted under `tests/`, `fuzz/`, `Fixtures/compat/` or `Vectors/`.
- A public item with no rustdoc; a fallible public function with no `# Errors`.

## Verification

- Run the Rust checks that AGENTS.md section 4 names. While developing, use the fast check and targeted tests; full suites, coverage and release builds belong to the hardening phase after the owner of the change confirms it works (AGENTS.md section 4, standing rules).
- Test-first list: "security-sensitive and data-loss code gets its failing tests, vectors or fuzz harness before the code. If you are unsure whether code is on the list, treat it as test-first. No silent exceptions to coverage or test rules; any exception is written and justified in the pull request (PD-54)." (AGENTS.md section 4, TESTING_STRATEGY section 1)
- Gate evidence (AGENTS.md section 8, merge rule; ADR 0047, amendment "merges by the CTO session"): maintainer approval is required "for any change that loosens a gate: one that deletes, disables, skips or weakens a check, a test, a hook, a required status check, a ruleset or a CODEOWNERS entry, shrinks a corpus, a fixture or a vector (deleting or shrinking a file under `fuzz/`, `Fixtures/compat/`, `Vectors/` or `tests/`, or disabling or ignoring a test, included), or lowers a path class". "Adding corpus files, fixtures or tests needs no maintainer approval."
- Every question in [checklist.md](checklist.md) is answered by reading the changed code. A search only points at code to read; an empty result proves nothing.
