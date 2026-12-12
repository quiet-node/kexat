# ADR 0023: Browser fill and passkeys: MV3 extension over native messaging, exact-host default, WebAuthn client checks

## Status

Superseded by 0046 ([ADR 0046](0046-browser-extension-out-of-first-release.md), 2026-12-09, PD-48): the browser extension, website fill, signup password fill and passkeys are out of the first release; the design below is kept for the roadmap. Previously: accepted 2026-12-07 (PD-34; exact-host default, passkey wording; formerly PRD OQ-35), pending spikes F4/S5, F4/S6; amended 2026-12-07 (SEC-01; PD-34; see Amendments); amended 2026-12-08 (PD-45, see Amendment); amended 2026-12-08 (PD-46, see Amendment): the public-wording condition no longer waits for a paid external review. Amended 2026-12-11 (see Amendment, pointer to ADR 0052): ADR 0052 (proposed 2026-12-11, accepted 2026-12-12) returns website login fill, signup fill and passkeys to the first release through a Chrome extension; this ADR stays superseded and is its starting point, not its decision. Amended 2026-12-12 (see Amendment, ADR 0052 accepted): ADR 0052 accepted (PRD PD-93), keeping its pending conditions; this ADR stays superseded.

## Date

2026-12-07

## Context and problem

Website logins and TOTP must work for agents without returning values in replies (PD-22: not blind, labelled "agent can see this"), and passkey sign-in needs the owner's Touch ID each time (PD-22, PD-34 (a)). The native messaging channel is not a trust boundary: Chromium reads the user-level manifest first, and any owner process can run the genuine host (F4 RT-2).

## Requirements and constraints

- FR-20, FR-21, FR-26, FR-48, INT-02, PD-17, PD-22, PD-09, SEC-03, SEC-09, AC-20 to AC-22, AC-47, PD-34.
- F4 RT-2 (high), RT-3, RT-4 (high), RT-8, RT-9.

## Options considered

| Sub-decision | Options | Chosen |
|---|---|---|
| Browser transport | native messaging; localhost HTTP or WebSocket; core drives CDP; `kexat run` login (deferred) | native messaging |
| Passkeys | main-world `navigator.credentials` override with native fallback; `chrome.webAuthenticationProxy`; CDP virtual authenticator (private key crosses to agent side, rejected); macOS credential provider (no evidence Chromium honours it) | override for `get()` only; `create()` passes to the native implementation |
| Site match | exact recorded host; registrable domain (Bitwarden default per F4, from memory, UNVERIFIED) | exact host default, base-domain per record as owner opt-in |

## Trade-off analysis

Native messaging gives a browser-enforced caller gate, unlike localhost HTTP or CDP. Because the channel is agent-reachable, Kexat claims no origin binding it cannot verify: the passkey popup labels the origin "reported by the browser channel", and sign-in is refused unless the host's reported parent is a signed, supported browser. Exact-host matching narrows convenience (login pages often sit on another subdomain) to keep SEC-03 meaningful; base-domain matching is a Touch ID owner opt-in. Passkey creation stays native on day one, so new passkeys are not stored in the vault, which is against the spirit of D-10.

## Security and operational implications

- Fill: locate exactly one matching tab (else `ambiguous_page` or `no_matching_page`), log before act, fill username and password, extension re-checks the origin immediately before writing, submit if asked (default false when the page host differs from the recorded host). Replies carry roles and the label, never values. Rate limits 30 per session and 120 vault-wide per hour (starting values).
- TOTP computed at fill time (waits for the next step if under 3 seconds remain; never the same code twice in a step).
- Signup fills the generated password once at creation (PD-08 reading, decided by PD-34 (f)); item stays unusable until the owner confirms the place.
- WebAuthn client checks in the core with test vectors: `rpId` equals or is a registrable domain suffix of the reported origin's effective domain; core builds `clientDataJSON` itself; cross-origin frames refused unless the top-level page delegated `publickey-credentials-get`; `allowCredentials` and `userVerification` honoured; UP and UV set only after Touch ID; conditional `get` and all `create()` go native.
- The core records the host's reported parent program, raises a Kexat-window notice (not an alert) when it is not a supported browser or two channels connect.
- Extension runs in the agent's browser profile only, never the owner's personal profile, with host permissions limited to what fill needs. Ego Lite support is UNVERIFIED (F4/S5, PD-34 (e)); fallback is Chrome.
- Passkey sign-in never works unattended (PD-22); conditional UI passkeys are unsupported.

## Evidence

- F4 red-team findings RT-2, RT-3, RT-4, RT-8 (plain ids; open concerns are tracked in [RISK_REGISTER](../architecture/RISK_REGISTER.md), spike criteria in [IMPLEMENTATION_PLAN section 2](../architecture/IMPLEMENTATION_PLAN.md)); [R4 B1, B4, B6, P1 to P3, C-1, C-5](../research/tech/R4-ssh-browser-fill.md); [SYSTEM_ARCHITECTURE 3.6, 3.7, 4.8, 6.9](../architecture/SYSTEM_ARCHITECTURE.md); [PRD PD-17, PD-22, PD-34](../product/PRD.md)
- WebAuthn source: https://raw.githubusercontent.com/w3c/webauthn/main/index.bs and https://w3c.github.io/webauthn/
- Chromium native messaging: user-level manifest wins; service worker lifetime limits (VERIFIED 2026-12-07 against Chromium source during the F4 red-team review; source URL not recorded here).
- Bitwarden default base-domain matching: fetched 2026-12-07 for F4 RT-8. Public Suffix List as the registrable-domain source is UNVERIFIED as a dependency choice.

