# R2: Secure Enclave, Touch ID approvals and key hierarchy

**Note (2026-12-09):** the product is named Kexat (PD-56); "the vault" in this record means the product unless it names the vault file or database. The role account written `_vault` here is now `_kexat`. Later decisions changed where the code runs: the core is written in Rust and the Swift app holds the Secure Enclave keys and shows the Touch ID prompt, talking to the core over a local Unix socket instead of XPC (PD-50, ADR 0044). The Rust cryptography set replaces CryptoKit in the core (PD-51, ADR 0045). The Secure Enclave and Touch ID findings below stay valid for the app. Kexat locks on restart, logout, crash and update only, with no idle auto-lock (PD-52).

**Status:** research record, written 2026-12-06. Design phase only: no code was written, nothing was installed, no experiment was run on this machine. Every URL below was fetched on 2026-12-06 unless marked UNVERIFIED. Where this file says "DTS engineer", it means an Apple Developer Technical Support engineer answering on the Apple Developer Forums: that is an Apple employee's statement, not documentation.

**Inputs read:** PRD section 0 (PD-01 to PD-28) and earlier project research (D-01 to D-18, OQ-04).

**One-paragraph answer.** The Kexat core (PD-26, its own system account, run by launchd as a daemon) cannot hold a biometry-gated Secure Enclave key or show a Touch ID prompt. Apple's own technical note says the data protection keychain, which Touch ID protection and Secure Enclave protection both need, works only in a user login context and is not usable from a daemon. So the biometric key and the prompt must live in a small app that runs in the owner's login session (the Kexat app). The core holds only the matching public key and verifies signatures (PD-23). The vault master key is wrapped to a second Secure Enclave key (unlock slot) and to the recovery key (recovery slot). After one Touch ID at startup the app hands the unwrapped master key to the core over a code-signature-checked XPC connection, and the core keeps it in memory so Free secrets work with the screen locked (D-07). This design is sound, but three things remain unproven and need a hands-on test on a real Mac: that no other same-user process can reach the key, whether a password or Apple Watch path exists next to the fingerprint, and what happens on a Mac without Touch ID.

---

## 1. Questions

- Q1. Which Apple APIs give a biometry-gated Secure Enclave key, and which access control flags and LocalAuthentication settings apply (biometryCurrentSet, biometryAny, userPresence, privateKeyUsage, LAContext reuse, evaluatedPolicyDomainState)?
- Q2. Can a LaunchDaemon, or a process under a separate system account, use Secure Enclave keys with biometry? Which keychain (data protection or file-based) is available to daemons and to other accounts? Which process must hold the biometric key and show the prompt?
- Q3. PD-23: what exactly must the signed approval cover to stop replay and substitution? How does the app prove it is the genuine app?
- Q4. Touch ID prompt text: can the caller set it, can another same-user process show a look-alike prompt, what does Apple say about LocalAuthentication UI trust? What does Apple's Touch ID keyboard change? What about Macs without Touch ID?
- Q5. Key hierarchy for data at rest: vault master key, wrapping, recovery key wrapping, unlock after restart (PD-04), and Free secrets usable while the screen is locked (D-07).

---

## 2. Findings

Format per finding: claim, evidence (URL, date checked 2026-12-06), confidence, status. VERIFIED means I read it in a primary source during this run. UNVERIFIED means from memory, a forum anecdote, or a source that I could not confirm.

### 2.1 Platform and API facts

**F1. The Secure Enclave only creates, holds and uses NIST P-256 keys, and key material cannot be moved in or out.**
- Evidence: "Works only with NIST P-256 elliptic curve keys... can only be used for creating and verifying cryptographic signatures, or for elliptic curve Diffie-Hellman key exchange". "Can't encode preexisting keys... Not having a mechanism to transfer plain-text key data into or out of the Secure Enclave is fundamental to its security." Hardware floor: "a Mac with the Touch Bar and Touch ID or with an M1 or later processor". https://developer.apple.com/documentation/security/protecting-keys-with-the-secure-enclave (fetched as https://developer.apple.com/tutorials/data/documentation/security/protecting-keys-with-the-secure-enclave.json).
- Consequence: a Secure Enclave key can never be backed up or moved to a new Mac. Recovery (D-11, PD-19) needs a portable second path. The Secure Enclave can wrap or unwrap a master key but cannot store an arbitrary secret.
- [corrected in verification] "Only P-256" is true for the Security framework (`SecKey`) path that the quoted article describes, but it is out of date for CryptoKit. CryptoKit's `SecureEnclave` namespace also lists `MLKEM768`, `MLKEM1024`, `MLDSA65` and `MLDSA87`, all macOS 26.0 or later, and their private key types take an `accessControl` argument. https://developer.apple.com/documentation/cryptokit/secureenclave and https://developer.apple.com/documentation/cryptokit/secureenclave/mlkem768/privatekey (checked 2026-12-06). The SE ML-KEM key conforms to `KEMPrivateKey`, not to an HPKE Diffie-Hellman key type, and the only post-quantum HPKE suite listed (`XWingMLKEM768X25519_SHA256_AES_GCM_256`) is a hybrid with X25519, which the Secure Enclave does not do, so a post-quantum slot D is not available as a ready standard envelope today. The design keeps P-256.
- Confidence: high. VERIFIED.

**F2. Access control flag semantics.**
- `biometryCurrentSet`: "Constraint to access an item with Touch ID for currently enrolled fingers, or from Face ID with the currently enrolled user." Discussion: "The item is invalidated if fingers are added or removed for Touch ID, or if the user re-enrolls for Face ID." https://developer.apple.com/tutorials/data/documentation/security/secaccesscontrolcreateflags/biometrycurrentset.json
- `biometryAny`: "Constraint to access an item with Touch ID for any enrolled fingers, or Face ID." "The item is still accessible by Touch ID if fingers are added or removed". https://developer.apple.com/tutorials/data/documentation/security/secaccesscontrolcreateflags/biometryany.json
- `userPresence`: "Constraint to access an item with either biometry or passcode." "Biometry doesn't have to be available or enrolled... equivalent to specifying `biometryAny`, `or`, and `devicePasscode`." https://developer.apple.com/tutorials/data/documentation/security/secaccesscontrolcreateflags/userpresence.json
- `privateKeyUsage`: "Enable a private key to be used in signing a block of data or verifying a signed block." "Without the flag, key generation still succeeds, but signing operations that attempt to use it fail" (from the Secure Enclave article in F1). https://developer.apple.com/tutorials/data/documentation/security/secaccesscontrolcreateflags/privatekeyusage.json
- Consequence: `userPresence` is wrong for this product, because it accepts a passcode and breaks PD-05 (no typed-password fallback). `biometryCurrentSet` is right for approvals: adding a finger needs the Mac password (F8; the earlier reference to F11 was wrong [corrected in verification]), and the key dies when the finger set changes. Cost: every fingerprint change invalidates the key and forces a re-enrolment flow (section 4).
- Confidence: high. VERIFIED.

**F3. The Secure Enclave article contradicts itself on password fallback.** It says that with `biometryAny` the key is available "only when the system can authenticate the user with Touch ID or Face ID (or a fallback passcode)". The flag pages (F2) do not mention a passcode path for `biometryAny` or `biometryCurrentSet`. Which is true on macOS for a Secure Enclave key is not settled by documentation. This is a test item (section 6, T3). Source: F1 URL.
- Confidence on "unknown": high. UNVERIFIED as to the real behaviour.

**F4. LocalAuthentication reuse and policies.**
- `touchIDAuthenticationAllowableReuseDuration`: "If the user unlocks the device using Touch ID within the specified time interval, then authentication for the receiver succeeds automatically, without prompting the user for Touch ID." "The default value is `0`, meaning that Touch ID authentication isn't reused." Maximum is the constant `LATouchIDAuthenticationMaximumAllowableReuseDuration`; its numeric value is not stated on its page. https://developer.apple.com/tutorials/data/documentation/localauthentication/lacontext/touchidauthenticationallowablereuseduration.json and https://developer.apple.com/tutorials/data/documentation/localauthentication/latouchidauthenticationmaximumallowablereuseduration.json
- `LAPolicy.deviceOwnerAuthentication`: "In macOS with Touch ID, Apple Watch, or the user's password." "In macOS, the system simultaneously looks for a nearby, paired Apple Watch... When these options aren't available, the system prompts the user for the device passcode or user's password." The dialog has "a fallback button... When the user taps the fallback button, the system reverts to asking for the device passcode or user's password." https://developer.apple.com/tutorials/data/documentation/localauthentication/lapolicy/deviceownerauthentication.json
- `LAPolicy.deviceOwnerAuthenticationWithBiometrics`: "User authentication with biometry." https://developer.apple.com/tutorials/data/documentation/localauthentication/lapolicy.json
- Consequence: PD-02 ("never reuse an earlier approval") and PD-06 (no grace window) require reuse duration 0 and a fresh LAContext per approval. Never use `deviceOwnerAuthentication` for vault approvals, because it allows password and Watch. The approval's real gate is the key's own access control (F2), not an LAContext policy check, because a policy check returns a boolean in the caller's process and a boolean can be faked by code in that process (this is the "flag, not signature" point of PD-23).
- Confidence: high. VERIFIED.

