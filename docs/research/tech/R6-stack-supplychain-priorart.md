# R6: Language and stack, supply chain, distribution, build versus adopt

**Note (2026-12-09):** the product is named Kexat (PD-56); "the vault" in this record means the product unless it names the vault file or database. The language question (Q1) was decided after this record: the core, CLI, MCP server, SSH agent and parser helper are written in Rust, and a small Swift macOS app holds the popup UI, Touch ID and Secure Enclave keys (PD-50, ADR 0044, which supersedes ADR 0003). The Rust dependency rule and cryptography set are in ADR 0044 and ADR 0045 (PD-51). Sparkle is ruled out (ADR 0041), and the browser extension is out of the first release (PD-48, ADR 0046).

**Author:** research specialist R6. **Date checked for every source below:** 2026-12-06. **Status:** design-phase research. No code written, nothing installed, no experiments run.

**How to read labels.** Each finding has a confidence (high, medium, low) and a status. VERIFIED means I fetched the page itself and the claim is in the page text. UNVERIFIED means it came from memory, from a search-result snippet, or from a page that did not state it. Two Apple pages (the HTML versions of the notarization and TN3137 pages) returned only a title, and the fetch tool filled in from memory. I discarded those answers and cite only the Apple JSON-endpoint versions of those pages, which returned real text.

## 1. Questions

- Q1. Which language for the Kexat core daemon and the CLI: Rust, Swift or Go? Which for the approval app and menu bar UI?
- Q2. How do we ship: Developer ID, notarization, hardened runtime, stapling, Gatekeeper, auto-update, Homebrew, and no pipe-to-shell (PD-24)?
- Q3. What supply-chain controls fit a vault that is itself the highest-value target on the machine, and what do recent incidents teach?
- Q4. Is AGPL-3.0 (PD-28) compatible with the dependencies we are likely to use and with Apple frameworks? What does the CLA require?
- Q5. Should we fork, embed or adopt an existing project (KeePassXC, Bitwarden clients, Vaultwarden, Secretive, a credential-proxy project) instead of building? What exists in late 2026 and how are we different?
- Q6 (added). Do the platform facts about Secure Enclave, keychains and daemons fit the architecture implied by PD-04, PD-23 and PD-26?

## 2. Findings

### 2.1 Platform facts that constrain the language and the architecture

