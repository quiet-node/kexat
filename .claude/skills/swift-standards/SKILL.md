---
name: swift-standards
description: "Kexat Swift app rules. Use before writing, changing or reviewing Swift code, the Xcode project, entitlements, code-signing settings or any Package.swift in the macOS app (popup UI, Touch ID, Secure Enclave keys): Swift 6 strict concurrency, Apple system frameworks only, the one socket decoder, force unwraps and traps on decoded data, Logger and .private, secret lifetime in a screen, popup text, DocC comments."
---

# Swift standards

## Overview

The rules that bind the Swift app, each quoted or closely paraphrased from the record that sets it. The record wins over this file; never restate a rule more loosely than its source. The Rust core is bound by sections 7.1 to 7.4 of AGENTS.md and the `rust-standards` skill. Secrets, guards, claims and review classes are in the `kexat-security` skill.

"Section 7.5 binds the Swift app." (AGENTS.md section 7 intro)

## When to Use

- Before writing or changing a `.swift` file, the Xcode project, an entitlements file, a code-signing setting or a package manifest of the app. Entitlements files and code-signing settings in `app/` and `Packaging/` derive S3 (ADR 0047 item 2): a cryptography decision, and maintainer approval in the cases of the merge rule of AGENTS.md section 8; any mismatch between the declared and the derived class is a blocker.
- When reviewing a change that does any of that.
- When a popup, a screen that shows a secret, the Touch ID flow or a read from the local socket is touched.
- Not for Rust (use `rust-standards`).

## Process

1. Find the rule groups below that the change touches.
2. Write the code against them. Short patterns are in [examples.md](examples.md); they are illustrative, not compiled.
3. Before committing, and when reviewing, walk [checklist.md](checklist.md) by reading the changed code.
4. If the app needs to do more than the rules allow (policy, parsing, storage, a new dependency), stop and use the `adr-flow` skill.

### What the app is for (AGENTS.md 7.5)

- "The app is small: popup UI, Touch ID and the Secure Enclave keys. Logic belongs in the Rust core; do not add policy, parsing or storage to the app without an ADR." (7.5)
- "The core never holds Secure Enclave keys; the app does (daemons cannot use the data protection keychain). The app and the core talk only over the local Unix socket with peer checks; no FFI between them and no XPC (ADR 0044)." (section 3 rule 9)

### Language and frameworks (7.5, section 3 rule 5)

- "Swift 6 language mode with strict concurrency checking. Apple system frameworks only (section 3 rule 5). CryptoKit is used only for the Secure Enclave keys." (7.5)
- "The Swift app uses Apple system frameworks only: no third-party Swift packages, SwiftPM plugins or macros. Sparkle is not allowed (ADR 0041)." (section 3 rule 5)
- "No third-party build-time code. No build scripts that fetch code and no package postinstall hooks. No generated code from outside this repo, except as ADR 0044 allows: a package on the allowlist may contain source files that a program wrote, when the review record of that exact version names each such file that a build of Kexat compiles, what wrote it and what was checked (amendment of 2026-12-30, which holds the full conditions); exception 1 of the amendment of 2026-12-25 covers two experiments only and never the product." (section 3 rule 5)
- Cryptography: CryptoKit "in the Swift app for the Secure Enclave keys only" (section 3 rule 1). Never invent a primitive, a mode, a KDF, a padding scheme or a MAC construction.
- "Test installs use the test identity ... Never sign a test build with an Apple Development identity on a Mac that holds a production vault (F1 RT-5)." (section 4, standing rules)

### Decoding what the socket sends (7.5)

- "Everything the app reads from the socket is decoded by one decoder with a size cap and a typed error. No force unwraps (`!`), `try!`, `as!`, `fatalError` or `precondition` on decoded data." (7.5)
- Everything read from the socket, and any text an agent supplied, is hostile input: "Anything agent-reachable is hostile (section 7)" and "Fail closed on hostile input." (section 3 rule 8). The reasoning of 7.3 (checked arithmetic, caps before allocating, reject do not repair) applies to the decoder's logic even though 7.3 is written for the Rust core.

