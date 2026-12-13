# Swift standards examples

All snippets are illustrative, not compiled. Type names and message shapes are placeholders; the real ones are set by the code that follows M1. Test values are throwaway generated markers, never a real secret. Rules are in [SKILL.md](SKILL.md).

## One decoder, a size cap, a typed error, no traps (7.5)

```swift
// illustrative, not compiled
import Foundation

/// Why a socket message was refused.
enum DecodeError: Error {
    case tooLarge
    case truncated
    case malformed
}

/// The only place the app turns socket bytes into a message.
///
/// - Parameter data: Bytes read from the local socket. Treated as hostile.
/// - Returns: The decoded message.
/// - Throws: ``DecodeError`` for any input that is over the cap or not well formed.
func decodeMessage(_ data: Data) throws -> PopupMessage {
    let maxBytes = 16 * 1024
    guard data.count <= maxBytes else { throw DecodeError.tooLarge }
    guard let text = String(data: data, encoding: .utf8) else { throw DecodeError.malformed }
    // ... one parse path; every failure throws DecodeError, never traps.
    return try PopupMessage(parsing: text)
}
```

Wrong: `try! JSONDecoder().decode(...)`, `message.title!`, `data[0]` without a count check, `fatalError("unexpected")`.

## Logging without a secret (7.5)

```swift
// illustrative, not compiled
import OSLog

private let log = Logger(subsystem: "example.app", category: "popup")

func didClose(requestCount: Int) {
    log.info("popup closed, requests: \(requestCount)")
}
```

A count is not secret-bearing. A secret value is never copied into a log (7.2). A value that may be secret-bearing is never printed, and any `Logger` use that touches one uses `.private` (7.5).

## A screen holds a secret only while it is open (7.5)

```swift
// illustrative, not compiled
@MainActor
final class SecretScreenModel {
    private var shown: SecretBytes?

    func open(_ value: SecretBytes) { shown = value }

    /// Clears the value the moment the screen closes.
    func close() { shown = nil }
}
```

`SecretBytes` stands for whatever wiped-on-release holder the app uses; the value never goes into a cache, a singleton or `UserDefaults`.

## A popup keeps trusted and agent text apart (7.5)

```swift
// illustrative, not compiled
struct PopupContent {
    // Trusted fields come from the vault, first.
    let trustedTitle: String
    let trustedGuardLevel: String
    // Agent-supplied text is separate, and shown as agent text.
    let agentSuppliedNote: String
}
```

The view renders the fixed template with the trusted fields first, then the agent text in its own clearly separate area. The agent text never goes into the template string.

## Apple frameworks only (section 3 rule 5)

Right: `import SwiftUI`, `import AppKit`, `import LocalAuthentication`, `import OSLog`, and `import CryptoKit` in the Secure Enclave key code only.

Wrong: any `.package(url: ...)` entry, any Swift macro package, Sparkle, or a build phase that downloads code.

## A secret value in a test is a marked throwaway (AGENTS.md section 3 rule 4)

```swift
// illustrative, not compiled
let throwawayTestValue = "THROWAWAY-GENERATED-0001"
```

Never a real credential, never a value that looks like one from a real service.
