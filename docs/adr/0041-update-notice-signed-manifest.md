# ADR 0041: Update notices from a core-fetched, Ed25519-signed manifest; no Sparkle

## Status

Accepted 2026-12-07 (ruling DP-3 on the blueprint decision points; IND-08, FND-08). Supersedes ADR 0025. Amended 2026-12-08 (PD-47, see Amendment): checksum replaces Team ID in the notice; not notarized. Amended 2026-12-09 (PD-50, PD-51, see Amendment): Rust core, Rust signature check, F1/SP-16. Amended 2026-12-11 (see Amendment): core-verified update copy proposed in ADR 0049; manifest key custody and lifecycle wording. Amended 2026-12-11 (see Amendment, the update check in the courier): the courier of ADR 0050 performs the fetch as a job with no secret, and the core makes no outbound connection; the signature check in the core and the parsing in the helper are unchanged. Amended 2026-12-12 (see Amendment, ADR 0050 accepted): ADR 0050 accepted (PRD PD-93), keeping its pending conditions; accepted with it: the amendment of 2026-12-11 "the update check in the courier"; ADR 0049 and the amendment that points to it stay Proposed. Amended 2026-12-22 (see Amendment, older ADRs read for release 0.1; Proposed, pending PRD OQ-151 and, for each part that rests on another pending amendment, the acceptance of that amendment): in 0.1 the core parses the manifest after its signature verifies, and `kexat status` shows the update. Amended 2026-12-23 (PD-121, see Amendment, manifest key lifecycle and custody; Proposed until the maintainers accept it with the pull request that adds it): one compiled-in key with no successor, expiry or revocation; the core refuses a manifest issued more than 24 hours ahead of the Mac's wall clock and tells the owner to check the releases page by hand, and the accepted mark belongs to the compiled-in key; the key is held in a protected CI release environment. Amended 2026-12-25 (see Amendment, the bytes of the update manifest; Proposed): the exact bytes of the signed body, which begins with the label `update-manifest/v1`, with limits and a typed error for every refusal; the whole response is 156 to 165 bytes.

## Date

2026-12-07

## Context and problem

ADR 0025 kept Sparkle inside the owner app to announce updates, with its installer components stripped and a core-fetched signed manifest as the fallback (SA-D8). Two problems remained. Sparkle parsed its XML feed inside the app that can use the Secure Enclave approval keys, and whether it checks the feed signature before parsing was UNVERIFIED (FND-08, T-112). Proving that `Autoupdate`, `Updater.app` and Sparkle's XPC services were absent needed spike F3/S6, and Sparkle's root-installer advisories (versions below 2.9.6, and a 2026 `.pkg` replay advisory) made it a dependency to watch for a component the product never uses to install. The independent review asked for the manifest to become the primary path (IND-08). DP-3 dropped Sparkle entirely.

## Requirements and constraints

- PD-24, PD-26, DEP-10, DEP-11, AC-38, AC-55, AC-56; PD-04; F3 RT-4 (high), RT-5, RT-9.
- F2 parsing rule as scoped by DP-1: every hand-written parser of agent- or upstream-supplied structured data, the update manifest included, runs in the parser helper.

## Options considered

1. **Core fetches a small Ed25519-signed manifest from one fixed URL, verifies the signature over the raw bytes, has the helper parse it, and pushes the notice to the app (chosen, DP-3).**
2. **Sparkle in the app, informational only, installer components stripped (ADR 0025, now superseded):** vetted feed client, but an XML parser in the process that can use the approval keys and a third-party dependency with root-installer history.
3. **The app fetches the signed manifest (IND-08 variant):** keeps the network fetch and the parser input in the app that holds the Secure Enclave key access.
4. **Sparkle installs the `.pkg` (option C), split train (option B), root auto-updater (option E):** rejected in ADR 0002 and ADR 0025; unchanged.

## Trade-off analysis

Option 1 removes a dependency, the app's only network fetch, and the in-app feed parser. The bytes are authenticated before any code interprets them, and the interpretation runs in the helper, so a forged or malformed manifest never reaches a parser in the core or the app. The cost is a small amount of project-owned code (fetch, fixed-offset split, signature check, high-water mark, notice) that Sparkle used to provide. Option 3 keeps hostile input next to the approval keys for no gain.

## Security and operational implications