**F-01. Secure Enclave keys are P-256 only and cannot be imported or exported.**
- Evidence: Apple "Protecting keys with the Secure Enclave", JSON endpoint https://developer.apple.com/tutorials/data/documentation/security/protecting-keys-with-the-secure-enclave.json (checked 2026-12-06). It says only NIST P-256 keys, no import, no export, device-bound, `biometryAny` access control available, Macs with Touch ID or M1 and later.
- Consequence: existing ed25519 SSH keys cannot move into the Secure Enclave. This backs PD-15 (Kexat makes new SSH keys). Secure Enclave keys are suitable for the approval signature (PD-23), not for the vault's stored secrets.
- [corrected in verification] "P-256 only" is true for that Security-framework article but no longer for CryptoKit: the CryptoKit `SecureEnclave` namespace also lists `MLKEM768`, `MLKEM1024`, `MLDSA65` and `MLDSA87`, available from macOS 26.0 (https://developer.apple.com/tutorials/data/documentation/cryptokit/secureenclave/mldsa65.json, 2026-12-06). No Ed25519 or Curve25519 type exists in the Secure Enclave, so the SSH conclusion stands. Hardware wording is exact: "a Mac with the Touch Bar and Touch ID or with an M1 or later processor", so Intel Macs without a Touch Bar (including Intel desktops) are excluded.
- Confidence: high. VERIFIED.

**F-02. CryptoKit exposes Secure Enclave through `SecureEnclave.P256`, and newer ML-KEM and ML-DSA variants are listed.**
- Evidence: https://developer.apple.com/tutorials/data/documentation/cryptokit/secureenclave.json (2026-12-06). The page does not say which OS release added the post-quantum types and does not describe `dataRepresentation` or authentication context.
- Confidence: high for P-256 existence, low for details. VERIFIED (P-256), UNVERIFIED (everything else, including whether a CryptoKit Secure Enclave key needs keychain entitlements).
- [corrected in verification] The post-quantum Secure Enclave types are available from macOS 26.0 (MLDSA65 page, 2026-12-06). Apple DTS states that a CryptoKit Secure Enclave key needs no keychain at all: it is created directly and its `dataRepresentation` can be persisted by the caller (https://developer.apple.com/forums/thread/804612?answerId=865384022, DTS, Nov 2025). Whether that blob is bound to the creating app is not documented (section 8, C-1).

**F-03. The data protection keychain, which Touch ID protection and Secure Enclave keys require, is available only in a user login context. A launchd daemon cannot use it.**
- Evidence: Apple TN3137, JSON endpoint https://developer.apple.com/tutorials/data/documentation/technotes/tn3137-on-mac-keychains.json (2026-12-06). The page says the data protection keychain is "User login context only", that biometric protection and Secure Enclave-protected keys need it, and that programs outside a user context such as a launchd daemon must target the file-based keychain, which it calls "on the road to deprecation".
- [corrected in verification] TN3137's statement is about the data protection keychain and is still true. Its implication for the Secure Enclave is out of date: Apple DTS wrote in November 2025 that with CryptoKit "the old answer of 'No, because of the data protection keychain constraint' is no longer valid", that a daemon-created Secure Enclave key "works", but "Is it supported? And I don't have an official answer to that" (https://developer.apple.com/forums/thread/804612?answerId=865384022, checked 2026-12-06). Before first login, creation fails with `errSecInteractionNotAllowed` unless the key uses `kSecAttrAccessibleAlways` (deprecated). Touch ID-gated use still needs a user session. So: the core can probably hold a non-biometric Secure Enclave key, but the design must not depend on undocumented behavior; the Touch ID approval key must stay in the app.
- Consequence: PD-26 runs the Kexat core under its own system account. That core cannot hold or use Touch ID-protected keys or data protection keychain items (it may be able to use a non-biometric CryptoKit Secure Enclave key, undocumented, see correction above). The PD-23 approval key must live in the approval app in the owner's login session. The core stores only the matching public key and verifies signatures. This is compatible with PD-23 (the core checks the signature) but it is the architecture, and it must be designed on purpose. Unlock after restart (PD-04) then needs the approval app to release key material to the core after Touch ID. See section 5, risk S-1.
- Confidence: high. VERIFIED.

**F-04. Restricted entitlements such as `keychain-access-groups` must be authorized by a provisioning profile, and a command-line tool or daemon needs an app-like bundle to embed one.**
- Evidence: TN3137 JSON above (profile requirement, "not for command-line tools"); Apple "Signing a daemon with a restricted entitlement", https://developer.apple.com/tutorials/data/documentation/xcode/signing-a-daemon-with-a-restricted-entitlement.json (2026-12-06), which describes wrapping the daemon in an app-like bundle with `embedded.provisionprofile`. That page does not discuss Developer ID distribution.
- Consequence: anything that needs restricted entitlements ties the build to an Apple Developer team and its provisioning profiles. Contributors and people who build from source cannot produce a build that holds the same entitlements. Whether Developer ID builds can use `keychain-access-groups` through a profile is not stated on these pages and needs a test (section 6, T-4).
- Confidence: high for the profile requirement, low for the Developer ID case. VERIFIED / UNVERIFIED as stated.
- [corrected in verification] The Developer ID case is answered by Apple DTS (May 2026): "the data protection keychain _is_ available to directly distributed programs that use Developer ID signing", the access "must be authorised by a provisioning profile", and keychain access groups "must be prefixed by your Team ID", so items can be shared only with programs from the same team (https://developer.apple.com/forums/thread/826107?answerId=887712022, 2026-12-06). Developer Account Help's capability table is the primary reference, but its checkmarks did not survive text extraction (https://developer.apple.com/help/account/reference/supported-capabilities-macos), so T-4 still confirms it on hardware.

**F-05. `SMAppService` registers helper executables inside the app bundle as login items, launch agents or launch daemons, subject to user approval in System Settings.**
- Evidence: https://developer.apple.com/tutorials/data/documentation/servicemanagement/smappservice.json (2026-12-06): macOS 13 and later, replaces `SMJobBless`, `register()` makes the service eligible "subject to user approval". [corrected in verification] The page marks `SMJobBless` deprecated but does not itself say `SMAppService` replaces it; it says `register` and `unregister` "provide a replacement for installing property lists in `/Library/LaunchDaemons`".
- Consequence: this is the mechanism behind PD-14 step 2. The page does not say how a dedicated account is created. A daemon plist can name a user, but the account must already exist (UNVERIFIED), and creating it needs privileged code, probably a signed installer package script. See T-1.
- Confidence: high for the API, low for the account question. VERIFIED / UNVERIFIED.

**F-06. Rust tier support: aarch64 and x86_64 Linux and Windows MSVC are Tier 1 and `aarch64-apple-darwin` is Tier 1; `x86_64-apple-darwin` is Tier 2.**
- Evidence: https://doc.rust-lang.org/rustc/platform-support.html (2026-12-06).
- Confidence: high. VERIFIED.

**F-07. Swift supports macOS, Linux (Ubuntu, Debian, Fedora, Amazon Linux, UBI) and Windows as hosts, plus Android, WebAssembly and a static Linux SDK as targets. Swift Crypto mirrors the part of CryptoKit that needs no special hardware, re-exports CryptoKit on Apple platforms, and uses vendored BoringSSL elsewhere.**
- Evidence: https://www.swift.org/platform-support/ and https://github.com/apple/swift-crypto (2026-12-06). Swift Crypto is Apache-2.0. Its README does not mention Secure Enclave.
- Consequence: a Swift core does not block Linux or Windows for the portable parts. The platform-specific parts (Touch ID, Secure Enclave, XPC, `SMAppService`) would need replacements on any other OS in any language.
- Confidence: high. VERIFIED.

**F-08. Rust bindings to Apple frameworks exist but I could not confirm their maturity for the parts we need.**
- Evidence: `security-framework` 3.7.0 covers keychain items, keys, access control and trust, but the docs page does not mention Secure Enclave or LAContext (https://docs.rs/security-framework/latest/security_framework/). `objc2-local-authentication` exposes LAContext, LAPrivateKey and LAPublicKey features, latest version seen 0.3.2 (search snippet only, https://lib.rs/crates/objc2-local-authentication). A safe wrapper crate states that some access-control evaluation is exposed only as raw unsafe functions (search snippet only).
- Consequence: a Rust core or app would call Apple security APIs through unsafe bindings or thin wrappers with a smaller review base than Apple's own Swift APIs.
- Confidence: medium. Partly VERIFIED (docs.rs), partly UNVERIFIED (snippets).

**F-09. `zeroize` gives no guarantee against stray copies.**
- Evidence: https://docs.rs/zeroize/latest/zeroize/ (2026-12-06): version 1.9.2; moves can create copies; stack spills may leave copies; reallocation may leave uncleared copies; `mlock` and `mprotect` are out of scope; microarchitectural leaks are out of scope.
- Consequence: Rust is not a memory-hygiene answer by itself. I found no primary source on Swift's equivalent behavior, so I make no claim about Swift. Both languages need a documented, tested handling of secret buffers.
- Confidence: high for zeroize limits. VERIFIED. Swift behavior: UNVERIFIED.

### 2.2 Distribution

**F-10. Notarization requirements.**
- Evidence: https://developer.apple.com/tutorials/data/documentation/security/notarizing-macos-software-before-distribution.json (2026-12-06): Developer ID certificate (not Mac Distribution, ad hoc or development), Hardened Runtime for apps and command-line targets, secure timestamp, no `com.apple.security.get-task-allow`. Ticket can be stapled; Gatekeeper finds the ticket on first install or run. Notarization "isn't App Review".
- [corrected in verification] The page does name the tools: "The `notarytool` and `stapler` command-line tools (included with Xcode)", and says the notary service stopped accepting `altool` uploads on 2023-11-01; non-app targets use `notarytool` directly.
- Not on the page: the exact `notarytool` and `stapler` command forms (Apple says Xcode tools handle them), what Gatekeeper does offline without a staple, and the annual Developer Program fee. Those are UNVERIFIED here.
- Confidence: high. VERIFIED (requirements), UNVERIFIED (offline behavior, fee).

**F-11. Sparkle 2 signs updates with EdDSA (ed25519); `SUPublicEDKey` goes in `Info.plist`; keep signing keys away from the machine that hosts the product; serve updates over HTTPS; optional signed feeds via `SURequireSignedFeed`.**
- Evidence: https://sparkle-project.org/documentation/ (2026-12-06).
- Confidence: high. VERIFIED.

**F-12. Sparkle has had real vulnerabilities, including one that bypassed signature checks.** [corrected in verification] The only verified advisory cited here (GHSA-g3hp) states installed-code integrity is not affected; the "bypassed signature checks" wording rests on the unverified CVE-2025-0509 snippet. The advisory list has grown well past 2.9.2, see the correction below.
- Evidence: GHSA-g3hp-f6mg-559v (CVE-2026-47122): the installer's XPC listener stops validating connections after stage 1, so any local process can inject forged appcast item data; UI spoofing only, installed-code integrity unaffected; fixed in 2.9.2, CVSS 4.2 (https://github.com/sparkle-project/Sparkle/security/advisories/GHSA-g3hp-f6mg-559v, 2026-12-06, VERIFIED). CVE-2026-47121 (delta file symlink traversal, 2.x up to 2.9.1, fix version inferred as 2.9.2) and CVE-2025-0509 (an attacker could replace an existing signed update with another payload, before 2.6.4) come from search snippets only (OSV and NVD listings).
- Consequence: pin Sparkle at 2.9.2 or later, track its advisories, and treat the updater as attack surface.
- Confidence: high for GHSA-g3hp, medium for the other two. VERIFIED / UNVERIFIED as stated.
- [corrected in verification] 2.9.2 is not a safe floor. The Sparkle advisory list (https://github.com/sparkle-project/Sparkle/security/advisories, 2026-12-06) shows five other advisories, all published on or after the 2.9.2 fix: GHSA-hg88-v3cw-3qrh (delta symlink traversal, Moderate, 2026-05-19); GHSA-gmj2-gq3j-vqmj (incomplete fix of CVE-2026-47121, Moderate, 2026-08-02); GHSA-3x7w-j75x-ppq5 ("Local privilege escalation when the installer runs in the system domain", High, CVSS 7.0, affects <= 2.9.5, fixed 2.9.6, 2026-08-17); GHSA-4v99-qgq9-6pxp (root-privileged cleanup follows a symlink in the console user's home, High, CVSS 7.8, 2.2.0 to 2.9.5, fixed 2.9.6, 2026-08-17); and GHSA-gcjm-h3jh-p2vc (older signed `.pkg` replayed as an update, downgrade to an exploitable version, affects "All", fix "2.11 (and follow mitigations section)", Moderate, 2026-11-17). Latest stable is 2.10.1; 2.11.0-beta.1 is a pre-release (https://github.com/sparkle-project/Sparkle/releases, 2026-12-06). The two High advisories need only a process running as the logged-in console user while the installer runs as root, which is exactly an agent on the owner's account during an update of a bundle containing a system daemon.

**F-13. Homebrew requires casks to pass Gatekeeper checks. Unsigned casks have been disabled.**
- Evidence: https://docs.brew.sh/Acceptable-Casks (2026-12-06): Gatekeeper-assessable artifacts "must pass Homebrew's Gatekeeper checks and must not require System Integrity Protection or Gatekeeper to be disabled or bypassed". Homebrew cask issue 248381 carries "cask disabled" and "unsigned" labels (fetched, but the page did not state a date policy). A 2026-09-01 disable date and the 5.0.0 notarization claim come from secondary sources only.
- Consequence: a signed and notarized app is eligible. Casks also need notability. See F-14 and R-7 for the PD-24 conflict.
- Confidence: medium. Partly VERIFIED.

**F-14. Pipe-to-shell and Gatekeeper.**
- Claim: files fetched by `curl` carry no quarantine attribute, so Gatekeeper does not assess them; browser downloads do get one. This is the technical reason PD-24 is right to require a browser download.
- Evidence: none fetched. This is from memory and also means any process the agent runs can fetch and run code without a Gatekeeper prompt.
- Confidence: medium. UNVERIFIED (test T-6 confirms).
- [corrected in verification] Now sourced: Apple DTS (Quinn) wrote "Most Unix-y tools don't quarantine their downloads, including curl and scp" and "Gatekeeper usually only kicks in the app is quarantined" (https://developer.apple.com/forums/thread/666452, posted November 2020, checked 2026-12-06). Note Apple's hedge "usually" and the age of the post. Confidence medium-high; T-6 still confirms on macOS 27.

### 2.3 Supply chain

**F-15. xz-utils backdoor (CVE-2024-3094, disclosed 2024-03-29).**
- Evidence: Andres Freund's oss-security post https://www.openwall.com/lists/oss-security/2024/03/29/4 (2026-12-06). One part of the backdoor existed only in release tarballs (5.6.0, 5.6.1) via a modified `m4/build-to-host.m4` and was absent from git and from GitHub's auto-generated archives; the bulk was hidden in obfuscated test files in git.
- Lessons: build releases from a tagged git commit in CI, never ship a tarball with generated files that are not in git; binary test fixtures are an attack surface; a long-term social-engineering takeover of a small project is a real threat. For us: few maintainers, two-person review on release changes.
- Confidence: high. VERIFIED.

**F-16. Nx "s1ngularity" (2025-08-26).**
- Evidence: Nx advisory https://github.com/nrwl/nx/security/advisories/GHSA-cxm3-wv7p-598c (2026-12-06): a GitHub Actions workflow using `pull_request_target` had a bash injection through the PR title; it exposed the npm publish token; malicious versions were published 2025-08-26 and removed about two hours later. A postinstall script collected credentials from the filesystem and published them to repositories in the victim's account. The Nx Console extension could trigger it by installing the latest `nx`. The advisory does not mention AI tools. Socket and Snyk report that the script invoked installed AI CLIs (Claude, Gemini, Amazon Q) with permission-bypass flags to find secrets (https://socket.dev/blog/nx-packages-compromised, https://snyk.io/blog/weaponizing-ai-coding-agents-for-malware-in-the-nx-malicious-package, search snippets only). A 2026-05-28 CISA alert on Nx Console and GitHub repositories exists but returned 403, so its content is UNVERIFIED.
- [corrected in verification] Timing: the first malicious `nx` versions appeared at 6:32 PM EDT on 2025-08-26 and were removed "as of 10:44 PM EDT", about four hours, not two; `@nx/key` and `@nx/enterprise-cloud` versions stayed until 6:20 AM EDT on 2025-08-27. The advisory does mention "AI agents" as an install path and its appendix contains the payload's "file-search agent" prompt; it does not name Claude, Gemini or Q (GHSA-cxm3-wv7p-598c, 2026-12-06).
- Lessons: no `pull_request_target` with secrets in our CI; release tokens only in protected environments; malware now uses the victim's own AI agents to hunt for secrets, which is exactly the threat this product exists for, and it also targets our developers' machines.
- Confidence: high for the advisory facts, medium for the AI-CLI detail. Mixed.

**F-17. Shai-Hulud npm worm (2025-09).**
- Evidence: CISA alert page 2025-09-23 returned 403 on direct fetch; a search snippet from cisa.gov says over 500 packages, harvested credentials uploaded to public GitHub repositories named Shai-Hulud, and the worm used stolen tokens to publish tainted versions of other packages (https://www.cisa.gov/news-events/alerts/2025/09/23/widespread-supply-chain-compromise-impacting-npm-ecosystem).
- Lessons: stolen publish tokens self-propagate; a dependency cooldown (do not adopt versions in their first days), scoped short-lived tokens, and no long-lived registry tokens on developer machines.
- Confidence: medium. UNVERIFIED (snippet only).

**F-18. Ledger Connect Kit (2023-12-14).**
- Evidence: https://www.ledger.com/blog/security-incident-report (2026-12-06): a former employee was phished, the attacker used a session token to reach the employee's npm account and bypassed two-factor authentication; npm access was not revoked at offboarding; malicious 1.1.5 to 1.1.7 were published and loaded at runtime from a CDN; live roughly five hours, active draining under two hours.
- Lessons: offboarding must revoke registry and signing access; session-token theft defeats TOTP, so use hardware-key (phishing-resistant) 2FA for release accounts; never load code at runtime from a mutable remote location.
- Confidence: high. VERIFIED.

**F-19. Rust-specific: the August 2026 arrayref compromise ran malware at build time.**
- Evidence: StepSecurity https://stepsecurity.io/blog/arrayref-rust-crate-supply-chain-attack (2026-12-06): on 2026-08-20 malicious `arrayref` 0.3.10, `internment` 0.8.7 and `append-only-vec` 0.1.9 pulled in an attacker-owned `proc-macro1` crate whose `build.rs` downloaded and ran a second stage at compile time. The attacker yanked clean versions within about 40 seconds to push users to the bad one. Plain `cargo audit` reported nothing because the malicious versions were deleted instead of flagged. Socket and a Rust news summary describe the same event (search snippets). March 2026 had five malicious time-utility crates that exfiltrated `.env` files (search snippet).
- Lessons: every Rust dependency can run arbitrary code on the build machine and in CI, where release credentials live; `build.rs` and proc-macros are the weak point; the Rust project has not shipped build-script sandboxing (search snippets only). A Rust core with a normal crate tree has a materially larger build-time attack surface than a Swift core that depends on Apple's frameworks plus a few packages.
- Confidence: high (StepSecurity), medium (rest). Mostly VERIFIED.

**F-20. Tools.**
- `cargo-vet` records audits by a trusted entity, supports shared audits, relative (diff) audits and an exceptions list (https://mozilla.github.io/cargo-vet/). `cargo-deny` checks advisories, bans, licenses and sources (https://embarkstudios.github.io/cargo-deny/). Both VERIFIED at the introduction level.
- SLSA v1.0 Build track: L1 provenance exists; L2 hosted build with signed provenance; L3 hardened builds with isolated runs and protected signing secrets (https://slsa.dev/spec/v1.0/levels, VERIFIED).
- GitHub artifact attestations produce build provenance for binaries and SBOMs, verified with `gh attestation verify` (https://docs.github.com/en/actions/security-for-github-actions/using-artifact-attestations/using-artifact-attestations-to-establish-provenance-for-builds, VERIFIED). The page did not state the SLSA level or Sigstore use, so those are UNVERIFIED. [corrected in verification] Now VERIFIED: attestations alone provide "SLSA v1.0 Build Level 2"; reusable workflows that isolate the build are the route to Build Level 3; "GitHub uses Sigstore"; public repositories write to the Sigstore Public Good Instance transparency log, private ones use GitHub's instance with no transparency log (https://docs.github.com/en/actions/concepts/security/artifact-attestations, 2026-12-06). Secretive says its builds carry GitHub Artifact Attestations since 3.0 (https://github.com/maxgoedjen/secretive, VERIFIED).
- [corrected in verification] Swift also runs third-party code at build time: SwiftPM build-tool and command plugins, and Swift macros. SwiftPM documents that plugins run in a sandbox that blocks network access and arbitrary file writes on platforms that support it (https://github.com/apple/swift-package-manager/blob/main/Documentation/Plugins.md, search result, 2026-12-06), and `--disable-sandbox` turns that off. Whether macros are sandboxed is UNVERIFIED. The Swift advantage is a smaller tree, not the absence of build-time execution.
- SwiftPM has no cargo-vet equivalent that I could confirm. UNVERIFIED. The practical Swift answer is few dependencies, vendored into the repo or pinned by revision, reviewed by hand.

### 2.4 Licensing

**F-21. License compatibility with AGPL-3.0.**
- Apache-2.0 into GPLv3 is allowed, the reverse is not; Apache-2.0 is not compatible with GPLv2 (https://www.apache.org/licenses/GPL-compatibility.html, VERIFIED).
- GPLv3 section 13 lets a GPLv3 work be combined with an AGPLv3 work; the GPLv3 terms stay on the GPL part and AGPL section 13 applies to the combination (https://opensource.org/license/gpl-3-0, VERIFIED). So GPLv3-only code can sit under our AGPLv3 project. GPLv2-only code cannot.
- MPL-2.0 defines "Secondary License" to include AGPL-3.0 (https://www.mozilla.org/en-US/MPL/2.0/, VERIFIED). The MPL FAQ says combination is allowed only as a real Larger Work, unless the file is marked "Incompatible With Secondary Licenses", and the MPL source must stay available under the MPL (https://www.mozilla.org/en-US/MPL/2.0/FAQ/, VERIFIED; the FAQ itself does not mention AGPL).
- MIT, BSD and ISC are permissive and GPL-compatible. I did not fetch an FSF page for this (gnu.org timed out twice). UNVERIFIED but low risk.
- Confidence: high where VERIFIED.

**F-22. The CLA changes what we may take from other projects.**
- PD-28 lets the company sell the code under a paid licence. The company can relicense only code it owns or code under a permissive licence. Code from GPL or AGPL projects cannot be relicensed commercially by us. Licences seen: KeePassXC "GPL-2 or GPL-3" (https://github.com/keepassxreboot/keepassxc, VERIFIED); Bitwarden MCP server GPL-3.0 (https://github.com/bitwarden/mcp-server, VERIFIED); Bitwarden clients repo GPL-3.0 plus a separate Bitwarden License (https://github.com/bitwarden/clients, VERIFIED, directory split not stated); Vaultwarden AGPL-3.0, Rust (https://github.com/dani-garcia/vaultwarden, VERIFIED); Secretive MIT (raw LICENSE, VERIFIED); OneCLI Apache-2.0 (https://github.com/onecli/onecli, VERIFIED); Bitwarden Agent Access Apache-2.0 (https://github.com/bitwarden/agent-access, VERIFIED); Sparkle: MIT (UNVERIFIED, not fetched); swift-crypto Apache-2.0 (VERIFIED). [corrected in verification] Sparkle is MIT (https://raw.githubusercontent.com/sparkle-project/Sparkle/2.x/LICENSE, 2026-12-06), and it bundles bsdiff (BSD two-clause), sais-lite (MIT-style), a portable Ed25519 implementation (zlib-style) and SUSignatureVerifier (BSD two-clause), so the allowed list needs zlib.
- Confidence: high. VERIFIED.

**F-23. Apple frameworks and GPL.**
- GPLv3 section 1 defines System Libraries as components included in the normal packaging of a Major Component (kernel, window system and so on) of the operating system on which the work runs, which serve only to enable use of the work with that component or to implement a Standard Interface (opensource.org copy, VERIFIED). That supports linking to macOS system frameworks, but whether each Apple framework qualifies, and how Apple's SDK and developer terms interact with AGPL, is a legal question I cannot settle. Open-source apps shipping on macOS with Developer ID are common (Secretive, KeePassXC), which is practical evidence, not legal analysis. Fits OQ-30.
- Confidence: medium. Text VERIFIED, application UNVERIFIED (lawyer).

**F-24. CLA tooling.**
- CLA assistant (SAP): Apache-2.0, signs inside the PR with GitHub identity, free SAP-hosted instance, signature data held in a Cosmos DB on Azure in Europe, self-hostable with a MongoDB-compatible database, a GitHub Actions "lite" version is Alpha (https://github.com/cla-assistant/cla-assistant, 2026-12-06, VERIFIED).
- Consequence: the hosted tool stores contributor identity at a third party, which is a small privacy and continuity cost. The company must keep its own copy of every signature, because the CLA is the legal basis for the paid licence. The Signed-off-by (DCO) that developers add to commits is not a relicensing grant.
- Confidence: high. VERIFIED.

### 2.5 Prior art as of 2026-12-06

**F-25. 1Password.** Three offers: (a) coding agents on the machine use 1Password Environments, mounted as a local `.env` file, and the agent can read that file (https://www.1password.dev/security-for-ai, VERIFIED); an Environments MCP server returns names, not values (search snippets, announced 2026-05-20 with OpenAI Codex, UNVERIFIED); (b) sandboxed agents: NVIDIA OpenShell (beta), Credential Broker (public preview), service accounts; (c) "1Password for Agents" for personal agents that sign in to websites: the agent never sees credentials, 1Password fills username, password and one-time password into the agent's browser, the owner approves on their own device while the agent waits (https://browserbase.com/changelog/1password-for-agents dated 2026-10-22, and the 1Password page above, VERIFIED). The mechanism started as Secure Agentic Autofill with Browserbase (early access 2025-10-08), using a Noise-based encrypted channel between the approving device and a remote extension (https://1password.com/blog/closing-the-credential-risk-gap-for-browser-use-ai-agents, VERIFIED). Whether it works with Claude Code driving a local browser is not established (search snippet claims otherwise, UNVERIFIED). Closed source, account-based, vendor cloud.

**F-26. Bitwarden.** MCP server (GPL-3.0, local, 340 stars when fetched): it can read items including passwords, and the README warns responses may reveal sensitive information and recommends a local LLM, so values can enter the model context (https://github.com/bitwarden/mcp-server, VERIFIED). Agent Access (Apache-2.0, Rust, alpha, Noise tunnel, `aac run` injects credentials as environment variables into a child process, prebuilt for macOS, Linux and Windows) (https://github.com/bitwarden/agent-access, VERIFIED; Bitwarden's blog dated 2026-05-05 describes it as alpha, https://bitwarden.com/blog/how-bitwarden-helps-secure-agentic-ai-access-to-your-credentials.md, VERIFIED). Environment injection puts the value in a process the agent started, so it is not blind to that process. [corrected in verification] The current README says "early preview stage" rather than alpha, and its `aac connect --output json` example returns the password in JSON, so the tool offers a non-blind path directly (https://github.com/bitwarden/agent-access, 2026-12-06).

**F-27. Credential proxies.** OneCLI (Apache-2.0, Rust gateway plus TypeScript API and Next.js dashboard, Docker or Helm, write-only vault with AES-256-GCM, per-tool "Always allow, Needs approval (waits up to 3 minutes), Never", new items default to always allow, approvals answered in a browser dashboard, runs on macOS, Linux, Windows) (https://github.com/onecli/onecli, VERIFIED). [corrected in verification] Windows is "use WSL", not native; a self-hosted gateway "uses plain HTTP until you add a certificate"; the gateway "sits between your agents and the internet" via proxy settings written into the agent's config, which is the same proxy-variable dependency noted for Agent Vault (README, 2026-12-06). This is the closest match to the Free, Ask, Never model. Infisical Agent Vault (HTTP forward proxy, terminates TLS with a locally trusted CA, strips agent credentials and injects real ones, agent can unset `HTTPS_PROXY` so the network must block other egress, CA must be protected like the credentials, started as a research preview and is now an Infisical product) (https://infisical.com/blog/agent-vault-the-open-source-credential-proxy-and-vault-for-agents, VERIFIED). A separate docs site says the standalone Agent Vault is no longer maintained and points to the Infisical product; I could not confirm it is the same project (https://docs.agent-vault.dev, UNVERIFIED relation). Other proxies (Aegis, agent-vault-proxy) are search-snippet leads only.

**F-28. Enterprise and workload platforms.** Aembit: IAM for agentic AI announced 2025-10-30, MCP Identity Gateway, "blended identity", secretless injection, policies in Aembit Cloud (https://docs.aembit.io/ai-guide/mcp/identity-gateway/ and search snippets, medium). Keeper: Agent Kit launched 2026-04-30 and an MCP integration for Secrets Manager from 2025-07 (search snippets, UNVERIFIED). Doppler: official MCP server is experimental, with a `--read-only` flag, lists and reads secret values (https://docs.doppler.com/docs/mcp, search snippet, medium). Infisical added agent access (MCP) in its January 2026 update (snippet, UNVERIFIED). All are server-based or vendor-cloud and team-oriented.

**F-29. Secretive** (MIT, Swift) keeps SSH keys in the Secure Enclave, optionally requires Touch ID or Apple Watch per use, notifies on use, installs through Homebrew or a release download, with GitHub artifact attestations since 3.0 (https://github.com/maxgoedjen/secretive, VERIFIED). It does no agent policy, no Free/Ask/Never, and its keys need the user session for every use.

**F-30. KeePassXC** (GPL-2 or GPL-3) has browser integration including passkeys and an SSH agent (https://github.com/keepassxreboot/keepassxc, VERIFIED). **Vaultwarden** is an unofficial AGPL Rust server for Bitwarden clients, which is a sync server, not a local agent-facing vault.

## 3. Options compared

### 3.1 Language for the core daemon and CLI

The deciding facts: the core runs under a separate account with no Secure Enclave access (F-03); the approval app needs Secure Enclave, LocalAuthentication, SwiftUI, XPC and `SMAppService` (F-01, F-05); PD-25 forbids adding certificates to system trust, so the core cannot be a TLS-intercepting proxy and instead issues outbound requests itself; the core needs an ssh-agent protocol implementation; the dependency tree is the supply-chain surface (F-19).

| | A. Swift everywhere | B. Swift app plus Rust core | C. Go core plus Swift app |
|---|---|---|---|
| Memory safety | Safe by default, `unsafe` available. | Rust safe by default, `unsafe` available. | GC language, memory-safe, but cannot zeroize reliably (no source fetched, reasoning only). |
| Apple API access | Native: Security, CryptoKit, LocalAuthentication, XPC, `SMAppService`, URLSession with system trust. | Core reaches Apple APIs through bindings (F-08) or not at all. App is Swift. | Needs cgo or a Swift shim for Security.framework. Weakest. |
| Crypto libraries | CryptoKit ships with the OS, so no crypto dependency on macOS. Swift Crypto for Linux later (F-07). | RustCrypto, ring, aws-lc-rs and `ssh-key` exist (UNVERIFIED which are best audited). | `x/crypto`, mature (UNVERIFIED). |
| Dependency count | Near zero third-party on macOS if we depend only on Apple frameworks plus a few Apple-maintained packages. I did not measure. | Two toolchains. A Rust core normally pulls dozens of crates, each able to run `build.rs` (F-19). | Go has no build-script execution, but a module tree still exists. |
| Binary size | Swift on macOS uses the OS runtime, so small. | Small static binary. | Larger, static runtime. |
| Linux and Windows later | Swift hosts exist (F-07) but Apple-specific parts need rewrites everywhere. | Rust Tier 1 on both (F-06). Rust core is the most portable part. | Excellent portability. |
| Contributor pool | Smaller for security-focused open source (UNVERIFIED, no survey fetched). | Rust attracts security-minded contributors (UNVERIFIED). Two languages split reviewers. | Large pool. |
| Operational cost | One toolchain, one signing flow, one XPC model. | Two build systems, FFI or XPC glue, two sets of advisories to track. | Same as B. |
| Security | Smallest build-time attack surface of the three. Secret-buffer hygiene needs a documented approach (UNVERIFIED). | `zeroize` helps but has stated limits (F-09). Larger build-time attack surface. | Weakest for secret hygiene. |

### 3.2 Approval app and menu bar UI

| | Swift and SwiftUI (with AppKit where needed) | Electron or Tauri | Rust UI toolkit |
|---|---|---|---|
| Secure Enclave, Touch ID, XPC | Native. | Needs a native bridge in every case. | Needs bindings. |
| Attack surface | Small, no embedded browser. | Embedded web engine and a large JS dependency tree (npm incidents F-16, F-17). | Moderate. |
| Native feel, menu bar | Best. | Acceptable. | Worse. |
| Verdict | Chosen. | Rejected: the approval popup must be the most trustworthy surface in the product (PD-23). | Rejected. |

### 3.3 Update channel

| | Sparkle 2 (EdDSA, signed feed) | Own updater | No auto-update, manual download or Homebrew |
|---|---|---|---|
| Security | Widely used, has had advisories (F-12). Needs offline signing key. | A custom update path is custom crypto-adjacent code we would own. | No update channel to attack. Slow patching. |
| Reliability | Mature. | Unproven. | Depends on the owner. |
| Operational cost | Low. | High. | Lowest, but leaves vulnerable versions in use. |
| Verdict | Chosen with conditions (section 4). | Rejected. | Fallback if Sparkle conflicts with PD-26 in test T-5. |

### 3.4 Build versus adopt

| | Build the Kexat core and approval flow ourselves | Fork KeePassXC | Embed or fork Bitwarden clients or Vaultwarden | Fork or embed Secretive | Adopt OneCLI or Agent Vault as the proxy layer | Use Bitwarden Agent Access |
|---|---|---|---|---|---|---|
| Licence under PD-28 | Ours. | GPL: cannot be sold under a paid licence. | GPL or AGPL or Bitwarden License: same problem. | MIT: allowed. | Apache-2.0 allowed (OneCLI). Agent Vault licence unknown. | Apache-2.0 allowed. |
| Fit | Exact. | Desktop password manager with no agent model, C++/Qt app. | Server-sync model, not a local agent vault. | SSH keys in Secure Enclave only. Secure Enclave needs user context (F-03), conflicts with Free secrets used while locked (D-07). | HTTP proxy only, Docker-oriented, interception CA conflicts with PD-25 (Agent Vault). No browser, TOTP, passkey, SSH. | Needs a Bitwarden vault, alpha, injects into a child process environment. |
| Security | Our own review burden. | Large mature code base, not designed for hostile local agents. | Same. | Small, reviewed by many. | Young projects. | Alpha. |
| Operational cost | Highest effort. | Large fork to maintain against upstream. | Large. | Low for the parts we borrow. | Extra service and Docker on the owner's Mac. | Dependency on another product. |

## 4. Recommendation for this product

**R-1. Language: Swift for everything that runs on the Mac (core daemon, CLI, approval app, menu bar), Apple frameworks first, third-party packages almost none.** This is conditional on section 5 risk S-1 and on tests T-1 to T-4. Reasons: the platform-bound parts (Secure Enclave, LocalAuthentication, XPC, `SMAppService`, system trust store) are Swift-native and are exactly where a vault is most likely to be wrong; CryptoKit means no crypto library to adopt on macOS; the dependency tree and its build-time execution risk (F-19) is the smallest; one toolchain and one signing flow. Portability to Linux and Windows is not blocked: keep the vault file format, request format and policy rules specified in plain documents with test vectors so a second implementation (possibly Rust) can be built later. Rust remains the contingency for the core if test T-7 shows the ssh-agent and HTTP client work in Swift to be unreasonable, but only with a vendored, `cargo-vet`-audited, `--locked` dependency set.

**R-2. UI: SwiftUI with AppKit where needed. No embedded web engine in the approval popup.**

**R-3. Use only established cryptography.** On macOS use CryptoKit primitives (AES-GCM, ChaCha20-Poly1305, HKDF, Curve25519, P-256) and Secure Enclave P-256 for approval signatures. Do not design a new construction. Whether the vault file should use an existing format with a reviewed specification instead of a custom envelope is a question for the crypto-design phase, not decided here.

**R-4. The approval signing key lives in the approval app, not the core (F-03).** The core stores the public key and verifies. The unlock secret that the core needs after a restart (PD-04) is released by the approval app after Touch ID. One candidate, UNVERIFIED and for the crypto-design phase: the app holds a Secure Enclave-wrapped key-encryption key and hands the unwrapped key to the core over an authenticated XPC connection, the core keeping it in memory only. [corrected in verification] Two additions. (a) PD-23 says the key is "usable only by the genuine Kexat app"; a CryptoKit key whose `dataRepresentation` sits in a file under the owner's account does not meet that, because Apple does not document that the blob is bound to the creating app, and a same-user process that can load it could raise its own Touch ID prompt. Store the approval key as a Secure Enclave key in the data protection keychain under a Team ID-prefixed access group authorized by a Developer ID provisioning profile (F-04 correction), and prove in T-4 that a differently signed same-user process cannot use it. (b) Use `biometryCurrentSet` rather than `biometryAny`, so enrolling a new finger invalidates the key, and do not add `userPresence` or `devicePasscode`, since PD-05 forbids a passcode fallback; Apple's own article describes `biometryAny` with "(or a fallback passcode)", so T-3 must confirm no passcode path exists.

**R-5. Distribution.** Developer ID Application certificate; Hardened Runtime on every executable (app, daemon, CLI); secure timestamp; no `get-task-allow`; notarize with Apple's tools and staple; ship as a notarized disk image or installer package that the owner downloads in a browser (PD-24). If the dedicated account (PD-26) needs privileged creation, use a signed installer package; confirm in T-1.

[corrected in verification] R-5 addition: a drag-installed app bundle is owned by the owner's account, and the `SMAppService` daemon executable lives inside that bundle, so a same-user process able to write the bundle could replace code that then runs under the Kexat account. macOS "App Management" protection is meant to stop this, but third-party reports describe bypasses and Full Disk Access implying App Management (secondary sources, UNVERIFIED). Prefer a signed installer package that leaves the daemon root-owned, and have the core check its XPC peers by audit token against a designated requirement anchored to the Team ID, never by path or PID.

**R-6. Updates: Sparkle 2.9.2 or later, signed feed required (`SURequireSignedFeed`),** [corrected in verification: floor is the latest stable release, 2.10.1 as of 2026-12-06, moving to 2.11 when it is stable; set `SURequireSignedFeed`, `SUVerifyUpdateBeforeExtraction` (required for signed feeds per https://sparkle-project.org/documentation/) and `SURequireFeedBundleIdentifier` (2.11+); the core keeps a monotonic minimum version in its own protected files and refuses older app or daemon builds, which closes the GHSA-gcjm downgrade class independently of Sparkle; and decide in T-5 whether the root-owned daemon should be updated by Sparkle at all, since both High 2026 advisories are local privilege escalations against Sparkle's system-domain installer by the console user] EdDSA private key kept offline on a hardware-protected or air-gapped machine and never on a CI runner or a developer laptop that runs agents, HTTPS appcast.** An update can change the code that holds every secret, so an update must not install silently: show the owner what changes and require a Touch ID to apply it, consistent with PD-06 (gives agents more than they have now). Because PD-04 locks the vault on every start, an update also costs the owner an unlock. Keep a kill switch: a documented manual path that does not use Sparkle.

**R-7. Homebrew cask: see maintainer-level item.** Technical position: a notarized app is eligible (F-13), but `brew install --cask` is a command an agent can run, which is the install path PD-24 excludes.

**R-8. Supply chain controls.**
- Dependencies: an allowlist file in the repo; each addition needs a written reason and a review by someone other than the author; vendor sources or pin by exact revision; commit the resolved lock file; build CI with the lock file enforced (the Swift and Rust equivalents of `--locked`); a cooldown of several days before adopting new dependency versions (lesson of F-17 and F-19).
- If any Rust ever enters: `cargo-vet` plus `cargo-deny` (advisories, bans, licenses, sources), build scripts and proc-macros on an explicit allowlist, no network access in builds. Note that `cargo audit` alone missed the arrayref incident (F-19).
- CI: no `pull_request_target` with secrets; third-party actions pinned by commit SHA; GitHub environments with required reviewers for release jobs; release signing only on a protected job or a dedicated release Mac; short-lived credentials; hardware-key 2FA for every account that can publish or sign; revoke access at offboarding the same day (F-16, F-18).
- Provenance: GitHub artifact attestations for every released artifact and SBOM, aiming at SLSA Build L2, and L3 if the GitHub build isolation supports it (UNVERIFIED which level GitHub's attestations meet); publish the verification command in the README. Generate an SBOM (SPDX or CycloneDX) per release and attest it.
- Reproducibility: build the same commit twice in CI and compare the unsigned binaries; the signed and notarized artifact will differ because of the signature timestamp, so publish the unsigned hashes and the procedure to check them (T-8).
- Build releases from a git tag only, never from a tarball that contains generated files (F-15).
- Treat developers' machines as targets: they run agents, and malware now drives local AI CLIs (F-16). No release secrets on those machines.

**R-9. Licensing.**
- Allowed dependency licences: MIT, BSD, ISC, Apache-2.0, MPL-2.0 (file-level obligations, check for Exhibit B), CC0, Unicode. [corrected in verification] Add zlib (Sparkle bundles a zlib-style Ed25519 implementation). Disallowed without review: GPL-2.0-only, any GPL or AGPL code we cannot relicense, SSPL, BUSL, non-commercial licences. Enforce with a licence check in CI (`cargo-deny` licenses for Rust; for Swift a script over the dependency list).
- CLA: use CLA assistant or an equivalent bot, but store a copy of each signature ourselves; lawyer to approve the CLA text and the licence choice (OQ-30). The CLA is also what lets us take permissive code and relicense our own, and it blocks taking GPL code.
- Apple frameworks: treat as System Libraries under GPLv3 section 1 pending the lawyer's confirmation (F-23).

**R-10. Build versus adopt: build the core. Borrow ideas, not code.**
- KeePassXC, Bitwarden clients and Vaultwarden: rejected first because their licences block the paid-licence path in PD-28 (F-22), second because their architecture does not fit (human password manager, sync server).
- Secretive (MIT): do not fork; study its Secure Enclave and notification code. Its model (keys in the Secure Enclave, user session each use) does not fit Free secrets used while the screen is locked (D-07). If the owner wants hardware-bound SSH keys later, it is a separate "hardware key" class that always needs Touch ID.
- OneCLI (Apache-2.0): do not embed. It is Docker and dashboard centered, defaults to always allow, and has no Touch ID, browser, TOTP, passkey or SSH path. Read it as the closest competitor and as a source of design ideas (write-only vault, fail closed, 3-minute approval wait).
- Infisical Agent Vault: rejected as a base. It intercepts TLS with its own CA, which PD-25 forbids us to add to system trust; I did not check whether its CA is trusted system-wide or only inside the agent environment, so this is a reason it does not fit, not a verified defect. It also depends on the agent not unsetting its proxy variable.
- Bitwarden Agent Access: alpha, ties us to a Bitwarden vault and to environment-variable injection. Rejected as a base; worth tracking as an interoperability target for import.

**How we are different, in plain terms.** Competitors split into two groups. Cloud password managers (1Password, Bitwarden, Keeper) add agent sign-in or MCP access on top of an account and vendor infrastructure. Credential proxies (OneCLI, Infisical Agent Vault, Aembit) hide API keys from agents but only for HTTP and mostly on servers. Our combination is: local only, no vendor server, fingerprint-signed approvals tied to the Secure Enclave, one vault covering web logins, authenticator codes, passkeys, API keys and SSH, a fixed Free, Ask, Never model with no bypass, and honest labeling where blindness cannot be achieved (PD-22). The risk is that two parts of this are copyable: 1Password already ships agent sign-in with on-device approval (F-25), and OneCLI already has Free, Ask, Never in open source (F-27).

**Rejected alternatives summary.** Rust core without evidence that Swift fails (larger build-time attack surface, bindings to Apple APIs); Go (weak on Apple APIs and secret hygiene); Electron or Tauri UI; own updater; embedding any GPL or AGPL password manager; adopting a Docker-based proxy; recommending `curl | sh` in any form.

## 5. Systemic risks

**S-1. The approval and unlock architecture must reconcile PD-23, PD-26 and PD-04 with the keychain rules.** The Secure Enclave key and Touch ID protection need a user login context (F-03); the core is in another account. If the design assumed the core would hold a Secure Enclave key, it cannot. [corrected in verification: the core cannot hold a Touch ID-gated key; it can probably hold a non-biometric CryptoKit Secure Enclave key, but Apple DTS calls that working yet not officially supported, so treat it as optional hardening, never as a requirement] The safe shape is: app signs, core verifies, app releases the unlock key. That shape depends on the core authenticating the genuine app over XPC (T-3) and means the approval app is as trusted as the core. An agent that can drive the owner's screen reaches the app (already stated in PD-23).

**S-2. "Genuine app" depends on Apple signing identity and possibly provisioning profiles (F-04).** Anyone building from source gets a different signature, so their app cannot satisfy the core's check unless the check is configurable, and a configurable check is an attack path. Forks and contributors need a documented build-and-sign flow with their own Team ID and their own pinned requirement. This affects the open-source value proposition.

**S-3. The release pipeline is the single point of total compromise.** One stolen publish or signing credential (F-16, F-17, F-18) plus the auto-update channel (F-12) gives an attacker code that runs next to every secret. The controls in R-6 and R-8 are required, not optional.

**S-4. The maintainers' and contributors' own machines run agents.** Malware that drives local AI CLIs to find secrets (F-16) targets exactly our team. Release credentials must never live there.

**S-5. Update and install paths versus PD-24.** A cask or any scripted install that an agent can run weakens PD-24 (F-14, R-7).

**S-6. Apple platform drift.** The file-based keychain is described as heading toward deprecation (F-03), `SMJobBless` is already deprecated, and macOS 27 is current. Architecture that relies on file-based keychain behavior in a daemon is exposed.

**S-7. Competitive convergence.** 1Password's agent sign-in with on-device approval (F-25) and OneCLI's three-level approvals (F-27) overlap with the core idea. This does not invalidate the architecture, but it limits how long "agent-first vault" alone is a differentiator.

## 6. Open items needing a hands-on test on a real Mac

Describe only; none have been run.

- **T-1. Daemon under a dedicated account.** Register a launch daemon with `SMAppService` whose plist names a dedicated user. Record: whether registration works when the account does not exist, who creates the account and with what privilege (installer package script?), the System Settings approval flow wording, what happens on update, and whether the owner can approve without admin rights.
- **T-2. Secure Enclave from the daemon account.** From a process running as that account, try to create and use a Secure Enclave P-256 key (CryptoKit and Security framework). Expected: fails (F-03). Record the exact error.
- **T-3. App signs, core verifies.** In the owner's session, create a P-256 key with `biometryAny` and private-key-usage in the Secure Enclave, sign a request description, send it over XPC to the daemon in the other account, verify there. Test whether the daemon can require that the XPC peer has a specific code-signing requirement, and what an agent running as the same user can do to reach the app (can it call the app's XPC service, synthesize the Touch ID prompt, or read the signed blob).
- **T-4. Entitlements.** Check whether a CryptoKit Secure Enclave key (opaque data representation, not stored in the keychain) works in a Developer ID app with Hardened Runtime and no provisioning profile. Then check whether `keychain-access-groups` with an embedded profile works in a Developer ID helper. Record which entitlements the final design truly needs. [corrected in verification] The test must be adversarial, not only functional: from a second, differently signed (and an ad hoc signed) process running as the owner, try to use the approval key, both by loading a copied `dataRepresentation` blob and by querying the keychain item. Pass only if both fail. A working blob-in-a-file design is a fail for PD-23.
- **T-5. Sparkle with a registered daemon.** With Sparkle 2.9.2 or later [corrected in verification: 2.10.1 or later, and 2.11 once stable], update an app bundle that contains a registered daemon running under another account: does Sparkle replace the bundle, does the daemon restart, does the registration survive, do code-signature checks on the XPC peer still pass, and does a Touch ID prompt before install fit the flow.
- **T-6. Gatekeeper path.** Notarize and staple a build, download it through a browser, run `spctl --assess` on the quarantined copy and open it; repeat with an unstapled copy while offline; repeat with the same file fetched by `curl` and confirm no quarantine attribute is set.
- **T-7. Swift core feasibility.** Write throwaway spikes for the three risky parts in Swift: the ssh-agent wire protocol with ed25519 signing and host-key checks, an outbound HTTPS request that adds one header using the system trust store, and a local socket server with peer credential checks. Count transitive dependencies with the package manager. Decide A versus B on that evidence.
- **T-8. Reproducible build.** Build the same tag twice on clean CI runners and compare the unsigned binaries; if they differ, find the source (embedded paths, timestamps). Confirm the signed artifact differs only in the signature.
- **T-9. Memory hygiene.** In a debug build, load a secret, use it, drop it, then dump process memory and search for the value, in Swift (and in Rust if option B is revived). Document what the language guarantees and what it does not.
- **T-10. Homebrew.** Confirm what a cask install does to quarantine and whether it can be limited to a human-run install (documentation only).

## 7. Sources list

All checked 2026-12-06. "S" marks pages fetched and read; "Sn" marks search snippets only.

- S: https://developer.apple.com/tutorials/data/documentation/security/protecting-keys-with-the-secure-enclave.json
- S: https://developer.apple.com/tutorials/data/documentation/cryptokit/secureenclave.json
- S: https://developer.apple.com/tutorials/data/documentation/technotes/tn3137-on-mac-keychains.json
- S: https://developer.apple.com/tutorials/data/documentation/xcode/signing-a-daemon-with-a-restricted-entitlement.json
- S: https://developer.apple.com/tutorials/data/documentation/servicemanagement/smappservice.json
- S: https://developer.apple.com/tutorials/data/documentation/security/notarizing-macos-software-before-distribution.json
- S: https://sparkle-project.org/documentation/
- S: https://github.com/sparkle-project/Sparkle/security/advisories/GHSA-g3hp-f6mg-559v
- Sn: OSV and NVD entries for CVE-2026-47121, CVE-2026-47122, CVE-2025-0509
- S: https://docs.brew.sh/Acceptable-Casks
- S: https://github.com/Homebrew/homebrew-cask/issues/248381 (labels only)
- S: https://www.openwall.com/lists/oss-security/2024/03/29/4
- S: https://github.com/nrwl/nx/security/advisories/GHSA-cxm3-wv7p-598c
- Sn: https://socket.dev/blog/nx-packages-compromised and https://snyk.io/blog/weaponizing-ai-coding-agents-for-malware-in-the-nx-malicious-package
- Sn: https://www.cisa.gov/news-events/alerts/2025/09/23/widespread-supply-chain-compromise-impacting-npm-ecosystem (403 on fetch)
- Sn: CISA alerts of 2026-04-20 (Axios) and 2026-05-28 (Nx Console), both 403 on fetch
- S: https://www.ledger.com/blog/security-incident-report
- S: https://stepsecurity.io/blog/arrayref-rust-crate-supply-chain-attack
- Sn: https://www.socket.dev/blog/popular-rust-crates-compromised, https://thehackernews.com/2026/08/rust-supply-chain-attack-puts-build.html
- S: https://mozilla.github.io/cargo-vet/
- S: https://embarkstudios.github.io/cargo-deny/
- S: https://slsa.dev/spec/v1.0/levels
- S: https://docs.github.com/en/actions/security-for-github-actions/using-artifact-attestations/using-artifact-attestations-to-establish-provenance-for-builds
- S: https://doc.rust-lang.org/rustc/platform-support.html
- S: https://www.swift.org/platform-support/
- S: https://github.com/apple/swift-crypto
- S: https://docs.rs/zeroize/latest/zeroize/
- S: https://docs.rs/security-framework/latest/security_framework/
- Sn: https://lib.rs/crates/objc2-local-authentication
- S: https://www.apache.org/licenses/GPL-compatibility.html
- S: https://opensource.org/license/gpl-3-0
- S: https://www.mozilla.org/en-US/MPL/2.0/ and https://www.mozilla.org/en-US/MPL/2.0/FAQ/
- S: https://github.com/cla-assistant/cla-assistant
- S: https://github.com/keepassxreboot/keepassxc
- S: https://github.com/maxgoedjen/secretive and its raw LICENSE
- S: https://github.com/dani-garcia/vaultwarden
- S: https://github.com/bitwarden/clients, https://github.com/bitwarden/mcp-server, https://github.com/bitwarden/agent-access, https://bitwarden.com/blog/how-bitwarden-helps-secure-agentic-ai-access-to-your-credentials.md
- S: https://github.com/onecli/onecli
- S: https://infisical.com/blog/agent-vault-the-open-source-credential-proxy-and-vault-for-agents and https://docs.agent-vault.dev
- S: https://www.1password.dev/security-for-ai, https://1password.com/blog/closing-the-credential-risk-gap-for-browser-use-ai-agents, https://browserbase.com/changelog/1password-for-agents
- Sn: Aembit (https://docs.aembit.io/ai-guide/mcp/identity-gateway/), Keeper Agent Kit, Doppler (https://docs.doppler.com/docs/mcp), 1Password Environments MCP (May 2026)
- Not obtained: gnu.org license list and GPL FAQ (timed out), Apple HTML pages (title only)

## 8 Independent verification (2026-12-06)

**Reviewer:** independent fact-checker and red-team reviewer. **Method:** each claim below re-fetched from a primary source on 2026-12-06; forum posts by Apple DTS engineers are treated as near-primary and labeled as such. Wrong statements were corrected inline above and marked "[corrected in verification]". No code written, nothing installed, nothing run on the machine.

**Verdict in one line:** the direction (Swift on the Mac, app signs and core verifies, build not adopt, Developer ID plus notarization, heavy release-pipeline controls) holds. Three things were wrong enough to change the design: the Sparkle version floor, the claim that the core cannot touch the Secure Enclave at all, and the missing requirement that the approval key be bound to the genuine app (PD-23).

### 8.1 Checked claims

| # | Claim (section) | Verdict | Primary source checked 2026-12-06 | Note |
|---|---|---|---|---|
| V-1 | Secure Enclave keys are P-256 only, no import or export (F-01) | CORRECTED | developer.apple.com/tutorials/data/documentation/security/protecting-keys-with-the-secure-enclave.json; .../cryptokit/secureenclave.json; .../cryptokit/secureenclave/mldsa65.json | No import or export: confirmed. P-256 only: true for the Security-framework path; CryptoKit adds ML-KEM 768/1024 and ML-DSA 65/87 in the Secure Enclave from macOS 26.0. Still no Ed25519, so the SSH conclusion stands. Hardware: Touch Bar plus Touch ID Intel Macs, or M1 and later. |
| V-2 | Data protection keychain is user-login-context only; a launchd daemon cannot use it (F-03) | CONFIRMED | .../technotes/tn3137-on-mac-keychains.json | Verbatim: "only available in a user login context. You can't use it, for example, from a `launchd` daemon." File-based keychain "on the road to deprecation". |
| V-3 | Therefore the core cannot use the Secure Enclave (F-03, S-1) | CORRECTED | https://developer.apple.com/forums/thread/804612?answerId=865384022 (DTS, Nov 2025); https://developer.apple.com/forums/thread/799625 (DTS retraction) | DTS: CryptoKit Secure Enclave keys work from a daemon without the keychain, "has worked this way since the introduction of Apple CryptoKit", but no official support statement. Pre-login use needs `kSecAttrAccessibleAlways`. Touch ID-gated use still needs the user session. |
| V-4 | Restricted entitlements need a provisioning profile and an app-like bundle for a daemon (F-04) | CONFIRMED | .../xcode/signing-a-daemon-with-a-restricted-entitlement.json; TN3137 | Page also suggests a system extension where the API allows it. |
| V-5 | Whether Developer ID builds can use keychain access groups is unknown (F-04) | CORRECTED (answered) | https://developer.apple.com/forums/thread/826107?answerId=887712022 (DTS, May 2026) | Yes, with a provisioning profile; groups are Team ID-prefixed. Capability table at developer.apple.com/help/account/reference/supported-capabilities-macos did not extract; T-4 confirms. |
| V-6 | `SMAppService`, macOS 13+, replaces `SMJobBless`, register is subject to user approval (F-05) | CONFIRMED with wording fix | .../servicemanagement/smappservice.json | Page marks `SMJobBless` deprecated; it says register replaces installing plists in `/Library/LaunchDaemons`. No word on `UserName` or account creation, so T-1 stands. |
| V-7 | Rust tiers: `aarch64-apple-darwin` Tier 1, `x86_64-apple-darwin` Tier 2 (F-06) | CONFIRMED | https://doc.rust-lang.org/rustc/platform-support.html | Both "with Host Tools". |
| V-8 | `zeroize` 1.9.2 limits: moves, stack spills, reallocation, `mlock` out of scope (F-09) | CONFIRMED | https://docs.rs/zeroize/latest/zeroize/ | Docs also say register clearing needs compiler support. |
| V-9 | Notarization requirements (F-10) | CONFIRMED, one fix | .../security/notarizing-macos-software-before-distribution.json | Developer ID cert, Hardened Runtime for app and command-line targets, secure timestamp, no `get-task-allow`. The page does name `notarytool` and `stapler`; `altool` refused since 2023-11-01. Offline Gatekeeper behavior still not stated. |
| V-10 | Sparkle EdDSA, `SUPublicEDKey`, keys off the host, HTTPS, `SURequireSignedFeed` (F-11) | CONFIRMED, incomplete | https://sparkle-project.org/documentation/ | Signed feeds also need `SUVerifyUpdateBeforeExtraction`; docs recommend `SURequireFeedBundleIdentifier` against cross-product `.pkg` downgrade. |
| V-11 | GHSA-g3hp / CVE-2026-47122, fixed 2.9.2, CVSS 4.2, integrity unaffected (F-12) | CONFIRMED | https://github.com/sparkle-project/Sparkle/security/advisories/GHSA-g3hp-f6mg-559v | Published 2026-05-19, affects <= 2.9.1. |
| V-12 | "Pin Sparkle at 2.9.2 or later" (F-12, R-6, T-5) | CORRECTED | https://github.com/sparkle-project/Sparkle/security/advisories; .../GHSA-3x7w-j75x-ppq5; .../GHSA-4v99-qgq9-6pxp; .../GHSA-gcjm-h3jh-p2vc; https://github.com/sparkle-project/Sparkle/releases | Two High LPEs fixed in 2.9.6 (2026-08-17); an all-versions `.pkg` replay and downgrade advisory (2026-11-17) fixed in 2.11, still beta. Floor: 2.10.1 stable now, 2.11 when stable, plus feed settings and our own minimum-version check. |
| V-13 | Homebrew casks must pass Gatekeeper checks (F-13) | CONFIRMED | https://docs.brew.sh/Acceptable-Casks | The page does not mention signing, notarization or an unsigned-cask date; the 2026-09-01 date and 5.0.0 claim remain UNVERIFIED. The page confirms macOS 27 is the latest stable macOS. |
| V-14 | `curl` downloads are not quarantined, so Gatekeeper does not assess them (F-14) | CONFIRMED (DTS forum, 2020) | https://developer.apple.com/forums/thread/666452 | "usually only kicks in" when quarantined. Old post; T-6 confirms on macOS 27. |
| V-15 | xz backdoor: tarball-only `build-to-host.m4`, bulk in test files (F-15) | CONFIRMED | https://www.openwall.com/lists/oss-security/2024/03/29/4 | 5.6.0 and 5.6.1 tarballs. |
| V-16 | Nx: `pull_request_target` bash injection, npm token, removed about two hours later, no AI mention (F-16) | CORRECTED | https://github.com/nrwl/nx/security/advisories/GHSA-cxm3-wv7p-598c | About four hours for `nx`; `@nx/key` and `@nx/enterprise-cloud` stayed until 6:20 AM EDT on 2025-08-27. Advisory mentions "AI agents" and quotes the agent prompt; does not name specific CLIs. |
| V-17 | arrayref compromise 2026-08-20 via `proc-macro1` `build.rs`, clean versions yanked, `cargo audit` silent (F-19) | CONFIRMED | https://stepsecurity.io/blog/arrayref-rust-crate-supply-chain-attack | Secondary but detailed; yanks of 0.3.5 to 0.3.9 within 16 seconds; malicious versions online 86 to 107 minutes; crates.io has since reversed the yanks. |
| V-18 | GitHub attestations: SLSA level and Sigstore unknown (F-20) | CORRECTED (answered) | https://docs.github.com/en/actions/concepts/security/artifact-attestations | Build L2 by default, L3 through isolated reusable workflows, Sigstore, public transparency log for public repos. |
| V-19 | GPLv3 section 13 allows combining with AGPLv3 (F-21) | CONFIRMED | https://opensource.org/license/gpl-3-0 | Verbatim. |
| V-20 | MPL-2.0 Secondary License includes AGPL-3.0 (F-21) | CONFIRMED | https://www.mozilla.org/en-US/MPL/2.0/ | Section 1.12 names "the GNU Affero General Public License, Version 3.0". |
| V-21 | GPLv3 System Libraries definition (F-23) | CONFIRMED (text) | https://opensource.org/license/gpl-3-0 | Application to Apple frameworks remains a lawyer question (OQ-30). |
| V-22 | Licences: KeePassXC GPL-2 or GPL-3, OneCLI Apache-2.0, Agent Access Apache-2.0, Sparkle MIT (F-22) | CONFIRMED; Sparkle now VERIFIED | GitHub repos; raw Sparkle LICENSE | Sparkle bundles zlib-style and BSD-style code; add zlib to the allowlist. |
| V-23 | `security-framework` 3.7.0, no Secure Enclave or LAContext coverage (F-08) | CONFIRMED | https://docs.rs/security-framework/latest/security_framework/ | Has an `access_control` module. |
| V-24 | OneCLI: Free/Ask/Never-like modes, new items always allow, 3-minute wait, Docker, AES-256-GCM (F-27) | CONFIRMED, one fix | https://github.com/onecli/onecli | Windows only through WSL; self-hosted gateway plain HTTP until a certificate is added. |
| V-25 | Bitwarden Agent Access alpha, env-var injection (F-26) | CONFIRMED, wording | https://github.com/bitwarden/agent-access | README says "early preview"; `aac connect --output json` returns the password. |
| V-26 | 1Password for Agents dated 2026-10-22, agent never sees credentials, owner approves on own device (F-25) | CONFIRMED | https://browserbase.com/changelog/1password-for-agents | Page names only Browserbase sessions; local-browser support still UNVERIFIED. |
| V-27 | Secretive: Secure Enclave keys, optional Touch ID or Watch, notifications, attestations since 3.0 (F-29) | CONFIRMED | https://github.com/maxgoedjen/secretive | Uses keychain APIs, so it needs the user session, consistent with F-03. |

### 8.2 Challenges to the recommendation

**C-1. PD-23 "usable only by the genuine Kexat app" is not met by the design as written (security, high).** R-4 and T-4 lean toward a CryptoKit Secure Enclave key held as an opaque blob with no provisioning profile. Apple does not document that a CryptoKit `dataRepresentation` is bound to the creating app; a developer-forum reply argues it is not, and isolation comes from keychain access control (https://developer.apple.com/forums/thread/786223, could not be fetched, rate limited, UNVERIFIED). If the blob can be loaded by any process of the owner's account, an agent that reads it can make its own Touch ID request with its own wording, and the owner, trained to touch for the vault, may approve. The approval is then a genuine Secure Enclave signature over an agent-written request. Fix: keychain-stored Secure Enclave key in a Team ID-prefixed access group under a Developer ID provisioning profile (V-5), adversarial T-4, and the core verifies the signature over the core's own canonical request description, never one supplied by the app. This also deepens S-2: anyone building from source needs their own Apple team and profile.

**C-2. Update channel is the most likely privilege-escalation path, and the floor was wrong (security, high).** Sparkle had two High local privilege escalations in 2026 that need only the logged-in console user while Sparkle's installer runs as root, which is our exact configuration (agent on the owner's account, daemon in the system domain). A third advisory lets an attacker who controls the feed replay an older signed `.pkg` to downgrade into a known bug. Fixes are inline in R-6. Strongest alternative the researcher did not weigh: update the app through Sparkle but never let Sparkle touch the daemon; the core itself checks a signed, monotonically increasing version before accepting a new daemon build, or the owner installs a new signed `.pkg` downloaded in a browser, consistent with PD-24's reasoning. Rate this in T-5.

**C-3. Agent-writable code path into the Kexat account (security, high, missed).** With a drag install, the bundle that contains the daemon executable is owned by the owner's account. Code that runs under the Kexat account (PD-26) would then be replaceable by a same-user process unless App Management protection holds, and third-party reports describe bypasses and Full Disk Access granting it (UNVERIFIED, secondary). Many developers grant their terminal Full Disk Access, and agents inherit it. PD-26's whole value depends on this. Fix in R-5 correction: root-owned install via signed package, and XPC peer checks by audit token plus code-signing requirement.

**C-4. Swift-everywhere has its own weak spots (challenge to R-1, medium).** Strongest alternative: option B, a Swift app plus a small Rust core with a vendored, `cargo-vet`-audited, build-script-allowlisted tree. Arguments for B the researcher underweighted: Swift has no `zeroize` equivalent and copy-on-write `Data`, `Array` and immutable `String` make stray copies likely; the core must parse hostile input (ssh-agent wire format, OpenSSH key formats, WebAuthn and CBOR, HTTP), and in Swift those parsers are hand-written by us, while Rust has reviewed libraries. Arguments that still favor A: Apple-native XPC peer checks, CryptoKit, system trust store, no FFI boundary, smaller dependency tree. Swift also executes third-party code at build time (SwiftPM plugins, sandboxed by default on macOS; macros, sandbox status UNVERIFIED), so ban third-party plugins and macros. Verdict: keep A, but make T-7 and T-9 decision gates with written pass criteria (dependency count, parser code size, memory-dump result), not afterthoughts.

**C-5. Touch ID policy flags (security, medium, missed).** Use `biometryCurrentSet`, not `biometryAny`, so a newly enrolled finger cannot approve; avoid `userPresence` and `devicePasscode` to honor PD-05. Apple's own article text says `biometryAny` works with Touch ID "(or a fallback passcode)", so T-3 must prove there is no passcode path.

**C-6. Hardware scope (product, medium).** Secure Enclave on Intel requires a Touch Bar Mac; Intel desktops have no Secure Enclave key support for this flow. Mac-only (PD-27) plus PD-05 and PD-23 effectively means Apple silicon, or Touch Bar Intel Macs. Stating "Apple silicon only" would also make the `x86_64-apple-darwin` Tier 2 question moot.

**C-7. Possible missed platform path (UNVERIFIED).** macOS has AuthenticationServices credential provider extensions through which third-party apps supply passwords and passkeys to the system. Whether that fits better than a browser extension for PD-22 and Ego Lite was not checked here; flag it for the browser research track.

**C-8. PD consistency.** No recommendation conflicts with a PD decision once corrected. R-7 (Homebrew) conflicts with PD-24 in spirit, correctly escalated. R-6's Touch ID before update is consistent with PD-06; with PD-04 every update also costs an unlock, as stated. PD-25 forbids a system-trust CA, which correctly rules out Agent Vault and any MITM design. PD-23 needs C-1 to hold.

### 8.3 Still UNVERIFIED after this pass

- CVE-2025-0509 details (NVD page returned no content).
- Whether a CryptoKit Secure Enclave `dataRepresentation` is bound to the creating app (forum thread 786223 rate limited).
- Whether Swift macros run sandboxed at build time.
- Homebrew's unsigned-cask disable date and the 5.0.0 notarization claim.
- CISA alerts (Shai-Hulud, Nx Console, Axios): 403 on fetch.
- 1Password for Agents with a local browser driven by Claude Code.
- App Management protection strength and bypasses (secondary sources only).
- Developer Account Help capability table cell for Keychain sharing under Developer ID (checkmarks not extracted; DTS statement used instead).
- Offline Gatekeeper behavior without a stapled ticket.
