# Design Review

**Status:** closure check of the integrated design, 2026-12-07; updated the same day for the CTO rulings on the blueprint decision points DP-1 to DP-12 (section 2.4, 4, 5). Design phase only: nothing was built, installed or run. Marked 2026-12-08 where PD-45 and PD-46 (no paid external review, no dedicated test Mac) change a concern. **Reviewer role:** Independent Technical Reviewer (closure check). **Approver:** CTO.

**What this document is.** The record of the design review of the vault's architecture: who reviewed it, through which lenses, what they found, whether each critical and high finding is now closed consistently across the documents, which decisions changed, what remains, and whether the design is ready for implementation planning. It does not reopen any CTO ruling.

**Documents checked:** [CTO_WORKLOG.md](../CTO_WORKLOG.md) (rulings, final), [PRD.md](../product/PRD.md), [SYSTEM_ARCHITECTURE.md](SYSTEM_ARCHITECTURE.md) (cited `SA`), [SECURITY_ARCHITECTURE.md](../security/SECURITY_ARCHITECTURE.md) (cited `SEC`), [THREAT_MODEL.md](../security/THREAT_MODEL.md) version 2 (cited `TM`), [ADRs 0001 to 0040](../adr/README.md), [TECHNICAL_RESEARCH.md](../research/TECHNICAL_RESEARCH.md) (cited `TR`), the four review files in [review/](review/) and the decision panels F1 to F5 in [decisions/](decisions/). Security review findings are written "review SEC-nn" where a PRD `SEC-nn` could be meant.

---

## 1. Review process

| Lens | Reviewer role | Output | Findings | Date |
|---|---|---|---|---|
| Application security red team | Application Security Red Team | [review/security.md](review/security.md) | review SEC-01 to SEC-11 (3 High, 8 Medium) | 2026-12-07 |
| Reliability and performance | Performance and Reliability Engineer | [review/reliability.md](review/reliability.md) | REL-01 to REL-19 (7 High, 11 Medium, 1 Low) | 2026-12-07 |
| Operability, release and test | Infrastructure, Release and DevOps Architect plus QA and Verification Architect | [review/operability.md](review/operability.md) | OPE-01 to OPE-13 (4 High, 8 Medium, 1 Low) | 2026-12-07 |
| Requirements coverage, governance and simplicity | Independent Technical Reviewer | [review/independent.md](review/independent.md) | IND-01 to IND-16 (4 High, 6 Medium, 6 Low) | 2026-12-07 |
| Integration | Principal Software Architect (integrator) | Integrator result in the design workflow journal; recorded in section 2.4 of this document (DP-7) | FND-01 to FND-12 (2 High, 7 Medium, 3 Low) | 2026-12-07 |
| Threat model | Threat Modeling Specialist | [THREAT_MODEL.md](../security/THREAT_MODEL.md) version 2, 112 threats, corrections in its section 15 | Folded into the four reviews and the rulings | 2026-12-07 |
| Research consolidation | Research consolidation | [TECHNICAL_RESEARCH.md](../research/TECHNICAL_RESEARCH.md); its findings, from the research-consolidation result in the design workflow journal, are recorded in section 2.4 (DP-7) | X-1 to X-12 (3 High, 5 Medium, 4 Low) | 2026-12-07 |

No review raised a Critical finding.

**Sequence.**

1. The four reviews ran against SA, SEC, TM version 2 and ADRs 0001 to 0033 (worklog Workflow 3).
2. The CTO ruled on every critical and high finding ("CTO rulings on design review" in the worklog): all accepted, with named adoptions and acknowledgements.
3. Engineers applied the fixes the same day: SA revised with SA-D10 to SA-D18 and Appendix D; SEC sections 4.7 to 4.10 and 5.8 added and section 11 made the only claims list; TM 2.1; ADRs 0034 to 0040 written and 13 ADRs amended; PRD section 21 made the single founder register (OQ-29 to OQ-42; since extended to OQ-45).
4. This closure check (2026-12-07) did not trust the fixers' self-reports in SA Appendix D or the ADR README. It read the sections each fix claims, checked every critical and high finding across SA, SEC, TM, the ADRs and the PRD, searched for IDs that do not resolve and for flows described differently in different documents, and fixed small inconsistencies in place (list in section 4.5).

---

## 2. Findings table

Status values: **closed** (the documents now meet the finding consistently), **closed with residual** (met, with a stated remaining risk or a pending founder (OQ-13, OQ-30, OQ-36 only) or CTO confirmation that does not change the design), **gated on spike** (the design depends on a spike result; a fallback is named), **accepted risk** (the CTO accepted the consequence), **open** (not closed, or closure cannot be verified).

Severities are those of the source records. The integrator and research-consolidation severities come from the workflow journal (2.4, DP-7).

### 2.1 Critical and high findings from the four reviews

