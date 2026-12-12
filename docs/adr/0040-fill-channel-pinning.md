# ADR 0040: Ask website fills pinned to the browser channel present at approval time

## Status

Superseded by 0046 ([ADR 0046](0046-browser-extension-out-of-first-release.md), 2026-12-09, PD-48): there is no website fill in the first release; the pinning design below is kept for the roadmap. Previously: accepted 2026-12-07 (design review SEC-01); public wording of the residual accepted 2026-12-07 (PD-34 c), to stay broad until TM/SP-10 passes and an independent review confirms it (roadmap, ADR 0042; DP-8); pending spikes F3/S10 and F4/S5 (TM/SP-10); amended 2026-12-07 (DP-8; PD-34; see Amendments); amended 2026-12-08 (PD-46, see Amendment). Amended 2026-12-11 (see Amendment, pointer to ADR 0052): channel pinning is re-decided in ADR 0052 (proposed 2026-12-11, accepted 2026-12-12); this ADR stays superseded. Amended 2026-12-12 (see Amendment, ADR 0052 accepted): ADR 0052 accepted (PRD PD-93), keeping its pending conditions; this ADR stays superseded.

## Date

2026-12-07

## Context and problem

The core sent a fill to whichever native messaging channel answered `locate` with a matching tab. A hostile owner-account process with no special permissions can start the genuine native messaging host by hand, kill the browser-spawned host (same uid), and receive the username, password and live code of an Ask login the next time any honest session with a live approval calls `fill`. The owner approved "this agent, this site"; the value went to an unrelated process with no popup and no alert. The grant check bound the requesting session, but nothing bound the delivery channel (SEC-01).

## Requirements and constraints

- PD-22, PD-02, FR-20, D-14; SEC-01 (high); TM T-046, T-053, T-109; F4 RT-2, RT-3; PD-34 (c).

## Options considered

1. **Deliver Ask fills only to channels whose host's reported parent is a signed, supported browser, pinned at grant time to the parent browser process (chosen).**
2. **Browser-parent rule only, no pinning:** a rogue host that impersonates a browser parent after the approval still wins.
3. **No change, wording only:** leaves "any process, any time" exposure for Ask logins.

## Trade-off analysis

Pinning moves the attack from "any process, any time after any approval" to "a process already in place before the approval that impersonates a browser parent". The parent check is reported and racy (SA 3.6), so this is a narrowing, not a closure, and the claim wording must change either way.

## Security and operational implications

- When the grant is created, the core records the set of qualifying channels connected at that moment: channels whose host's reported parent is a signed, supported browser binary (code identity checked against a fixed list of browser Team IDs and identifiers). The pin identifies the parent browser process (pid plus start time), not the native-messaging port, so an MV3 service-worker restart that reconnects the same browser process keeps the pin (SA 4.8.1, SEC 4.7).
- `locate` and `fill` for that grant go only to channels in the pinned set. A channel whose parent is another process, an unsupported program or an unsigned binary never receives an Ask value, even when it is the only one connected; a channel that connects after the grant is not in the set. Otherwise the core refuses with `browser_not_connected` and logs the refused channel's reported parent. If no qualifying channel was connected when the grant was created, the grant cannot be used for fill.
- The security review also proposed refusing whenever the set of connected channels changed at all since the grant. That is not adopted: pinning to the browser process gives the same protection against a later rogue channel without breaking fills on a reconnect (SEC 4.7).
- The Kexat-window log entry shows the delivering channel's reported parent.
- Free fills are unchanged: any owner-account process can obtain a Free website login (PD-34 (c)).
- Test case for TM/SP-10: a rogue host plus a killed genuine host plus an honest Ask fill must fail.

## Evidence

- Design review concern SEC-01 and F4 red-team findings RT-2, RT-3 (plain ids; open concerns in [RISK_REGISTER](../architecture/RISK_REGISTER.md)); [SYSTEM_ARCHITECTURE SA-D18, 3.6, 4.8.1, 6.9](../architecture/SYSTEM_ARCHITECTURE.md); [THREAT_MODEL T-046, T-053, T-109](../security/THREAT_MODEL.md); [ADR 0023](0023-browser-fill-passkeys.md).

