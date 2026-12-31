# ADR 0032: Licence: AGPL-3.0 plus CLA, pending lawyer check

## Status

Accepted (PD-28). The lawyer check is dropped and no CLA text is adopted now (PD-55, 2026-12-09, see Amendment): contributions carry the DCO sign-off, and the CLA question is PRD OQ-46. Amended 2026-12-07 (DP-3, see Amendment). Amended 2026-12-08 (PD-47, see Amendment): fork caveat reworded. Amended 2026-12-09 (PD-50, PD-55, see Amendment). Amended 2026-12-23 (PD-122, see Amendment, a CLA before the first outside contribution; Proposed until the maintainers accept it with the pull request that adds it): a CLA, accepted once by a comment and recorded by a bot, is required before the first outside contribution merges; the DCO sign-off stays. Amended 2026-12-24 (see Amendment, two licences allowed for one crate; accepted 2026-12-24 with the ADR 0013 amendment "the SQLCipher version and its source crate"): `blessing` and WTFPL are allowed for the crate `sqlcipher-src` only. Amended 2026-12-24 (see Amendment, the exception for `sqlcipher-src` names one version; accepted 2026-12-24 with the ADR 0013 amendment "conditions and checks for the SQLCipher pin"): the exception covers version 421.0.0 only. Amended 2026-12-30 (PD-181, see Amendment, version 3 of the licence only; decided by the maintainers 2026-12-30): `AGPL-3.0-only`. Amended 2026-12-31 (see Amendment, `blessing` in `libsqlite3-sys`; accepted 2026-12-31 by the maintainers): the exception for `blessing` also names `libsqlite3-sys` 0.41.0.

## Date

2026-12-07

## Context and problem

The project is open source and self-hosted, with a stated plan to sell the code under a paid licence later. The choice of licence is hard to reverse: moving from a strict licence to a looser one is easy; moving the other way causes community revolt and forks (the HashiCorp and OpenBao example in PD-28).

## Requirements and constraints

- PD-28, NFR-09, DEP-08, AC-58, OQ-30; NFR-04 (open source trust).
- The maintainers are not lawyers (OQ-30).

## Options considered

1. **AGPL-3.0 from day one, plus a contributor licence agreement (CLA) so the project can also sell the code under a paid licence (chosen, PD-28).**
2. **Permissive licence (MIT or Apache-2.0):** nothing stops a cloud provider selling a closed hosted copy.
3. **Source-available licence:** not open source; undermines the open-source trust story.
4. **AGPL without a CLA:** no right to relicense contributed code for a paid licence.
5. **Defer the choice:** conflicts with AC-58.

## Trade-off analysis

AGPL-3.0 stops a cloud provider selling a closed hosted copy, as with Bitwarden's server licence choice noted in PD-28, and keeps the option of a paid licence through the CLA. The cost is contributor friction from the CLA and corporate AGPL policies that exclude the project. A signed CLA is mandatory for any outside contribution. Third-party code on the allowlist (ADR 0003) and Apple frameworks as System Libraries have licence implications that the lawyer should confirm (R6 F-23).

## Security and operational implications

- Not a technical control, but a release gate: before the code is public or takes an outside contribution the repository carries the AGPL-3.0 licence and a CLA (AC-58). No outside contribution is accepted without a signed CLA.
- A licence allowlist is enforced in CI (SEC 8; R6 R-9). Allowed dependency licences per R6 R-9: MIT, BSD, ISC, Apache-2.0, MPL-2.0 (file-level obligations), CC0, Unicode, zlib; GPL and AGPL code we cannot relicense is disallowed without review. In use: SQLCipher (BSD-style), Argon2 reference (CC0 or Apache-2.0), age (BSD-3-Clause), Sparkle (MIT, VERIFIED per R6 V-22, bundling zlib-style code).
- No paid folder until a paid feature exists.
- Open-source security caveat: builds from source or forks need their own Apple Developer team, profile and access group to get the same security (PRD OQ-36); documentation says so.

## Evidence

- [PRD PD-28, NFR-09, DEP-08, AC-58, OQ-30](../product/PRD.md); [SECURITY_ARCHITECTURE 8 (Licence)](../security/SECURITY_ARCHITECTURE.md); F2 panel licences row; [R6 F-23, R-9](../research/tech/R6-stack-supplychain-priorart.md)
- age licence: https://github.com/FiloSottile/age/blob/main/LICENSE (BSD-3-Clause, VERIFIED for the F5 panel).
- The HashiCorp and OpenBao precedent and Bitwarden's licence structure are cited in PD-28 and by the discovery research; not re-fetched for this ADR (UNVERIFIED here).
- Not legal advice.