| ID | Severity | Lens | Status | Where closed |
|---|---|---|---|---|
| review SEC-01 | High | Security | closed with residual | SA-D18, SA 4.8.1, 6.5 step 6, 6.9 step 3, 7.2; SEC 4.7, 11.1; ADR 0040, ADR 0023 amendment; TM T-046 (Ask part Medium 3). Residual: a rogue host already in place with a browser parent when the owner approves (T-109). Public wording stays broad until the TM/SP-10 rogue-host case passes and an independent review confirms it (roadmap, ADR 0042; CTO ruling DP-8, condition changed by PD-46 on 2026-12-08); the founder accepted the wording as PD-34 (c) on 2026-12-07 (formerly OQ-35 (c)), scoped to stay broad until TM/SP-10 passes and an independent review confirms fill pinning. |
| review SEC-02 | High | Security | closed with residual | SA-D16, SA 6.20, 3.3 hardening; SEC 4.4, 4.5, 6; ADR 0037; TM T-011 and 12.1. Residual: an agent driving the window can still stage a change for the owner's touch (T-011). Touch ID on `owner_set_value` and `restore_version` decided as PD-33 (formerly OQ-34, 2026-12-07). |
| review SEC-03 | High | Security | closed with residual | SA 6.2 steps 3 to 10; SEC 4.10; ADR 0039; TM T-067 re-rated High (8). Residual: detection of agent hosts is best effort and the owner can override (logged). Ordering change to PD-14 decided as PD-32 (formerly OQ-33, 2026-12-07); PD-32 (d) depends on spike F4/S5. |
| REL-01 | High | Reliability | closed | SA-D10, SA 5.3.2, 6.3 steps 5, 6 and 9; ADR 0008 amendment. Verified by F1/SP-9 and SA/S-7 fault injection. |
| REL-02 | High | Reliability | closed | SA-D11, SA 5.3, 5.3.1; ADR 0016 amendment, ADR 0035. Deliberate deviation: closed log segments live inside the generation because they are keyed to K_db (reason in SA 5.3). Verified by SA/S-7. |
| REL-03 | High | Reliability | closed | SA-D12, SA 5.7, 6.3 step 7, 6.17 step 3; ADR 0035, ADR 0007 amendment. Floor raised after the verified commit; pre-migration generation kept until the first post-migration backup is acknowledged. |
| REL-04 | High | Reliability | closed | SA 5.4 self-checks, 6.13 step 2; ADR 0015 amendment. The owner restore drill is optional and owner-started, never reminded (CTO ruling). |
| REL-05 | High | Reliability | closed with residual | SA 4.4 token buckets, 5.5; SEC 4.6; ADR 0038, ADR 0014 amendment. Aggregation of successful uses decided as PD-36 (formerly OQ-38, 2026-12-07); numbers are provisional constants, final after F5/SP-3 (DP-6, PD-38). |
| REL-06 | High | Reliability | closed with residual | SA 5.4 log-delta files, 9.3; ADR 0038, ADR 0015 amendment. Log-only days now upload about 90 MiB a month. Residual: SA 9.3 computes about 12 GiB a month at the use-rate ceiling, above iCloud's free 5 GB tier. The earlier worst case, about 200 GiB a month at the F5 RT-14 snapshot cap, is replaced by CTO ruling DP-10 (change deltas within 60 seconds, snapshots at most daily), about 2 to 3 GiB a month at the L-2 limit. PD-18 reading decided as PD-37 (formerly OQ-39, 2026-12-07). |
| REL-07 | High | Reliability | closed with residual | SA-D14, SA 3.1, 3.3, 4.1 deadlines, 4.12 `vault_unavailable`, 7.1 liveness, 8; ADR 0006 amendment. Residual by ruling: no automatic restart, so a hung core keeps Free down until the owner restarts it (one admin prompt, then Touch ID). |
| OPE-01 | High | Operability | closed with residual | SA-D15, SA 6.19, 3.11, 11; ADR 0034; SEC 4.4 `uninstall_remove_all`. PRD requirements decided as PD-41 (formerly OQ-43, 2026-12-07): FR-50, FR-51, AC-60, AC-61. Verified by SA/S-8. |
| OPE-02 | High | Operability | closed | Same as REL-03; 12-month support window and compatibility corpus as a release gate (SA 5.7 items 8 and 10). |
| OPE-03 | High | Operability | gated on spike | SA 6.3 step 9, 5.7 item 8; ADR 0009 amendment, ADR 0035. Depends on SA/S-9 showing that one provisioning profile can list every access group in the 12-month window. Read with PD-47 (2026-12-08): without a paid Apple account there is no Team ID access group or provisioning profile, so SA/S-9 as written is void for the first release and the replacement follows F1/SP-14 (ADR 0009 amendment). Fallback named: keys older than the window go through a restore from backup with the recovery key (no device code, PD-45), and the update notice says so. |
| OPE-04 | High | Operability | closed | SA-D17, SA 3.3, 3.13; ADR 0036. The per-criterion split of acceptance criteria into test tiers belongs to the testing strategy (blueprint). This check aligned SA 3.13 with the rule that no Apple Development certificate sits on a Mac that holds a production vault (SEC 8). |
| IND-01 | High | Independent | closed | SEC 11 is the only claims list, reconciled with TM version 2 on 2026-12-07; TM 15 points to it; SA 6.11 step 5 and ADR 0024 amended. Also closes review SEC-04 (Medium). The claim rows tied to the threats this check read (T-046, T-067, T-098, T-099, T-102, T-105, T-108 and the device-code, hand-over and extension corrections of TM 15) are consistent with TM version 2; the other rows were not re-derived. |
| IND-02 | High | Independent | closed with residual | SA 6.20, 5.1, section 13 rows FR-30, HA-05, EC-05, EC-12, AC-01, AC-24, AC-25; SEC 4.4; ADR 0037. A-02 and A-03 decided as PD-33 (formerly OQ-34, 2026-12-07). That an owner action ending without a yes does not count toward the cut-off is confirmed by CTO ruling DP-5. |
| IND-03 | High | Independent | closed with residual | PRD section 21 is the single register, OQ-29 to OQ-45 (all answered on 2026-12-07 as PD-29 to PD-43 except OQ-30 and OQ-36, which stay open); SEC 13.2 and TM 17 are now link tables from their former item numbers to the register. Residual: the worklog has no E-9 onward entries (the worklog is the CTO's file), and the PRD change set covering PD-04, PD-12, PD-14, PD-18, PD-20, PD-21, PD-26, FR-12, FR-31, AG-07 and AC-27 waits for founder confirmation. |
| IND-04 | High | Independent | settled by PD-45 (2026-12-08): no 24-hour wait; closed with residual (earlier text below) | SA 6.16 re-enrolment step 3, 6.2 step 7 guidance; SEC 4.9; ADR 0010 amendment; TM T-099 (Medium 4). Residual: a thief who keeps the Mac offline for 24 hours. Wait decided as PD-31 (formerly OQ-32, 2026-12-07). Verified by F1/SP-13. Superseded 2026-12-08 (PD-45): there is no wait and no device code; after a fingerprint change or missing keys, new keys come only from a restore with the recovery key, so a thief without it cannot re-enrol (T-099); SA 6.16 now carries this. |

### 2.2 Integrator findings FND-01 to FND-12

Moved to section 2.4, which records each finding from its source with its severity (CTO ruling DP-7). The earlier table here inferred subjects from citations and marked every severity "not recorded"; it is replaced, not kept, so the two cannot disagree.

### 2.3 Research consolidation findings X-1 to X-12

Moved to section 2.4 for the same reason. This section first listed X-1 to X-4 only; the source record holds X-1 to X-12, and all twelve are recorded.

### 2.4 Integrator and research-consolidation findings from the source records (DP-7)

**Source.** CTO ruling DP-7: FND-01 to FND-12 come from the integrator's result and X-1 onward from the research consolidation's result, both in the design workflow journal of 2026-12-07 (the integrator's result lists SYSTEM_ARCHITECTURE.md and SECURITY_ARCHITECTURE.md as its files; the research consolidation's lists TECHNICAL_RESEARCH.md). The journal is a session record outside the repository; this section is the repository copy of the titles and severities. The DP-7 ruling names X-1 to X-4; the research record holds X-1 to X-12, so all twelve are recorded here. Each status was checked against the current documents on 2026-12-07.

**Integrator findings**

| ID | Title | Severity | Status | Where closed or what remains |
|---|---|---|---|---|
| FND-01 | Logout-lock signal rests on unverified facts (`proc_pidpath` for another user's process; an owner process keeping a `loginwindow` binary alive) | High | gated on spike | SA-D1 (pinned session `loginwindow`), SA 3.1 item 6; SEC 4.9; ADR 0012 and its amendment; TM T-108. Gate SA/S-1 on macOS 15, 26, 27. Fallback: minimal root session watcher, accepted by the CTO as fallback only; decided as PD-35 (e) (formerly OQ-37 (e), 2026-12-07): the root session watcher is added only if SA/S-1 fails. |
| FND-02 | Helper's network denial depends on a sandbox that may not work | High | gated on spike | SA 3.2 Sandbox row; SEC 7, 12, 13.1; TM T-096, TB-05; ADR 0004 amendment. Gate SA/S-2 with F2/S-3. Fallback by CTO ruling DP-9: a packet-filter rule that blocks all network for the helper uid; import decryption stays in the helper. Whether `pf` matches by user is UNVERIFIED and part of SA/S-2. |
| FND-03 | Helper launch uses a launchd key the man page discourages (`inetdCompatibility`) | Medium | gated on spike | SA 3.2 (launch shape and decided fallback `Wait` true with accept-and-spawn); ADR 0004; TM T-097. Both shapes tested in SA/S-2. |
| FND-04 | No local recovery slot deviates from the F1 and F5 text | Medium | accepted risk | SA-D4, SA 5.2; ADR 0010. Acknowledged by the CTO for the security gain: an owner who loses the Touch ID keys restores from backup (the device code no longer exists, PD-45). |
| FND-05 | Slot L (device-code HPKE wrap) is a new composition | Medium | settled by PD-45 (2026-12-08): slot L removed from the first release; no spike or review item | SEC 5.7, 13.1; SA 5.2. Earlier: SA/S-4 vectors and the external cryptography review (F5/SP-11; now an internal review, PD-46, ADR 0042). Slot L is removed (ADR 0010 option 3), so SA/S-4 and the slot L review item no longer apply. |
| FND-06 | age child parses hostile backups while holding core-account file access | Medium | closed with residual | SEC 7, 13.1; TM T-104, TB-12. Memory-safe reference code, fuzzed decrypt path (TESTING_STRATEGY FZ-07), used only at setup verification and restore; the decrypted archive is parsed in the helper's `restore` job (DP-1). Fallback if F5/SP-6 or TM/SP-29 forces it: the Go wrapper under the helper account. |
| FND-07 | Fallback egress helper sees echoed keys | Medium | closed with residual | SEC 13.1; TM T-037. Applies only if F2/S-6 fails; the core scans the raw stream as well as the decoded body. |
| FND-08 | Sparkle kept against the red team's preference | Medium | closed | CTO ruling DP-3: Sparkle dropped; the core fetches an Ed25519-signed manifest, verifies it over the raw bytes, the helper parses it, and the app only shows the notice (SA 3.11, 4.3, 6.17; SEC 9; TM T-074, T-112, T-113; ADR 0041 supersedes ADR 0025). Spike F3/S6 retired. |
| FND-09 | F4 agent contract changed; F4 and threat model v1 text are stale | Medium | closed | Notes at the top of F4 6.4.2, 6.9 and 6.10 point to SA 4.5 to 4.12; TM version 2 supersedes components E-09 and E-12 (TM 18). |
| FND-10 | Spike ID namespaces collide across documents | Low | closed | Qualified spike IDs everywhere: TM 0.1, IMPLEMENTATION_PLAN conventions and alias index (2.6), RISK_REGISTER conventions, TR identifiers. |
| FND-11 | Owner app moved out of `/Applications` | Low | gated on spike | SA-D6, SA 3.3; ADR 0002. Gate SA/S-5. Fallback from the finding: keep the bundle in `/Applications` and add the F3 RT-8 root-owned launcher that checks the bundle's signature; now named in the IMPLEMENTATION_PLAN SA/S-5 row. |
| FND-12 | Performance and size budgets are assumptions | Low | gated on spike | SA 9.1 to 9.3 are marked as assumptions; F5/SP-3, including the hostile load, replaces them before targets are fixed (TESTING_STRATEGY PB-11). |

**Research-consolidation findings**

| ID | Title | Severity | Status | Where closed or what remains |
|---|---|---|---|---|
| X-1 | Licence: OQ-12 recommends Apache-2.0 with DCO and no CLA, but PD-28 and NFR-09 say AGPL-3.0 with CLA | High | closed | Supersession note at the top of OQ-12 in [OPEN-QUESTIONS-RECOMMENDATIONS.md](../product/OPEN-QUESTIONS-RECOMMENDATIONS.md); TR section 3 row 26; ADR 0032; lawyer check PRD OQ-30. |
| X-2 | Transport and peer identity: R3 and R4 versus R1 (socket peer tokens are racy; XPC with one Mach service per peer class) | High | closed | XPC is the authenticated transport (SA 4.1, ADR 0006); sockets check uid only with `getpeereid` and a node ACL (SA 3.8); attribution is reported, never verified (ADR 0029). The ssh-agent socket is served by the core itself rather than through a user-side bridge (F4 ruling, SA 3.8, ADR 0022). |
| X-3 | R3 recommends a loopback gateway on day one; the F4 ruling removes it | Medium | closed | ADR 0021: gateway on a Unix socket only, day two, gated by TM/SP-09. |
| X-4 | Secure Enclave from a daemon: sources disagree on strength | High | closed | The F1 ruling chose C2: the core-held layer is a software key, so no Secure Enclave key is used from the daemon; TM/SP-15 is retired and F1/SP-1 (TM/SP-03) remains a gate (TM 16, ADR 0008); with no paid Apple account (PD-47) F1/SP-14 carries the genuine-app criterion. |
| X-5 | R2 labels `session_id` and `agent_program` as verified identity; R1 says they are advisory | Medium | closed with residual | Statement fields are reported attribution (ADR 0011, ADR 0029); the popup renders only from signed statement bytes (SA 4.2 `show`). The public wording "reported by macOS" is decided as PD-35 (b) (formerly OQ-37 (b), 2026-12-07). |
| X-6 | OQ-11 and OQ-16 predate the break-glass unlock (break-glass itself is out of the first release, PD-45) | Medium | open (documentation only) | The design follows F1, E-2 and E-7 (SA 6.16, ADR 0010, PD-31, formerly OQ-32); SP-04 (F1/SP-2) stays a gate. OQ-11 and OQ-16 in OPEN-QUESTIONS-RECOMMENDATIONS.md carry no supersession note, unlike OQ-12; that file is kept as a historical record (4.6). Owner: product (add the note when the file is next touched). |
| X-7 | Node `NODE_USE_ENV_PROXY` version differs between OQ-07 and R3 | Low | open (documentation only) | R3 values (v24.0.0 and v22.21.0) are the verified ones; OQ-07 text in OPEN-QUESTIONS-RECOMMENDATIONS.md is not corrected. No design depends on it. Owner: product, as X-6. |
| X-8 | OQ-26 and PD-24 say the owner downloads the app; the design installs a root-owned core with a signed `.pkg` | Medium | open (founder wording) | The design uses one `.pkg`, ad hoc signed and not notarized in the first release (C-6, SA 6.1, ADR 0002, PD-47). PD-24 and PD-14 step (1) in the PRD still say "app". PD rows are founder text and are not edited here; the rewording belongs in the PRD change set following PD-32 (formerly OQ-33). Confirmed by F3/S1, F3/S5 and TR/SP-36. |
| X-9 | OQ-10 and PD-18 "checks it leaves the Mac" is not achievable from local evidence | Medium | closed with residual | Kept conditional on F5/SP-5 (TM/SP-14): PD-37 (c), formerly OQ-39 (c); SEC 11.2 ("Backups are verified to leave your Mac" for Dropbox); SA 5.4 courier. PD-18's own wording follows the founder reading PD-37 (formerly OQ-39, 2026-12-07). |
| X-10 | Native messaging manifest advice inconsistent across R1, R4 and the PD-14 step | Low | closed | App-written user-level manifests, no root-owned manifests (SA 3.6, 4.8.1); the browser channel is not a boundary (SEC 11.2, T-109). |
| X-11 | Test and spike identifier collisions | Low | closed | `TR/SP-nn` disambiguation (TR 1, TM 0.1 and 16); every `TR/SP-nn` mapped to a carrying spike in IMPLEMENTATION_PLAN 2.6. |
| X-12 | R4 and R1 state different SSH socket serving | Low | closed | Decided by the F4 ruling: the core serves one ssh-agent socket with a node ACL and `getpeereid`, and there is no owner-side bridge (SA 3.8, ADR 0022). Verified by F4/S4 and TR/SP-27. |

---

## 3. Decisions changed by the review

None of the CTO rulings on F1 to F5 was reopened. The review changed the following design decisions; each is in SA section 1.3 or an ADR, and founder-facing consequences are in PRD section 21.

**New architect decisions (SA-D10 to SA-D18).**

- **SA-D10:** per-unlock slot D rotation is two-phase with a `pending_epoch` anchor; old Secure Enclave keys are deleted only after `keys_durable` (REL-01).
- **SA-D11:** every key-changing or schema-changing operation builds a complete generation directory and commits with one atomic `CURRENT` rename, replacing the earlier rename sequence and `committed` marker (REL-02).
- **SA-D12:** forward-only staged migration after a snapshot; core floor raised after the verified commit, no longer at every unlock; one 12-month window for formats and access groups (REL-03, OPE-02, OPE-03).
- **SA-D13:** log volume controls: use-rate token buckets, counted entries for identical successful uses, a vault-wide refusal-row budget, hourly log-delta files instead of hourly snapshots (REL-05, REL-06, REL-12). ADR 0014's "uses are never aggregated" is narrowed.
- **SA-D14:** the core never refuses to start (`degraded` state instead), never kills itself, and clients get `vault_unavailable` after per-call deadlines. The reviewer's watchdog self-kill was not adopted (CTO ruling).
- **SA-D15:** uninstall with keep-data and remove-everything modes; remove-everything is Touch ID confirmed and crypto-erases first (OPE-01).
- **SA-D16:** owner secret management kinds, with Touch ID bound to a digest of the change for place, injection, value, restore and delete (IND-02, review SEC-02).
- **SA-D17:** `DeviceKeys` test seam, separate test identity, three test tiers; the core is identical in test and production (OPE-04).
- **SA-D18:** Ask website fills pinned to the qualifying browser processes connected at grant time (review SEC-01).

**Changes to earlier decisions.**

- **Logout lock (SA-D1):** the predicate is now the exit of the owner's session `loginwindow` pinned at unlock by pid and start time, not the absence of any owner process at that path (review SEC-08).
- **Break-glass (E-2, E-7):** out of the first release (PD-45, 2026-12-08). Earlier design: accepted only while Touch ID cannot unlock in this boot, at most three uses before a forced device-code re-issue (review SEC-09). Now the vault stays locked, Free included, until Touch ID works or the owner restores from backup.
- **Re-enrolment:** no wait (PD-45); new keys come only from a restore from backup with the recovery key (IND-04, settled).
- **First setup (PD-14):** quiet phase for the hand steps that show or take the recovery key and the Bitwarden passphrase (no device code, PD-45), before the agent's part; "setup finished" only after the agent's connection test, with a list of connected programs (review SEC-03, IND-09, T-069).
- **Trust anchors:** a dedicated anchor MAC under K_anchor (`anchor-mac/v1`) over anchors, policy rows and the latest policy-change log entry, instead of relying on SQLCipher page HMACs (review SEC-05).
- **Grants:** any change to a secret's policy or value ends every grant on it (review SEC-10).
- **Egress:** concurrency, body and deadline limits; injected header allowlist with a reviewed vendor list (wider than the review's pattern so real APIs are not pushed to hand-over); identity-only `Content-Encoding` on the URLSession engine (REL-09, review SEC-07, SEC-11).
- **Access groups:** the app carries entitlements for every group in the 12-month window and rotates along the chain, instead of current and previous only (OPE-03).
- **Ask fill pinning:** the review's item "refuse whenever the connected channel set changed" was not adopted; pinning to the browser process gives the same protection without breaking fills on a service-worker reconnect (SEC 4.7, ADR 0040).
- **Setup checks and approval habituation:** sudo Touch ID, automatic login and broad privacy grants are checked and warned about; guided sorting is the first step after import; daily approval counts per reported program; a 1.5-second non-activation delay and a queue count on popups (T-090, T-021, T-020).
- **Claims:** SEC 11 is the only claims list; the restart and file-copy claims named the device code (removed from the first release, PD-45); the hand-over claim says a hand-over is a disclosure; Ask website-login exposure is stated (IND-01, review SEC-01, SEC-04).
- **Governance:** PRD section 21 is the single founder register (OQ-29 to OQ-45). Answered 2026-12-07 as PD-29 to PD-43; still open: OQ-13, OQ-30, OQ-36.

**CTO rulings on the blueprint decision points (2026-12-07).** Recorded in IMPLEMENTATION_PLAN 7.3 and applied across SA, SEC, TM, the ADRs, the testing strategy, the risk register and the PRD:

- **DP-1 (IND-06):** the core may use Apple system code for TLS, HTTP framing and XPC typed decoding and may scrub byte substrings; every hand-written parser of agent- or upstream-supplied structured data runs in the helper (new `restore` and `manifest` jobs, SA 4.3).
- **DP-2 (IND-07):** no owner withdraw; an owner action pre-empts the queue and an on-screen agent popup is re-queued, not ended; an explicit owner "No" counts (SA 7.3, ADR 0019).
- **DP-3 (IND-08, FND-08):** Sparkle dropped; core-fetched Ed25519-signed manifest (ADR 0041 supersedes ADR 0025; SA-D8 superseded).
- **DP-4 (REL-17):** no local verified database copy.
- **DP-5:** an owner action that ends without a yes does not count toward the cut-off.
- **DP-6:** ADR 0028 and ADR 0038 numbers are provisional constants until F5/SP-3.
- **DP-7:** FND and X findings recorded in 2.4.
- **DP-8:** broad Ask website-login wording until TM/SP-10 passes and an independent review confirms it (roadmap, ADR 0042; condition changed by PD-46).
- **DP-9 (FND-02):** packet-filter rule for the helper uid if the sandbox cannot deny network; import decryption stays in the helper.
- **DP-10:** agent-caused changes in encrypted change deltas within 60 seconds; snapshots at most daily and on owner changes.
- **DP-11:** extension in plain JavaScript, no npm, no bundler, deterministic packaging.
- **DP-12:** swift-crypto as a test-only dependency for Linux tier 1.
- **Also:** RG-01 and RG-08 ratified (RG-08 removed on 2026-12-08 by PD-46: now the README disclaimer check); QA/S-1 to QA/S-5 join Phase 0; A-14 settled by design (AC-39); AGENTS.md commit rule is project policy; no Homebrew cask.

---

## 4. Remaining concerns

### 4.1 Unverifiable findings

None remain. FND-03, FND-10 to FND-12 and X-2 to X-4 had no source record in the repository when this check first ran. Under CTO ruling DP-7 their records were taken from the design workflow journal and every FND and X finding is now recorded with its severity and status in section 2.4. Three research findings stay open as documentation or founder-wording items (X-6, X-7, X-8); none changes the design.

### 4.2 CTO-level decisions

Every CTO-level decision this check listed was ruled on 2026-12-07 (IMPLEMENTATION_PLAN 7.3): IND-06 by DP-1, IND-07 by DP-2, IND-08 and FND-08 by DP-3, REL-17 by DP-4, the SA 6.20 cut-off reading by DP-5, the ADR 0028 numbers by DP-6, the Ask website-login wording by DP-8, the FND-02 fallback by DP-9 (packet-filter rule, not core decryption), and the agent-caused snapshot cadence by DP-10. One decision point raised by the implementation plan is still open: **DP-13**, where the helper protocol version required by SA 5.7 is carried (before M2 entry).

### 4.3 Founder items

All in PRD section 21. On 2026-12-07 the founder accepted the CTO recommendation, with no change, on fifteen items; each is now a PD row: OQ-29 is PD-29 (screen lock and approvals; includes REL-14 part b; adds the `owner_away` refusal), OQ-31 is PD-30 (platform floor), OQ-32 is PD-31 (device code, break-glass limits, 24-hour wait; amended by PD-45, 2026-12-08: none of the three in the first release), OQ-33 is PD-32 (setup hand steps, quiet setup, admin prompt per update; (d) depends on spike F4/S5), OQ-34 is PD-33 (owner add, edit, delete; Touch ID on owner value edits), OQ-35 is PD-34 (website logins, passkeys, Ego Lite, wording; (c) stays broad until TM/SP-10 passes and an independent review confirms fill pinning; condition changed by PD-46), OQ-37 is PD-35 (stated limits, root watcher fallback only if SA/S-1 fails, Remote Login default off, IND-15), OQ-38 is PD-36 (FR-31 counted entries), OQ-39 is PD-37 (PD-18 readings), OQ-40 is PD-38 (three agent write limits; numbers provisional until F5/SP-3), OQ-41 is PD-39 (RSA SSH keys owner-only), OQ-42 is PD-40 (PD-05 with no Touch ID hardware; immediate `touch_id_unavailable` refusal), OQ-43 is PD-41 (uninstall and diagnostics requirements FR-50, FR-51, AC-60, AC-61), OQ-44 is PD-42 (Phase 0 spikes; amended by PD-46, 2026-12-08: on the founder's Mac in a separate test account, no dedicated test Mac; design approval itself is PD-44, given the same day), OQ-45 is PD-43 (external security review; reversed by PD-46, 2026-12-08: no paid external review, no reviewers booked). **Still open:** OQ-13 (name), OQ-30 (lawyer check) and OQ-36 (open-source builds, Chrome Web Store; the cask part is settled by CTO ruling, no Homebrew cask; ADR 0026 stays pending founder).

### 4.4 Medium and low findings

- **Closed in SA** (SA Appendix D.2, spot-checked): REL-08 to REL-13, REL-14 part a, REL-15, REL-16, REL-18; review SEC-04 to SEC-11; OPE-06, OPE-08, OPE-11, OPE-12 (SA part), OPE-13 (SA part); IND-05, IND-09 to IND-11, IND-13, IND-14, IND-16.
- **Closed in other documents by this check:** IND-12 (ADR 0010 now names local APFS snapshots, not Time Machine), IND-13 SEC part (SEC 5.5 and ADR 0016 narrow the vault-id rule to derivations from MK), IND-10 SEC part (SEC 13.2 item 2 now information only), review SEC-05, SEC-07, SEC-08, SEC-11 and REL-09, REL-11, REL-12, REL-15, REL-16, REL-18, OPE-11 (ADR amendments that SA section 14 claimed but the ADR files did not carry).
- **Closed by CTO rulings on 2026-12-07:** REL-17 (DP-4), IND-06 (DP-1), IND-07 (DP-2), IND-08 (DP-3).
- **Not closed, with owner:** REL-14 part b (decided as PD-29, formerly OQ-29; PD-29 adds the `owner_away` refusal); REL-19 (waits for SA/S-1); IND-15 (decided as PD-35 (d), formerly OQ-37 (d): Remote Login default off); OPE-05 (reproducible-build mapping: release pipeline specification in the blueprint); OPE-09 (release runbook and single points of failure: blueprint and risk register); OPE-10 (platform canary suite and runtime self-tests: testing strategy); OPE-13 PRD part (AC-27 wording in the PRD change set after PD-32 (formerly OQ-33); AC-38 allowlist for the core's update-manifest fetch and Chrome Web Store traffic in the PRD change set).

### 4.5 Inconsistencies found and fixed in this check

- **SA section 14 named ADRs that do not exist.** It listed 0039 as crash-safe storage commits and 0040 as core liveness, with "to be written" statuses and slugs that differ from every file 0034 to 0040, while PD-32 and PD-34 (formerly OQ-33 and OQ-35) cite the files' meanings (quiet setup, fill pinning). SA rows 0010, 0012 and 0034 to 0040 now match the ADR files; crash-safe commits and liveness are recorded as amendments to ADRs 0006, 0008 and 0016.
- **SA section 14 claimed ADR amendments that were missing.** ADRs 0007 (OPE-11), 0012 (review SEC-08), 0014 (REL-12, REL-18), 0015 (REL-11, REL-15, REL-16, review SEC-06), 0016 (review SEC-05 `anchor-mac/v1`, IND-13) and 0020 (REL-09, review SEC-07, SEC-11) now carry short dated amendments that point to the normative SA and SEC text. ADR 0016's original reliance on page HMACs for anchors is marked superseded.
- **ADR 0040 and the ADR 0023 amendment described a different Ask fill pin** (first `locate` responder, refuse on any channel-set change) from SA 4.8.1 and SEC 4.7 (browser process plus start time, change-refusal not adopted). Both ADRs now match SA and SEC. SA 6.9 step 3 now limits `locate` for an Ask login to the pinned channels.
- **ADR 0037 used the kind name `set_value_owner`;** SA, SEC and TM use `owner_set_value`. Renamed in the ADR. SA 6.20 now states that `restore_version`'s Touch ID follows the `owner_set_value` rule (PD-33), as ADR 0037 already did.
- **Floor timing disagreed.** ADRs 0007 and 0035 raised the core floor only after a post-migration backup was acknowledged; SA 5.7 raises it after the verified commit and keeps the pre-migration generation until that backup is acknowledged. ADRs aligned to SA.
- **ADR 0006 said the owner restarts a hung core "from the app";** SA 7.1 has the owner restart the Mac or run the `sudo launchctl kickstart` command the window shows. ADR aligned.
- **SA-D1 and SA 6.18 still described the unpinned logout predicate.** Both now name the pinned session `loginwindow`.
- **SA 3.13 allowed an Apple Development identity for a test install beside a production vault,** which SEC 8 and F1 RT-5 forbid. SA now restricts Development signing to Macs with no production vault.
- **SEC 4.4 omitted three owner-action kinds** used elsewhere (`restore_version`, `uninstall_remove_all`, `verify_backup`). Added. **SEC 4.6 omitted** the use-rate token buckets, the refusal-row budget and the egress caps. Added.
- **Wrong cross-references:** SEC 3 cited SA 6.3 step 8 for access-group versioning (now step 9); SEC 4.6 cited TM 17 item 7 for the write-limit notice (item 6, now PD-38, formerly OQ-40); SEC 13.1 cited TM 17 item 4 for theft with a known password (item 3, now PD-31, formerly OQ-32); ADR 0027 cited TM 17 item 11 for the Homebrew cask (item 9, now PRD OQ-36, still open); SA 6.14 step 7 cited TM 17 item 13 for a version 1 item that TM 17 lists as settled.
- **TM T-069** still said the setup summary was "not designed"; SA 6.2 step 12 designs it. Row updated, score kept until tested. **TM 16** still listed SP-26 to SP-29 as "proposed, none yet" although SEC 12 carries all four. Updated.
- **Spike ID collision.** TR section 6 defines SP-26 to SP-37, and its SP-26 to SP-29 are different tests from TM's SP-26 to SP-29. Not renumbered; TR and TM now say that outside TR the research tests are cited `TR/SP-nn`. Which architecture spike carries each `TR/SP-26` to `TR/SP-37` was not recorded; IMPLEMENTATION_PLAN 2.6 now maps them.
- **IND-03 register gaps.** SEC 13.2 and TM 17 kept full lists without links to the register; both now map every item to its OQ. The OPE-01 acceptance criterion and the OPE-07 diagnostics requirement were marked "listed as open" in SA but were in no register; added as PRD OQ-43 (decided as PD-41), and SA 6.19, 10 and Appendix D now point there.
- **ADR 0034** offered a signed uninstall `.pkg` as an alternative to the tool, which SA 6.19 does not have, and did not name the owner-action kind or the tool's refusal rule. Aligned with SA 6.19 and SEC 4.4.
- **PRD OQ-39 (d)** (decided as PD-37 (d)) asked the founder to accept the free iCloud tier on the old hourly-snapshot figure; it now states the design's worst cases from SA 9.3 (about 12 GiB a month; the about 200 GiB case was later replaced by CTO ruling DP-10 and is now about 2 to 3 GiB).
- **ADR README** notes were stale (0032 to 0040 "missing" from SA 14; a reference to "findings returned with this task"). Rewritten; amended-ADR list and statuses updated.

### 4.6 Left as found

- [OPEN-QUESTIONS-RECOMMENDATIONS.md](../product/OPEN-QUESTIONS-RECOMMENDATIONS.md) says it answers "each open question in PRD section 21", but those questions (OQ-01 to OQ-28) are now decided PD items and the register uses OQ-29 onward. Historical research record; not edited.
- SA Appendix D.3 still lists IND-12, IND-13 and review SEC-04 non-SA parts as not closed; they are closed by this check. Appendix D now points to this document as the cross-document record.
- The worklog has no E-9 onward entries for the un-escalated changes IND-03 listed; they are all in PRD section 21, which the worklog names as the only home of open questions.

### 4.7 Residual risks that stay large after the fixes

- **Free website logins** are obtainable by any program in the owner account (T-046, Critical 9, accepted under PD-22 and E-5).
- **Bitwarden export during setup** stays High 8 (T-067): quiet setup removes known agent hosts only.
- **Owner privacy grants and sudo Touch ID** stay High 6, rising to Critical 9 if TM/SP-25 finds nothing readable (T-090).
- **Habituation** stays High 6 (T-021); no control proves the owner read a popup.
- **Cloud upload under agent load** is about 12 GiB a month at the use-rate ceiling (SA 9.3), so a runaway or hostile agent can still exhaust a consumer cloud quota; the buckets and L-2 bound the log and the writes, not the upload (PD-37 (d), formerly OQ-39 d). CTO ruling DP-10 removed the larger agent-caused snapshot case (about 200 GiB a month before, about 2 to 3 GiB now).
- **More than 40 rows of SEC 12 are gates** that must pass before build or before the claim they support. The ones that can change the design rather than confirm it: F1/SP-1 (key-use barrier; failure stops PD-23), F1/SP-14 and F1/SP-15 (key confinement and peer admission without a Team ID, PD-47; failure sends a pay-or-weaker-guard choice to the founder), TM/SP-01 (Full Disk Access against the role account), SA/S-1 (logout predicate, root fallback), SA/S-2 and F2/S-3 (helper sandbox network denial), F2/S-6 (`Authorization` injection on URLSession), SA/S-9 (access-group chain), TM/SP-10 (Ego Lite and rogue-host fill), SA/S-4 (slot L; removed from the first release, PD-45).

---

## 5. Verdict on readiness for implementation planning

**Ready for implementation planning, with no open condition.** Not ready for build.

- **Why ready.** Every critical and high finding from the four reviews is closed, closed with a stated residual, or gated on a named spike with a named fallback. None is open. After the fixes in section 4.5 and the application of the CTO rulings DP-1 to DP-12, SA, SEC, TM, the ADRs and the PRD describe the same flows with the same IDs, and SEC 11 is the single claims list, consistent with TM version 2. The worklog rule that founder escalations proceed on the CTO recommendation means the pending OQ items do not block planning.
- **Condition closed (DP-7).** The integrator findings FND-01 to FND-12 and the research-consolidation findings X-1 to X-12 are recorded from their source with severities and checked statuses (2.4). Every FND finding is closed, accepted or gated on a named spike with a fallback. Three research findings remain open as documentation or founder-wording items (X-6, X-7 in the historical OQ file; X-8 in the PD-24 and PD-14 wording), none of which changes the design.
- **Carry-overs into the blueprint (status).**
  1. The CTO-level decisions in 4.2 are ruled; only DP-13 (helper protocol version placement) remains and must be ruled before M2 entry.
  2. The gate spikes in 4.7 are the first milestones in IMPLEMENTATION_PLAN section 2, ordered so that design-changing spikes run first; the `TR/SP-nn` tests are mapped to their carrying spikes, and QA/S-1 to QA/S-5 joined Phase 0. F3/S6 is retired by DP-3.
  3. The Medium items assigned to the blueprint in 4.4 (OPE-05, OPE-09, OPE-10, the testing-strategy split of OPE-04) are planned there, not in the architecture.
- **Why not ready for build yet.** CON-07 is satisfied: the founder approved the foundational design on 2026-12-07 (PD-44), after answering the register except OQ-13, OQ-30 and OQ-36, which do not block building. PD-42 authorizes Phase 0 spikes, moved by PD-46 (2026-12-08) to the founder's Mac in a separate test account, and no spike has run. Product code waits for the M1 gates: the Wave 1 spikes and the internal cryptography review (ADR 0042) with no blocking finding.
