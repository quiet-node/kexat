# ADR 0023: Browser fill and passkeys: MV3 extension over native messaging, exact-host default, WebAuthn client checks

## Status

Accepted 2026-12-07 (founder accepted the CTO recommendation, PD-34; exact-host default, passkey wording; E-3, E-4; formerly PRD OQ-35). Pending spikes F4/S5, F4/S6. Amended 2026-12-07 (SEC-01; founder answers; see Amendments). Amended 2026-12-08 (PD-45, see Amendment). Amended 2026-12-08 (PD-46, see Amendment): the public-wording condition no longer waits for a paid external review.

## Date

2026-12-07

## Context and problem

Website logins and TOTP must work for agents without returning values in replies (PD-22: not blind, labelled "agent can see this"), and passkey sign-in needs the owner's Touch ID each time (PD-22, E-3). The native messaging channel is not a trust boundary: Chromium reads the user-level manifest first, and any owner process can run the genuine host (F4 RT-2).

## Requirements and constraints

- FR-20, FR-21, FR-26, FR-48, INT-02, PD-17, PD-22, PD-09, SEC-03, SEC-09, AC-20 to AC-22, AC-47, E-3, E-4.
- F4 RT-2 (high, founder-level), RT-3, RT-4 (high), RT-8, RT-9.

## Options considered

| Sub-decision | Options | Chosen |
|---|---|---|
| Browser transport | native messaging; localhost HTTP or WebSocket; core drives CDP; vault-run login (deferred) | native messaging |
| Passkeys | main-world `navigator.credentials` override with native fallback; `chrome.webAuthenticationProxy`; CDP virtual authenticator (private key crosses to agent side, rejected); macOS credential provider (no evidence Chromium honours it) | override for `get()` only; `create()` passes to the native implementation |
| Site match | exact recorded host; registrable domain (Bitwarden default per F4, from memory, UNVERIFIED) | exact host default, base-domain per record as owner opt-in |

## Trade-off analysis

Native messaging gives a browser-enforced caller gate, unlike localhost HTTP or CDP. Because the channel is agent-reachable, the vault claims no origin binding it cannot verify: the passkey popup labels the origin "reported by the browser channel", and sign-in is refused unless the host's reported parent is a signed, supported browser. Exact-host matching narrows convenience (login pages often sit on another subdomain) to keep SEC-03 meaningful; base-domain matching is a Touch ID owner opt-in. Passkey creation stays native on day one, so new passkeys are not stored in the vault, which is against the spirit of D-10.

## Security and operational implications

- Fill: locate exactly one matching tab (else `ambiguous_page` or `no_matching_page`), log before act, fill username and password, extension re-checks the origin immediately before writing, submit if asked (default false when the page host differs from the recorded host). Replies carry roles and the label, never values. Rate limits 30 per session and 120 vault-wide per hour (starting values).
- TOTP computed at fill time (waits for the next step if under 3 seconds remain; never the same code twice in a step).
- Signup fills the generated password once at creation (PD-08 reading pending founder confirmation); item stays unusable until the owner confirms the place.
- WebAuthn client checks in the core with test vectors: `rpId` equals or is a registrable domain suffix of the reported origin's effective domain; core builds `clientDataJSON` itself; cross-origin frames refused unless the top-level page delegated `publickey-credentials-get`; `allowCredentials` and `userVerification` honoured; UP and UV set only after Touch ID; conditional `get` and all `create()` go native.
- The core records the host's reported parent program, raises a vault-window notice (not an alert) when it is not a supported browser or two channels connect.
- Extension runs in the agent's browser profile only, never the owner's personal profile, with host permissions limited to what fill needs. Ego Lite support is UNVERIFIED (F4/S5, E-4); fallback is Chrome.
- Passkey sign-in never works unattended (PD-22); conditional UI passkeys are unsupported.

## Evidence

- [F4 6.8, 10 RT-2, RT-3, RT-4, RT-8](../architecture/decisions/F4-agent-surface-protocols.md); [R4 B1, B4, B6, P1 to P3, C-1, C-5](../research/tech/R4-ssh-browser-fill.md); [SYSTEM_ARCHITECTURE 3.6, 3.7, 4.8, 6.9](../architecture/SYSTEM_ARCHITECTURE.md); [PRD PD-17, PD-22](../product/PRD.md); [CTO_WORKLOG E-3, E-4](../CTO_WORKLOG.md)
- WebAuthn source: https://raw.githubusercontent.com/w3c/webauthn/main/index.bs and https://w3c.github.io/webauthn/
- Chromium native messaging: user-level manifest wins; service worker lifetime limits (VERIFIED per F4 section 5; Chromium source).
- Bitwarden default base-domain matching: fetched 2026-12-07 per F4 RT-8. Public Suffix List as the registrable-domain source is UNVERIFIED as a dependency choice.