- **Fetch.** The core fetches one fixed HTTPS URL compiled into the core, at start and then about once a day, with URLSession (system TLS and HTTP framing, allowed in the core by DP-1). No cookies, no cache, no redirect to another host, a response cap of a few KiB and a per-request deadline. The request carries no vault id, count or other vault data (AC-38).
- **Signature first.** The response is a fixed-length Ed25519 signature followed by the manifest bytes. The core splits it at the fixed offset and verifies the signature with CryptoKit against the public key compiled into the core, over the raw manifest bytes, before anything parses them. A failed check discards the bytes and logs an operational event; nothing reaches the helper or the app.
- **Parse in the helper.** Only verified bytes go to the helper's `manifest` job, which returns fixed fields: format version, build number, issue time, security flag, expected file name and size. The core re-checks by comparison only: the build is newer than the running build and not older than the newest build accepted before; the issue time is not older than the newest one accepted before; the file name equals the name the core builds from the build number, byte for byte.
- **Notice.** The core pushes `notice{kind: update_available}` with those fields to the app. The app renders it from a fixed template, never shows or opens a URL from the manifest, and opens the download page compiled into the app. Each notice names the expected file name, size and signer Team ID (compiled into the app) and tells the owner to type the administrator password only after opening the Installer's lock icon and seeing `<TEAMID>`. Security releases are marked as such. The product never raises any other admin prompt; non-security changes are batched so prompts stay rare (F3 RT-4, carried over from ADR 0025).
- **Freshness.** The Kexat window warns when the newest valid manifest is older than 45 days, and the core never accepts a manifest older than the last one accepted (F3 RT-9, carried over from ADR 0025).
- **Key.** The manifest signing key is an Ed25519 key held offline on the release Mac with the other release keys (ADR 0027). Changing it ships in a signed `.pkg`.
- **Downgrade.** Unchanged: ADR 0007 floors; an older core relocks after unlock; the manifest high-water mark stops a replayed older notice.

## Evidence

- Rulings DP-1 (held by the ADR 0004 amendment) and DP-3 (held by this ADR); design review concerns IND-08 and FND-08 (plain ids; open concerns in [RISK_REGISTER](../architecture/RISK_REGISTER.md)).
- F3 red-team findings RT-4, RT-5, RT-9 (plain ids; the RT-5 alternative is this design); [SYSTEM_ARCHITECTURE 3.11, 4.3, 6.17](../architecture/SYSTEM_ARCHITECTURE.md); [SECURITY_ARCHITECTURE 9](../security/SECURITY_ARCHITECTURE.md).
- Sparkle advisories GHSA-3x7w, GHSA-4v99 (fixed 2.9.6), GHSA-gcjm (fixed 2.11) per [TECHNICAL_RESEARCH section 2](../research/TECHNICAL_RESEARCH.md); not re-fetched for this ADR.

## Decision

Do not ship Sparkle. The core fetches a small Ed25519-signed update manifest from one fixed URL, verifies the signature over the raw bytes before anything parses it, has the parser helper parse it, and pushes an informational notice to the app. Every update remains a signed, notarized `.pkg` the owner downloads from the compiled-in download page and installs through the macOS Installer after verifying `<TEAMID>`.

## Consequences and accepted compromises

- Every update costs the owner an admin password; patch latency depends on the owner (unchanged).
- A screen-controlling agent can still click through a fake installer (PD-23 caveat, unchanged).
- A frozen or blocked manifest host can hide a security release for up to 45 days before the warning (unchanged).
- The core makes one outbound request to a project-run host; the network allowlist test (RG-13) names it.
- Spike F3/S6 is retired; its ID is not reused.

## Revisit conditions

- The manifest signing key is compromised or must be rotated outside a release.
- Update friction or the phishing risk is measured as real: reopen option E only in a no-argument form with external review (as ADR 0025).

## Amendment (2026-12-08, PD-47 no paid Apple account)

Read with ADR 0043. Every update stays an Ed25519 signed manifest and a `.pkg` the owner downloads from the compiled-in download page and installs through the macOS Installer, but the `.pkg` is ad hoc signed and not notarized, with no Team ID. The notice no longer names a signer Team ID and no longer tells the owner to look for `<TEAMID>` in the Installer. The manifest gains one fixed field, `file_sha256` (32 bytes), parsed by the helper under the same caps and typed errors as the other fields; the notice names the expected file name, size and SHA-256 checksum, and the owner checks the downloaded file against it before opening it. This is an S2 change to a parser of external bytes: the hostile-input corpus and the TM rows are updated with it. After install, the installer-recorded code directory hash pinned for peer admission (spike F1/SP-15) replaces any Developer ID or Team ID check on the updated binaries. The owner opens the update once through Open Anyway if macOS blocks it, and is told never to turn Gatekeeper off.

## Amendment (2026-12-09, PD-50, PD-51)