## Decision

Provide browser fill through an MV3 extension and the `vault-nmhost` relay on the `<id>.fill` service, with exact recorded host as the default match, base-domain match as a per-record owner opt-in, and the WebAuthn client checks above enforced in the core. Passkey origin is shown as reported. Ship passkey `get()` only on day one.

## Consequences and accepted compromises

- Filled values are readable by an agent that drives the browser (PD-22).
- A same-user process can impersonate the extension or host and receive fill values; accepted because PD-22 already treats filled logins as readable.
- Passkeys never work unattended and are not stored for new registrations.
- Ego Lite support unproven; PD-22 fallback is Chrome.

## Revisit conditions

- F4/S5 fails for Ego Lite: Chrome becomes the supported agent browser (PD-34 (e)); revisit `kexat run` login.
- Chromium ships a credential-provider API for extensions, or Apple's credential-provider path reaches Chromium: revisit passkey handling and day-one create.
- PD-22 or PD-34 changes.

## Amendment (2026-12-07)

SEC-01 (design review). Fills of Ask website logins are delivered only to a browser channel whose host's reported parent is a signed, supported browser, pinned at grant time to the parent browser process (pid plus start time), so a channel that connects later never receives the value and a service-worker reconnect of the same browser keeps the pin (ADR 0040, SA 4.8.1, SEC 4.7). The browser-parent rule, which this ADR applied to passkey sign-in only, therefore also applies to every Ask fill. The public wording becomes: "Any program on the Mac can obtain a Free website login, and an Ask website login while any session's approval for it is live" (PRD OQ-35).

## Amendment (2026-12-07, PD-34)

On 2026-12-07 PRD OQ-35 was decided as PRD PD-34. It covers: (a) every passkey sign-in needs Touch ID, so passkeys never work unattended; (b) Kexat cannot verify which site a passkey sign-in is for and shows the site as the browser reported it; (c) the public wording quoted in the amendment above, which stays this broad until spike TM/SP-10 passes and the external security review confirms the fill pinning (ADR 0040, DP-8); (d) logins fill only on the exact recorded host by default, with base-domain matching as a per-record option; (e) Ego Lite support is unproven and needs spike F4/S5 before build, with Chrome as the fallback for agent logins; (f) at signup Kexat fills the password it generated once, at creation (a reading of PD-08). "(PRD OQ-35)" above now reads as decided by PD-34. Spikes F4/S5 and F4/S6 are still pending.

## Amendment (2026-12-08, PD-45 cut list)

PRD PD-45 (2026-12-08) puts passkeys out of the first release. The passkey sub-decision, the WebAuthn client checks, "Ship passkey `get()` only on day one" and the passkey consequences above are not built in the first release and are not claimed. Bitwarden passkey items are imported and kept owner-only and unused; Kexat offers no passkey sign-in until passkey support ships. PD-34 (a) and (b) wait for passkey support. Website login and TOTP fill, the exact-host default, the signup rule and the Ask-fill pinning (ADR 0040) are unchanged. Spike F4/S6 and any passkey test rows are out of the first release. Revisit condition: a later release may add passkey sign-in through a new ADR.

## Amendment (2026-12-08, PD-46 zero budget)

The PD-34 amendment above says the public wording of item (c) stays broad until TM/SP-10 passes and the external security review confirms fill pinning. PRD PD-46 and ADR 0042 remove the paid external review; the condition is now "until TM/SP-10 passes and an independent review confirms it (roadmap, ADR 0042)", so the wording stays at its broad form. No claim is added; SEC 11 stays the only claims list.

## Amendment (2026-12-09, PD-48): superseded by ADR 0046

PRD PD-48 and [ADR 0046](0046-browser-extension-out-of-first-release.md) put the browser extension out of the first release: no website fill, no signup password fill and no passkeys (FR-20 and FR-26 deferred). Nothing in this ADR is built, tested or claimed in the first release, and the fill rate limits, the WebAuthn checks and the `vault-nmhost` relay do not exist in it. The text above is kept as the roadmap design; a later release that brings browser fill back revisits it through a new ADR, with the Rust core and Swift app split of ADR 0044 and the cryptography set of ADR 0045 in place of the Swift-only stack this ADR assumed.

## Amendment (2026-12-11): pointer to ADR 0052

- ADR 0052 (proposed 2026-12-11, pending SA/S-11) brings website login fill, signup with vault-generated passwords and passkeys back into the first release. This ADR stays superseded and is not revived as written; its design is the starting point. What differs: a host that talks to the core over its own socket under ADR 0044, not a Swift relay over XPC; Chrome only, with the extension loaded unpacked from the source tree and no store listing (PD-65); passkeys through the extension wrapping `navigator.credentials`, with the vault holding the key and signing, no stronger than a password here (PD-66); the owner may set a passkey to Free, which relaxes this ADR's Touch ID on every passkey sign-in (PD-65 (c)); exact host only and no submit after fill until maintainers decide the base-domain opt-in and submit after fill; the label, the warnings, the fill rate limits and exact-host targeting return; and the stated limit uses the wide wording of ADR 0052.

## Amendment (2026-12-12): ADR 0052 accepted

- On 2026-12-12 the maintainers accepted ADR 0052 (PRD PD-93), keeping its pending conditions. This ADR stays superseded; its design is the starting point of ADR 0052, not its decision, and the pointer amendment of 2026-12-11 above is read with that acceptance.