### Secrets in the app (7.5)

- "The app holds secret values only while a screen the owner opened needs them and clears them when the screen closes." (7.5)
- "No `print`, `NSLog`, `dump` or `debugPrint` of secret-bearing values; use `Logger` with `.private`." (7.5)
- "Never copy a secret into a log row, audit entry, diagnostic export, error message, popup text, file name, notification, pasteboard (except an owner-requested copy with a timed clear) or crash annotation." (7.2, written for the whole product)
- "Hardened runtime on; no `get-task-allow` in any release entitlement." (7.2)
- "No 'test mode', 'trust anything' or 'skip Touch ID' path may exist in any release binary (ADR 0036)." (section 3 rule 3)

### Popups (7.5)

- "Popups follow the popup text rules (section 3 rule 3): a fixed template, trusted fields first, agent-supplied text kept separate." (7.5)
- The popup text rules are on the guard list that must never be weakened: "Do not loosen, bypass, stub, flag off, widen or add an exception to: ... popup text rules ..." (section 3 rule 3). "Other code that carries a guard of section 3 rule 3 derives at least S2; in review it is covered by Keel's security reviewer and by its correctness reviewer, which checks breaks of section 3 rule 3 (ADR 0047 amendment of 2026-12-20)." (section 8)

### Documentation (engineering standard, harness guidance)

- DocC comments (`///`) on every public and internal declaration that another file uses, with `- Parameter`, `- Returns` and `- Throws` where they apply. Comments explain why and cite the ADR or SA section for a non-obvious rule (AGENTS.md 7.4, applied here by the same reasoning).
- No dead code and no commented-out code (AGENTS.md 7.4).

## Common Rationalizations

| Thought | Answer |
|---|---|
| "A force unwrap is safe, the core always sends this field." | 7.5: no `!`, `try!`, `as!`, `fatalError` or `precondition` on decoded data. Anything agent-reachable is hostile. |
| "A small Swift package saves an hour." | Section 3 rule 5: Apple system frameworks only; no third-party Swift packages, plugins or macros. |
| "The app can check the policy itself, it is one `if`." | 7.5: no policy, parsing or storage in the app without an ADR. |
| "I will log the value once to debug the popup." | 7.5: no `print`, `NSLog`, `dump` or `debugPrint` of secret-bearing values; use `Logger` with `.private`. 7.2: never copy a secret into a log row. |
| "Keep the value in the view model until the app closes." | 7.5: only while the screen the owner opened needs it; clear on close. |
| "The agent's text is just a string in the popup." | 7.5: fixed template, trusted fields first, agent-supplied text kept separate. |
| "A debug flag to skip Touch ID will speed up testing." | Section 3 rule 3 and ADR 0036: no such path may exist in a release binary. Test seams live in the test bundle. |

## Red Flags

- `!` on an optional, `try!`, `as!`, `fatalError(` or `precondition(` anywhere the value came from the socket.
- An `import` of anything other than an Apple system framework; a `Package.swift` dependency; a `.package(` line; a build phase script that downloads.
- `CryptoKit` used for anything other than the Secure Enclave keys.
- `print(`, `NSLog(`, `dump(` or `debugPrint(` near a secret-bearing value; a `Logger` call with a secret interpolated without `.private`.
- A secret held in a long-lived property, singleton, cache or `UserDefaults`.
- A second place that decodes socket bytes.
- A popup that interleaves agent-supplied text with the fixed template.
- Policy, parsing or storage logic in a view or a model.

## Verification

- The build commands are TBD until M1 (AGENTS.md section 4): "Do not invent or guess commands". Until then walk [checklist.md](checklist.md) by reading the code.
- When section 4 names the commands, use the fast check (it includes the Swift app build) and targeted tests while developing; full suites and release builds belong to hardening (section 4, standing rules).
- Touch ID and Secure Enclave behaviour is tier T3: "the project's Mac, separate test account, person present; Touch ID in a VM is UNVERIFIED and not relied on" (section 4).
- Every question in [checklist.md](checklist.md) is answered by reading the changed code. An empty search proves nothing.