- **Runtime (PD-50, ADR 0044).** The core that fetches and checks the manifest is the Rust daemon `kexatd`, the parser helper that runs the `manifest` job is the Rust `kexat-parse`, and the core pushes the notice to the Swift app over the owner socket of ADR 0044, not XPC. Every other step above is unchanged.
- **Fetch.** URLSession is no longer the core's HTTPS client. The fetch keeps every rule above (one fixed compiled-in HTTPS URL, no cookies, no cache, no redirect to another host, a response cap of a few KiB, a per-request deadline, no vault data in the request); which HTTP and TLS client the Rust core uses is open and is decided at milestone M0 with the blind-egress client (ADR 0020 amendment, ADR 0044). The parsing-rule scope of DP-1 that allowed Apple system code for HTTP framing in the core is read with the ADR 0004 amendment.
- **Signature check (PD-51, ADR 0045).** The Ed25519 signature over the raw manifest bytes is verified in the core with `ed25519-dalek` using `verify_strict`, in place of CryptoKit, against the public key compiled into the core, before anything parses the bytes. A failed check still discards the bytes and logs an operational event.
- **Missing checksum (reading of PD-47, 2026-12-08).** The core never sees the file the owner downloads, so it cannot compare checksums itself. A missing or malformed `file_sha256` fails closed: no update is offered. Matching the downloaded file against the checksum is an owner check, helped by published checksums and reproducible builds (ADR 0027). A stolen manifest key could name an attacker's checksum; this is accepted for the first release, the key stays offline (ADR 0027), and T-107 and T-112 carry the raised scores.
- **Peer admission after an update.** The PD-47 amendment above names spike F1/SP-15. F1/SP-15 is replaced by F1/SP-16 (ADR 0044): after an install or update, the core admits the updated app and helper over the local Unix socket by reading the peer audit token and checking the peer's code signature against the code identity pinned without a Team ID. No admission claim is made until F1/SP-16 passes.

## Amendment (2026-12-11): core-verified update copy (ADR 0049, Proposed) and manifest key wording

This amendment changes no accepted decision. It points to a proposal and corrects two statements that say more than the design holds.

- **Update check (ADR 0049, Proposed).** The owner's hand check of `file_sha256` reads a file in a folder the owner's account can write, so a same-user process can swap the file after a correct check and before the Installer opens it. ADR 0049 proposes that the installed core hash its own copy of the package, in a directory the owner account cannot write, against the signed manifest, and that the Installer be opened only on that copy, with the hand check kept as a second check. Until ADR 0049 is accepted and spike F3/S15 passes, the "Missing checksum" reading of 2026-12-09 stands: the hand check is the only check, and the swap window is open (TM T-107).
- **"Changing it ships in a signed `.pkg`."** Since PD-47 the `.pkg` is unsigned (its binaries are ad hoc signed), with no publisher identity, so a new manifest key would reach owners through the same owner-checked package path that the key exists to protect. No successor key, key expiry, revocation, escrow or bound on how far a manifest's issue time may run ahead of the last accepted one is designed; a manifest accepted with a far-future issue time or build number would make the core refuse every later genuine manifest. This is open as PRD OQ-54 and tracked as RISK_REGISTER R-66; no scheme is chosen here.
- **"Held offline on the release Mac."** For the first release this means the separate macOS user account on the project's one Mac (ADR 0027 amendment of 2026-12-09), not separate hardware and not an air gap; a compromise of the owner account that reaches root reaches the key.

## Amendment (2026-12-11): the update check in the courier

Decision of the maintainers of 2026-12-11 (PRD PD-71, answering OQ-67), with ADR 0050 proposed the same day; this amendment is Proposed with ADR 0050. Where this amendment and the text above differ, this amendment wins.

- **Who fetches.** The courier of ADR 0050, the only part of Kexat that goes online, performs the update check as a job that carries no secret: one request to the one fixed HTTPS address, at start and then about once a day. The core no longer fetches and links no TLS or HTTP client: it hands the courier the job and receives the raw bytes. No second network-facing program is added. Where the text above says "the core fetches", read "the core has the courier fetch".
- **Fetch rules unchanged.** One fixed HTTPS address compiled into the core (recommended: named in the job, so the courier holds no destination of its own), no cookies, no cache, no redirect followed (a 3xx is a failed fetch; the courier follows no redirect, ADR 0050), a response cap of a few KiB, a per-request deadline, and no vault id, count or other vault data in the request (AC-38). The courier applies its own dial rules to it (system trust with the host name validated, the private-address check and the dial-time pin; ADR 0050). URLSession is not used (amendment of 2026-12-09).
- **Signature check and parsing unchanged.** The core splits the returned bytes at the fixed offset and verifies the Ed25519 signature with `ed25519-dalek` using `verify_strict` over the raw manifest bytes before anything parses them; only verified bytes go to the helper's `manifest` job; the courier never interprets them. A compromised courier can withhold or alter the bytes: an altered manifest fails the signature check and is discarded, and a withheld one meets the 45-day stale-manifest warning, as a blocked manifest host does.
- **Consequence.** "The core makes one outbound request to a project-run host" now reads: the courier makes it for the core. The network allowlist test (RG-13) names it as a courier connection, and AC-38 shows that the core makes none.

