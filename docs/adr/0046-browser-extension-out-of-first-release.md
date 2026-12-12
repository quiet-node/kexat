# ADR 0046: Browser extension out of the first release: no website fill, no signup fill, no passkeys

## Status

Superseded in part by 0052 ([ADR 0052](0052-website-login-browser-extension.md), accepted 2026-12-12, PRD PD-93; see Amendments): website login fill, signup password fill and passkeys return to the first release (PD-63, PD-65 to PD-67, PD-73 to PD-75, PD-77 to PD-80 and PD-84), built last, pending SA/S-11; the rest of this ADR stands. Previously: accepted 2026-12-09 (maintainers; PRD PD-48). Supersedes ADR 0023 (browser fill and passkeys), ADR 0026 (extension distribution) and ADR 0040 (fill channel pinning); their designs are kept for the roadmap. Read with PD-49 (Kexat is the agent vault only). Amended 2026-12-11 (see Amendment, ADR 0052 proposed): imported passkeys, agent-created passkeys and the fill rules that return. Amended 2026-12-12 (see Amendment, ADR 0052 accepted): ADR 0052 accepted (PRD PD-93), still pending its spikes; the two amendments of 2026-12-11 are accepted with it; with the owner's starting-level setting on, an agent creates a passkey with no Touch ID (PRD PD-89), and an Ask passkey needs Touch ID for every signature (PRD PD-91).

## Date

2026-12-09

## Context and problem

The design gave agents website logins through an MV3 browser extension and a native messaging host (ADR 0023), distributed through the Chrome Web Store (ADR 0026), with Ask fills pinned to the browser channel present at approval time (ADR 0040). This is the largest and least proven part of the design. The native messaging channel is not a trust boundary: any owner process can run the genuine host (F4 RT-2), and pinning narrows but does not close that (SEC-01, T-109). The extension runs scripts on every page and updates through a Google-held channel outside the release train (F4 RT-9). Support in the agent browser is unproven (F4/S5), and the public wording for Ask website logins stays broad (PD-34 (c)). Passkeys were already out of the first release (PD-45).

At the same time PD-49 makes Kexat the agent vault only: the owner keeps their existing password manager for daily use, so Kexat does not need to fill websites for the owner, and FR-02 (replacing the password manager on the desktop) is dropped until autofill returns. The project has no budget (PD-46), one Mac, and a new Rust core (ADR 0044). The question is whether browser fill belongs in the first release.

## Requirements and constraints

- PD-48, PD-49, PD-22, PD-34, PD-45, PD-25, PD-11; FR-20, FR-21, FR-26, FR-02; OQ-36.
- AGENTS.md section 3 rule 3: never weaken a guard. Removing a feature must not leave a guard half-built or a path open.
- SEC 11 is the only claims list; a feature that is not built carries no claim.
- Zero budget (PD-46); no paid Apple account (PD-47, ADR 0043).

## Options considered

1. **No browser extension in the first release; keep the designs of ADR 0023, 0026 and 0040 for the roadmap (chosen).**
2. **Ship website login and TOTP fill as designed, without passkeys (ADR 0023 as amended by PD-45):** keeps the native messaging residual, the Chrome Web Store channel, the browser matrix in T3 and four gate spikes on the critical path, for a path that is not blind anyway (PD-22).
3. **Ship fill through a different transport (localhost HTTP, CDP, a `kexat run` login):** rejected in ADR 0023 for weaker caller gates; reopening them is a new design, not a cut.

## Trade-off analysis

Website fill is the one agent path that PD-22 already labels as not blind: an agent that drives the browser can read the filled page. Its security value in the first release is therefore lower than that of blind HTTP (ADR 0020) and SSH signing (ADR 0022), while its cost is the highest of any feature: a second distribution channel, a same-user impersonation residual, a supported-browser list, a browser-process pin and its spikes. Dropping it removes that surface and shortens the path to a working first release. The cost is convenience: agents cannot log in to websites through Kexat until fill returns. Because the owner keeps their existing password manager (PD-49), the owner loses no daily website fill they had before.

## Security and operational implications

