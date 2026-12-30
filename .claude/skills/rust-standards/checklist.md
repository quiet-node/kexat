# Rust standards checklist

Walk this list before a commit and in a review. It passes only when each question is answered by reading the changed code. A search is a lead, never a proof: an empty result proves nothing, and a hit is not a verdict until read. Rules are in [SKILL.md](SKILL.md); citations are to [AGENTS.md](../../../AGENTS.md).

## Structure (7.1)

- Is `unsafe` or FFI absent from every crate except the one small reviewed crate, and does every other crate forbid `unsafe` code?
- Is pure logic free of platform-specific code, with platform code behind the SA section 12 seams?
- Does every time read go through the one clock interface (expiry logic is the main case), with no direct system clock read?
- Does every external boundary the change touches have one decoder with a size cap, a depth cap and a defined error type?

## Hostile input (7.3)

- Is every byte that an agent, server, file, backup, import, helper or peer can influence treated as hostile?
- Is there no `unwrap`, `expect`, `panic!`, `unreachable!`, `todo!`, `unimplemented!` or release-reachable `assert!` on a path derived from that input?
- Is every length, count and offset from input handled with `checked_*` arithmetic, `try_from` (not `as`) and `get` (not indexing or slicing)?
- Is every cap (bytes, depth, element count, string length, loop iterations, decompression ratio) applied before allocating, with a typed error on overflow?
- Does every parser return a value or a defined error for every input, with no unbounded time or memory?
- Does the parser refuse non-canonical encodings, duplicate keys, trailing bytes, unknown critical fields, non-identity content encodings and invalid UTF-8 where text is required, instead of repairing them?
- Does a hand-written parser of agent- or upstream-supplied structured data run in the parser helper, and TLS and HTTP framing in the courier, never in the core?
- Does every new parser have a corpus with hostile cases, joined to the 24-hour fuzz gate (`F2/S-1`)?
- Do refusals that PD-10 requires to be indistinguishable keep fixed-length replies and constant-shape log entries?

## Other rules (7.4)

- Is there no shared mutable state without a lock or a single owning thread (the actor; ADR 0055), does the accept thread block only in `accept()`, make no other blocking call and hand each connection off (ADR 0055), and does every socket call have a total deadline measured on the clock interface and a `vault_unavailable` path?
- Are errors from a closed set of typed codes, with no secret or path in a description and agent-facing text from a fixed table?
- Does vault state get written only under the generation-directory and two-phase commit rules (SA 5.3), with forward-only staged migration?
- Is there no `println!`, `eprintln!`, `print!` or `dbg!` anywhere in the core, and no `{:?}` or other string formatting of a secret-bearing value, with no secret value formatted into a log field?
- Do comments explain why and cite the ADR or SA section for a non-obvious rule, with no commented-out code and no TODO without an issue reference?

## Crates and build code (section 3 rule 5)

- Is every new runtime crate on the ADR 0044 allowlist, with a pinned version, written reason, second reviewer and licence check, and are the proc macros and `build.rs` of every dependency audited? If not on the allowlist, is there an ADR?
- Is there no build script, postinstall hook or generated code that fetches from outside this repo?
- Is there no generated code from outside this repo, apart from source files inside a package on the allowlist? Does the review record of that exact version name each such file that a build of Kexat compiles, what wrote it and what was checked (ADR 0044, amendment of 2026-12-30)?
- Is no code vendored or copied with an unknown licence?

## Engineering standard

- Does every public item carry rustdoc, with `# Errors` on fallible ones and `# Safety` on `unsafe` ones?
- Are domain values typed (not bare integers or strings) and states enums?
- Is the time and space complexity stated on each hot path?
- Is there no dead code, and no abstraction that has only one use?

## Hand-off

- Does the change touch a secret, a guard, a log, an error text or a claim? If yes, walk the `kexat-security` checklist too.
- Does the change need to differ from a decision? If yes, stop and use `adr-flow`.