## Amendment (2026-12-12): ADR 0050 accepted

- On 2026-12-12 the maintainers accepted ADR 0050 (PRD PD-93), keeping its pending conditions (its spikes, or design-only status, or open questions). Accepted with it, as tied to it: the amendment of 2026-12-11 "the update check in the courier" above; nothing in it that depends on a spike is claimed until it passes. Every other amendment above keeps its own status; ADR 0049 and the amendment that points to it stay Proposed.

## Amendment (2026-12-22): older ADRs read for release 0.1 (Proposed)

Proposed, pending PRD OQ-151; it takes effect only when maintainers accept it. The bullets on what the owner and agents see also depend on PRD OQ-149. A part that rests on another amendment still pending takes effect only with that amendment. It applies to 0.1 only, restates ADR 0059 and its amendments, and decides nothing of its own. The item numbers below are those of ADR 0059.

- **Parsing (item 12).** There is no parser helper. The core parses the manifest itself, only after its Ed25519 signature verifies.
- **Where the owner sees it (item 13; PRD OQ-149).** The root step `kexat status` takes the place of the Kexat window. It shows an available update and the last update check with its result, as text. It shows no address from the manifest. No record says how 0.1 points the owner to the download page compiled into the app.
- **What agents see (PRD OQ-149).** Only the fixed notice line of the ADR 0059 amendment, which does not say that the notice is about an update.
- **Installing (item 23).** The owner downloads the package and runs the root step `kexat update <file>`. The core compares the hash of the package with the signed manifest and writes a core-owned copy, and the owner opens only that copy. Gates: SA/S-15 (item 18) and, as the ADR 0059 amendment pending PRD OQ-162 sets, SA/S-18, with F3/S15 in its place until SA/S-18 exists. Neither has a fallback in 0.1.
- **Stated limit.** A security release can go unseen until the owner learns of the notice in one of the ways that the ADR 0059 amendment pending PRD OQ-149 lists.

The fetch by the courier as a job with no secret, the signature check and the refusal of an older manifest are unchanged. The text above stays in force for 0.2.

## Amendment (2026-12-23, PD-121): manifest key lifecycle and custody

The content of this amendment is **Proposed** (2026-12-23). It changes an Accepted decision, where the key is held, and adds a refusal; it takes effect only when the maintainers accept it with their approval of the pull request that adds it (PRD PD-121, answering PRD OQ-54). Until then the text above stands.

- **One key.** The core trusts one Ed25519 public key compiled into it, as above; this is unchanged. There is no successor key, no second key, no expiry and no revocation path. A new key reaches owners only in a new package, over the path the owner checks by hand that the key exists to protect (amendment of 2026-12-11). This is a stated limit.
- **Time check.** The core refuses a manifest whose issue time is more than 24 hours ahead of the Mac's wall clock. It reads wall time through a named wall-time method of the one clock interface (AGENTS.md section 7.1), the same kind of read as the TOTP time step of ADR 0059; its uses here are this check and the 45-day stale-manifest warning where the reading has one, and no expiry logic uses it. The refusal is shown as the result of the update check, with a fixed text that the update check cannot be relied on and that the owner should look at the releases page by hand: in 0.1 as the result of the last update check that `kexat status` shows (amendment of 2026-12-22), and in 0.2 in the Kexat window. No second state is added.
- **The mark belongs to the key.** The accepted mark (the build number and issue time of the newest manifest accepted) is stored with the fingerprint of the compiled-in public key that verified it, as a non-secret counter in the core's `state/` directory, outside every generation (SA 5.3). A build whose compiled-in key has another fingerprint starts a fresh mark at its own build number and build time. No other event resets the mark, so while the compiled-in key stays the same no manifest is accepted out of order, and a manifest of an old key does not verify under a new one. The condition of "Parse in the helper" that the build is newer than the running build decides whether an update is offered; it does not refuse a manifest that names the running build, which counts for the mark. A manifest that names a build below the running one is still refused.
- **Residual.** A manifest signed by a stolen key can name a very high build number: the owner then sees an update that does not exist, and genuine notices below it are refused as older until the owner installs a build with a new key by hand (One key). A stolen key with control of the download path can hide a genuine notice for as long as that control lasts, by signing fresh issue times. A manifest signed with a forged issue time up to 24 hours ahead of the Mac's clock, more if the clock was ahead, is accepted and keeps genuine manifests issued before that time refused as older after the attacker is gone, until the genuine issue times pass it. A Mac clock set back by more than 24 hours plus a genuine manifest's age makes that manifest refused with the fixed text; a clock set ahead lets the time check allow more, and the 45-day warning rests on the same clock. Going back by hand to a build with an earlier key starts a fresh mark at that build's own values, so notices of that earlier key newer than that build can be accepted again; this needs a downgrade made by hand, and a notice installs nothing.
- **"Held offline on the release Mac."** Replaced, for this key, by the custody of the ADR 0027 amendment of the same date: an environment secret of a protected GitHub Actions release environment, with signing in CI and one spare encrypted copy in the owner's password manager (by the maintainers' decision of 2026-12-23). The reading of the amendment of 2026-12-11 that "held offline" means the separate account on the project's one Mac, and the words "the key stays offline (ADR 0027)" of the amendment of 2026-12-09, no longer apply to this key. Stated cost: whoever controls the GitHub account that administers the repository, or the release workflow, can sign a fake manifest (ADR 0027 amendment of 2026-12-23).
- **Unchanged.** The signature check over the raw bytes before any parse, the refusal of an older manifest (Freshness, Downgrade) under one key, the fixed fields, the 45-day stale-manifest warning, the courier's fetch as a job with no secret, and the 0.1 reading of the amendment of 2026-12-22.
- **Dependents.** ADR 0059 item 11 and its M2 clock line (the wall-time method gains the uses above), SA 3.11, 3.13, 4.3, 5.3, 6.23 and 8, SEC 2, 8, 9 and 12, SA 14, TM T-112, RISK_REGISTER R-66 and IMPLEMENTATION_PLAN 9.4 are read with this amendment. No claim of SEC 11 changes.