- **Not built.** No MV3 extension, no native messaging host (`vault-nmhost`) and no `<id>.fill` service exist in the first release. There is no website login fill, no TOTP fill, no signup password fill and no passkey sign-in. Milestone M6 is removed.
- **Website logins.** As PD-48 states, until fill returns any agent use of a website login falls under PD-25: it is not blind and is available only as a labelled hand-over under PD-11 (ADR 0024). The hand-over switch, the labels and the logging of ADR 0024 apply unchanged. Imported passkey items stay owner-only and unused (FR-21, PD-45).
- **Surfaces removed.** The same-user native messaging impersonation (F4 RT-2), the fill-channel residual (SEC-01, T-046, T-053, T-109) and the extension supply-chain channel (F4 RT-9) do not exist in the first release. The guards designed for them (browser-parent check, grant-time pin, `browser_not_connected`, fill rate limits, WebAuthn client checks) are not weakened: there is no path for them to guard.
- **Spikes.** F4/S5 and F3/S10, and with them the TM/SP-10 cases they carry, no longer gate the first release; F4/S6 already left the first release with passkeys (PD-45). Their ids are kept and not reused; they return with browser fill.
- **Claims.** The PD-34 (c) wording describes no first-release behaviour and is not claimed. SEC 11 carries no browser-fill claim for the first release.
- **Other designs touched.** The extension-install hand step of PD-32 (d) does not exist (ADR 0039 amendment); the Remote Login setting of ADR 0030 covers Free hand-over only; uninstall removes no extension or native messaging manifest (ADR 0034 amendment); the Chrome Web Store upload key leaves the release keys (ADR 0027 amendment); `set_place` covers API and SSH hosts only (ADR 0037 amendment).
- **Distribution.** OQ-36 closes as moot for the first release. Distribution through the Chrome Web Store is a roadmap item.

## Evidence

- [PRD PD-48, PD-49, PD-22, PD-34, PD-45, FR-20, FR-21, FR-26](../product/PRD.md); [ADR 0023](0023-browser-fill-passkeys.md), [ADR 0026](0026-extension-distribution.md), [ADR 0040](0040-fill-channel-pinning.md) and their amendments.
- F4 red-team findings RT-2, RT-9 and design review concern SEC-01 (plain ids; open concerns in [RISK_REGISTER](../architecture/RISK_REGISTER.md)); [THREAT_MODEL T-046, T-053, T-109](../security/THREAT_MODEL.md); spike list in [IMPLEMENTATION_PLAN section 2](../architecture/IMPLEMENTATION_PLAN.md).
- No new external facts are relied on; the browser facts behind the superseded ADRs keep their own labels there.

## Decision

The first release ships no browser extension: no website login fill, no signup password fill and no passkeys. ADR 0023, ADR 0026 and ADR 0040 are superseded for the first release, and their designs are kept as the starting point for the roadmap. Agent use of a website login is available only as a labelled hand-over under PD-11 until fill returns.

## Consequences and accepted compromises

- Agents cannot log in to websites through Kexat in the first release, except by a labelled hand-over, which is a disclosure (PD-35 (c)).
- The owner keeps their existing password manager for website logins (PD-49); secrets kept there stay outside Kexat's protection (SEC-18).
- The superseded designs assumed the Swift-only stack and XPC; bringing fill back needs a new ADR on the Rust core and Swift app split (ADR 0044) and its peer checks.
- The browser-fill spikes and the browser matrix leave the first-release critical path.

## Revisit conditions

- The first release works and agents need website logins: write a new ADR that brings back fill, starting from ADR 0023 and ADR 0040, with distribution per ADR 0026.
- Browsers offer an authenticated native messaging caller identity, or a credential-provider API that reaches the agent browser.
- Autofill for the owner returns to scope (FR-02, PD-49).

## Amendment (2026-12-11): website login, signup and passkeys return to the first release (ADR 0052)

The content of this amendment is **Proposed** (2026-12-11) and waits for maintainers to accept [ADR 0052](0052-website-login-browser-extension.md); the Decision above stands in full until then.