## Decision

License the project under AGPL-3.0 from the first public commit, with a CLA covering all outside contributions that allows the project to also offer the code under a paid licence. A lawyer confirms the licence, the CLA wording and the right to sell paid licences before the code goes public (OQ-30); this ADR stays "accepted pending lawyer check" until then.

## Consequences and accepted compromises

- CLA friction and AGPL corporate-policy exclusions reduce contributor and adopter pool.
- If the lawyer disagrees, the licence or CLA text changes before publication, which is cheap now and expensive later.

## Revisit conditions

- The lawyer check (OQ-30) finds a problem with AGPL, the CLA or Apple System Library dependencies.
- A paid feature is planned: define the open-core boundary (not in PD-28 scope).
- Company structure changes.

## Amendment (2026-12-07): Sparkle removed (DP-3)

DP-3 (ADR 0041) removes Sparkle from the product, so it leaves the list of licences in use. swift-crypto (Apache-2.0) is allowed as a test-only dependency (DP-12) and is never shipped.

## Amendment (2026-12-08, PD-47 no paid Apple account)

Read with ADR 0043. The caveat that builds from source or forks need their own Apple Developer team, profile and access group is replaced. A fork or build from source is a different app with its own signature. The documentation says that such a build is not the genuine app and that whether it can reach the genuine app's keys is the subject of spike F1/SP-14; it makes no stronger claim.

## Amendment (2026-12-09, PD-55, PD-50)

- **No lawyer check (PD-55).** There is no lawyer review; PRD OQ-30 is dropped. The "pending lawyer check" status, the lawyer step in the Decision, the lawyer consequence and the OQ-30 revisit condition above no longer apply. Nothing here is legal advice.
- **No CLA adopted now (PD-55).** No CLA text is adopted now: the Apache Individual CLA names the Apache Software Foundation and cannot be used unmodified. Contributions use the Developer Certificate of Origin (DCO) sign-off (`git commit -s`) on every commit for now. Which standard, reusable CLA text to adopt, if any, before accepting outside contributions is PRD OQ-46 (CLA text). The release gate above reads as AC-58 now states it: the AGPL-3.0 licence is in place and no outside contribution is accepted without a DCO sign-off on every commit; if a CLA is adopted under OQ-46, no outside contribution is accepted without a signed CLA.
- **Paid licence.** A DCO sign-off certifies the contributor's right to submit the code under the project licence; it grants the project no right to relicense that code. The plan in PD-28 to also sell the code under a paid licence therefore rests on the answer to OQ-46 and waits for it (PD-55).
- **Licences in use (PD-50).** The core is Rust and the app is a small Swift macOS app (ADR 0044). The runtime crates on the ADR 0044 allowlist are checked against the licence allowlist above by cargo-deny in CI; every allowlist entry carries a licence check (ADR 0044); crate licences are not listed here. The swift-crypto test-only allowance (DP-12) no longer applies, because the cryptography in the core and its tests uses the Rust set of ADR 0045. The pinned Go age binary stays a test-only cross-check (ADR 0045) and its BSD-3-Clause licence is unchanged.

## Amendment (2026-12-23, PD-122): a CLA before the first outside contribution

The content of this amendment is **Proposed** (2026-12-23). It changes the "No CLA adopted now" item of the amendment of 2026-12-09 and takes effect only when the maintainers accept it with their approval of the pull request that adds it (PRD PD-122, answering PRD OQ-46). Until then that item stands.

- **Rule.** A contributor licence agreement (CLA) is required before the first outside contribution merges. Until its text and its check exist, no outside contribution merges.
- **How it is accepted.** The contributor accepts the CLA once, by a comment on their pull request, and a bot records the acceptance. No bot is chosen here.
- **What it grants.** Contributors keep their copyright and grant the project a licence broad enough to also offer their contribution under paid and closed licences, with no payment owed. The option of a paid licence (PD-28) stays open; it no longer waits for a CLA choice.
- **DCO.** The DCO sign-off on every commit stays (PD-55, AC-58). The release gate above reads: the AGPL-3.0 licence is in place, and no outside contribution is accepted without a DCO sign-off on every commit and the contributor's recorded acceptance of the CLA.
- **Later work.** The CLA text and its check are later work under their own ticket. The bot is a CI tool, so an amendment of ADR 0054 admits it before it runs, and it runs no pull request code with write access or secrets.