## Amendment (2026-12-25): the bytes of the update manifest (Proposed)

Proposed; it needs the review of ADR 0042 and takes effect only when it is accepted under the merge rule of AGENTS.md section 8. The text above fixes the response as an Ed25519 signature followed by the manifest bytes and names the fields; it does not say how the fields become bytes. This amendment does. It adds limits on the values and loosens no check; it changes no field, no key and nothing that the owner sees.

"Rule n" means a rule of the ADR 0016 amendment of 2026-12-13, and "the amendment of PD-121" means the amendment of 2026-12-23 above. Both are marked Proposed; this amendment is accepted with them or after them, never before. A choice that no record gives is marked "(proposed choice)".

### What is signed

- **Response.** 64 bytes of Ed25519 signature (32 bytes R, then 32 bytes S, RFC 8032), then the body. Nothing comes before, between or after.
- **Signed message.** Exactly the body: every byte from offset 64 to the end of the response, the label included and the signature not. It is signed as plain Ed25519, with no prehash and no context parameter, and checked with `verify_strict` (ADR 0045).
- **Label (proposed choice).** The body begins with the label `update-manifest/v1` in the encoded form of rule 3. By its letter rule 1 does not ask for it, because it lists hashes, MACs, HKDF, AEAD and HPKE inputs and no signature message. It is used all the same, so that this message names its own purpose, as the inputs of rule 1 do. The label is 18 characters of 0x21 to 0x7E, ends in `/v1`, and in its encoded form is neither equal to, nor a prefix of, nor prefixed by any label in the records or the prefix `VAULT-APPROVAL\x00`.

### Layout

The body is these fields in this order, with nothing between them. Integers are unsigned and big-endian (rule 5).

| # | Field | Encoding | Bytes | Accepted values |
|---|---|---|---|---|
| 1 | Label `update-manifest/v1` | Encoded label (rule 3) | 19 | Exactly these 18 ASCII characters and one 0x00 |
| 2 | Format version | u8 (rule 6) | 1 | 0x01 |
| 3 | Build number | u64 (rule 6) | 8 | 1 to 4,294,967,295 |
| 4 | Issue time | u64, seconds since the Unix epoch, UTC (rule 12) | 8 | Every value decodes; the time check and the mark limit it |
| 5 | Security flag | u8 (rule 6) | 1 | 0x00 not a security release, 0x01 a security release |
| 6 | File name | u32 byte count, then that many bytes (rule 7) | 4 + 11 to 20 | `Kexat-<build>.pkg`, with field 3 for `<build>` |
| 7 | File size in bytes | u64 (rule 6) | 8 | 1 to 1,073,741,824 (1 GiB) |
| 8 | `file_sha256`, the SHA-256 of the whole package file | Raw bytes, no prefix (rule 8) | 32 | Every value |

The body is 92 to 101 bytes, and the response is 156 to 165 bytes.