## Decision

Provide browser fill through an MV3 extension and the `vault-nmhost` relay on the `<id>.fill` service, with exact recorded host as the default match, base-domain match as a per-record owner opt-in, and the WebAuthn client checks above enforced in the core. Passkey origin is shown as reported. Ship passkey `get()` only on day one.

## Consequences and accepted compromises

- Filled values are readable by an agent that drives the browser (PD-22).
- A same-user process can impersonate the extension or host and receive fill values; accepted because PD-22 already treats filled logins as readable.
- Passkeys never work unattended and are not stored for new registrations.
- Ego Lite support unproven; PD-22 fallback is Chrome.

## Revisit conditions

- F4/S5 fails for Ego Lite: Chrome becomes the supported agent browser (E-4); revisit vault-run login.
- Chromium ships a credential-provider API for extensions, or Apple's credential-provider path reaches Chromium: revisit passkey handling and day-one create.
- Founder changes PD-22 or answers the exact-host and signup wording.

## Amendment (2026-12-07)

CTO ruling on design review, SEC-01. Fills of Ask website logins are delivered only to a browser channel whose host's reported parent is a signed, supported browser, pinned at grant time to the parent browser process (pid plus start time), so a channel that connects later never receives the value and a service-worker reconnect of the same browser keeps the pin (ADR 0040, SA 4.8.1, SEC 4.7). The browser-parent rule, which this ADR applied to passkey sign-in only, therefore also applies to every Ask fill. The public wording becomes: "Any program on the Mac can obtain a Free website login, and an Ask website login while any session's approval for it is live" (PRD OQ-35).

## Amendment (2026-12-07, founder answers)

On 2026-12-07 the founder accepted the CTO recommendation on PRD OQ-35 with no change; the decision is PRD PD-34. It covers: (a) every passkey sign-in needs Touch ID, so passkeys never work unattended; (b) the vault cannot verify which site a passkey sign-in is for and shows the site as the browser reported it; (c) the public wording quoted in the amendment above, which stays this broad until spike TM/SP-10 passes and the external security review confirms the fill pinning (ADR 0040, DP-8); (d) logins fill only on the exact recorded host by default, with base-domain matching as a per-record option; (e) Ego Lite support is unproven and needs spike F4/S5 before build, with Chrome as the fallback for agent logins; (f) at signup the vault fills the password it generated once, at creation (a reading of PD-08). "PD-08 reading pending founder confirmation" in the implications, "answers the exact-host and signup wording" in the revisit conditions and "(PRD OQ-35)" above now read as decided by PD-34. Spikes F4/S5 and F4/S6 are still pending.

## Amendment (2026-12-08, PD-45 cut list)

The founder accepted the v1 cut list on 2026-12-08 (PRD PD-45, [V1_CUT_LIST](../product/V1_CUT_LIST.md) item 9). Passkeys are out of the first release. The passkey sub-decision, the WebAuthn client checks, "Ship passkey `get()` only on day one" and the passkey consequences above are not built in the first release and are not claimed. Bitwarden passkey items are imported and kept owner-only and unused; the vault offers no passkey sign-in until passkey support ships. PD-34 (a) and (b) wait for passkey support. Website login and TOTP fill, the exact-host default, the signup rule and the Ask-fill pinning (ADR 0040) are unchanged. Spike F4/S6 and any passkey test rows are out of the first release. Revisit condition: a later release may add passkey sign-in through a new ADR.

## Amendment (2026-12-08, PD-46 zero budget)

The founder-answers amendment above says the public wording of item (c) stays broad until TM/SP-10 passes and the external security review confirms fill pinning. PRD PD-46 and ADR 0042 remove the paid external review; the condition is now "until TM/SP-10 passes and an independent review confirms it (roadmap, ADR 0042)", so the wording stays at its broad form. No claim is added; SEC 11 stays the only claims list.