- **What is superseded.** On 2026-12-11 the maintainers put website password login back in the first release (PRD PD-63, which amends PD-48): a Kexat browser extension fills the login page, built after the signing and courier pathways, with a theft-possible promise (ADR 0052). In a second round the same day they also brought back signup with vault-generated passwords (PD-67) and passkeys through the extension, with the vault holding the key and signing (PD-66), chose Chrome first, and chose loading the extension unpacked from the source tree with no store listing (PD-65). Once ADR 0052 is accepted, the parts of this ADR that cut website login fill, signup password fill, passkeys, the extension and its native messaging host are read through it, and the "Surfaces removed" item no longer holds for them (T-046, T-053 and T-109 return; T-103 returns only with a store listing).
- **What still stands.** No owner autofill (FR-02, PD-49); milestone M6 stays removed until a new milestone is planned for website fill; distribution through the Chrome Web Store stays a roadmap item (PD-65, PD-70); authenticator code (TOTP) fill is a roadmap item (PD-70), and until PRD OQ-74 is answered there is no base-domain opt-in; ADR 0023, ADR 0026 and ADR 0040 stay superseded. Their designs are not revived as written: ADR 0052 lists what is re-decided under ADR 0043 and ADR 0044 (the native messaging host and its peer checks, the extension's identity without a paid account, channel pinning, the passkey signing algorithm). Whether imported passkey items become usable is open in ADR 0052.
- **Until fill ships.** Agent use of a website login stays a labelled hand-over under PD-11, as the Decision above says, and passkeys stay owner-only and unused (PD-45 (c)).
- **Claims.** No claim changes now. SEC 11 is revised for website login and passkeys only after ADR 0052 is accepted and spike SA/S-11 is published.

## Amendment (2026-12-11): ADR 0052 proposed

- ADR 0052 was proposed on 2026-12-11, pending SA/S-11, F1/SP-16 and the browser spikes re-scoped from roadmap rows. The amendment above ("website login, signup and passkeys return to the first release") stays Proposed with it and is accepted only with it; nothing in it that depends on those spikes is claimed until they pass.
- **Settled since, by PRD PD-74 and PD-79.** An imported passkey item becomes usable only after the owner confirms its site with Touch ID, and an agent may create a passkey with one Touch ID at creation. The earlier "agent can see this" label, the Ask screen warning, the fill rate limits and exact-host tab targeting return; the base-domain opt-in and submit after fill are not settled, so there is neither until maintainers decide (ADR 0052 (n)).
- **Until fill ships** the rule of the amendment above stands: agent use of a website login is a labelled hand-over under PD-11, and passkeys stay owner-only and unused.
- **Still standing from this ADR.** No owner autofill (FR-02, PD-49); milestone M6 stays removed; the website work is milestone M10 (IMPLEMENTATION_PLAN section 7); the Chrome Web Store as a later item (PD-70); ADR 0023, ADR 0026 and ADR 0040 superseded, their designs the starting point and not the decision.

## Amendment (2026-12-12): ADR 0052 accepted

- **Superseded in part.** The maintainers accepted ADR 0052 on 2026-12-12 (PRD PD-93), still pending SA/S-11, F1/SP-16 and the browser spikes re-scoped from roadmap rows. The parts of this ADR that cut website login fill, signup password fill, passkeys, the extension and its native messaging host are superseded by it, and the two amendments of 2026-12-11 above, whose content was Proposed with ADR 0052, are accepted with it; nothing in them that depends on those spikes is claimed until they pass.
- **Passkey creation and signatures (PRD PD-89, PD-91).** The "one Touch ID at creation" for an agent's passkey named in the amendment of 2026-12-11 above applies only while the owner's starting-level setting is off; with it on, an agent creates a passkey with no Touch ID and it starts at Free. An Ask passkey needs Touch ID for every signature; a grant never serves one.
- **Until fill ships** the rule of the first amendment above still stands: agent use of a website login is a labelled hand-over under PD-11, and passkeys stay owner-only and unused.
- **Still standing from this ADR**, as the amendment of 2026-12-11 above lists: no owner autofill (FR-02, PD-49); milestone M6 stays removed; the website work is milestone M10; the Chrome Web Store as a later item (PD-70); ADR 0023, ADR 0026 and ADR 0040 superseded, their designs the starting point and not the decision.