- **Format version and label.** Label `/v1` goes only with format version 0x01, and a later layout raises both. The byte stays because the field list above names it.
- **Build number (proposed choice).** The records give two forms: a `u32` (ADR 0060, Proposed) and a string of one to three integers joined by periods, such as `1.2.0` (ADR 0016 amendment of 2026-12-22, Proposed). A release build number is one integer from 1 to 4,294,967,295, and its decimal digits, with no leading zero, are the `CFBundleVersion` and the compiled-in build string of every binary of that release. This is the only form that both records can carry, and it gives each build one spelling. The value 0 and every value above 4,294,967,295 are refused by the decoder, before any comparison with the running build or the mark. ADR 0016 is not changed: a floor string with periods still decodes there. A release whose build string is not one such integer could not be named by any manifest, so the release build has to refuse that string; this check belongs in the build and packaging scripts and is written with them at M1. The version shown to people, such as 0.1, is not this number.
- **File name.** The pattern is the one of SA 6.1. The digits are those of the build number, with no leading zero, so one build has one name. The core builds the name itself from field 3 and compares it with field 6 byte for byte, as above; the longest name is 6 + 10 + 4 = 20 bytes. Field 6 is a file name and not an integer field, so rule 5, which forbids the decimal text of a number as the encoding of a number, does not reach it. After that the core uses its own string and not the bytes of field 6.
- **File size (proposed choice of the cap).** No record limits it. In 0.1 the core reads it, to cap the bytes that `kexat update <file>` streams to it (ADR 0049, Proposed; ADR 0059 item 23); in 0.2 the notice of the text above also names it to the owner. No part of Kexat downloads the package: the owner does. Because the value is signed, the cap of 1 GiB bounds only a mistake of the release or a stolen key, that is, how much disk one such stream may take; it does not replace the check of the file against size and hash. Its cost: the cap is compiled in, so an installed build refuses a manifest that names a larger package, and a larger package needs an earlier release, at or below the old cap, that raises it. A build that skipped that release is then updated by hand.

### Reading order

The order is part of the decision: the first step that fails names the error, and nothing after it runs. Until step 5 has passed whole, no field is shown, logged or stored, and none is used for anything but these checks. A refused response is discarded and leaves the mark and the newest accepted manifest as they were.

1. **Size.** A response shorter than 156 or longer than 165 bytes is refused with `manifest_size`, from its length alone, before the core allocates anything more for it. The courier's reply has its own cap of 8 KiB before that (ADR 0060).
2. **Signature.** Split at offset 64 and verify the signature over the raw body with the one compiled-in key. A failure is `manifest_signature`. No byte of the body has been interpreted before this point.
3. **Fields.** Read fields 1 to 8 in order. When fewer bytes remain than a read needs, the error is `manifest_truncated`; otherwise the value is checked at once against the table: `manifest_label`, `manifest_version`, `manifest_build`, `manifest_flag`, `manifest_name_length` (a count below 11 or above 20, checked before the name is read) and `manifest_file_size`. Fields 4 and 8 and the bytes of the name have no value error here.
4. **End.** A byte left after field 8 is refused with `manifest_trailing`.
5. **Comparison**, by the core, in this order (proposed choice; the records name these checks and give them no order):
   - (a) the file name differs from the name built from field 3: `manifest_name`;
   - (b) the issue time is more than 86,400 seconds ahead of the Mac's wall clock: `manifest_time_ahead` (amendment of PD-121). The limit is computed with a checked addition. An overflow, a clock before 1970 and a clock that cannot be read refuse with the same error (proposed choice). It stands before (c) to (e) so that none of those three hides its fixed text;
   - (c) the build number is below the running build: `manifest_below_running`;
   - (d) the build number is below that of the mark: `manifest_older_build`;
   - (e) the issue time is below that of the mark: `manifest_older_time`.

Equal values pass (c), (d) and (e) (amendment of PD-121). A manifest that passes all five steps is accepted, becomes the newest accepted manifest and counts for the mark; an update is offered only when its build number is above the running build. Steps 3 and 4 are pure functions of the body; in 0.1 the core runs them, and in 0.2 the helper's `manifest` job does (SA 4.3), with the same bytes and errors.

The fifteen names above are the closed set of typed errors for this input. They are not codes of ADR 0060, and this amendment sets no text for the owner or an agent. An entry in the log may carry the error name and never a byte of the refused response.

One value has one encoding: every field has a fixed width or a checked count, each integer has one form at its width, the flag has two valid bytes, the name follows from the build number, there is no optional, repeated or unknown field, and no byte may follow the last one. The signature is not part of the value: the holder of the key can make more than one valid signature over the same body, and the core neither stores nor compares signatures.