**F5. `evaluatedPolicyDomainState` is per-process and deprecated.** "The value of this property is different in different processes, so you can't compare the value from one app to the value from another app." Marked deprecated in macOS 15.0. https://developer.apple.com/tutorials/data/documentation/localauthentication/lacontext/evaluatedpolicydomainstate.json
- Consequence: do not use it to detect finger changes. Rely on key invalidation (F2) instead. Its replacement `LAContext.domainState` (type `LADomainState`) exists on macOS 15.0 and later. [corrected in verification: previously UNVERIFIED] https://developer.apple.com/documentation/localauthentication/lacontext/domainstate (checked 2026-12-06). Its page has no description, so whether it is comparable across processes is UNVERIFIED.
- Confidence: high. VERIFIED (deprecation and per-process note).

**F6. The Touch ID dialog shows the app name and the caller's reason text.**
- `localizedReason`: "The localized explanation for authentication shown in the dialog". "It should not contain the app name, because that appears elsewhere in the authentication dialog. In macOS this appears in the dialog title". https://developer.apple.com/tutorials/data/documentation/localauthentication/lacontext/localizedreason.json
- Login sample: "The name of your app already appears before the reason you give". https://developer.apple.com/tutorials/data/documentation/localauthentication/logging-a-user-into-your-app-with-face-id-or-touch-id.json
- Consequence: the caller sets the reason string. The reason is not part of what the Secure Enclave signs (F1, F2 show no such input). So the prompt text is user-interface only and gives no security by itself. The popup in the Kexat app (PD-06, P-09) is where the owner reads the request.
- Confidence: high. VERIFIED.

**F7. Apple publishes nothing I could find about who can show a Touch ID dialog, or whether another process can show a look-alike.** A web search for LocalAuthentication UI trust, `LocalAuthenticationRemoteService` and spoofing returned only forum threads about unrelated issues and one thread saying the Authorization Services plug-in checks for Apple-signed callers (a different path). I found no statement on how the displayed app name is derived for an unbundled command-line binary. Apple's guide pages do not address it either.
- Confidence: medium that no primary statement exists (search is not proof). UNVERIFIED on the behaviour. Test T5.
- Reasoning that does not depend on it: a look-alike prompt from another process only gets a signature from a key that process can use. If the vault's key is unreachable to it (F9, F10), the fake gains nothing except training the owner to touch the sensor. The remaining attack is a phished password dialog, which MITRE ATT&CK T1056.002 documents (taken from earlier project research, not re-fetched here).

**F8. Touch ID on a Mac has hard availability limits.**
- Apple: you need your password to use Touch ID when "You haven't logged in to your account since you last logged out, including by shutting down or restarting your Mac", "You haven't unlocked your Mac in more than 48 hours", "You're changing Touch ID settings", "Your fingerprint isn't recognised five times in a row", or "Your Mac is set up to log in automatically." https://support.apple.com/en-gb/102356
- Platform Security: "Touch ID doesn't replace the need for a device passcode or user password" after startup, restart, or logout. Changing or removing fingerprints always requires the password. https://support.apple.com/guide/security/touch-id-and-face-id-security-sec067eb0c9e/web
- Touch ID keyboard: the keyboard "performs the role of the biometric sensor... does not store biometric templates or perform matching"; it "needs to be securely paired to the Secure Enclave"; "can be used with any Mac with Apple silicon"; a Mac keeps up to five pairings; traffic is "encrypted by AES-GCM with a key length of 256 bits". https://support.apple.com/guide/security/secure-intent-and-connections-to-the-secure-enclave-secf60513daa/web (the fetched page was the "Magic Keyboard with Touch ID" section). Models with USB-C need macOS Sequoia 15.1 or later per https://support.apple.com/en-gb/102356.
- Clamshell (closed lid) with the built-in sensor: neither page mentions it. UNVERIFIED. Test T9.
- Consequence: Ask approvals are impossible after a restart until the owner has typed the macOS password once, then Touch ID works. This fits PD-04 (Kexat is locked at start anyway). The 48-hour rule means an owner who never touches the Mac for two days must type the password first. Auto-login Macs cannot use Touch ID at all until the next password login. Kexat must tell the owner this in its refusal text (PD-05).
- Confidence: high. VERIFIED.

**F9. Biometry-protected and Secure Enclave-protected keychain items require the data protection keychain, which is available only in a user login context, not to daemons.**
- TN3137 raw text (I fetched the JSON and read the text, not a summary): "Some keychain features require the data protection keychain, including: iCloud Keychain... Protecting an item with biometrics (Touch ID and Face ID)... Protecting a key with the Secure Enclave." "The data protection keychain is only available in a user login context. You can't use it, for example, from a daemon." "Programs that run outside of a user context, like a daemon, must target the file-based keychain." In the system context "the search list includes just the System keychain". "macOS builds the list of data protection keychain access groups available to your program from its code signing entitlements. These entitlements must be authorized by a provisioning profile." https://developer.apple.com/documentation/technotes/tn3137-on-mac-keychains (read via https://developer.apple.com/tutorials/data/documentation/technotes/tn3137-on-mac-keychains.json).
- DTS engineer (forum thread 786171, accepted answer, May 2025): the data protection keychain requires "an App ID that's authorised by a profile" and "to be running in a user context". "If you're building a `launchd` daemon then that last point is a showstopper." Standalone executables can carry a profile via the app-wrapper technique, "This works for, say, `launchd` agents and command-line tools. It won't work for `launchd` daemons". https://developer.apple.com/forums/thread/786171
- Confidence: high (documentation plus DTS). VERIFIED.

