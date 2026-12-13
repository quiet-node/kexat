# Swift standards checklist

Walk this list before a commit and in a review. It passes only when each question is answered by reading the changed code. A search is a lead, never a proof. Rules are in [SKILL.md](SKILL.md); citations are to [AGENTS.md](../../../AGENTS.md).

## Scope (7.5, section 3 rule 9)

- Is the change limited to popup UI, Touch ID and the Secure Enclave keys, with no policy, parsing or storage added to the app?
- Does the app talk to the core only over the local Unix socket, with no FFI and no XPC?
- Does the app hold Secure Enclave keys and the core none?

## Language and dependencies (7.5, section 3 rule 5)

- Is the target in Swift 6 language mode with strict concurrency checking, and does it build without disabling either?
- Does every `import` name an Apple system framework? Is there no third-party Swift package, SwiftPM plugin or macro, and no Sparkle?
- Is CryptoKit used only for the Secure Enclave keys?
- Is there no build script or generated code fetched from outside this repository?

## Decoding (7.5)

- Is everything read from the socket decoded by one decoder with a size cap and a typed error?
- Is there no `!`, `try!`, `as!`, `fatalError` or `precondition` on decoded data?
- Does the decoder refuse over-cap, truncated, non-canonical and trailing-byte input with a typed error instead of repairing it?

## Secrets (7.5, 7.2)

- Is each secret value held only while the screen the owner opened needs it, and cleared when that screen closes?
- Is there no `print`, `NSLog`, `dump` or `debugPrint` of a secret-bearing value, and does every `Logger` call that may touch one use `.private`?
- Does no secret reach a log row, audit entry, diagnostic export, error message, popup text, file name, notification, the pasteboard (except an owner-requested copy with a timed clear) or a crash annotation?
- Is there no `get-task-allow` in any release entitlement, and hardened runtime on?
- Is there no "test mode", "trust anything" or "skip Touch ID" path in a release binary?

## Popups (7.5, section 3 rule 3)

- Does each popup follow a fixed template, with trusted fields first and agent-supplied text kept separate?
- Does the change leave the popup text rules, the approval statement and the Touch ID binding unweakened?

## Documentation and tidiness

- Does each declaration another file uses carry a DocC comment, with comments that explain why and cite the ADR or SA section where the rule is not obvious?
- Is there no dead code and no commented-out code?

## Hand-off

- Does the change touch a guard, a log, an error text, a popup or a claim? If yes, walk the `kexat-security` checklist too, and the PR description answers the section 8 checklist.
- Does the change need to differ from a decision? If yes, stop and use `adr-flow`.