### Cases

- **Older manifest, downgrade.** Fields 3 and 4 are what (c), (d) and (e) compare. The mark, its tie to the key and its start values stay as the amendment of PD-121 sets them; the build time that starts a mark is a time in the form of rule 12. A first install, which has no stored mark, is read here as the case of a build with another key. What the core does when the stored update mark is missing is in no record; for damaged counters in `state/`, where SA 5.3 keeps the mark, FZ-11 of TESTING_STRATEGY expects `degraded` or a relock. Both cases are open as PRD OQ-189. This layout adds no protection against a stolen key: such a manifest can still name a build number up to 4,294,967,295, and genuine notices below it are then refused until the owner installs by hand a build with a new key. The residuals of that amendment stay as written there. A release that signs too high a build number by mistake has the same effect, because the value is a legal one: the corrected manifest is refused until a release has a build number at least as high, or until the owner installs by hand a build with a new key.
- **Same build number, other content.** With an equal or a later issue time it passes (d) and (e), as the records have it, and takes the place of the one before. Only the holder of the key can make one.
- **Another product or channel.** A manifest signed with another key fails step 2. Another message signed with this key is refused by step 1 when its length leaves the range and at the label otherwise, unless it was composed as an update manifest. The records have one release train (ADR 0002) and no second channel, and the test identity shares the address and the key (ADR 0036 amendment of 2026-12-22, Proposed), so the body names neither a channel nor an identity. A second channel would need its own decision.
- **Cut short or with bytes added.** On the way to the Mac, step 1 or step 2 refuses it, because the signature covers the whole body. A body that was signed wrong is refused by the first of steps 1, 3, 4 and 5 (a) that it fails. A missing `file_sha256` always makes the response too short for step 1. A short or a long one is `manifest_size` when the response leaves 156 to 165 bytes, and otherwise `manifest_truncated` or `manifest_trailing`; there is no other malformed form of it.
- **Swapped download.** Fields 7 and 8 fix the package. The check of the file is that of ADR 0049 and, by hand, of the text above; this amendment does not change it.
- **Expired manifest.** The records give a manifest no expiry, only the 45-day stale-manifest warning, which reads field 4. The body has no expiry field.
- **Key change.** The body names no key. A manifest signed with an earlier or a later key fails step 2 in a build that holds another key, and the mark of the new key starts as the amendment of PD-121 says.
- **Layout change.** One address serves one manifest, so once a manifest with another label or format version is published there, a build that knows only this layout refuses it, offers no update and meets the 45-day warning. Such a change therefore needs a release that reads the new layout first, and a build that skipped it is updated by hand.

### Options considered

1. **JSON with fixed keys.** Rejected: spaces, key order, escapes and number forms give many encodings of one value, and the core would need a JSON parser for this file.
2. **Deterministic CBOR.** Rejected: there is no CBOR library (ADR 0056), and a second hand-written CBOR decoder is more code than eight fields in a fixed order.
3. **The tagged fields of ADR 0060.** Rejected: tags bring order, repetition, absence and unknown tags, each of which needs a refusal, and no field here is optional.
4. **The fixed layout of rule 4 (chosen).** One reader with one variable-length field, and the integer and label forms that the other compositions use.

For the separation of purposes, the context parameter of Ed25519ctx (RFC 8032) was rejected because this ADR and ADR 0045 name plain Ed25519 with `verify_strict`. For the build number, a string with periods was rejected because `1.2` and `1.2.0` are one build with two spellings, and because ADR 0060 cannot carry it.

### Security implications

- **No new primitive, mode, key, library or parser format.** The signature check, its place before any parse and the one compiled-in key are unchanged.
- **Confusion with other signed or authenticated bytes.** The records give the update-manifest key no other use (ADR 0027). The approval statement is signed by another key with another algorithm and has its own prefix (ADR 0011). The keys with which the vault signs for an agent are other keys. The label keeps the messages apart even if one key were ever used twice by mistake.
- **Resources.** At most 165 bytes reach the signature check, one check runs for each fetch, and the only variable-length field holds at most 20 bytes.
- **No guard is loosened.** Every check of the text above stays. No security claim is added (SEC 11 is unchanged).

### Evidence