## Amendment (2026-12-24): two licences allowed for one crate (ADR 0013)

The content of this amendment is Proposed with the ADR 0013 amendment of 2026-12-24 and is accepted only with it.

- **Exception.** The licences `blessing` (the public-domain notice of SQLite) and WTFPL (LibTomCrypt) are allowed for the crate `sqlcipher-src` only. The licence check names the crate and the two licences, so any other package under them still fails.
- **Why.** The crate that carries the SQLCipher source declares `MIT AND BSD-3-Clause AND blessing AND WTFPL` (VERIFIED from the package of version 421.0.0, 2026-12-24). MIT and BSD-3-Clause are on the list already. LibTomCrypt is in the package but is not compiled.
- **Not changed.** The list of allowed dependency licences for every other dependency.

## Amendment (2026-12-24): the exception for `sqlcipher-src` names one version (ADR 0013)

The maintainers accepted this amendment on 2026-12-24, together with the ADR 0013 amendment of the same date "conditions and checks for the SQLCipher pin". The acceptance takes effect when the pull request that adds both merges.

- **One version.** The exception for `blessing` and WTFPL covers `sqlcipher-src` 421.0.0. Another version needs its own amendment. Version 422.0.0, which the lockfile lists for a WebAssembly dependency, is never built and is not covered by this exception. By the maintainers' decision of 2026-12-24 a package that is never built, this version included, needs no amendment of this ADR and passes the licence check only through its own entry on the list of packages that are never built, which the maintainers approve with its licences (ADR 0013, the amendment named above, item 6).
- **Files with a licence of their own.** The package holds two BLAKE2 files of LibTomCrypt, `blake2b.c` and `blake2s.c`, under CC0, the OpenSSL licence or Apache-2.0, at the user's option (VERIFIED from the headers in the package of version 421.0.0, 2026-12-24). They are not compiled. CC0 and Apache-2.0 are on the list already, so the exception stays at two licences.

## Amendment (2026-12-30, PD-181): version 3 of the licence only

Decided by the maintainers on 2026-12-30.

- **Licence.** Kexat's own code is licensed under version 3 of the GNU Affero General Public License only, SPDX `AGPL-3.0-only`, with no "or any later version". "AGPL-3.0" in the text above means this.
- **Why.** Nobody outside the project can then change the terms of Kexat's code by publishing a later version of the licence.
- **Changing it later.** The maintainers can allow later versions afterwards, for code whose copyright holders agree or have granted that right; for outside contributions the place to grant it is the CLA of the amendment of 2026-12-23, whose text is not written yet. A permission for later versions cannot be withdrawn from a copy already given out.
- **Not changed.** The text of `LICENSE`, the CLA requirement, the DCO sign-off and the licences allowed for dependencies.

## Amendment (2026-12-31): `blessing` in `libsqlite3-sys` (PRD OQ-197, point 1)

**Status of this amendment: Accepted 2026-12-31 by the maintainers**, in one ruling with the ADR 0013 amendments of 2026-12-27 on the features of `rusqlite` and of 2026-12-31 on the versions of `cc` and `sqlite-wasm-rs`. It takes effect with the merge of the pull request that adds it.

- **Decision.** The exception for `blessing` also names `libsqlite3-sys`, in version 0.41.0 only.
- **Why.** The manifest of this package declares MIT and nothing else, but its folder `sqlite3/` holds SQLite source, whose authors give up their copyright with the blessing. Kexat does not compile these files. Whoever passes the package on passes them on too, so the record names them.
- **No effect on the check.** The licence check compares declared licences. It passes with and without this amendment, and `deny.toml` gets no entry for it.
- **Not changed.** WTFPL stays allowed for `sqlcipher-src` 421.0.0 alone.
- **Evidence.** VERIFIED 2026-12-31 (the published package, whose SHA-256 is the one in ADR 0013): the declared licence, and the blessing in `sqlite3.c`, `sqlite3.h`, `sqlite3ext.h` and `wasm32-wasi-vfs.c` of that folder.
