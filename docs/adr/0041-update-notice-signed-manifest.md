# ADR 0041: Update notices from a core-fetched, Ed25519-signed manifest; no Sparkle

## Status

Accepted 2026-12-07 (ruling DP-3 on the blueprint decision points; IND-08, FND-08). Supersedes ADR 0025. Amended 2026-12-08 (PD-47, see Amendment): checksum replaces Team ID in the notice; not notarized. Amended 2026-12-09 (PD-50, PD-51, see Amendment): Rust core, Rust signature check, F1/SP-16. Amended 2026-12-11 (see Amendment): core-verified update copy proposed in ADR 0049; manifest key custody and lifecycle wording. Amended 2026-12-11 (see Amendment, the update check in the courier): the courier of ADR 0050 performs the fetch as a job with no secret, and the core makes no outbound connection; the signature check in the core and the parsing in the helper are unchanged. Amended 2026-12-12 (see Amendment, ADR 0050 accepted): ADR 0050 accepted (PRD PD-93), keeping its pending conditions; accepted with it: the amendment of 2026-12-11 "the update check in the courier"; ADR 0049 and the amendment that points to it stay Proposed. Amended 2026-12-22 (see Amendment, older ADRs read for release 0.1; Proposed, pending PRD OQ-151 and, for each part that rests on another pending amendment, the acceptance of that amendment): in 0.1 the core parses the manifest after its signature verifies, and `kexat status` shows the update. Amended 2026-12-23 (PD-121, see Amendment, manifest key lifecycle and custody; Proposed until the maintainers accept it with the pull request that adds it): one compiled-in key with no successor, expiry or revocation; the core refuses a manifest that runs more than a bound ahead of the running build's own compiled-in build number and build time, set before the first release that compiles in the key, and tells the owner to check the releases page by hand; the key is held in a protected CI release environment.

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
- **Bound on how far a manifest runs ahead.** The checks run in this order. First, unchanged, a manifest that names a build below the highest accepted build number is refused as older. Second, a manifest that names a newer build is refused when its build number is more than a fixed N above the running build's, or its issue time is more than a fixed D after the running build's build time. Third, a manifest that names the running build or an older one is never refused for its issue time, but the stored issue-time mark, which the stale-manifest warning reads, never goes past the running build's build time plus D. The condition of "Parse in the helper" that the build is newer than the running build decides whether an update is offered; it does not refuse a manifest that names the running build, which counts for the issue-time mark. Both reference values are compiled into the build: no manifest and no clock of the owner's Mac moves them.
- **Reset on a newer build.** The core keeps the accepted mark (the build number and issue time of the newest manifest it has accepted) and the highest build number it has recorded as run. Both are non-secret plaintext counters in its `state/` directory, outside every generation, written like its other counters there (SA 5.3). When the core starts and its compiled-in build number is higher than the highest build number recorded as run, it records the new number and resets the accepted mark to the build's own compiled-in build number and build time. A plain restart, a reinstall of the same build and the start of an older build never reset it. After a reset, a manifest that names a build older than the running one is still refused as older. The reset does not touch the backup high-water mark of ADR 0017. Stated exception: the reset lowers the mark, so a genuine manifest that the old mark refused as superseded is accepted again when it names a build no older than the running one, and a newer notice it superseded stays unseen. Whoever controls the download path can repeat that replay at each fetch. It ends when a genuine newer manifest gets through; if none does, the 0.2 stale-manifest warning appears 45 days after the replayed manifest's issue time. In 0.1, which sets no 45-day warning (amendment of 2026-12-22), only a genuine manifest ends it.
- **The owner is told.** A refusal for the bound does not go silent. It is shown in the update-check state the owner already sees, with a fixed text that the update check cannot be relied on and that the owner should look at the releases page by hand: in 0.1 as the result of the last update check that `kexat status` shows (amendment of 2026-12-22), and in 0.2 as the stale-manifest warning of the Kexat window, shown at once. No second state is added. So an install far behind a genuine newer build refuses it and is told to update by hand. With no new build, the 0.2 stale-manifest warning appears once the running build's build time plus D plus 45 days has passed, even while genuine manifests arrive; it is a warning, not a refusal.
- **Setting N and D.** N stays small. D is at least the longest planned gap between releases, so the warning above does not appear while releases come on plan, and as small as that floor allows. The matching duty: the maintainers publish a new build within D plus 45 days of the newest one's build time. The values of N, D and the longest planned gap are set by a later amendment of this ADR, under the review of ADR 0042, before the first release that compiles in the key.
- **Residual of the bound.** A manifest signed by a stolen key can raise the accepted mark up to the bound, a build number up to N above the running build's and an issue time up to D after its build time, so genuine notices below it are refused as older until a genuine build passes it, or until the owner installs a newer build by hand, which resets the mark (Reset on a newer build). While that build trusts the stolen key, the thief can raise it again, so the lasting repair is a build with a new key (One key). A stolen key can also hold off the stale-manifest warning until the running build's build time plus D plus 45 days.
- **"Held offline on the release Mac."** Replaced, for this key, by the custody of the ADR 0027 amendment of the same date: an environment secret of a protected GitHub Actions release environment, with signing in CI and one spare encrypted copy in the owner's password manager (by the maintainers' decision of 2026-12-23). The reading of the amendment of 2026-12-11 that "held offline" means the separate account on the project's one Mac, and the words "the key stays offline (ADR 0027)" of the amendment of 2026-12-09, no longer apply to this key. Stated cost: whoever controls the GitHub account that administers the repository, or the release workflow, can sign a fake manifest (ADR 0027 amendment of 2026-12-23).
- **Unchanged.** The signature check over the raw bytes before any parse, the refusal of an older manifest (Freshness, Downgrade) except after a reset (Reset on a newer build), the fixed fields, the 45-day stale-manifest warning, read from the stored mark, the courier's fetch as a job with no secret, and the 0.1 reading of the amendment of 2026-12-22.
- **Dependents.** SA 3.11, 4.3, 5.3 and 6.23, SEC 8 and 9, TM T-112, RISK_REGISTER R-66 and IMPLEMENTATION_PLAN 9.4 are read with this amendment. No claim of SEC 11 changes.