## Decision

Pin each Ask website-fill grant to the qualifying browser processes connected at grant time, deliver only to channels whose reported parent is one of them, and state the residual publicly.

## Consequences and accepted compromises

- Stated residual: a rogue channel that is already connected, alone, when the grant is created is pinned with it; a process that launches a real browser binary as the host's parent passes the parent check (T-109).
- Public wording (OQ-35): "Any program on the Mac can obtain a Free website login, and an Ask website login while any session's approval for it is live."
- A browser restart during an approved task (a new browser process) forces a new approval; a service-worker reconnect does not.

## Revisit conditions

- TM/SP-10 shows the reported parent can be spoofed cheaply: treat Ask fills as no stronger than Free in all wording.
- Browsers offer an authenticated native messaging caller identity.

## Amendment (2026-12-07): public wording (DP-8)

Ruling DP-8 on the blueprint decision points (2026-12-07). The public wording for Ask website logins stays broad ("any program in your account can obtain it while an approval is live") until TM/SP-10 passes and the external security review confirms the pinning; only then may it narrow. SECURITY_ARCHITECTURE 11.1 and PRD OQ-35 (c) follow this rule.

## Amendment (2026-12-07, PD-34)

On 2026-12-07 PRD OQ-35 was decided as PRD PD-34. Item (c) is the public wording of this ADR's residual: "any program on the Mac can obtain a Free website login, and an Ask website login while any session's approval for it is live". It stays this broad until spike TM/SP-10 passes and the external security review confirms the fill pinning (DP-8). The references to OQ-35 above now read as decided by PD-34 (c). Spikes F3/S10 and F4/S5 (TM/SP-10) are still pending.

## Amendment (2026-12-08, PD-46 zero budget)

The condition in the public-wording amendment above (DP-8) changes from "until TM/SP-10 passes and the external security review confirms the pinning" to "until TM/SP-10 passes and an independent review confirms it (roadmap, ADR 0042)". No paid review happens in the first release, so the wording stays broad: "any program in your account can obtain it while an approval is live". No claim is added.

## Amendment (2026-12-09, PD-48): superseded by ADR 0046

PRD PD-48 and [ADR 0046](0046-browser-extension-out-of-first-release.md) put the browser extension and website fill out of the first release. No fill grant, channel pin or `browser_not_connected` refusal exists in it, spikes F3/S10, F4/S5 and TM/SP-10 no longer gate the first release, and the PD-34 (c) wording describes no first-release behaviour, so it is not claimed. The design above is kept for the roadmap; a later release that brings browser fill back revisits it through a new ADR, with the peer checks of ADR 0044 in place of the XPC-era assumptions.

## Amendment (2026-12-11): pointer to ADR 0052

- ADR 0052 (proposed 2026-12-11, pending SA/S-11) re-decides channel pinning: it recommends keeping this ADR's rule (an Ask fill or signature delivered only to channels whose host's parent is a supported browser binary, pinned at grant time to that browser process), and the technical lead ruled that the bridge admits only a caller whose parent process is the genuine Chrome, as an added guard for which no claim is made, UNVERIFIED until SA/S-11 (recorded as PRD PD-78, which maintainers may revisit). Until a pin is shown to hold, the public wording keeps the broad form of PD-34 (c), as widened on 2026-12-11. TM/SP-10, F3/S10 and F4/S5 are re-scoped for that work. This ADR stays superseded; its design is the starting point.

## Amendment (2026-12-12): ADR 0052 accepted

- On 2026-12-12 the maintainers accepted ADR 0052 (PRD PD-93), keeping its pending conditions. This ADR stays superseded; its design is the starting point of ADR 0052, not its decision, and the pointer amendment of 2026-12-11 above is read with that acceptance.