- VERIFIED (RFC 8032, rfc-editor.org, read 2026-12-25): an Ed25519 signature is R in 32 octets followed by S in 32 octets (section 5.1.6); verification fails when S is out of range (section 5.1.7); plain Ed25519 has no context (section 5.1).
- VERIFIED (docs.rs, `ed25519-dalek` 3.0.0, `VerifyingKey::verify_strict` with its source, and the crate readme, read 2026-12-25): every verify function of the crate refuses an S that is out of range, and `verify_strict` also refuses an R or a public key of small order and uses the equation without the cofactor; the feature `legacy_compatibility`, which is not a default, turns certain signature checks off. The version and features that Kexat pins are checked by the vectors below.
- VERIFIED 2026-12-22 in the ADR 0016 amendment of that date: Apple describes `CFBundleVersion` as one to three integers separated by periods, so one integer is a valid value.
- Computed from the table: 19 + 1 + 8 + 8 + 1 + 4 + 8 + 32 = 81 bytes without the name; with a name of 11 to 20 bytes, 92 to 101; with the signature, 156 to 165.
- UNVERIFIED: that every release package stays far below 1 GiB. Nothing has been built.

### Consequences

- **Vectors needed, not written here** (rule 16; ADR 0042, by a second implementation written from this text alone). The rule: every accepted value at each end of a limit and every listed value once in an accepted response; every cause of every error once; and every two checks that follow one another in the reading order, where one input can fail both, once with an input that fails both, so that the first names the error. A response is validly signed as it stands unless the list says otherwise. The rule asks for these:
   - Accepted: the shortest and the longest response; build numbers 1 and 4,294,967,295; flags 0x00 and 0x01; name counts 11 and 20; file sizes 1 and 1,073,741,824; an issue time exactly 86,400 seconds ahead; equal values for (c), (d) and (e).
   - Refused for a value: a label with `/v2`; format version 0x02; build numbers 0 and 4,294,967,296; flag 0x02; name counts 10 and 21 written into an otherwise valid body; file sizes 0 and 1,073,741,825; a name that is not the one of the build number; an issue time 86,401 seconds ahead, and one of 2^64 - 1; with a test clock, a clock before 1970, one that cannot be read, and one to which 86,400 cannot be added without an overflow (all three `manifest_time_ahead`); lower values for (c), (d) and (e).
   - Refused for the length: the shortest body cut by one byte and the longest with one added (`manifest_size`); the body of build 10 cut by one byte (`manifest_truncated`) and with one byte added (`manifest_trailing`), and these two also with the signature of the whole body (`manifest_signature`).
   - Refused for the signature: one whose S is out of range (S plus the group order); one whose R is the byte 0x02 followed by 31 bytes 0x00, which is not a point of the curve, with an S in range; one that a check without the strict rule accepts, where R is the identity point and S is k, the hash value of RFC 8032 section 5.1.7, times the secret scalar modulo the group order; and one that only a check with the cofactor accepts, where R is r times the base point plus a point of small order other than the identity, S is r plus k times the secret scalar modulo the group order, and k is computed over that R. All four are `manifest_signature`.
   - Refused by the first of two failing checks: a response of the wrong size with an invalid signature; a body with a wrong label and an invalid signature; bodies that are wrong in both fields of each of the pairs 1 and 2, 2 and 3, 3 and 5, 5 and 6 (its count), and 6 (its count) and 7; a body whose name count is 0xFFFFFFFF, so that the count is refused before the name is read (`manifest_name_length`); the body of build 10 with file size 0, once cut by one byte and once with one byte added; a body whose name is not the one of the build number, with one byte after its end; and bodies that fail (a) and (b), (b) and (c), (c) and (d), and (d) and (e).
   - The keys of the vectors are test keys (ADR 0036 amendment of 2026-12-22, Proposed).
- **Signing step.** It builds field 6 from field 3 itself and refuses every body that steps 1, 3, 4 or 5 (a) refuse (rule 16).
- **Dependents at acceptance.** The registry of SA 5.2 gains `update-manifest/v1`, by a dated amendment of ADR 0016 that adds signature messages to rule 1 and "Ed25519 signature message" to the kinds of use of rule 2. The format document under `docs/format/` publishes this layout (rule 14), and IMPLEMENTATION_PLAN section 6.2 lists its format version. The F5/SP-10 row there takes the vectors above, and its build scripts of M1 take the refusal of a build string that is not one integer. SA 3.11, 4.3 and 6.23 and SEC 9 point to this layout. The six lists that name each composition gain the update manifest: the rule "Composition specs and a second implementation" of ADR 0042 (amendment of 2026-12-11), by a dated amendment of that ADR, SEC 5.7, the DF-08 and RG-07 rows of TESTING_STRATEGY, the F5/SP-11 (design pass) row of IMPLEMENTATION_PLAN section 2, and the reduced list for RG-05 in ADR 0059, by a dated amendment of that ADR. FZ-13 and IA-10 of TESTING_STRATEGY already name this input and take their limits from here. ADR 0060 needs no change.
- **Review.** The review of ADR 0042 covers this layout before any code writes or reads it.