**F10. CryptoKit Secure Enclave keys do work from a daemon without the data protection keychain, but only without a biometry gate, and Apple has not documented or supported this.**
- DTS engineer, thread 804612 (Nov 2025, "Recommended"): "AFAICT this does actually work. However, there's one significant wrinkle." The key access class defaults to `kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly`, so a daemon that needs the key before any user logs in must use `kSecAttrAccessibleAlways`. [corrected in verification] `kSecAttrAccessibleAlways` is deprecated since macOS 10.14 (https://developer.apple.com/documentation/security/ksecattraccessiblealways, checked 2026-12-06), and the same DTS post says to use it only for keys needed before any login; a daemon that serves only logged-in users should keep the default `AfterFirstUnlockThisDeviceOnly`. "Is it supported? And I don't have an official answer to that... without documentation you're essentially trading in implementation details." "The Secure Enclave doesn't store keys. Rather, it wraps the key... It's then up to you as to where you want to store the wrapped key." https://developer.apple.com/forums/thread/804612?answerId=865384022
- DTS engineer, thread 799625: first answer "Using the SE from a launchd daemon is not supported"; a later correction (shown as "Nov '26" on the page) says the Secure Enclave part is "wrong, or at least it's wrong for modern iterations of Apple CryptoKit" while "The bit about the data protection keychain is still true." https://developer.apple.com/forums/thread/799625 . The same correction appears at https://developer.apple.com/forums/thread/786171. Date note: the pages show "Nov '25" on 804612 and "Nov '26" on 799625 and 786171. I record the dates as displayed and cannot reconcile them; today is 2026-12-06, so a Nov 2026 correction pointing at a Nov 2025 answer is plausible.
- DTS engineer, thread 115833 (April 2019): Secure Enclave key generation from a launchd daemon failed with `errSecInternal` (-26276) and `setoken` logs "The connection to service named com.apple.CoreAuthentication.agent was invalidated". `com.apple.CoreAuthentication.agent` is published by a launch agent limited to session types Aqua, LoginWindow and Background. "I suspect that there's no way to make this work, but I can't be 100% sure". https://developer.apple.com/forums/thread/115833 . Pre-CryptoKit; the cause (no CoreAuthentication in a daemon context) is what matters for biometry.
- Consequence: a daemon can at most use a non-biometric Secure Enclave key (hardware binding, no owner presence). A biometry-gated key needs the CoreAuthentication UI agent, which exists only in a user session (inferred from the 2019 thread and F9; not stated by Apple as a rule for biometry). The prompt cannot come from the core.
- Confidence: medium. These are DTS statements and forum anecdotes, not documentation. The conclusion "the core cannot show the prompt" is high-confidence because it also follows from F9 plus the obvious fact that a daemon has no screen. Status: VERIFIED that the statements exist; UNVERIFIED that the behaviour holds on current macOS (test T1).

**F11. Who can use a Secure Enclave key stored in the keychain is decided by the keychain access group, which is decided by code signing entitlements and a provisioning profile.**
- Platform Security: "Keychain items can be shared only between apps from the same developer." Access groups are enforced "through code signing, provisioning profiles, and the Apple Developer Program." "ACLs are evaluated inside the Secure Enclave". "The secret key always requires a round trip through the Secure Enclave." https://support.apple.com/guide/security/keychain-data-protection-secb0694df1a/web
- DTS engineer (thread 723715, Jan 2023, accepted): "only apps from the same team can share keychain items", and a Secure Enclave key can be shared across apps of one team through a shared access group; a different team's app: "That's not supported." https://developer.apple.com/forums/thread/723715
- DTS engineer (thread 810676, Jan 2026): two apps with the same access group and signing identity can both use a Secure Enclave key; "It seems pretty reasonable to me." https://developer.apple.com/forums/thread/810676
- Consequence: access control to a Secure Enclave key in the keychain is team-and-access-group scoped, not per-process. Any code that can obtain the Kexat app's access group entitlement (the Kexat team's own signed binaries) can use the key. Another same-user app from another team cannot. This is the barrier PD-23 depends on.
- [added in verification] Strongest primary source for this rule: TN3125 says `keychain-access-groups` is a restricted entitlement that "must be authorized by a provisioning profile", and "the fact that the `keychain-access-groups` entitlement must be authorized by a profile means that other developers can't impersonate your app in order to steal its keychain items." https://developer.apple.com/documentation/technotes/tn3125-inside-code-signing-provisioning-profiles (checked 2026-12-06). Note what it does not cover: every past signed build of the Kexat app carries the same access group (see section 8, downgrade).
- Confidence: high for the rule, medium for "unforgeable by a same-user agent" (never tested by Apple's documentation against an adversarial same-user process). Status: VERIFIED for the rule, UNVERIFIED for the adversarial claim (test T2).

**F12. A CryptoKit Secure Enclave key blob (`dataRepresentation`) is not documented as bound to the creating app.** Apple's page says only "A data representation of the private key." https://developer.apple.com/tutorials/data/documentation/cryptokit/secureenclave/p256/signing/privatekey.json . A forum experiment (search summary of forum threads including 786223 and 810676) reports another process, even a different Team ID or unsigned, could sign with the blob. I did not open that thread. The DTS statement that "it wraps the key in such a way that only it can unwrap it" (F10) says the Enclave wraps, not that the app is bound.
- Consequence: treat the blob as a bearer token for the key. If any same-user process can read the blob (for example a file in the owner's home), it can ask the Secure Enclave to use the key, raise its own Touch ID prompt, and get a valid signature over bytes it chose. That is exactly the attack OQ-04 warned about. The blob must therefore never be a file, and must live only in a keychain item that is locked to Kexat's access group, or the app must use the persistent `SecKey` form where it never handles the blob.
- [corrected in verification] This is no longer only an anecdote. In thread 786223 the DTS engineer replied in May 2026 "Agreed", said "I no longer believe that the key is tied to your App ID", and reproduced passing an SE-protected key between two apps (on iOS 26.4.2). The claims that a different Team ID or an unsigned process can use the blob come only from the original poster and are not confirmed by Apple. https://developer.apple.com/forums/thread/786223 (checked 2026-12-06). Consequence: the keychain access group is the only barrier between a same-user process and Kexat's Secure Enclave keys; the Secure Enclave itself does not check which app asks.
- Confidence: medium-high (DTS reproduction on iOS, not documentation, not tested on macOS). Test T2 covers it.

**F13. No hardware attestation of a Secure Enclave key exists on macOS that I can find.** `DCAppAttestService.isSupported` is documented as false on a Mac, including Mac Catalyst and iOS apps on Apple silicon. https://developer.apple.com/tutorials/data/documentation/devicecheck/dcappattestservice/issupported.json . The core therefore cannot cryptographically verify that a submitted public key lives in a Secure Enclave, or that the Kexat app made it. Other attestation paths (Managed Device Attestation, MDM) need MDM and are out of scope; I did not research them.
- Consequence: first enrolment of the approval public key is trust-on-first-use, and re-enrolment must be authorised by something an agent cannot produce, which is the recovery key (PD-14 step 4, PD-20).
- Confidence: high for App Attest on Mac. VERIFIED. High that no other path was found, medium on completeness. UNVERIFIED for "none exists".

**F14. XPC can enforce a code-signing requirement on the peer.** `NSXPCConnection.setCodeSigningRequirement(_:)`: "Use this method to enforce a code-signing requirement on the peer process of an XPC connection... If new messages don't match the requirement, the connection becomes invalidated." macOS 13.0+. https://developer.apple.com/tutorials/data/documentation/foundation/nsxpcconnection/setcodesigningrequirement(_:).json . The C function `xpc_connection_set_peer_code_signing_requirement` exists on macOS 12.0 and later. [corrected in verification: previously UNVERIFIED] https://developer.apple.com/documentation/xpc/xpc_connection_set_peer_code_signing_requirement(_:_:) (checked 2026-12-06).
- Confidence: high for the API. VERIFIED.

**F15. Hardened runtime blocks the usual same-user injection routes unless exception entitlements are added.** "protects the runtime integrity of your software by preventing certain classes of exploits, like code injection, dynamically linked library (DLL) hijacking, and process memory space tampering." Exceptions: `com.apple.security.cs.allow-dyld-environment-variables`, `com.apple.security.cs.disable-library-validation`, `com.apple.security.cs.debugger`. Notarization requires hardened runtime. https://developer.apple.com/tutorials/data/documentation/security/hardened-runtime.json . I could not fetch the `get-task-allow` page (404), so its exact effect on debugger attach is UNVERIFIED here. The OQ-04 review cites an Apple page for it (not re-fetched).
- Confidence: high for hardened runtime text. VERIFIED.

**F16. The Secure Enclave matches the fingerprint, and the main processor cannot read the sensor data.** "the Secure Enclave compares incoming data from the biometric sensor against the stored templates". "The processor forwards the data to the Secure Enclave but can't read it." Hardware: all Apple silicon Macs and Intel Macs with a T2 chip have a Secure Enclave. https://support.apple.com/guide/security/touch-id-and-face-id-security-sec067eb0c9e/web and https://support.apple.com/guide/security/secure-enclave-sec59b0b31ff/web
- Consequence: an agent controlling the screen cannot fake a fingerprint match through software; it can only act on prompts that need no fingerprint, or trick the owner. This is the factual basis of PD-23. It says nothing about a password or Watch path (F3).
- Confidence: high. VERIFIED.

**F17. Apple CryptoKit's Secure Enclave key-agreement key conforms to the HPKE private key protocol, so a standard RFC 9180 envelope can be unwrapped by the Secure Enclave.** `SecureEnclave.P256.KeyAgreement.PrivateKey` conforms to `HPKEDiffieHellmanPrivateKey`; `HPKE.Recipient(privateKey:ciphersuite:info:encapsulatedKey:)` exists (macOS 14.0+); suite `HPKE.Ciphersuite.P256_SHA256_AES_GCM_256` exists. https://developer.apple.com/tutorials/data/documentation/cryptokit/secureenclave/p256/keyagreement/privatekey.json , https://developer.apple.com/tutorials/data/documentation/cryptokit/hpke/recipient.json , https://developer.apple.com/tutorials/data/documentation/cryptokit/hpke/ciphersuite.json . RFC 9180: base mode "there is no authentication of the remote party at all", it provides message secrecy; per-context binding via `info`. https://www.rfc-editor.org/rfc/rfc9180.html
- Open point: whether decapsulation with a biometry-gated Secure Enclave key triggers the Touch ID prompt as expected. UNVERIFIED (test T6). The page text did not state that the `SK` generic constraint accepts the Secure Enclave type; the conformance on the key page implies it.
- Alternative: `SecKeyAlgorithm.eciesEncryptionCofactorVariableIVX963SHA256AESGCM` (macOS 10.13+). The page has no description at all, so its precise format and whether the Secure Enclave runs it are UNVERIFIED. https://developer.apple.com/tutorials/data/documentation/security/seckeyalgorithm/eciesencryptioncofactorvariableivx963sha256aesgcm.json . Apple's Secure Enclave article names the sibling algorithm `kSecKeyAlgorithmECIESEncryptionCofactorX963SHA256AESGCM` for Secure Enclave encryption (F1 URL). `ecdsaSignatureMessageX962SHA256` exists since macOS 10.12 (page has no description). https://developer.apple.com/tutorials/data/documentation/security/seckeyalgorithm/ecdsasignaturemessagex962sha256.json
- Confidence: high that the types exist, medium that the biometry flow works end to end. Mixed.

**F18. HKDF is fit for a high-entropy recovery key and unfit for a password.** RFC 5869: input key material "may already be a good pseudorandom key" and then "the 'extract' stage is not necessary"; "The extract step in HKDF can concentrate existing entropy but cannot amplify entropy"; deriving from "a source of low entropy, such as a user's password" needs a slow password KDF. `info` "bind[s] the derived key material to application- and context-specific information." https://www.rfc-editor.org/rfc/rfc5869.html . The PD-20 recovery key has 26 Crockford base32 characters, which is 26 x 5 = 130 bits (arithmetic from the PRD format, not an Apple fact). That is enough that HKDF alone is fine, with no Argon2.
- Confidence: high. VERIFIED.

**F19. WebAuthn's approach to challenges and signing is the model to copy.** "challenges MUST contain enough entropy to make guessing them infeasible. Challenges SHOULD therefore be at least 16 bytes long." The Relying Party "SHOULD store the challenge temporarily until the operation is complete." "The authenticator signs over the client data, but is otherwise not interested in its contents." https://w3c.github.io/webauthn/ (sections 13.5.3 and the signature overview, fetched with curl as the W3C TR URL returned a bot challenge; I did not bypass it).
- Consequence: copy the pattern (core makes a random single-use challenge and checks the signature against its stored copy). Also copy the limit: a signature proves a key and a finger, not that the owner understood the text.
- Confidence: high. VERIFIED.

**F20. Deterministic encoding exists as a standard.** RFC 8949 section 4.2.1 core deterministic encoding: shortest integer and length forms, definite lengths only, map keys sorted bytewise. https://www.rfc-editor.org/rfc/rfc8949.html (first 100000 characters read; later parts unread).
- Confidence: high for the three rules quoted. VERIFIED.

### 2.2 Daemon and system-account consequences (answer to Q2)

| Question | Answer | Evidence |
|---|---|---|
| Can a launchd daemon use the data protection keychain? | No. | F9, TN3137 and DTS. VERIFIED. |
| Can a daemon use a biometry-protected keychain item? | No. Biometric item protection needs the data protection keychain (F9). | VERIFIED. |
| Can a daemon use any Secure Enclave key? | Probably yes via CryptoKit, no biometry, undocumented and unsupported. | F10, medium. |
| Can a daemon show Touch ID? | No evidence it can; the 2019 thread points the other way. | F10. UNVERIFIED on current macOS (T1). |
| Which keychain does a daemon get? | Only the file-based System keychain. | F9. VERIFIED. |
| Can a second user account, under a separate system account (for example `_kexat`), use the owner's keychain? | No. Each user has exactly one data protection keychain, "The system selects the correct keychain based on the context of the caller." A system account with no login has no user context. | F9. VERIFIED for the rule; the exact behaviour of a hidden role account is UNVERIFIED. |
| Which process holds the biometric key and shows the prompt? | An app (or a user-session launch agent) running in the owner's login session. | Follows from the rows above. |
| Does the Kexat app need a provisioning profile? | Yes: the keychain access group comes from entitlements "authorized by a provisioning profile" (F9). The profile must be embedded in the app bundle. [corrected in verification] A Developer ID provisioning profile works: TN3125 says "macOS supports provisioning profiles for both App Store and Developer ID distribution" and that Developer ID profiles expire "far in the future"; Apple's capability table ticks "Keychain sharing" for Developer ID. https://developer.apple.com/documentation/technotes/tn3125-inside-code-signing-provisioning-profiles and https://developer.apple.com/help/account/reference/supported-capabilities-macos (checked 2026-12-06). | VERIFIED on paper; behaviour still to confirm in T7. |

---

## 3. Options compared

### 3.1 Where the approval key lives (answer to "who holds the biometric key")

| Option | Pros | Cons | Security | Reliability | Performance | Operational cost |
|---|---|---|---|---|---|---|
| A. Vault app in the owner's session holds a persistent biometry-gated Secure Enclave key (SecKey, data protection keychain, team access group). Core stores the public key and verifies signatures. | Only design that Apple documents end to end (F1, F2, F9, F11). Matches PD-23. Prompt appears where the owner is. Key bytes never held by the app. | Key lives in the owner's account, so the isolation of PD-26 does not cover the approval key. Same-user processes can ask the app (not the key) to sign if the app exposes a path. Deleting `~/Library/Keychains` kills the key (denial of service). Needs provisioning profile and Apple Developer membership. | Strong if access group lock holds (T2). | Dies if fingers change or the Mac is erased; recovery key re-enrols. Needs the login session. | Prompt latency is user time; signature is milliseconds. | Signing identity, profile renewal, notarization. |
| B. Core (daemon, `_kexat` account) holds a Secure Enclave key via CryptoKit, no biometry, and a separate GUI prompt acts as a policy gate. | No keychain dependency; works before login. | Not a biometric signature, so the core cannot prove a finger was present. Any root process can use the key. Apple "trading in implementation details" (F10). Approval collapses to "GUI said yes", which PD-23 forbids. | Weak for approvals. | Depends on undocumented behaviour. | Fast. | Low. |
| C. Core under the owner's account in a LaunchAgent instead of PD-26's separate account. | Core and key together; simplest; DP keychain available. | Loses PD-26: any agent under the owner's account can read, change or delete the vault's files. | Weak against the main threat. | Good. | Fast. | Lowest. |
| D. CryptoKit blob in a file. | Simple, portable code. | Blob is a bearer token for the key (F12); any same-user process may use it and show its own prompt. | Fails PD-23. | OK. | Fast. | Low. |

Result: A is the only option that satisfies PD-23, PD-26 and PD-05 together. B, C and D are rejected. The cost of A is stated plainly in section 5 (systemic risks).

### 3.2 How the vault master key is wrapped for the device slot

| Option | Pros | Cons | Security | Reliability | Performance | Operational cost |
|---|---|---|---|---|---|---|
| 1. SecKey ECIES: `SecKeyCreateEncryptedData` with the public key (core can wrap with the public key only); unwrap with `SecKeyCreateDecryptedData` in the app, key gated by biometryCurrentSet. | Apple's own algorithm; one call; app never handles key bytes; the core wraps with the public key only. | Apple-specific wire format; the algorithm page has no description; whether the Secure Enclave runs the `VariableIV` variant is UNVERIFIED. [corrected in verification] Apple's Secure Enclave article names `eciesEncryptionCofactorX963SHA256AESGCM` (not the `VariableIV` variant) as the algorithm to use with a Secure Enclave key, so test that one first in T6 and treat `VariableIV` as the unproven variant. Fine here since recovery is a separate slot. | Good. | Depends on T6. | Fast. | Low. |
| 2. CryptoKit HPKE (RFC 9180), recipient is a `SecureEnclave.P256.KeyAgreement.PrivateKey`. | Open standard; cross-checkable by any HPKE library; `info` and `aad` bind context; no hand-assembled construction. | macOS 14+ floor; the app handles the key blob in memory (must live only in a locked keychain item); biometry on decapsulation UNVERIFIED. | Good, if the blob never leaves the keychain item. | Depends on T6. | Fast. | Low. |
| 3. Hand-built ECDH + HKDF + AEAD. | Works on any macOS. | A custom composition. Prohibited by project rule "no custom cryptography". | Unknown. | n/a | n/a | n/a |
| 4. Keychain generic-password item with a biometry access control holding the master key. | Simple API. | Master key becomes a keychain item in the owner's account; item lifetime, backup and sync semantics are Apple's; harder to test. | Medium. | Lost with the keychain. | Fast. | Medium. |
| 5. Passphrase-derived key. | Portable. | Violates PD-05 (no typed password) and invites offline guessing; Argon2-class cost. | Weaker. | Good. | Slow by design. | Medium. |

Result: option 1 or 2; choose after T6. Default to option 1 for the key-handling reason (the app never holds key bytes), fall back to option 2 if ECIES decryption does not run in the Secure Enclave, and keep the blob only inside an access-group keychain item. Reject 3, 4 and 5.

### 3.3 How the unwrapped key reaches the core

| Option | Pros | Cons | Security |
|---|---|---|---|
| App sends the unwrapped key to the core over XPC with `setCodeSigningRequirement` pinning team ID and bundle ID in both directions (F14). | Native, authenticated, local only. Core keeps the key in memory so Free secrets work with the screen locked (D-07). | The key sits briefly in the app's memory and in the XPC message. Hardened runtime (F15) is the only protection for that memory against same-user code. | Acceptable for the stated threat model; listed as systemic risk R2. |
| Core never gets the key; Secure Enclave unlocks per use. | Smallest exposure. | Impossible: the daemon cannot reach a biometric key (section 2.2). | n/a |
| Core holds the key at rest unwrapped (device-only SE slot, no biometry). | Boots unattended. | Breaks PD-04 (locked at start) as a cryptographic property; becomes policy only. | Weak. |

Result: first option.

---

## 4. Recommendation for this product

### 4.1 Process split

- **Vault core** (launchd daemon, its own system account, PD-26): holds the master key in memory after unlock; stores the pinned approval public key; builds approval statements; verifies signatures; enforces expiry, single use and sessions; never prompts.
- **Vault app** (signed, notarized, hardened runtime, in the owner's login session): holds the biometric Secure Enclave keys; renders the popup from the core's statement; runs the Touch ID prompt; signs; unwraps the master key at startup and passes it to the core.
- **Rules:** the app must expose no scripted way to approve (no URL scheme, AppleScript command, App Intent or command-line flag that signs without the popup). The same-user agent can launch the genuine binary, so the only approval path must be the on-screen popup plus a finger (this is the "agent that controls the screen" limit that PD-23 already states).

### 4.2 Keys

Two separate Secure Enclave P-256 keys, created in the app with `kSecAttrTokenIDSecureEnclave`, permanent, in the data protection keychain, under the Kexat team access group, `kSecAttrAccessibleWhenUnlockedThisDeviceOnly`, flags `privateKeyUsage` plus `biometryCurrentSet`:

1. **Approval key** (ECDSA, `ecdsaSignatureMessageX962SHA256`): signs approval statements (PD-23).
2. **Unlock key** (key agreement or ECIES decrypt): unwraps the master key slot at startup (PD-04).

Why two: key separation by purpose, and a different invalidation story. Whether `WhenUnlocked` is the right class on macOS, where Apple says "Data Protection isn't used directly to enforce these guarantees" (F11 page, Mac specifics), is UNVERIFIED (T8).

Use `biometryCurrentSet` for both (challenged in section 8.2, C3 [added in verification]). A fingerprint change invalidates them. Recovery path: the owner types the recovery key into the app (PD-20), the app creates new keys, and the core re-wraps the master key slot and re-pins the public key after verifying a proof derived from the recovery key (below). This is the only owner proof an agent cannot produce, and it fits PD-19 and PD-20.

### 4.3 Master key hierarchy

```
Recovery key (26 Crockford base32 chars, 130 bits, shown once, PD-20)
Vault master key VMK (256-bit random from the system CSPRNG, generated by the core)
  slot D (device): VMK wrapped to the unlock key public key (ECIES or HPKE)
  slot R (recovery): VMK wrapped by AEAD under HKDF-SHA256(recovery key, salt, info="vault/slot-R/v1")
  subkeys: HKDF-SHA256(VMK, info = purpose and record id) for database records, log integrity (HMAC), backup, keyed value hashes
```

- Slot D lives in the core's protected directory (readable only by the core account). A stolen disk image cannot unwrap it without the Secure Enclave and a finger.
- Slot R is also written into every backup (PD-18). A new Mac restores from backup plus the recovery key alone (PD-19), then rotates the VMK and creates new Secure Enclave keys (PD-19, P-07).
- Per-record subkeys through HKDF with the record id as `info` avoid managing nonces under one key; the database format itself is another document's decision.
- Rejected: wrapping the VMK with a password-derived key (PD-05), storing the VMK in a keychain item (option 4), unattended unlock through a no-biometry daemon key (option B).

### 4.4 Unlock and the screen lock (PD-04, D-07)

1. Core starts, VMK absent, state `locked`; every request, Free included, gets "vault locked" (PD-04).
2. Owner logs in to macOS (password; Touch ID is unavailable until then, F8). The app starts at login.
3. App asks the core for the slot D blob, runs one Touch ID prompt, decrypts, and sends the VMK to the core over the pinned-requirement XPC connection.
4. Core keeps the VMK in memory. Free requests need nothing more. A locked screen, sleep and the 48-hour Touch ID rule do not affect Free. Ask requests need a fresh Touch ID and therefore need the owner to have unlocked macOS with the password.
5. Core and app both zero the VMK buffers on lock state change. Core runs with hardened runtime, no core dumps, and memory locked.

### 4.5 PD-23 approval statement (what is signed)

Signed bytes (deterministic encoding per RFC 8949 section 4.2.1, fixed field order and types; or a fixed length-prefixed binary layout if CBOR is rejected; do not use free-form JSON):

| Field | Why it is there |
|---|---|
| `domain` = "vault-approval", `version` | Domain separation, so no other signature can be replayed here and the format can change. |
| `vault_id` | Random per-vault id. Stops a statement from one vault being accepted by another. |
| `key_id` | Hash of the approval public key. Binds to a key epoch (rotation, PD-19). |
| `request_id` (128-bit random) | Identifies exactly one pending request in the core. |
| `nonce` (core-generated, at least 16 random bytes, F19) | Freshness. Single use, stored by the core until the request ends. |
| `action` (use secret blind, hand-over, change value, owner action such as lower guard level, PD-06 types) | One fingerprint approves exactly one named change (PD-06). Stops an approval for "use" being used as "hand over" (PD-11). |
| `secret_id` and `secret_version` or record hash | Substitution: approval for secret A cannot be applied to secret B, or to a later value of A. |
| `place_of_use` canonical form, from Kexat's own record | Binds the approval to the recorded site or host (PD-25), not to the agent's claim. |
| `request_digest` (hash of the canonical request: method, host, header name; for a changed value, keyed hash of the new value) | Binds the approval to the actual operation. Keyed so the log cannot be used to guess a low-entropy value offline. |
| `session_id`, `agent_program` (verified identity, start time) | Approval covers only the session that asked (D-06, PD-03). The stated limit of PD-03 (an agent can start a new session) stays. |
| `issued_at`, `expires_at` (at most 5 minutes later, PD-07) and, for grants, `grant_until` (at most issued + 1 hour, PD-02) | Expiry. Core's clock decides. |
| `display_digest` (hash of the exact popup text the app rendered, supplied by the core) | Ties the signature to what the popup said. |

Core procedure:

1. Core creates the statement, stores its bytes under `request_id`, and sends the structured fields to the app.
2. App renders the popup from the fields, then asks the Secure Enclave to sign the core-provided bytes with a new `LAContext` (reuse duration 0, F4).
3. App returns the signature. The core verifies it against its stored bytes, not against bytes the app supplies; checks the request is still pending, unexpired and not already consumed; marks it consumed; mints an in-memory grant bounded by `grant_until` and the session.
4. Any other outcome is a refusal, and a timeout counts towards the PD-07 cut-off.

Attack coverage:

| Attack | Stopped by |
|---|---|
| Replay of an old signature | Single-use `nonce` and `request_id`, expiry. |
| Approval for one secret reused for another | `secret_id`, `secret_version`. |
| Approval for use reused for hand-over or value change | `action`. |
| Approval from vault A or an earlier key epoch | `vault_id`, `key_id`. |
| Approval used by a different session | `session_id`, `agent_program`. |
| Altered destination or request | `place_of_use`, `request_digest`. |
| App signs something other than what it showed | Only partly: `display_digest` records what was shown; a genuine app is trusted. A compromised app is out of scope. |
| Owner approves a request they misread | Not stopped. The signature proves a key and a finger, not understanding (F19). |
| Agent times a real request when the owner expects another Touch ID prompt | Not stopped; only one popup at a time, and a short code in the system sheet reason text that matches the popup (below) is a cheap mitigation. |

Prompt text: set `localizedReason` to a short fixed form such as "Approve vault request 7K2Q", where "7K2Q" is the first four base32 characters of the statement digest also shown in large type in the popup. The sheet already shows the app name (F6). This only helps an owner who checks. It adds no security against a fake window, because a fake window yields no valid signature (F7 reasoning).

### 4.6 How the app proves it is genuine

Three layers, none sufficient alone:
1. **Keychain access group (F11):** the approval key is usable only by code carrying the Kexat team's access group entitlement, authorized by a provisioning profile. Other-team same-user processes cannot reach it. Key lives only as a keychain item or a persistent SecKey, never a file (F12).
2. **Core checks the peer (F14):** `setCodeSigningRequirement` pinning team ID, bundle ID and hardened runtime flag on every connection to the core and in the other direction.
3. **Hardened runtime without `disable-library-validation` and without `allow-dyld-environment-variables` (F15):** blocks the usual injection routes. Release builds without `get-task-allow`.

First enrolment of the approval public key (F13: no attestation): the core accepts it only in the `uninitialized` state, only from a connection that passes the code-signing requirement, and then requires the recovery key to be typed back (PD-14 step 4) as proof before setup completes. Re-enrolment after a fingerprint change or a new Mac follows the same recovery-key proof.

### 4.7 Rejected alternatives (summary)

- Approval as a yes/no flag from the app: forbidden by PD-23; a flag can be faked by any code that can reach the core.
- `userPresence` or `deviceOwnerAuthentication` for approvals: accept password and Watch, contrary to PD-05.
- A daemon-held Secure Enclave key without biometry: not an owner-presence proof.
- Moving the core into the owner's account: loses PD-26.
- A file blob key: bearer token (F12).
- `biometryAny` for approvals: allows a finger added later. Only choose it if the re-enrolment flow proves too painful; this is a maintainer-level tradeoff (section 5). See section 8.2, C3, which argues the recovery-key exposure tips this toward `biometryAny` [added in verification].

---

## 5. Systemic risks

- **R1. The approval key and prompt must live in the owner's session, which narrows PD-26.** The core's files are protected by the separate account, but the approval key is in the owner's keychain, in the same account as the agents. Mitigation is the access group lock and hardened runtime. If T2 fails (another same-user process can use the key or the blob), PD-23 as written does not hold, and Kexat cannot claim approvals resist a same-user agent. This is the central risk.
- **R2. The master key passes through the app's memory and XPC after every unlock.** A same-user process that defeats hardened runtime, or steals the app's code signature, reads it. The core account cannot protect this step. If Kexat is distributed with a debug entitlement (`get-task-allow`) by accident, the protection is gone.
- **R3. The agent can delete the owner's keychain files** (`~/Library/Keychains/`). That destroys the Secure Enclave key references. Data is not lost (slot R and backups remain) but approvals and unlock are denied until recovery with the recovery key. It is a denial-of-service lever for any agent.
- **R4. Dependence on undocumented behaviour.** The "core cannot prompt" conclusion rests on TN3137 (documented) plus 2019 and 2025 DTS posts (statements). A change in macOS that allowed the core to use a biometric key would simplify the design, not break it. A change that removed same-team keychain access for the app would break it.
- **R5. Touch ID availability.** Restart, 48 hours, five failed attempts, auto-login (F8). On a Mac without Touch ID or a Touch ID keyboard, Ask cannot work at all (PD-05). A dead sensor blocks all Ask and owner actions (PD-06). [added in verification] The Magic Keyboard with Touch ID needs a Mac with Apple silicon (Lightning models macOS 11.4 or later, USB-C models macOS 15.1 or later; https://support.apple.com/en-gb/102356, checked 2026-12-06). So an Intel desktop Mac, including T2 models that have a Secure Enclave but no built-in sensor, can never use Ask or any PD-06 owner action, and cannot finish setup step 3 (PD-14). Owner actions that "need Touch ID" (PD-06) include viewing their own secrets (PD-13), so on such a Mac the owner cannot view their own values either. Worse, under PD-04 Kexat is locked at every start until a fresh Touch ID unwraps slot D, so on a Mac with no Touch ID Kexat never unlocks and every request, Free included, gets "vault locked". The same holds after any restart while the sensor is dead, the keyboard is unplugged or unpaired, or the unlock key was invalidated by a finger change: all agents stay blocked until Touch ID works again or the owner uses the recovery key. PD-05's wording ("Ask requests are refused") understates this and must change (section 8.2, C7).
- **R6. Fingerprint invalidation.** `biometryCurrentSet` kills both keys when a finger is added or removed. Owners with a household or injured finger may hit it. Recovery requires the recovery key.
- **R7. Provisioning and distribution.** The keychain access group requires a provisioning profile (F9). Open-source forks cannot reuse Kexat's team access group, so every fork needs its own Apple Developer identity and its own signing. This affects the AGPL community build story (PD-28) and OQ-30. [corrected in verification] A Developer ID provisioning profile supports Keychain sharing (TN3125 and Apple's capability table, see section 2.2), so the official build is not blocked; T7 still confirms behaviour. A user who builds from source without a paid Apple Developer account cannot get the access group at all, so the community build has no Secure Enclave approval key and cannot meet PD-23.
- **R8. A fake password dialog or any prompt the owner habitually approves** defeats the design. No cryptography fixes that. Touch ID sudo (`pam_tid`) makes a habitual touch grant root (taken from earlier project research, not re-fetched).
- **R9. The signature does not prove what the owner read.** Stated in F19 and section 4.5.

---

## 6. Open items needing a hands-on test on a real Mac

Each test is described, not run. Record macOS version, hardware, and whether a Touch ID keyboard was used.

- **T1. Can a launchd daemon show a biometric prompt or use a biometric key?** Make a test daemon (LaunchDaemon, own account, then `root`) call `SecKeyCreateRandomKey` with `kSecAttrTokenIDSecureEnclave` and `biometryCurrentSet`, and a CryptoKit equivalent. Expect failure or no prompt. Also try `kSecAttrAccessibleAfterFirstUnlock...` and `Always` variants without biometry. Start from a clean boot before login (Terminal or SSH starts hide the issue, as the DTS post warns).
- **T2. Can another same-user process reach the approval key or blob?** From a process with a different team ID, an unsigned binary, and an ad hoc signed binary: query by tag and access group, enumerate keychain items, try to use the key reference, and try to read the keychain item that holds a CryptoKit blob. Try hardened and non-hardened callers. Also: with the blob as a file in the home directory, can a different-team process rehydrate and sign? This confirms or refutes F12. Also test with the app launched through `open`, `exec`, and `DYLD_INSERT_LIBRARIES`.
- **T3. Is there a password or Apple Watch path?** For a key with `privateKeyUsage` plus `biometryCurrentSet`, and one with `biometryAny`: trigger a signature, then try Cancel, the fallback button, typing the macOS password, and a nearby Apple Watch. Also with 5 failed fingerprints. Record exactly what the sheet shows and what the key allows. Also test with `localizedFallbackTitle` set to an empty string (Apple documents that an empty string hides the fallback button [added in verification]). Never add the `companion` flag (macOS 15.0+, page has no description, semantics UNVERIFIED) or the `watch` flag (deprecated in macOS 15.0) to either key; T3 must confirm that a key without them refuses Apple Watch.
- **T4. Reuse.** Two signatures back to back from fresh `LAContext` objects with reuse duration 0, and from one context. Expect two prompts. Also check behaviour right after unlocking the Mac with Touch ID (the case Apple's reuse text describes).
- **T5. Prompt spoofing.** From an unbundled command-line binary, a bundled app named "Vault", and an app with Kexat's display name but another team: call `evaluatePolicy` with a look-alike reason. Record the app name shown in the sheet. Check whether the sheet text can be set to mimic the vault's. Check whether an agent driving the screen can click Cancel or the fallback button through Accessibility.
- **T6. Unwrap with the Secure Enclave key.** For both `SecKeyCreateDecryptedData` with `eciesEncryptionCofactorVariableIVX963SHA256AESGCM` and CryptoKit `HPKE.Recipient` with `SecureEnclave.P256.KeyAgreement.PrivateKey`: does the biometric prompt appear on unwrap, does the operation run in the Secure Enclave, and what is the failure when the key is invalidated?
- **T7. Provisioning and distribution.** Build the app with a Developer ID profile and the keychain access group (Developer ID profiles do support Keychain sharing on paper [corrected in verification]). Check the key survives app updates, notarized re-signing and a different signing identity. Check the unsigned and ad hoc case (expect `errSecMissingEntitlement`-type failures; exact code UNVERIFIED).
- **T8. Lifecycle.** Does the key survive macOS updates, an erase and reinstall (expect no), Time Machine restore to another Mac (expect no), a changed login password? Does `WhenUnlockedThisDeviceOnly` block key use while the screen is locked on macOS?
- **T9. Macs without Touch ID and special setups.** Apple silicon Mac mini without a Touch ID keyboard; an Intel Mac without a T2 (no Secure Enclave, `SecureEnclave.isAvailable` false per its page); built-in sensor with the lid closed and an external keyboard; a Touch ID keyboard connected over USB and Bluetooth. Record the exact errors and what Kexat should say.
- **T10. Fingerprint changes.** Add a finger, remove a finger, with `biometryCurrentSet` and `biometryAny`. Confirm which operations fail afterwards, the error, and that the macOS password is required to change fingers.
- **T11. XPC code-signing requirement.** Verify a non-vault process (same user) is refused; verify the requirement in both directions; verify behaviour across app updates; verify that a re-signed vault binary is refused.
- **T12. Daemon restart and unlock.** Kill the core while the app runs, reboot, and sleep for over 48 hours: confirm the unlock flow, that Free works with a locked screen after unlock, and that the clock keeping the 1-hour approval keeps counting through sleep (PD-02).

---

## 7. Sources

Apple, fetched 2026-12-06:
- Protecting keys with the Secure Enclave: https://developer.apple.com/documentation/security/protecting-keys-with-the-secure-enclave
- SecAccessControlCreateFlags biometryCurrentSet, biometryAny, privateKeyUsage, userPresence: https://developer.apple.com/documentation/security/secaccesscontrolcreateflags
- TN3137 On Mac keychain APIs and implementations: https://developer.apple.com/documentation/technotes/tn3137-on-mac-keychains
- LAContext touchIDAuthenticationAllowableReuseDuration, LATouchIDAuthenticationMaximumAllowableReuseDuration, evaluatedPolicyDomainState, localizedReason: https://developer.apple.com/documentation/localauthentication/lacontext
- LAPolicy and deviceOwnerAuthentication: https://developer.apple.com/documentation/localauthentication/lapolicy
- Logging a user into your app with Face ID or Touch ID: https://developer.apple.com/documentation/localauthentication/logging-a-user-into-your-app-with-face-id-or-touch-id
- CryptoKit SecureEnclave.P256 signing and key agreement private keys, HPKE, HPKE.Recipient, HPKE.Ciphersuite: https://developer.apple.com/documentation/cryptokit/secureenclave
- SecKeyAlgorithm eciesEncryptionCofactorVariableIVX963SHA256AESGCM and ecdsaSignatureMessageX962SHA256: https://developer.apple.com/documentation/security/seckeyalgorithm
- Signing a daemon with a restricted entitlement: https://developer.apple.com/documentation/xcode/signing-a-daemon-with-a-restricted-entitlement
- NSXPCConnection setCodeSigningRequirement: https://developer.apple.com/documentation/foundation/nsxpcconnection/setcodesigningrequirement(_:)
- Hardened Runtime: https://developer.apple.com/documentation/security/hardened-runtime
- DCAppAttestService isSupported: https://developer.apple.com/documentation/devicecheck/dcappattestservice/issupported
- SecureEnclave isAvailable: https://developer.apple.com/documentation/cryptokit/secureenclave/isavailable
- Apple Platform Security guide, Secure Enclave: https://support.apple.com/guide/security/secure-enclave-sec59b0b31ff/web
- Apple Platform Security guide, Touch ID and Face ID security: https://support.apple.com/guide/security/touch-id-and-face-id-security-sec067eb0c9e/web
- Apple Platform Security guide, Keychain data protection: https://support.apple.com/guide/security/keychain-data-protection-secb0694df1a/web
- Apple Platform Security guide, Magic Keyboard with Touch ID and secure intent: https://support.apple.com/guide/security/secure-intent-and-connections-to-the-secure-enclave-secf60513daa/web
- If Touch ID isn't working on Mac: https://support.apple.com/en-gb/102356

Apple Developer Forums (DTS engineer statements, not documentation):
- Definitive Rules for Using Secure Enclave on MacOS: https://developer.apple.com/forums/thread/786171
- Using Cryptokit.SecureEnclave API from a Launch Daemon: https://developer.apple.com/forums/thread/799625
- Creating machine identifier to be used by daemon based app: https://developer.apple.com/forums/thread/804612?answerId=865384022
- Using Secure Enclave from a Daemon Process: https://developer.apple.com/forums/thread/115833
- Share access to Secure Enclave key with a third-party app: https://developer.apple.com/forums/thread/723715
- Clarification requested on Secure Enclave key usage across apps with shared keychain access group: https://developer.apple.com/forums/thread/810676
- Not opened, cited through a search summary only: https://developer.apple.com/forums/thread/786223 (blob use across processes), https://developer.apple.com/forums/thread/760541 (returned HTTP 429)

Standards:
- RFC 9180 HPKE: https://www.rfc-editor.org/rfc/rfc9180.html
- RFC 5869 HKDF: https://www.rfc-editor.org/rfc/rfc5869.html
- RFC 8949 CBOR, section 4.2: https://www.rfc-editor.org/rfc/rfc8949.html
- W3C WebAuthn (editor's draft), section 13.5.3 Cryptographic Challenges: https://w3c.github.io/webauthn/

Not re-fetched in this run, relied on only through earlier project research: MITRE ATT&CK T1056.002, the `pam_tid` sudo template, the 1Password accessibility statement, WWDC22 session 10096 on App Management.

---

## 8 Independent verification (2026-12-06)

**Reviewer role:** independent fact-checker and red-team reviewer. Method: every claim below was re-checked against a fresh fetch of the primary source on 2026-12-06 (Apple documentation JSON, Apple support and Platform Security pages, Apple Developer Forums threads, RFC text from rfc-editor.org, the WebAuthn editor's draft). Nothing was run on the machine except fetching those pages. Inline fixes in sections 2 to 6 carry the mark "[corrected in verification]" or "[added in verification]".

**Verdict:** the core recommendation (option A: biometric Secure Enclave keys in a Kexat app in the owner's session, core verifies signatures and holds the master key in memory) survives. It exposes one direct conflict between PD-05 and PD-04 (a Mac without working Touch ID never unlocks, so Free stops too; C7). Four factual errors or gaps were corrected (F1 key types, F12 strength, the ECIES algorithm choice, Developer ID profiles), several UNVERIFIED items are now confirmed, and five risks the draft missed are added below. One stronger variant of option A (8.2, C1) removes systemic risk R2 and should be evaluated in T1.

### 8.1 Checked claims

| # | Claim in the draft | Verdict | Primary source (checked 2026-12-06) |
|---|---|---|---|
| V1 | F1: the Secure Enclave works only with P-256; key material cannot be moved in or out; hardware floor is Touch Bar plus Touch ID or M1 or later. | CORRECTED. True for the `SecKey` path. CryptoKit adds Secure Enclave ML-KEM-768, ML-KEM-1024, ML-DSA-65 and ML-DSA-87 on macOS 26.0+, with `accessControl`. No standard HPKE suite pairs with the SE ML-KEM key, so P-256 stays the design choice. | developer.apple.com/documentation/security/protecting-keys-with-the-secure-enclave ; developer.apple.com/documentation/cryptokit/secureenclave ; .../secureenclave/mlkem768/privatekey ; .../cryptokit/hpke/ciphersuite |
| V2 | F2: `biometryCurrentSet` invalidates on finger add or remove; `biometryAny` survives; `userPresence` equals `biometryAny` or `devicePasscode`; `privateKeyUsage` needed for signing. | CONFIRMED (text matches word for word). Minor fix: the consequence cited F11 for "adding a finger needs the password"; the source is F8. | .../security/secaccesscontrolcreateflags/biometrycurrentset , /biometryany , /userpresence , /privatekeyusage |
| V3 | F3: the Secure Enclave article says `biometryAny` keys allow "a fallback passcode"; flag pages do not. | CONFIRMED that the contradiction exists. Behaviour still UNVERIFIED (T3). New facts: `localizedFallbackTitle = ""` hides the fallback button; `deviceOwnerAuthenticationWithBiometrics` returns `userFallback` to the app rather than offering a password; `watch` flag deprecated in macOS 15.0; a `companion` flag exists from macOS 15.0 with no description. | .../localauthentication/lacontext/localizedfallbacktitle ; .../lapolicy/deviceownerauthenticationwithbiometrics ; .../secaccesscontrolcreateflags/watch , /companion |
| V4 | F4: reuse duration default 0; maximum is a constant; `deviceOwnerAuthentication` allows Apple Watch and password on macOS. | CONFIRMED. Numeric value of `LATouchIDAuthenticationMaximumAllowableReuseDuration` is still not on Apple's page: UNVERIFIED, and irrelevant because the design uses 0. | .../lacontext/touchidauthenticationallowablereuseduration ; .../lapolicy/deviceownerauthentication |
| V5 | F5: `evaluatedPolicyDomainState` is per-process and deprecated in macOS 15.0; replacement UNVERIFIED. | CONFIRMED, and the replacement is now confirmed: `LAContext.domainState` / `LADomainState`, macOS 15.0+. Cross-process behaviour of the new type UNVERIFIED (no description on its page). | .../lacontext/evaluatedpolicydomainstate ; .../lacontext/domainstate ; .../localauthentication/ladomainstate |
| V6 | F6: the reason string is caller-set; on macOS it is the dialog title; the app name appears elsewhere. | CONFIRMED. | .../lacontext/localizedreason |
| V7 | F8: password needed after restart or logout, after 48 hours, five failed matches, Touch ID settings changes, auto-login; Touch ID keyboard pairing, five pairings, AES-GCM 256, Apple silicon; USB-C keyboard needs macOS 15.1. | CONFIRMED. Added: Lightning keyboard needs Apple silicon and macOS 11.4. The 48-hour rule is on the support page, not the Platform Security page. Clamshell still UNVERIFIED (neither page mentions it). | support.apple.com/en-gb/102356 ; support.apple.com/guide/security/secf60513daa/web ; support.apple.com/guide/security/sec067eb0c9e/web |
| V8 | F9: biometric and Secure Enclave keychain protection need the data protection keychain; it is "only available in a user login context"; not from a `launchd` daemon. | CONFIRMED (TN3137 text read directly; DTS thread 786171 May 2025 quotes match). | developer.apple.com/documentation/technotes/tn3137-on-mac-keychains ; developer.apple.com/forums/thread/786171 |
| V9 | F10: CryptoKit SE keys work from a daemon, unsupported; default class `AfterFirstUnlockThisDeviceOnly`; use `kSecAttrAccessibleAlways` before login; DTS later corrected "SE not supported from a daemon". | CONFIRMED (thread 804612 post Nov 2025; corrections in 799625 and 786171 displayed as Nov 2026). Added: `kSecAttrAccessibleAlways` is deprecated since macOS 10.14; the core only needs the key after the owner logs in, so the default class is enough. Thread 115833 (2019) not re-fetched: UNVERIFIED in this pass. | developer.apple.com/forums/thread/804612?answerId=865384022 ; /thread/799625 ; .../security/ksecattraccessiblealways |
| V10 | F11: keychain items are shared only within one developer; access groups enforced by code signing and profiles; ACLs evaluated inside the Secure Enclave. | CONFIRMED and strengthened: TN3125 says `keychain-access-groups` is restricted and that this is why "other developers can't impersonate your app in order to steal its keychain items". | support.apple.com/guide/security/secb0694df1a/web ; developer.apple.com/documentation/technotes/tn3125-inside-code-signing-provisioning-profiles |
| V11 | F12: a CryptoKit SE key blob is not bound to the creating app (forum anecdote, not opened). | CORRECTED upward. A DTS engineer reproduced cross-app use of an SE key blob in May 2026 (iOS 26.4.2) and withdrew their earlier "tied to your App ID" belief. Different Team ID and unsigned use remain the original poster's claims only. The blob is a bearer token; the keychain access group is the only barrier. | developer.apple.com/forums/thread/786223 |
| V12 | F13: `DCAppAttestService.isSupported` is false on a Mac. | CONFIRMED ("If you read isSupported from an app running on a Mac device, the value is false"). | .../devicecheck/dcappattestservice/issupported |
| V13 | F14: `NSXPCConnection.setCodeSigningRequirement(_:)` macOS 13.0+; C variant UNVERIFIED. | CONFIRMED; C variant `xpc_connection_set_peer_code_signing_requirement(_:_:)` confirmed on macOS 12.0+. Added: the method must be called before `resume()` and only once. | .../foundation/nsxpcconnection/setcodesigningrequirement(_:) ; .../xpc/xpc_connection_set_peer_code_signing_requirement(_:_:) |
| V14 | F15: hardened runtime blocks injection; notarization requires it. | CONFIRMED. `get-task-allow` page still not fetched: UNVERIFIED. | .../security/hardened-runtime |
| V15 | F16: the Secure Enclave matches fingerprints; the processor "can't read" sensor data; adding or removing fingers needs the password. | CONFIRMED. | support.apple.com/guide/security/sec067eb0c9e/web |
| V16 | F17: SE key-agreement key conforms to `HPKEDiffieHellmanPrivateKey`; `HPKE.Recipient` macOS 14.0+; suite `P256_SHA256_AES_GCM_256`; RFC 9180 base mode has no sender authentication. | CONFIRMED (conformance listed on the key page; Recipient platform macOS 14.0; suite listed; RFC 9180 section 9.8 text "in the Base mode, there is no authentication of the remote party at all"). Biometric prompt on decapsulation still UNVERIFIED (T6). | .../cryptokit/secureenclave/p256/keyagreement/privatekey ; .../cryptokit/hpke/recipient ; rfc-editor.org/rfc/rfc9180 |
| V17 | Option 1 algorithm `eciesEncryptionCofactorVariableIVX963SHA256AESGCM` (macOS 10.13+). | CORRECTED. The symbol exists, but Apple's SE article names `eciesEncryptionCofactorX963SHA256AESGCM` for SE encryption. Test the named one first in T6. | .../security/seckeyalgorithm/eciesencryptioncofactorvariableivx963sha256aesgcm ; SE article above |
| V18 | F18: HKDF "can concentrate existing entropy but cannot amplify entropy"; extract optional for a good PRK; 26 Crockford characters = 130 bits. | CONFIRMED (RFC 5869 sections 2 and 4; arithmetic correct). | rfc-editor.org/rfc/rfc5869 |
| V19 | F19: WebAuthn challenges "SHOULD therefore be at least 16 bytes long", section 13.5.3. | CONFIRMED in the editor's draft (section number 13.5.3). | w3c.github.io/webauthn/ |
| V20 | F20: RFC 8949 section 4.2.1 core deterministic encoding: no indefinite lengths, map keys sorted bytewise lexicographic. | CONFIRMED. | rfc-editor.org/rfc/rfc8949 |
| V21 | Section 2.2 and R7: which provisioning profile works for Developer ID is UNVERIFIED. | CORRECTED. Developer ID profiles exist and Apple's capability table ticks Keychain sharing for Developer ID. Behaviour still to confirm in T7. | TN3125 ; developer.apple.com/help/account/reference/supported-capabilities-macos |
| V22 | 4.2: `kSecAttrAccessibleWhenUnlockedThisDeviceOnly` behaviour on macOS. | Page CONFIRMED ("only while the device is unlocked", never migrates). Effect on macOS screen lock still UNVERIFIED (Platform Security says Data Protection "isn't used directly" on macOS). Harmless for this design: the app uses the keys only while the owner is at the Mac. T8. | .../security/ksecattraccessiblewhenunlockedthisdeviceonly ; secb0694df1a |

### 8.2 Challenges

**C1. Strongest alternative: keep option A, but never let the VMK enter the owner's session (nested wrap).** Slot D becomes two standard envelopes, one inside the other: the inner one is the VMK sealed with CryptoKit HPKE to a non-biometric `SecureEnclave.P256.KeyAgreement.PrivateKey` owned by the core (default class `AfterFirstUnlockThisDeviceOnly`). This must be CryptoKit, not a `SecKey`, because Secure Enclave `SecKey` items need the data protection keychain, which a daemon cannot use (F9). The core's key blob is a file in the core account's directory; per F12 it is a bearer token protected only by that account's file permissions, so root can use it. That is acceptable here, unlike the "never a file" rule in F12, because the blob alone opens only the inner layer and the outer layer still needs the owner's finger; the outer one seals that inner ciphertext to the app's biometric unlock key. At unlock the app removes the outer layer with Touch ID and passes only the inner ciphertext to the core, which removes the inner layer itself. Effect: systemic risk R2 (VMK in the app's memory and in XPC) disappears, because what crosses the owner's session is useless without the core's own key; PD-04 stays a cryptographic property because the outer layer still needs a finger. It uses no new primitive, only two standard envelopes, but a cryptography reviewer should still sign off on the layering. Cost: it depends on the undocumented daemon use of CryptoKit SE keys (F10, "trading in implementation details"), so it needs T1 to pass for a daemon running as the dedicated system account, and the design must fall back to plain option A if a macOS update breaks it. Options B, C and D stay rejected on the evidence in sections 2 and 3.

**C2. Missed attack: downgrade to an old genuine build.** The XPC requirement pins team ID and bundle ID, and the keychain access group is the same in every signed build. An agent can keep a copy of an older signed and notarized Kexat app with a known bug and launch it: it still passes `setCodeSigningRequirement`, still reaches the Secure Enclave keys, and the core accepts it. Fix: the core enforces a minimum app version (for example a requirement clause on a build-number field the team controls, or a version check in the handshake that the core refuses below a floor), and the floor is raised whenever a security fix ships. PD-23's "usable only by the genuine Kexat app" really means "by any build ever signed by the Kexat team"; the docs should say so.

**C3. Missed attack: recovery key phishing, made routine by `biometryCurrentSet`.** The recovery key opens slot R, and slot R is in every backup, including copy 1 in the owner's iCloud Drive or Dropbox (PD-18), which every agent under the owner's account can read. So whoever learns the recovery key can decrypt the whole vault offline. Under this draft, every fingerprint add or remove kills both keys and the only way back is typing the recovery key (4.2, 4.6). That trains the owner to type their most powerful secret whenever a window asks, and any same-user process can draw a window that looks like the vault's. Re-enrolment through the genuine app does not hand an agent the approval key (new keys are still finger-gated), but the leak of the recovery key alone is total loss. Fixes: (a) the genuine app asks for the recovery key only after the owner starts recovery from Kexat's own window, and the docs state that Kexat never asks on its own; (b) reconsider `biometryAny` for both keys, because in this product's threat model (a same-user agent, not a person with the Mac password at the keyboard) a later-added finger is a minor risk, while routine recovery-key entry is a major one; pair it with `LADomainState` change detection (macOS 15+) that alerts the owner when the finger set changes; (c) where an old key still works (lost recovery key on a working Mac, PD-20), require a signature from the old key as well. This is a maintainer-level tradeoff and supersedes the draft's mild framing of `biometryAny` in 4.7.

**C4. Missed: the app must hold no security state in the owner's account.** Everything the app stores under the owner's account (preferences, Application Support, caches, login item settings) can be edited by an agent. The app must take every security decision and every popup text from the core's signed statement, never from local files. The same applies to the popup: render it only from the exact statement bytes the core asked the app to sign, and drop the separate "structured fields" channel in 4.5 step 1 (or have the app check that they equal the decoded statement), so `display_digest` cannot drift from what is signed.

**C5. Missed detail: consume by request, not by signature.** ECDSA signatures are malleable (a second valid signature can be derived from a first without the key), so the core must mark a request consumed by `request_id` and `nonce`, never by a hash of the signature bytes. The draft's procedure already keys on `request_id`; this makes the reason explicit.

**C6. Missed detail: the PD-02 hour must count through sleep.** Some system clocks stop while the Mac sleeps. The core's expiry clock must be one that keeps counting during sleep (or wall-clock time with a guard against the clock being set back). Which Darwin clock to use is an implementation decision; T12 must test a sleep longer than one hour. UNVERIFIED as to specific clock names in this pass.

**C7. Conflicts with PD decisions.** None is broken outright. Three need the maintainers' attention: (1) PD-26 is narrowed: the approval key, and in the draft the VMK in transit, live in the owner's account (C1 removes the VMK part, not the key part). (2) Direct conflict between PD-05 and PD-04 under this design: PD-05 says a Mac without Touch ID only loses Ask, but PD-04 locks the vault at every start until a fresh Touch ID, and the unlock is a Touch ID-gated unwrap of slot D, so such a Mac never unlocks and Free stops too. The same total block follows any restart while Touch ID is unavailable (dead sensor, unpaired keyboard, finger change). PD-05 must be reworded, or PD-04 must gain a non-Touch-ID unlock path such as the recovery key typed in Kexat's own window (which raises C3's exposure). Also, PD-14 step 3, PD-06 and PD-13 mean an Intel Mac without a built-in sensor cannot finish setup or view the owner's own secrets, because Apple's Touch ID keyboard needs Apple silicon; the product effectively requires an Apple silicon Mac or a Mac with a built-in sensor, and the install page should say so. (3) PD-28: a community build without a paid Apple Developer account cannot carry the keychain access group, so it cannot meet PD-23; the open-source promise needs to state that the security properties apply only to builds signed by a team with its own profile.

### 8.3 Still UNVERIFIED after this pass

- F3 and T3: whether a biometry-only Secure Enclave key on macOS ever accepts the password or an Apple Watch.
- F7 and T5: how the Touch ID sheet names an unbundled caller, and whether a look-alike sheet is possible.
- F10 and T1: CryptoKit SE use from a daemon under a dedicated system account on current macOS (DTS says it works; not documented).
- F12 and T2: cross-Team-ID and unsigned use of an SE key blob on macOS.
- T6: Touch ID prompt on ECIES decryption and HPKE decapsulation with an SE key; which ECIES variant runs in the Secure Enclave.
- T8: `WhenUnlockedThisDeviceOnly` behaviour on a locked macOS screen.
- `companion` access control flag semantics (no description on Apple's page).
- `LADomainState` cross-process comparability.
- Numeric value of `LATouchIDAuthenticationMaximumAllowableReuseDuration`.
- `get-task-allow` effect (page not fetched), thread 115833 (not re-fetched), clamshell Touch ID, MITRE T1056.002 and the `pam_tid` template (not re-fetched).
