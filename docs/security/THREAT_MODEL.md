# Threat Model, version 2

**Status:** version 2 (revision 2.7, see section 18), written 2026-12-07 in the design phase (step C of the CTO worklog, revised against step D, then for the CTO rulings on the blueprint decision points, then for the founder decisions PD-29 to PD-43, then on 2026-12-08 for PD-45, the v1 cut list, for PD-46, zero budget, ADR 0042, and for PD-47, no paid Apple Developer account, ADR 0043). Nothing has been built or tested. **Owner:** Threat Modeling Specialist, for the CTO. **Decision authority:** founder decisions D-01 to D-18 and PD-01 to PD-43, CTO decisions C-1 to C-6 and the CTO rulings on F1 to F5 are not reopened here. Founder escalations E-1 to E-8 were answered on 2026-12-07 through the PRD register (PD-29 to PD-43), except E-6 and E-8, which are OQ-36 and still marked "pending founder confirmation". Where a decision creates a technical problem, section 13 says so.

**What changed from version 1.** Version 1 modelled a strawman. Version 2 models the integrated design in [../architecture/SYSTEM_ARCHITECTURE.md](../architecture/SYSTEM_ARCHITECTURE.md) (cited as `SA` plus a section number) and [SECURITY_ARCHITECTURE.md](SECURITY_ARCHITECTURE.md) (cited as `SEC` plus a section number). The component table and data flow diagram now describe the real components; every threat T-001 to T-095 is re-mapped to the components and controls that now mitigate it, with new likelihood, residual risk, verification and status; seventeen threats introduced by the design are added as T-096 to T-112; the systemic weaknesses carry a status; and the spike list SP-01 to SP-25 is reconciled with the verification plan in SEC 12, with SP-15 retired and four proposed additions SP-26 to SP-29.

**Inputs, in priority order:** [../CTO_WORKLOG.md](../CTO_WORKLOG.md) (C-1 to C-6, rulings on F1 to F5, E-1 to E-8); [../product/PRD.md](../product/PRD.md); [../architecture/decisions/](../architecture/decisions/) F1 to F5 (section 10 red-team changes apply unless a ruling says otherwise); SA and SEC; research R1 to R6 (section 8 of each overrides earlier sections).

## 0. How to read this document

### 0.1 Identifier namespaces

IDs from version 1 are kept. A component or flow that no longer exists is marked "superseded" in place, never reused.

| Prefix | Meaning | Example |
|---|---|---|
| T-xxx (three digits) | A threat in this document's register (section 8). T-001 to T-095 from version 1; T-096 to T-112 new in version 2; T-113 new in version 2.3 (DP-3); T-114 and T-115 new in version 2.4 (PD-29, PD-40); T-118 and T-119 new in version 2.7 (PD-47). | T-011 |
| SP-xx | A threat model verification spike (section 16). Other documents cite these as `TM/SP-xx`. | SP-01 |
| `TR/SP-nn` | A test from the research catalogue, TECHNICAL_RESEARCH section 6. Its SP-26 to SP-37 are different tests from this document's SP-26 to SP-29 (section 16). | `TR/SP-30` |
| DP-n | A CTO ruling on a blueprint decision point (IMPLEMENTATION_PLAN 7.3, CTO_WORKLOG). | DP-3 |
| `F1/SP-n`, `F2/S-n`, `F3/Sn`, `F4/Sn`, `F5/SP-n`, `SA/S-n` | Spikes defined in the decision panels and in SA Appendix C. Always written qualified: TM SP-06, `F1/SP-6` and `F5/SP-6` are three different tests. | `F1/SP-1` |
| AS-xx | An asset (section 3) | AS-01 |
| ACT-xx | A threat actor (section 4) | ACT-03 |
| TB-xx | A trust boundary (section 2.3). TB-01 to TB-13 are as SEC 2 defines them; TB-14 is new here. | TB-12 |
| E-xx (component, two digits) and F-xx (flow, two digits) | Components and data flows (section 2). E-01 to E-20 and F-01 to F-22 from version 1; E-21 onward and F-23 onward new. | E-24, F-25 |
| SW-x | A systemic weakness (section 14) | SW-4 |
| AT-x | An attack tree (section 9) | AT-1 |
| FR, NFR, AG, HA, SEC, DEP, INT, EC, FS, AC, PD, D, C, OQ | PRD, discovery and worklog identifiers, used unchanged | FR-42, PD-07, C-1 |
| `F1 RT-n` | Red-team item n of decision panel F1 (section 10 of that file) | `F4 RT-2` |
| SA-Dn | A sub-decision taken in SA 1.3 | SA-D4 |

Note: E-1 to E-8 (one digit) are founder escalations. Components are always written "component E-01" or E-01 to E-31 (two digits). Decision panels are written F1 to F5; flows are F-01 to F-30 (hyphen, two digits).

### 0.2 Scales and the residual rating rule

| Likelihood | Meaning |
|---|---|
| High (H) | The named actor can do it today with public techniques and the conditions are normal for this product's users. |
| Medium (M) | Plausible, but needs a specific condition (a permission grant, an owner habit, a platform behaviour not yet verified, or an implementation defect of a known class). |
| Low (L) | Needs rare capability, a chain of independent failures, or a defect that a specific planned control targets. |

| Impact | Meaning |
|---|---|
| Critical (C) | Every secret in the vault, every user of the product, or the product's core promise (approval needs the owner's finger) is defeated. |
| High (H) | One or more Ask or Never secrets exposed or misused, a credential swapped, or total loss of vault access or data. |
| Medium (M) | Free secrets misused within their stated limits, availability lost for hours, or a record changed that undo can restore. |
| Low (L) | Nuisance, metadata leak, or a failure that is visible and cheap to recover. |

**Residual rating rule (new in version 2).** Likelihood in the register is the likelihood **after** the design's controls, assuming every gate spike named in the row passes. Score = likelihood (H 3, M 2, L 1) times impact (C 4, H 3, M 2, L 1). Residual rating: **Critical** 9 to 12; **High** 6 to 8; **Medium** 3 to 4; **Low** 1 to 2. Two overrides: (a) where the design removes the attack path entirely, the residual is Low whatever the impact, and the status says "removed by design"; (b) where a row depends on a spike, the row also states the rating if the spike fails. The column "L" shows the version 1 likelihood and the version 2 likelihood as "v1 to v2", for example "M to L"; for threats new in version 2 (T-096 onward) it shows "new: X", where X is the likelihood after controls.

**Status values for threats.** **Removed by design**: the architecture no longer has the attack path. **Mitigated**: a designed control brings the residual to the stated rating, verified by the named test. **Depends on spike**: the rating holds only if the named gate spike passes. **Accepted**: the residual is a stated limit of a founder decision, a CTO ruling or an owner choice, and must appear next to the related claim (NFR-08). **Open**: no adequate control is designed yet; the row says what is missing. A row can carry two values, for example "Mitigated; depends on spike".

### 0.3 Evidence labels

**VERIFIED** means a research file (section 8 included), a decision panel's evidence, or a primary source fetched for this document confirmed it. **VERIFIED (local)** is used as SA uses it. **UNVERIFIED** means no primary source confirmed it; it is a lead or an inference. **TM inference** marks reasoning by this document. Facts checked for version 2 on 2026-12-07:

- Chrome Web Store verified CRX uploads exist (opt-in since 2025-05-07); once opted in, the store rejects uploads not signed by the developer's registered key, then repackages the accepted upload with the store-held key so the extension ID stays the same (developer.chrome.com/blog/verified-uploads-cws, fetched 2026-12-07). VERIFIED. Consequence: the developer key controls uploads; Google still signs and distributes what users install.
- On macOS, another process's arguments can be read by a process of the same user through the `KERN_PROCARGS2` sysctl, which `ps` uses; reading another user's process needs elevated rights (getargv documentation, docs.rs/crate/getargv; Apple Developer Forums thread 681817; both fetched 2026-12-07). VERIFIED for arguments. Whether the environment block of a same-user, non-hardened child is returned the same way on macOS 15 to 27 is **UNVERIFIED** (SP-27).

## 1. Scope and working assumptions

### 1.1 In scope

The first release as defined by the PRD and built as SA describes: one Mac, one owner, agents of any type running under the owner's macOS account, and every path by which a secret is stored, used, approved, logged, backed up, imported, recovered or updated. The day-two Unix-socket gateway is modelled so its threats are known before it ships.

### 1.2 Working assumptions, updated to the design

Version 1's assumptions WA-01 to WA-11 are kept as IDs. Most are now design facts.

| ID | Version 2 content | Source | Status |
|---|---|---|---|
| WA-01 | Apple silicon Mac with Touch ID (built in or Magic Keyboard with Touch ID), macOS 15 or later. | E-1, SA 11, PD-30 | Decided (PD-30) |
| WA-02 | Core `vaultd` is a LaunchDaemon under the namespaced role account `_<vendor>vault`; every binary, the app bundle and all plists are root-owned, installed by one ad hoc signed, not notarized `.pkg` with a published SHA-256 checksum that the owner downloads in a browser and opens once through Open Anyway (PD-47). Postinstall records each role account's `GeneratedUID` and refuses a clash. | C-6, F3 ruling, SA 3.1, 3.11, SA-D6, F3 RT-7, PD-47 | Design fact |
| WA-03 | The core cannot use the data protection keychain; Secure Enclave keys and Touch ID live in the owner app. The core holds public keys, verifies signatures and holds the vault master key (VMK) only after unlock. | TN3137 (VERIFIED in R1, R2), F1 ruling | Design fact |
| WA-04 | Three XPC Mach services `<id>.owner`, `<id>.agent`, `<id>.fill`, one code-signing requirement per listener (pinned without a Team ID in the first release, `F1/SP-15`, PD-47), peer floor plus protocol range, `euid` equal to the enrolled owner. The ssh-agent socket and (day two) the gateway socket are served by the core with a node ACL and `getpeereid`. No owner-side SSH bridge; no TCP listener on any day. | SA 4.1, 3.8, 3.9, SA-D5 | Design fact |
| WA-05 | Key custody is decided: C2 nested wrap. Slot D = outer ECIES layer to a Touch ID-gated Secure Enclave unlock key, inner ChaCha20-Poly1305 layer under a core-held key `K_e` rotated at every unlock. Slot L = HPKE wrap of the VMK to a key derived from the device-local unlock code; out of the first release (PD-45): no device code and no slot L. No local recovery slot (SA-D4). | F1 ruling, SA 5.2 | Design fact; SA-D4 proposed |
| WA-06 | SQLCipher 4.21.x (`SQLITE_TEMP_STORE=3`, runtime guard) plus per-value ChaCha20-Poly1305. Backups: age v1 to a single `mlkem768x25519` recipient derived from the recovery key, written by the pinned reference age binary as a core child, carried to the destinations by the app. | F5 ruling, SA 3.10, 5.3, 5.4, SA-D7 | Design fact; crypto review gate (SEC 5.7) |
| WA-07 | Agent interface: one `vault` binary (MCP shim and CLI). Blind HTTP through MCP `http_request` on day one; Unix-socket gateway on day two. Hand-over primarily by `vault run` child injection; `reveal` is a labelled last resort. | F4 ruling, SA 4.5, 4.6 | Design fact |
| WA-08 | Browser fill: MV3 extension in the agent's browser profile only, distributed through the Chrome Web Store with verified uploads; native host relays frames; the channel is treated as reachable by any owner-account process. | F4 ruling, E-8, SA 3.6, 3.7 | E-8 pending founder confirmation (OQ-36) |
| WA-09 | SSH: the core serves the ssh-agent protocol with bind-required signing (F4 6.7.2 rules 1 to 11); RSA keys owner-only. | SA 4.7, F2 ruling | Design fact; RSA narrowing decided (PD-39) |
| WA-10 | Updates: every update is an ad hoc signed, not notarized `.pkg` through Apple Installer (PD-47); the signed manifest names its expected SHA-256 checksum (`file_sha256`). No Sparkle (CTO ruling DP-3): the core fetches an Ed25519-signed manifest from one fixed URL, verifies the signature over the raw bytes before anything parses it, the helper parses it, and the core pushes the notice to the app, which opens a compiled-in download page. Peer floor and core floor enforced by the core. | F3 ruling, DP-3, SA 3.11, 4.1, ADR 0041 | Design fact |
| WA-11 | Decided as PD-29 (formerly OQ-29): an approval survives a screen lock. Grants end at session end, 3,600 s on `mach_continuous_time`, a guard-level change or any vault lock. An Ask request made while the screen is locked, from a session with no live approval for that secret, is refused at once with `owner_away`: no popup, not counted (T-114). | PD-29, SEC 4.2, 4.3 | Decided (PD-29) |

### 1.3 Out of scope

- What an agent does inside a service after it has access (D-02, NG-01). It appears only as the "misuse at the real destination" residual.
- Physical attacks on the Secure Enclave, the sensor or the logic board, and attacks needing Apple's or Google's signing keys.
- A compromised macOS kernel. Root and admin are in scope only to state that the design does not defend against them (TB-06).
- Phone, cloud-hosted agents, teams (NG-05 to NG-07).

## 2. Architecture and data flow (integrated design)

### 2.1 Components

Version 1 components keep their IDs. "Changed" means the component exists with a new shape; "superseded" means the design removed it.

| ID | Component | Runs as | Design reference | Change from v1 |
|---|---|---|---|---|
| E-01 | Core daemon `vaultd`: policy, check order, statements, grants, cut-off, egress engine, ssh-agent, WebAuthn client, TOTP, seal and unseal, log, backup build, rollback and logout detection, floors | `_<vendor>vault`, root-owned binary, `SpawnConstraint` | SA 3.1 | Changed: holds the VMK after unlock (C2); parses no agent bytes beyond XPC plist fields, fixed framing and helper replies |
| E-02 | Parser helper `vault-parse`: parses every agent-reachable byte stream (request fields, ssh-agent frames, native-messaging JSON, WebAuthn options, Bitwarden import, backup names, fallback HTTP framing) | Helper role account `_<vendor>vaultp` (see E-21), sandbox, zero rlimits, one process per job | SA 3.2, 4.3 | Changed: own role account, not `_vault`; mandatory |
| E-03 | Egress engine for `http_request`: request built from parts, URLSession primary, Network.framework fallback with helper-decoded framing, scrubbing | Inside E-01 | SA 4.9 | Changed: gateway moved to E-23 |
| E-04 | Data store `data/` (core account 0700): `vault.db` and WAL, closed log segments, `slot_d.bin`, `slot_l.bin`, `staging/`, `tmp/`; trust anchors and hints are E-30 | Core account files | SA 5.3 | Changed: slot L added, no slot R; `slot_l.bin` out of first release (PD-45) |
| E-05 | Owner app `<Vault>.app`: popups from statement bytes, vault window, Touch ID, unlock, setup and restore screens, backup courier, user-level native messaging manifests, update notices pushed by the core (no Sparkle, DP-3) | Owner uid; bundle root-owned inside the install root, not `/Applications` | SA 3.3, SA-D6 | Changed: also the backup courier; root-owned location |
| E-06 | Owner keychain items: Secure Enclave approval key and unlock key in access group `<TEAMID>.<id>.k<N>` (versioned); the first release has no Team ID and so no such group: confinement is decided by `F1/SP-14` (PD-47) | Owner account (data protection keychain) | SA 5.2, 6.3 step 9 | Changed: `biometryCurrentSet`, versioned group |
| E-07 | Secure Enclave and Touch ID sensor | Hardware | SA 5.2 | Unchanged |
| E-08 | `vault` binary: MCP shim (`vault mcp`) and CLI | Owner uid; child of the agent or a shell | SA 3.5, 4.5, 4.6 | Changed: also starts `vault run` children (E-29) |
| E-09 | SSH socket bridge in the owner account | none | SA Appendix B | **Superseded**: the core serves the socket itself (E-24) |
| E-10 | Browser extension (MV3), agent profile only | Inside Chromium | SA 3.7 | Changed: distributed through E-25 |
| E-11 | Native messaging host `vault-nmhost` (frames only) and its user-level manifests written by the app | Owner uid | SA 3.6 | Changed: parent program recorded |
| E-12 | Backup helper in the owner session | none | SA Appendix B | **Superseded**: the app is the courier (E-05) |
| E-13 | Backup copy 1 (iCloud Drive or Dropbox folder) and copy 2 (external drive) | Owner-owned files; cloud provider | SA 5.4 | Changed: names bound to manifests, segments, supersession markers |
| E-14 | Install and update path: official download page, ad hoc signed, not notarized `.pkg` with a published SHA-256 checksum (PD-47), Apple Installer, root postinstall; Ed25519-signed update manifest fetched by the core from one fixed URL | Project infrastructure, root installer | SA 3.11, 6.1, 6.17 | Changed: no Sparkle (DP-3, ADR 0041) |
| E-15 | Bitwarden password-protected export file | Owner-owned file | SA 6.2 step 10 | Unchanged |
| E-16 | Recovery key (RK) on paper | Off the Mac | SA 5.2 | Changed: opens backups only (SA-D4) |
| E-17 | Agent hosts and every other owner-account process | Owner uid | SA 2 | Unchanged (untrusted) |
| E-18 | Chromium browser (Ego Lite, Chrome, Brave, Edge), agent profile, DevTools reachable by the agent | Owner uid | SA 2 | Unchanged |
| E-19 | External parties: upstream APIs, SSH servers, websites, cloud provider, update host | Internet | SA 2 | Unchanged |
| E-20 | Release infrastructure: repository, CI (no Developer ID or notarization credentials in the first release, PD-47), published checksums and attestations, update-manifest Ed25519 key, Chrome Web Store upload key, dedicated release Mac | Project | SEC 8 | Changed: adds the store upload key |
| E-21 | Helper role account `_<vendor>vaultp` and its launchd socket job `<id>.parse` with socket `helper/parse.sock` (core account 0600, `inetdCompatibility`) | launchd, root-owned plist | SA 3.2, SA-D2, SA-D9 | **New** |
| E-22 | age reference binary `bin/age`, short-lived child of the core | Core account | SA 3.10, 4.11, SA-D7 | **New** |
| E-23 | Gateway Unix socket `run/gateway.sock` with per-session `vgw_` tokens (day two) | Served by E-01 | SA 3.9, 4.10 | **New** (replaces the loopback part of E-03) |
| E-24 | ssh-agent socket `run/ssh/agent.sock` served by the core (node ACL for the owner uid, `getpeereid`) | Served by E-01 | SA 3.8, 4.7 | **New** (replaces E-09) |
| E-25 | Chrome Web Store channel: listing, verified uploads, store-signed updates to E-10 | Google infrastructure | SA 3.7, SEC 2 TB-13, E-8 | **New** |
| E-26 | Global LaunchAgent `/Library/LaunchAgents/<id>.app.plist` that starts and restarts E-05 | launchd in each Aqua session | SA 3.4 | **New** |
| E-27 | Root session watcher `<id>.sessiond` and listener `<id>.session` | root | SA 3.1 item 6 | **New, conditional**: exists only if `SA/S-1` fails and the founder accepts new root code |
| E-28 | Device-local unlock code (DC) on paper, and the HPKE slot L it opens | Off the Mac; slot in E-04 | SA 5.2, 6.16, E-7 | **New**; out of first release (PD-45) |
| E-29 | `vault run` child: the program the agent names after `--`, receiving a handed-over value in its environment or on stdin | Owner uid | SA 4.6, 6.11 | **New** |
| E-30 | Trust anchors (approval and unlock public keys, `key_id`, access-group version, owner uid, peer floor, core floor, slot epoch, biometry domain-state hash) in the encrypted database; plaintext `owner.hint` and `floor.hint` in `data/` | Core account | SA 4.1, 5.1, 5.3 | **New** |
| E-31 | Logout predicate inputs: the process table (owner `loginwindow`) and `SCDynamicStore` console-user notifications | Read by E-01 | SA 3.1, SA-D1 | **New** |

### 2.2 Data flow diagram

Solid arrows are intended flows. Dotted arrows are capabilities that any owner-account process has whether or not the design intends them; most threats live there.

```mermaid
flowchart LR
  subgraph NET["TB-01 Internet"]
    API["Upstream API hosts"]
    WEB["Websites"]
    SSHD["SSH servers"]
    CLOUD["Cloud provider"]
    UPD["Download page, signed update manifest"]
    CWS["E-25 Chrome Web Store"]
  end
  subgraph REL["TB-09 Release infrastructure E-20"]
    CI["Repository, CI, offline signing keys"]
  end
  subgraph OWN["TB-02 Owner account: same uid for agents, malware and the app"]
    AGENT["E-17 Agent host or any owner process"]
    SHIM["E-08 vault binary: MCP shim and CLI"]
    CHILD["E-29 vault run child"]
    SSHC["ssh client"]
    BROWSER["E-18 Chromium, agent profile"]
    EXT["E-10 Extension"]
    NMH["E-11 Native host"]
    SYNC["E-13 Copy 1 in cloud folder"]
    EXPORT["E-15 Bitwarden export"]
    CLIP["Clipboard"]
    KC["E-06 Keychain: approval and unlock keys"]
    LA["E-26 Global LaunchAgent"]
    LW["E-31 owner loginwindow, console user"]
    subgraph APPB["TB-03 Hardened app, root-owned bundle"]
      APP["E-05 Owner app and backup courier"]
    end
  end
  subgraph SEB["TB-04 Secure Enclave and Touch ID"]
    SEK["E-07"]
  end
  subgraph VA["TB-02 / TB-05 core account _vendorvault"]
    CORE["E-01 Core vaultd: policy, egress E-03, statements, log"]
    SSHS["E-24 ssh-agent socket"]
    GWS["E-23 gateway socket, day two"]
    AGE["E-22 age child"]
    DB[("E-04 data/ and E-30 anchors, hints")]
  end
  subgraph HB["TB-05 / TB-14 helper account _vendorvaultp"]
    HLP["E-02 vault-parse, one process per job, via E-21"]
  end
  DRIVE["E-13 Copy 2 on external drive"]
  HUMAN(("Owner"))
  PAPER["E-16 Recovery key, E-28 device code (not in first release)"]
  ROOT["Root or admin: no defense"]

  AGENT -->|"F-01 stdio MCP or exec"| SHIM
  SHIM -->|"F-02 XPC id.agent"| CORE
  SHIM -->|"F-25 env or stdin"| CHILD
  CORE <-->|"F-03 XPC id.owner: statements, signatures, unlock, owner actions"| APP
  APP -->|"F-04 sign or ECIES decrypt after Touch ID"| SEK
  HUMAN -->|"F-05 reads popup, touches sensor"| APP
  HUMAN -->|"F-27 types device code (not in first release) or recovery key"| APP
  PAPER -.- HUMAN
  AGENT -->|"F-06 day two, Unix socket plus token"| GWS
  GWS --- CORE
  CORE -->|"F-07 TLS, one injected header"| API
  SSHC -->|"F-08 ssh-agent protocol"| SSHS
  SSHS --- CORE
  SSHC -->|"F-10 SSH session with bind"| SSHD
  AGENT -->|"F-11 drives pages via DevTools"| BROWSER
  BROWSER --- EXT
  EXT -->|"F-12 native messaging"| NMH
  NMH -->|"F-13 XPC id.fill"| CORE
  EXT -->|"F-14 fill and submit"| WEB
  CORE -->|"F-23 helper/parse.sock, raw bytes in, flat fields out"| HLP
  CORE -->|"F-24 pipes: plaintext, recipient on fd 3, identity on stdin"| AGE
  CORE -->|"F-15 read-only fd of ciphertext"| APP
  APP -->|"F-15 copy 1"| SYNC
  APP -->|"F-17 copy 2"| DRIVE
  APP -->|"F-29 listings and fds"| CORE
  SYNC -->|"F-16 sync"| CLOUD
  CI -->|"F-18 signed pkg, signed manifest"| UPD
  UPD -->|"F-19 signed manifest fetched by the core; notice pushed to the app"| CORE
  HUMAN -->|"F-30 opens pkg, types admin password"| ROOT
  UPD -->|"F-20 pkg via Apple Installer"| CORE
  CI -->|"verified upload"| CWS
  CWS -->|"F-26 extension updates"| EXT
  EXPORT -->|"F-21 import via app and core"| HLP
  CORE --- DB
  APP -->|"F-22 owner copy, concealed, 90 s"| CLIP
  CORE -->|"F-28 reads process table"| LW
  LA -->|"starts, restarts"| APP

  AGENT -.->|"draws windows, drives the app with Accessibility or Override"| APP
  AGENT -.->|"reads, deletes"| SYNC
  AGENT -.->|"reads"| CLIP
  AGENT -.->|"reads"| EXPORT
  AGENT -.->|"deletes"| KC
  AGENT -.->|"rewrites user-level manifest, runs host"| NMH
  AGENT -.->|"runs genuine binary with any input"| SHIM
  AGENT -.->|"reads arguments, possibly environment"| CHILD
  AGENT -.->|"opens a look-alike pkg"| ROOT
  ROOT -.->|"full control"| CORE
```

### 2.3 Data flows

| ID | Flow | Boundary | Change from v1 |
|---|---|---|---|
| F-01 | Agent to `vault` binary (stdio MCP, argv, stdin) | none (same uid); untrusted input starts here | Unchanged |
| F-02 | `vault` binary to core over `<id>.agent` | TB-02 | Changed: peer floor plus protocol range (SA-D5) |
| F-03 | App and core over `<id>.owner`: `hello`, `unlock_request`, `show`, `answer`, owner actions, `display_secret`, courier messages, `import_open` | TB-02, TB-03 | Changed: the core pushes popups; only listener that accepts a signature |
| F-04 | App to Secure Enclave: ECDSA sign, ECIES decrypt of slot D's outer layer | TB-04 | Changed: decrypt yields only the inner ciphertext |
| F-05 | Owner reads popups and touches the sensor | TB-08 | Changed: the Touch ID sheet is the only "yes" |
| F-06 | Agent or SDK to the gateway | TB-02 | Changed: Unix socket only, day two |
| F-07 | Egress engine to upstream API | TB-01 | Changed: request built from parts; redirects never followed |
| F-08 | ssh client to core-served ssh-agent socket | TB-02 | Changed: direct to the core |
| F-09 | Bridge to core | n/a | **Superseded** with E-09 |
| F-10 | SSH session to server with `session-bind` | TB-01 | Unchanged |
| F-11 | Agent drives the browser through DevTools | TB-11 | Unchanged |
| F-12 | Extension to native host | none enforceable | Unchanged |
| F-13 | Native host to core over `<id>.fill` | TB-02 | Changed: outstanding request ids only; parent recorded |
| F-14 | Extension fills and submits | TB-11 | Changed: exact host default, origin re-check |
| F-15 | Core to app (read-only descriptor), app to copy 1 | TB-02, TB-07 | Changed: app is the courier |
| F-16 | Cloud folder to provider | TB-07 | Unchanged |
| F-17 | App to copy 2 on the external drive | TB-07 | Changed: via the app |
| F-18 | Release infrastructure to download page and update manifest | TB-09 | Changed: offline keys, attestations, reproducible builds |
| F-19 | Update manifest: fixed URL to the core (signature verified over the raw bytes), core to the helper's `manifest` job, core to the app as `notice` (notice only) | TB-09, TB-01, TB-05 | Changed (DP-3): no Sparkle; the app no longer fetches or parses update input |
| F-20 | `.pkg` through Apple Installer to every binary | TB-09, TB-06 | Changed: one train for all components |
| F-21 | Bitwarden export, app to core to helper `import` job | TB-02, TB-05 | Changed: parsed and decrypted in the helper |
| F-22 | App to clipboard (owner copy) | none | Changed: concealed type |
| F-23 | Core to parser helper over `helper/parse.sock` | TB-05, TB-14 | **New** |
| F-24 | Core to age child: plaintext stream, recipient on descriptor 3, identity on stdin, ciphertext or plaintext back | TB-12 | **New** |
| F-25 | CLI to `vault run` child: value in the child's environment or stdin | none (same uid) | **New** |
| F-26 | Chrome Web Store to the extension (updates) | TB-13 | **New** |
| F-27 | Owner types the device code (break-glass, re-enrolment) or the recovery key (setup type-back, re-issue, restore) in the vault window; app forwards to the core | TB-08, TB-02 | **New**; device-code part out of first release (PD-45): only the recovery key is typed, and re-enrolment is a restore |
| F-28 | Core reads the process table and console-user notifications for the logout predicate (or receives `<id>.session` reports, conditional) | TB-02 | **New** |
| F-29 | App lists backup destinations; raw names go to the helper `names` job; descriptors of the newest three files are hashed by the core | TB-02, TB-05, TB-07 | **New** |
| F-30 | Owner opens an update `.pkg` and types the admin password in Apple Installer, once per install and once per update | TB-08, TB-06 | **New** |

### 2.4 Trust boundaries

TB-01 to TB-13 are adopted from SEC 2 as written there. TB-14 was defined here and SEC 2 now carries it as "TB-14 (from TM)"; this table summarises all fourteen.

| ID | Boundary | Control in the design | Strength and limits |
|---|---|---|---|
| TB-01 | Internet to the Mac | TLS with system roots; host from the owner record; one injected header; no vault certificate in system trust | Strong for transport. Private-address block is a pre-request check on URLSession and a dial-time pin only on the fallback engine. |
| TB-02 | Owner account to the core account | Kernel uid rules; per-message code-signing requirement, pinned without a Team ID in the first release (`F1/SP-15`, PD-47); peer floor and protocol range; `euid` equals enrolled owner; socket node ACL plus `getpeereid` | Strong against non-root owner processes, conditional on SP-01 (Full Disk Access) and `F1/SP-15`. None against root. |
| TB-03 | Other owner-account code to the app | Hardened runtime, library validation, no `get-task-allow`, access group (none without a Team ID in the first release: key confinement per `F1/SP-14`, PD-47), no scripted entry points, root-owned bundle outside `/Applications` | Soft (same uid). Does not stop screen control (PD-23). Injection without a Team ID is `F1/SP-15`. |
| TB-04 | App to Secure Enclave and sensor | `biometryCurrentSet` plus `privateKeyUsage`, fresh context, no fallback | Proves a currently enrolled finger touched; proves nothing about what the owner read. |
| TB-05 | Core to parser helper | Separate role account, sandbox, zero rlimits, socket only the core account can open, hostile-reply decoding in the core | Uid separation protects `data/` and the core even if the sandbox fails; network denial depends on the sandbox or, if it cannot deny network, the DP-9 packet-filter rule for the helper uid (`SA/S-2`). |
| TB-06 | Root or admin to everything | Nothing | Stated limit. |
| TB-07 | Mac to off-Mac storage | age to a recovery-key-derived recipient; manifest HMAC; names bound to manifests; ciphertext hashes recorded | Confidentiality and forgery resistance; no availability (copy 1 deletable by any owner process). |
| TB-08 | What the owner sees to what is real | Popup rendered only from statement bytes with fixed templates and text rules; 4-character code in the Touch ID reason | Weak by nature against look-alike windows and screen control. |
| TB-09 | Release infrastructure to every Mac | Offline keys, published SHA-256 checksums, attestations, reproducible builds, floors; no Developer ID or notarization in the first release (PD-47) | Single point of total compromise if keys or CI fall. macOS shows no project signer, so a substituted download is caught only by an owner who checks the checksum or the attestations (T-119). |
| TB-10 | Other local accounts to the core | `euid` check; socket ACL and `getpeereid`; app exits for non-owner sessions | Strong if implemented. |
| TB-11 | Web page script to extension and browser | Chromium isolation; isolated-world fill; origin re-check | Holds against pages, not against an agent driving the browser or running the host. |
| TB-12 | Core to age child | Signature and pinned hash before exec; recipient by descriptor; one-stanza header check; HMAC verify before parsing decrypted output | The child runs with core-account file access and, as far as is known, network access (UNVERIFIED) while it parses a possibly hostile file. |
| TB-13 | Chrome Web Store to the extension | Verified uploads with an offline key; reproducible extension builds; agent profile only | Outside the `.pkg` train and the floors; Google signs what users install. |
| TB-14 | Between helper jobs (defined here; SEC 2 carries it) | Separate processes, one job per process; sandbox | **Weak**: all jobs share the helper uid, so isolation between a compromised job and other sessions' jobs rests on the sandbox and hardened runtime, not on uid rules (T-096, SP-28). |

## 3. Assets

Unchanged from version 1 except where marked.

| ID | Asset | Where it lives | Most important property |
|---|---|---|---|
| AS-01 | Secret values | E-04 (sealed per value) | Confidentiality |
| AS-02 | Secret metadata | E-04 | Confidentiality (names agent-readable, PD-10) |
| AS-03 | Policy: guard levels, hand-over switches, places, recorded host keys, fill match modes, Remote Login setting | E-04 | Integrity |
| AS-04 | Version history (PD-21) | E-04 | Integrity and availability |
| AS-05 | Audit log and its chain head | E-04, backup names and manifests | Integrity, completeness, availability |
| AS-06 | VMK and subkeys (`K_db`, `K_val`, `K_opd`), `K_e` | Core memory after unlock; slot D, slot L (no slot L in the first release, PD-45); `K_val` wrapped in every manifest | Confidentiality |
| AS-07 | Secure Enclave approval key and unlock key (use rights) | E-06, E-07 | Exclusive use by the genuine, current app build |
| AS-08 | Trust anchors and hints (changed) | E-30 | Integrity |
| AS-09 | Statements, nonces, grants, popup queue | Core memory | Integrity, freshness |
| AS-10 | Recovery key (changed: opens backups only) | Paper | Confidentiality |
| AS-11 | Backups with manifests, segments and markers | E-13 | Confidentiality, integrity, availability, freshness |
| AS-12 | Bitwarden export and its passphrase | E-15, owner's typing | Confidentiality until deleted |
| AS-13 | Gateway tokens (day two) and SSH connection bind state | Core memory, agent environment | Integrity of grants |
| AS-14 | Release signing material, now including the Chrome Web Store upload key | E-20 | Integrity for every user |
| AS-15 | The owner's attention and trust in the popup | The owner | Not exhaustible, not misdirectable |
| AS-16 | Availability of the vault for unattended agents | Whole system | Availability |
| AS-17 | Public security claims | Docs, screens | Accuracy (NFR-08) |
| AS-18 | Device-local unlock code (new); out of first release (PD-45) | Paper; slot L | Confidentiality; with a read of slot L it yields the VMK |
| AS-19 | Handed-over values in flight (new) | E-08 memory, E-29 environment or stdin | Confidentiality |

## 4. Threat actors

Unchanged from version 1 (ACT-01 to ACT-12), with these design-driven notes:

| ID | Actor | Version 2 note |
|---|---|---|
| ACT-01 to ACT-03 | Tricked agent, malicious local model, malware in the owner account | Can run every vault client binary with any input, start the native host, write user-level manifests, delete keychain items, kill the app (relaunched), read `vault run` children's arguments (VERIFIED) and possibly environment (UNVERIFIED), open `.pkg` files, and drive the genuine app with Accessibility or Override. Cannot connect to `<id>.owner` (code-signing requirement; without a Team ID only if `F1/SP-15` passes, PD-47) or to `helper/parse.sock` (core-account node). |
| ACT-04 | Malware with Full Disk Access | Whether it can read, rename or delete `data/` is still UNVERIFIED (SP-01, `F3/S3`). Under C2 a read yields ciphertext plus `slot_d.bin` and `slot_l.bin`, which matter only with a decrypt oracle (T-106) or a phished device code (T-098). In the first release there is no `slot_l.bin` and no device code (PD-45), so only the decrypt oracle remains. |
| ACT-05 | Root or admin | Out of scope. Under C2 root must capture the next unlock or the VMK in core memory; it no longer finds a key file. Admin password prompts now occur at every update (T-107). |
| ACT-06 | Thief with the Mac | `biometryCurrentSet` stops the "add a finger" escalation unless the thief also has the device code (T-099). In the first release there is no device code (PD-45): new keys need a restore with the recovery key, so the thief also needs the recovery key and a backup (T-088). |
| ACT-07 | Attacker with cloud-backup access | Unchanged: ciphertext only without RK. |
| ACT-08 | Malicious website | Cannot reach any vault listener (no TCP). |
| ACT-09 | Malicious or compromised upstream | Bytes reach the core only after TLS; on the fallback engine framing is decoded in the helper. |
| ACT-10 | Supply-chain attacker | Surfaces: two vendored C code bases, the age Go module tree, the Chrome Web Store channel, CI and signing keys. |
| ACT-11 | Phisher of paper secrets | Two targets now: RK (opens every backup) and DC (with a read of `data/`, or the Mac plus the login password, opens the live vault). In the first release only RK exists (PD-45). |
| ACT-12 | Owner mistakes | Unchanged; plus storing the DC with the Mac (no DC in the first release, PD-45; storing RK with the Mac stays a mistake, T-088), and opening an update package without checking the signer. |

## 5. Security invariants

INV-01 to INV-08 are unchanged. SEC 1 names the mechanism that holds each; the register cites them. Two refinements:

- **INV-01** now lists a sixth exit: a labelled hand-over into a `vault run` child chosen by the agent (T-102). The child is outside the vault's control.
- **INV-05** now includes trust anchors: any anchor mismatch after unlock relocks (E-30, T-105).

## 6. STRIDE per element

Cells list the register threats that apply. A dash means no material threat was found, not that none can exist.

| Element | S | T | R | I | D | E |
|---|---|---|---|---|---|---|
| E-01 Core | T-003, T-005, T-095 | T-007, T-025 | T-028, T-030 | T-007, T-026 | T-029, T-080, T-084, T-110 | T-004, T-007, T-023 |
| E-02 Parser helper, E-21 helper account | dash | T-096 | dash | T-096 | T-068, T-097, T-110 | T-096, T-097 |
| E-03 Egress engine | dash | T-039 | T-002 | T-035, T-036, T-037 | T-040 | T-038 |
| E-04 Data store | dash | T-022, T-025 | T-031 | T-022, T-024, T-026, T-106 | T-022, T-058, T-084 | T-023 |
| E-05 Owner app | T-012, T-014 | T-011, T-013 | T-030 | T-027, T-061 | T-063, T-082 | T-010, T-013 |
| E-06 Keychain items | T-010 | dash | dash | T-010, T-106 | T-081 | T-010 |
| E-07 Secure Enclave and sensor | T-018 | dash | dash | dash | T-083, T-100 | T-018 |
| E-08 `vault` binary | T-001, T-002 | T-006 | T-002 | T-102 | T-009 | T-004, T-006 |
| E-09 SSH bridge | superseded | | | | | |
| E-10 Extension | T-047, T-103 | T-049, T-051, T-103 | dash | T-048, T-049, T-052, T-103 | dash | T-053 |
| E-11 Native host | T-046, T-109 | T-046 | T-002 | T-046 | dash | T-053, T-109 |
| E-12 Backup helper | superseded | | | | | |
| E-13 Backup copies | T-064 | T-062, T-064 | T-062 | T-059, T-065 | T-062, T-066, T-093 | dash |
| E-14 Install and update path | T-070, T-107, T-112, T-118, T-119 | T-072, T-075 | dash | dash | T-078, T-113 | T-074, T-076, T-107 |
| E-15 Bitwarden export | dash | T-068 | dash | T-067 | T-068 | T-068 |
| E-16 Recovery key | T-060 | dash | dash | T-060, T-061, T-088 | T-093 | dash |
| E-18 Browser with DevTools | T-048 | T-048 | dash | T-048, T-052 | dash | T-053 |
| E-20 Release infrastructure | T-070 | T-072, T-073, T-077 | dash | T-072 | dash | T-072 |
| E-22 age child | dash | T-104 | dash | T-104 | T-066 | T-104 |
| E-23 Gateway socket (day two) | T-034, T-101 | T-039 | T-002 | T-101 | T-110 | T-101 |
| E-24 ssh-agent socket | T-002 | T-041 | T-002 | T-045 | T-110 | T-041, T-043, T-044 |
| E-25 Chrome Web Store channel | T-103 | T-103 | dash | T-103 | T-103 | T-103 |
| E-26 Global LaunchAgent | dash | dash | dash | dash | T-082 | dash |
| E-27 Root session watcher (conditional) | dash | dash | dash | dash | T-108 | T-108 |
| E-28 Device code and slot L (out of first release, PD-45) | T-098 | dash | dash | T-098, T-099 | T-100 | T-099 |
| E-29 `vault run` child | dash | dash | dash | T-102 | dash | dash |
| E-30 Anchors and hints | T-105 | T-105 | dash | dash | T-105 | T-105 |
| E-31 Logout predicate inputs | T-108 | dash | dash | dash | T-080, T-108 | dash |
| Owner (perception, TB-08) | T-014, T-015, T-109 | T-055, T-056 | T-030 | T-054, T-060, T-098 | T-021, T-079 | T-011, T-089, T-107 |

E-17 (agent hosts) and E-19 (external parties) are actors, not assets, and appear as the source of most rows.

## 7. STRIDE per boundary-crossing flow

| Flow | Boundary | S | T | R | I | D | E |
|---|---|---|---|---|---|---|---|
| F-01 Agent to `vault` binary | none | T-001 | T-007 | T-002 | T-008 | T-009 | dash |
| F-02 `vault` binary to core | TB-02 | T-003, T-005 | T-017 | T-002 | T-008 | T-029, T-110 | T-004 |
| F-03 App and core | TB-02, TB-03 | T-012, T-013 | T-017 | T-030 | T-027 | T-082 | T-010 |
| F-04 App to Secure Enclave | TB-04 | T-018 | dash | dash | T-106 | T-081, T-083 | T-010 |
| F-05 Owner to app | TB-08 | T-014, T-015 | T-011 | T-030 | T-060, T-061 | T-021, T-079 | T-011 |
| F-06 Agent to gateway socket (day two) | TB-02 | T-034, T-101 | T-039 | T-002 | T-101 | T-110 | T-101 |
| F-07 Egress to upstream | TB-01 | dash | T-039 | dash | T-036, T-037 | T-040 | T-038 |
| F-08 ssh client to core socket | TB-02 | T-002 | T-041 | T-002 | T-045 | T-110 | T-041, T-044 |
| F-10 SSH session to server | TB-01 | T-042 | dash | dash | T-043 | dash | T-043 |
| F-11 Agent drives browser | TB-11 | T-048 | T-048 | dash | T-048, T-052 | dash | T-053 |
| F-12 Extension to native host | none | T-046, T-047, T-109 | T-046 | dash | T-046 | dash | T-053 |
| F-13 Native host to core | TB-02 | T-046, T-109 | dash | T-002 | dash | T-110 | T-053, T-109 |
| F-14 Fill and submit | TB-11 | T-050 | T-051 | dash | T-049, T-052 | dash | dash |
| F-15, F-16, F-17 Backup courier to copies and provider | TB-02, TB-07 | T-063 | T-062, T-064 | T-063 | T-059 | T-062, T-063 | dash |
| F-18 to F-20 Release to notice and Installer | TB-09 | T-070, T-112, T-118, T-119 | T-072, T-073, T-075 | dash | dash | T-078, T-113 | T-074, T-076 |
| F-21 Export to helper | TB-02, TB-05 | dash | T-068 | dash | T-067, T-096 | T-068 | T-068, T-096 |
| F-22 App to clipboard | none | dash | dash | dash | T-054 | dash | dash |
| F-23 Core to helper | TB-05, TB-14 | dash | T-096 | dash | T-096 | T-097, T-110 | T-096 |
| F-24 Core to age child | TB-12 | dash | T-104 | dash | T-104 | T-066 | T-104 |
| F-25 CLI to `vault run` child | none | dash | dash | dash | T-102 | dash | dash |
| F-26 Store to extension | TB-13 | T-103 | T-103 | dash | T-103 | T-103 | T-103 |
| F-27 Owner types DC or RK (RK only in the first release, PD-45) | TB-08, TB-02 | T-014, T-098 | dash | dash | T-060, T-061, T-098 | T-100 | T-099 |
| F-28 Logout predicate | TB-02 | T-108 | dash | dash | dash | T-080, T-108 | dash |
| F-29 Destination listings | TB-02, TB-05, TB-07 | T-062 | T-062, T-064 | dash | dash | T-062 | dash |
| F-30 Owner runs an update `.pkg` | TB-08, TB-06 | T-107 | T-107 | dash | dash | dash | T-107 |

## 8. Threat register

Columns: **Components** are section 2.1 IDs. **Controls** name the design section that holds the control (SA or SEC) and the requirement it serves. **L** is likelihood, version 1 to version 2, after controls. **I** is impact. **Residual** applies the rule in 0.2 and states what remains. **Verification** names the spike or test, qualified. **Status** uses the values in 0.2. Threat text is shortened from version 1; where the design changed the threat itself, the change is stated in the threat cell.

### 8.1 Agent interface and identity

| ID | Threat | Components | Controls in the design | L | I | Residual | Verification | Status |
|---|---|---|---|---|---|---|---|---|
| T-001 | Any owner-account process runs the genuine `vault` binary and uses every Free secret, also with the screen locked. | E-08, E-01, E-17 | Free means any program (SEC 4.1, FR-08); guard levels; log every use (SEC 10); Free screen wording (SEC 11.1); Remote Login rule for fill and hand-over (T-111) | H to H | M | **High (6).** Free secrets are usable by any code running as the owner. | `F4/S3`, SP-06; doc review against NFR-08 | Accepted (SEC-06, D-07) |
| T-002 | Attribution spoofing: hostile code makes popups, alerts and the log name a trusted program. | E-08, E-11, E-24, E-01 | Session root from kernel facts and nearest non-wrapper ancestor; shown as "reported by macOS" in a separate area; never used to authorize (SEC 3, SA 5.1 Session, 6.5 step 4) | H to H | M | **High (6).** The "who" line and log attribution are advisory against hostile code. | SP-07 (`F4/S3`) informs | Accepted (PD-03; FR-12 and AG-07 wording decided as PD-35 (b), "as reported by macOS") |
| T-003 | An unsigned or modified program speaks the core protocol, or a user-domain look-alike service catches a client. | E-01, E-08, E-11, E-05 | Code-signing requirement per listener pinned without a Team ID in the first release (for example the code directory hash recorded at install and at each update from the single package, plus the identifier; `F1/SP-15`, PD-47; it replaces the Developer ID designated requirement until a paid account exists), hardened runtime, no `get-task-allow`, peer floor, protocol range, privileged clients pinning the core (SA 4.1, SA-D5) | M to L | C | **Medium (4).** Genuine-binary misuse remains (T-001). Fails to High if the version clause does not work for command-line tools and the Info.plist fallback is not built. PD-47: score kept only if `F1/SP-15` passes; if it fails (a re-signed or modified copy is admitted): **Critical (12)**, dependent work stops and the founder chooses between paying and a stated weaker guard (ADR 0043). | SP-06 (`F1/SP-5`, `F3/S4`, `F4/S3`, `F1/SP-15`); `SecCodeCreateWithXPCMessage` on macOS 15 | Mitigated; depends on spike |
| T-004 | An agent-facing peer sends a message that approves, lowers a level, switches hand-over on, records a place or host key, clears versions or lifts a cut-off. | E-01, E-08, E-11, E-24, E-23 | These operations do not exist on `<id>.agent`, `<id>.fill`, the SSH socket or the gateway; signatures accepted only on `<id>.owner` over core-stored statement bytes (SEC 4.5, SA 4.1) | M to L | C | **Medium (4).** Logic bugs in the envelope handler remain. | Core request-handler fuzzing with zero crash budget (`F2/S-1`); AC-14 for every owner action | Mitigated |
| T-005 | Another local account connects to a system-domain service or socket with the genuine client. | E-01, E-24, E-23, E-26 | `euid` equals enrolled owner; socket node ACL plus `getpeereid`; owner uid bound at enrolment; app exits in non-owner sessions (SA 4.1, 3.3, 3.8) | L to L | H | **Medium (3).** Root can still connect as anyone. | SP-06 (`F1/SP-5`, `F3/S4`), `F3/S9` | Mitigated |
| T-006 | Same-team confused deputy: an agent makes a vault-signed binary write into a vault path. | E-08, E-11, E-05 | No agent-runnable binary writes caller-chosen paths, extracts archives or updates (SEC 7); every binary and the app bundle root-owned outside `/Applications` (SA-D6), so the plant point named in `F3 RT-8` is gone | L to L | H | **Medium (3).** | SP-20 (`F3/S5`, `SA/S-5`) | Mitigated; depends on spike |
| T-007 | Hostile input to a parser in the process that holds every secret. | E-01, E-02, E-21 | All agent-reachable bytes that our code parses go to the helper under its own uid and sandbox; the core's own code decodes only XPC plist fields, fixed framing and helper replies with a non-trapping reader and re-checks by byte comparison; Swift with `-strict-memory-safety`; size caps; fuzzing. On the primary egress engine Apple's URLSession parses upstream response framing inside the core; non-identity `Content-Encoding` is refused and HTTP/3 is off where possible (SA 3.2, 4.3, SEC 7, review SEC-11) | M to L | C | **Medium (4).** The core still decodes XPC plist fields and helper replies, and URLSession parses upstream bytes in the core on the primary engine (a crash locks agents out; SEC 13.1); policy-logic errors are not contained. | `F2/S-1` (24-hour fuzzing, zero core and helper crashes), `F2/S-3`, `SA/S-2` | Mitigated; depends on spike |
| T-008 | Never-secret oracle across routes, timing, log growth or backup size. | E-01, E-24, E-11, E-13 | One "not visible" result with identical bytes and side effects; fixed-length refusal entries; backup padding to 1 MiB; identical `create_secret` and signup replies (SA 4.4 step 5, 5.4, 5.5) | M to L | M | **Low (2).** Small timing differences may remain measurable. | `F4/S7`, `F5/SP-2` (with `F5 RT-4` test) | Mitigated |
| T-009 | Polling miscounted: re-calls after tool timeouts open new popups and trip the cut-off. | E-08, E-01 | Auto-join on (session, ref, purpose) with or without the id; 50-second block; tasks on the 2026-07-28 era; 3 open per session (SA 4.5, 7.2) | M to L | M | **Low (2).** | SP-08 (`F2/S-4`, `F4/S1`) | Mitigated |

### 8.2 Approval, popup and Touch ID

| ID | Threat | Components | Controls in the design | L | I | Residual | Verification | Status |
|---|---|---|---|---|---|---|---|---|
| T-010 | The approval or unlock key is usable by another owner process (blob bearer token, or a keychain item reachable outside the group). | E-06, E-05, E-07 | Keys only as data protection keychain items in a Team ID access group, never blobs; group versioned per security release; statement bytes and nonces only on `<id>.owner`; core verifies against stored bytes (SEC 3, 5.6, SA 6.3 step 9). PD-47: no Team ID access group in the first release; whether the ad hoc signed app's keys stay unusable by a second ad hoc app, an unsigned binary and the vault CLI, including from copied key blobs and under `DYLD_INSERT_LIBRARIES`, is decided by `F1/SP-14` | M to L | C | **Medium (4).** Same-team development builds and old builds carrying the group remain usable as oracles; that case is T-106. If SP-03 or `F1/SP-14` fails: **Critical** (SW-1); dependent work stops and the founder chooses between paying and a stated weaker guard (ADR 0043). | SP-03 (`F1/SP-1`, including the vault CLI and the `F1 RT-5` development-build case; `F1/SP-14` without a Team ID) | Mitigated; depends on spike |
| T-011 | A screen-controlling agent stages an owner action in the genuine window so the owner's next touch approves it. Includes, from the design review (review SEC-02), edits that needed no touch in the first design: changing an owner-set place, the injected header, a value, or deleting an item. | E-05, E-17 | One fingerprint approves one named change; the Touch ID sheet is the only "yes" (no click path); 4-character code in the sheet reason; trusted fields first; `set_place`, `set_injection`, `owner_set_value` and `delete_item` are owner actions with the change bound in the statement, so no edit completes without a touch; revealed values hidden from assistive technology (SEC 4.4, 5.4, 6, SA 3.3) | M to M | H | **High (6).** An owner who touches without reading approves the staged change. Without the new kinds the window edits needed no touch at all. | SP-05 (`F1/SP-12`) informs | Accepted (PD-23, AG-10, `F1 RT-11`) |
| T-012 | Downgrade: an older genuine signed app or client build with a known bug. | E-05, E-08, E-11, E-01 | Peer floor (compiled and anchored, effective = max), core floor, protocol range, access-group version bump per security release so old builds hold no usable key (SA 4.1, 6.3 step 9; without a Team ID, how old builds' keys are retired is decided by `F1/SP-14`, PD-47) | M to L | H | **Medium (3).** Window between a fix and the floor rising on a given Mac; old builds as local decrypt oracles are T-106. | SP-06 (`F1/SP-5`, `F3/S7`); `F1/SP-14` | Mitigated; depends on spike (`F1/SP-14`) |
| T-013 | Code injection or scripted input into the app makes it sign other bytes. | E-05 | Hardened runtime, no DYLD or library-validation exceptions, no actions from launch arguments, URL schemes, Apple Events or Services; native UI; root-owned bundle (SEC 7, SA 3.3); ad hoc signed with the hardened runtime in the first release, where library injection refused without a Team ID is `F1/SP-15` (PD-47) | L to L | C | **Medium (4).** Whether hardened runtime blocks same-user memory reads is UNVERIFIED. The app parses no update input (DP-3). If `F1/SP-15` shows injection succeeds without a Team ID: **High (8)**, and the founder chooses between paying and a stated weaker guard (ADR 0043). | SP-19 (`F1/SP-7`, `F2/S-2`, `F1/SP-15`) | Mitigated; depends on spike |
| T-014 | Look-alike vault window or Touch ID sheet; harmless for approvals but trains the owner and solicits paper secrets or passwords. | E-05, E-17, owner | A fake popup yields no signature; the vault asks for RK, DC (not in the first release, PD-45) and the export passphrase only in flows the owner started in the vault window and never by popup, notification or agent reply (SA 6.16, SEC 3) | H to H | M | **High (6).** Owners do not reliably tell real windows from fakes. Its Critical outcomes are rated in T-060 and T-098. | SP-05 (`F1/SP-12`) informs; usability test | Accepted (stated in SEC 11.2) |
| T-015 | Agent-written text in the popup misleads the owner (reason, agent-created names, homograph places, reported requester or passkey origin). | E-05, E-01 | Render only from statement bytes with fixed templates; trusted fields first; agent text in a separate labelled area; control and bidi characters removed; one line per field with caps; hosts in ASCII or punycode with IDN marked (SEC 5.4, `F1 RT-7`) | H to M | H | **High (6).** An owner who misreads (FS-15) still approves; rules reduce but cannot remove this. | `F1/SP-12` with the `F1 RT-7` hostile-string corpus (informs only) | Mitigated in part |
| T-016 | One yes covers that session, that secret and that purpose for up to an hour, also through a screen lock (PD-29). | E-01 | Grant scope (session, secret, purpose); ends at session end, 3,600 s on the continuous clock, any vault lock (a screen lock does not end it, PD-29), or any change to that secret's policy or value (level, hand-over switch, place, injected header, fill hosts, host keys, owner value change); hand-over re-reads the switch every time; popup says "for this program, for up to one hour" (SEC 4.2, review SEC-10) | H to H | M | **High (6).** By design; any process in the session's tree can use the grant. | AC-41, AC-39, EC-11 | Accepted (PD-02, PD-29) |
| T-017 | Statement replay or substitution, or ECDSA malleability. | E-01, E-05 | F1 6.4 statement (17-field canonical CBOR, domain prefix), minted and stored by the core, consumed once by `request_id`, never by signature hash; verify against stored bytes (SEC 5.4) | L to L | H | **Medium (3).** Rests on the composition review. **PD-46 re-score (2026-12-08): L to M, High (6).** The independent cryptographer was a real control on composition errors; an internal review with test vectors is weaker (ADR 0042). | Unit and property tests; `F5/SP-11` internal cryptographic review with test vectors checked against independent implementations (M1 entry gate and release gate, ADR 0042) | Mitigated |
| T-018 | A password or Apple Watch fallback on the biometric keys. | E-06, E-07, E-05 | `biometryCurrentSet` plus `privateKeyUsage`, fresh `LAContext`, reuse 0, empty fallback title (SEC 2 TB-04) | L to L | H | **Medium (3).** | SP-04 (`F1/SP-2`, `F1/SP-4` with every finger removed) | Mitigated; depends on spike |
| T-019 | Clock games stretch grants or windows. | E-01 | `mach_continuous_time` for expiry; sequence numbers for ordering (SA 8) | L to L | L | **Low (1).** | SP-22 (`F1/SP-9`) | Mitigated |
| T-020 | Queue pre-emption and timing: the attacker's popup appears just before the one the owner expects. | E-01, E-05 | One slot; owner actions take priority, and an agent popup on screen when the owner starts an action is re-queued, not ended, then shown again as a new display with the non-activation delay (DP-2, SA 7.3); round-robin across sessions; Touch ID sheet is the only yes; 4-character code; "requester has exited" marking (SA 7.3, 6.12); about 1.5 s non-activation delay before the Touch ID evaluation starts on a newly shown popup; "N more waiting" in the popup (SEC 5.4, CTO ruling) | M to L | H | **Medium (3).** A touch in motion can no longer land on a popup that just replaced another; an owner who waits and then touches without reading is T-015 and T-021. | `F1/SP-12` timing test with two agents; usability test | Mitigated |
| T-021 | Habituation: after import everything is Ask, so the owner learns to touch without reading. | E-01, E-05, owner | PD-07 cut-off; guided sorting into Free, Ask and Never as the first step of the first session after import; daily approved, denied and unanswered counts per reported program on the status page (SEC 4.10, CTO ruling) | H to M | H | **High (6).** Sorting lowers the volume of early popups and the counts make a slow drip from one program visible; the owner can defer sorting and still touch without reading. | Dogfooding study of approval latency and error rate on seeded bad requests (no spike owns it) | Mitigated in part (SW-6) |
| T-095 | Key enrolment hijack: without app attestation, a process pins its own approval key at first enrolment or re-enrolment. | E-01, E-05, E-30, E-28 | First enrolment is trust on first use only in `uninitialized`, only on `<id>.owner` (genuine release build at or above the floor; admission pinned without a Team ID per `F1/SP-15`, PD-47), owner uid bound at that moment; re-enrolment needs the device code to open slot L and a Touch ID through the genuine app; every enrolment logged (SEC 3, SA 6.2 step 5, 6.16). Changed from v1: the recovery-key proof v1 proposed is replaced by the device code (F1 ruling, SA-D4). | L to L | C | **Medium (4).** Nothing protects a Mac already compromised at install; DC exposure is T-098. PD-45 note (2026-12-08): in the first release re-enrolment is only a restore from backup with the recovery key and a Touch ID through the genuine app (SA 6.16), so the device-code part is out of first release; score kept. | SP-06 (`F1/SP-5`, `F1/SP-15`); enrolment attempts from non-owner peers and from an old build; re-enrolment without the recovery key (first release) | Mitigated |

### 8.3 Core, storage and log

| ID | Threat | Components | Controls in the design | L | I | Residual | Verification | Status |
|---|---|---|---|---|---|---|---|---|
| T-022 | Full Disk Access (common for terminals and therefore agents) reads, renames or deletes `data/`. | E-04, E-30, E-17 | Under C2 a read yields ciphertext and slot files that need the Secure Enclave and a finger, or a decrypt oracle (T-106), or the device code (T-098); deletion is detected (slot files without database stays `locked`, "data missing") and recovered from backup (SA 8) | M to M | H | **High (6)** until SP-01 runs. If SP-01 shows FDA cannot touch `data/`: **Low**. If it can: PD-26 wording narrows (SEC 11.1). The device-code path is out of first release (PD-45). | SP-01 (`F3/S3`, `F1/SP-11`) gate for claim wording | Depends on spike |
| T-023 | Root or admin (phished password, habitual Touch ID for sudo, an admin prompt at every update) edits files, replaces binaries, captures the next unlock. | All | None technical (TB-06). Under C2 root finds no key file: it must capture the VMK at the next unlock or from core memory. Guidance: never Touch ID for sudo, admin password only in an Installer the owner started (SEC 13.1) | M to M | C | **High (8).** Total compromise, one step harder than v1's option (b). | Documentation review; SP-25 | Accepted (SEC-01, E-5 decided as PD-35 (a)) |
| T-024 | Offline copy of `data/` (Time Machine, disk image, stolen disk). | E-04 | C2: slot D needs this Mac's Secure Enclave and an enrolled finger; `data/` excluded from Time Machine; local APFS snapshots (24 hours) readable only by root (SA 5.3) | M to L | H | **Medium (3).** An old genuine build used as decrypt oracle reopens this path (T-106). | `F1/SP-3`, `F5/SP-9`, SP-17 | Mitigated |
| T-025 | Whole-database rollback revives old values and levels. | E-04, E-30, E-13 | At unlock the core compares the log head with authenticated backup names and markers; a newer authenticated snapshot or marker puts the vault in `held` with agents refused until the owner chooses; core floor (SA 5.6, 7.1) | L to L | H | **Medium (3).** Detected only when a newer authenticated backup is visible; needs write access to `data/` (root, or FDA if SP-01 fails). Anchors inside the rolled-back file: T-105. | `F5/SP-7` drill; SP-26 (proposed) rollback case | Mitigated |
| T-026 | Plaintext leakage: temp spill, plaintext export, core dumps, swap, log lines. | E-01, E-04, E-02 | `SQLITE_TEMP_STORE=3` with runtime guard; export via `ATTACH ':memory:'` and `sqlite3_serialize`; `RLIMIT_CORE` zero; `~Copyable` mlocked secret buffers; `Logger` private interpolation; per-value seal (SA 5.3, SEC 6) | M to L | C | **Medium (4).** URLSession and Foundation buffers and scrubber copies remain (documented sinks). | SP-17 (`F5/SP-1`, `F5/SP-2`), `F2/S-2` (with `F2 RT-11`) | Mitigated; depends on spike |
| T-027 | The master key passes through the owner app's memory after every unlock. | E-05, E-01 | **Removed by design:** under C2 the app decrypts only the outer layer and returns an epoch-bound inner ciphertext; the VMK never exists in the owner session (SA 6.3, Appendix B) | L to L | C | **Low (removed by design).** The residual combination (a copy of `slot_d.bin` plus an oracle) is T-106. | `F1/SP-6` (replay refused, rotation crash-safe) | Removed by design |
| T-028 | Log injection through agent-supplied strings. | E-01, E-05 | Structured entries; agent text capped, marked untrusted, control and bidi characters escaped on display (SA 5.5) | M to L | M | **Low (2).** | Injection corpus through every agent-facing field | Mitigated |
| T-029 | Log flood buries events, fills the disk or overflows the locked-period buffer. | E-01, E-04 | Aggregation of identical refusals within 60 s; 10 refusals per second per connection; group commit; immutable monthly segments; size notice at 256 MiB; locked-period buffer of 10,000 entries plus a dropped counter (SA 5.5) | M to M | M | **Medium (4).** Owner attention diluted; refusals beyond the buffer while locked are counted but not kept. | `F5/SP-3` hostile load (`F5 RT-1` e) | Mitigated; FR-31 reading decided as PD-36 |
| T-030 | Owner actions performed by a screen-driving agent are logged as the owner's. | E-01, E-05 | Each owner action names its kind, statement hash and channel (SEC 10). The v1 control "vault window lists recent owner actions on open" is not in SA. | M to M | M | **Medium (4).** Inherent. | SP-05; log wording review | Accepted |
| T-031 | Log tampering or truncation. | E-04, E-13 | Hash chain; head anchored in authenticated backup names and manifests; checked at unlock without RK; segments with recorded ciphertext hashes (SA 5.5) | L to L | M | **Low (2).** Not tamper-proof against root, the core account or an RK holder. | SP-18 (`F5/SP-6`), `F5/SP-7` | Accepted (stated limit) |

### 8.4 Blind API use, gateway and upstream

| ID | Threat | Components | Controls in the design | L | I | Residual | Verification | Status |
|---|---|---|---|---|---|---|---|---|
| T-032 | A website reaches a loopback gateway by DNS rebinding or cross-site requests. | E-23 | **Removed by design:** no TCP listener on any day; the gateway is a Unix socket browsers cannot reach; `Origin` and `Sec-Fetch-Site` still refused as defence in depth (SA 3.9, 4.10) | M to L | H | **Low (removed by design).** | `F4/S2` browser battery (day two gate) | Removed by design |
| T-033 | Loopback port squatting after a core restart. | E-23, E-24 | **Removed by design:** sockets live in core-owned `run/`; the owner cannot pre-create, rename or unlink there (SA 3.8, 11) | M to L | M | **Low (removed by design).** | `F3/S9` | Removed by design |
| T-034 | Gateway session token theft (day two): any owner process uses the grant while it lasts. | E-23, E-08 | Per-session 256-bit token from `vault env` only, never from the MCP `session` tool; ends with the session (SA 4.5, 4.6) | H to H | M | **High (6)** once the gateway ships. Identity is not principal (same as T-001). See T-101. | `F4/S2`, AC-41 | Accepted (day two) |
| T-035 | Host parsing confusion sends the key to the wrong host. | E-03, E-02 | Scheme, host and port come from the owner record, never agent bytes; helper splits the URL; the core compares the host byte for byte, enforces a strict path grammar, rebuilds from parts and reads the host back with the API URLSession uses (SA 4.3 `fields`, 4.9.1; C-4) | M to L | C | **Medium (4).** | `F2/S-6` (or `SA/S-3`), `F4/S2` corpus | Mitigated; depends on spike |
| T-036 | A redirect carries the credential to another origin. | E-03 | Redirects never followed; `redirect_location` returned to the agent without the credential (SA 4.9.1) | M to L | C | **Medium (4).** Fails to High if URLSession follows redirects in a way the delegate cannot refuse. | `F2/S-6` (redirects refused) | Mitigated; depends on spike |
| T-037 | The upstream echoes, stores or mints keys. | E-03, E-19 | Scrubbing of raw, base64, base64url, percent and JSON-escaped forms across chunks; `Accept-Encoding: identity`; both engines refuse other encodings; on the fallback engine the core also scans the raw upstream bytes, so a compromised helper that re-encodes an echo does not hide it (SA 4.9.3, 4.9.4, SEC 7, 13.1, FND-07) | M to M | H | **High (6).** Transformed echoes and key-minting APIs defeat blindness. | `F4/S2` echo server | Accepted (stated limit, SEC 11.1) |
| T-038 | Confused deputy at the real destination with a blind key. | E-03, E-19 | Guard levels, Ask, log. Misuse after access is NG-01. | H to H | H | **Critical (9).** Blind is not safe. | AC-15, AC-16 show binding only | Accepted (D-02) |
| T-039 | Request smuggling or header tricks place the key elsewhere, including an agent suggesting the injected header itself (a header the upstream logs or reflects, or a framing header; review SEC-07). | E-03, E-02 | Requests built from parts; agent `Authorization`, `Cookie`, `Host`, framing, hop-by-hop and `X-Forwarded-*` dropped; one injected header whose name comes from an allowlist and whose prefix is printable ASCII of at most 32 bytes, checked at recording and at every injection; header and prefix shown as agent-written in `confirm_place`; method allowlist; no shared upstream connection across sessions or secrets (SA 4.9.1, SEC 4.8) | L to L | H | **Medium (3).** | Smuggling corpus (`F2/S-6`, `SA/S-3`) | Mitigated |
| T-040 | Oversized or slow responses, or relayed prompt injection. | E-03, E-02 | 1 MiB cap, 60-second first byte, truncation; fallback framing decoded in the helper (SA 4.5, 4.9.3) | M to M | L | **Low (2).** Relayed injection is the agent's problem. | Load test | Mitigated |

### 8.5 SSH signing

| ID | Threat | Components | Controls in the design | L | I | Residual | Verification | Status |
|---|---|---|---|---|---|---|---|---|
| T-041 | Fail-open signing on an unbound or badly bound connection. | E-24, E-01, E-02 | Rules 1 to 11 of F4 6.7.2: bind required, one bind, poison on failure, identical processing while locked, userauth only; helper parses, the core verifies the bind signature itself and re-checks by offset; 8 signs per connection (SA 4.7, 6.8) | M to L | H | **Medium (3).** Clients that never bind cannot be used. | SP-12 (`F4/S4`), differential test against stock `ssh-agent` | Mitigated; depends on spike |
| T-042 | The recorded host key has no trust source (TOFU, MITM, or an agent-edited `~/.ssh/config` alias pointing elsewhere). | E-24, E-01, owner | Recording is an owner action with Touch ID; sources: provider-published, out-of-band, host CA; "seen on first connection" allowed but labelled weak; `known_hosts` never a source (SA 4.7, F4 6.7.3) | M to M | H | **High (6).** Owners cannot judge fingerprints, and the weak option exists. | Setup flow review; attempt to record from agent-edited files | Accepted (labelled) |
| T-043 | A hostile local client uses the key against a recorded host. | E-24, E-19 | Guard levels; Ask grants; 8 signs per connection; `ControlMaster` reuse documented | H to H | H | **Critical (9).** SSH is blind to the key, not to the server. | AC-18 | Accepted (D-02) |
| T-044 | Agent forwarding lets a compromised hop request signatures. | E-24 | Forwarding binds refused; ProxyJump binds per hop (F4 rule 5) | L to L | H | **Medium (3).** | SP-12 (`F4/S4`) | Mitigated |
| T-045 | Signing oracle for non-userauth data. | E-24, E-02 | Sign data parsed as `SSH_MSG_USERAUTH_REQUEST` only, no trailing bytes, bound session id and host key checked by offset; RSA owner-only (SA 4.7) | L to L | H | **Medium (3).** | AC-18; `F2/S-1` fuzzing | Mitigated |

### 8.6 Browser fill, authenticator codes and passkeys

| ID | Threat | Components | Controls in the design | L | I | Residual | Verification | Status |
|---|---|---|---|---|---|---|---|---|
| T-046 | Native messaging hijack or hand-run host: any owner process receives fill traffic, harvests Free logins and live TOTP codes in bulk, or makes honest fills fail with a rogue channel. From the design review (review SEC-01): it can also kill the browser-spawned host and collect an Ask login at the next honest fill under any session's live grant. | E-11, E-10, E-01 | Channel treated as agent-reachable; only outstanding request ids accepted; fills rate-limited (30 per session and 120 vault-wide per hour); reported parent recorded and shown; notice when a parent is not a supported browser or two channels connect; Free screen says any program can obtain a Free login (SA 3.6, 4.5, 4.8.1). Ask fills: delivered only to the channels pinned at grant time whose reported parent is a signed, supported browser process (pid plus start time); a channel that connects later never receives the value (SEC 4.7, SA 4.8) | H to H | H | **Critical (9)** for Free logins and codes, obtainable by any owner process at up to 120 per hour. **Ask logins: Medium (3)** (L, H): only a rogue host already connected, with a browser parent, when the owner approves. If the SP-10 rogue-host case fails: Ask logins **High (6)** and the SEC 11.1 fallback wording applies. | SP-10 (`F3/S10`, `F4/S5`, with the rogue-host Ask case), SP-24 | Accepted for Free (PD-22, E-5 decided as PD-34 (c)); Ask part mitigated, depends on spike |
| T-047 | A cloned extension with the vault's key loaded unpacked (Ego Lite). | E-10, E-18 | Same as T-046: the channel is not trusted | M to M | H | **High (6).** | SP-10 (`F4/S5`) | Accepted |
| T-048 | An agent with DevTools reads filled values or serves its own content under the real origin. | E-18, E-10 | Every fill labelled "agent can see this"; agent-exposed flag on the version (SA 6.9) | H to H | H | **Critical (9).** No blindness claimed. | SP-11 informs | Accepted (PD-22) |
| T-049 | A malicious website harvests fills (look-alike origin, hidden fields, iframes, autofill on load). | E-10, E-19 | Exact recorded host by default, base-domain matching only as an owner opt-in with `submit` false on mismatch; explicit request only; exactly one matching tab; origin re-checked immediately before writing; isolated world (SA 4.8.2, 6.9) | M to L | H | **Medium (3).** Script on the real site can read a filled field. | `F4/S8` | Mitigated |
| T-050 | Passkey assertion relay: the agent controls the page, the owner approves the real relying party, the agent relays the assertion. | E-10, E-11, E-01 | Touch ID per sign-in (C-1); core is the WebAuthn client and builds `clientDataJSON`; popup shows `rpId` and the origin as reported (SA 4.8.3, 6.10) | M to M | H | **High (6).** The prompt cannot show who receives the assertion. Origin forgery by a hand-run host is T-109. | `F4/S6` (with `F4 RT-4` vectors) | Accepted (PD-22, E-3); out of first release (PD-45): no passkey sign-in until passkey support ships |
| T-051 | Silent passkey registration through conditional create. | E-10, E-01 | **Removed by design:** `create()` and conditional `get` always go to the native implementation (SA 4.8.3) | M to L | M | **Low (removed by design).** | `F4/S6` | Removed by design; out of first release (PD-45) |
| T-052 | A filled TOTP code is relayed to an attacker's login in real time. | E-10, E-18, E-01 | Code computed at fill time, never twice in one step, exact host (SA 6.9) | M to M | H | **High (6).** A Free login plus its code is a working login for any owner process. | AC-20 | Accepted (PD-17, PD-22) |
| T-053 | A Free website login is, in practice, a hand-over to every owner process. | E-10, E-11, E-18 | Free screen wording and claims (SEC 11.1); fill rate limits | H to H | H | **Critical (9).** | Doc and screen review against NFR-08 | Accepted (PD-22, E-5) |
| T-054 | An owner process reads the clipboard during the owner's own copy. | E-05 | `copy_value` with Touch ID each time; concealed pasteboard type, local only, cleared after 90 s (SEC 6) | H to M | H | **High (6).** The concealed type hides the value from clipboard history tools, not from a reading process. | AC-53 | Accepted (PD-13) |

### 8.7 Agent changes, versions and growth

| ID | Threat | Components | Controls in the design | L | I | Residual | Verification | Status |
|---|---|---|---|---|---|---|---|---|
| T-055 | Credential swap: an agent-typed value is the attacker's own credential and the owner approves. | E-01, E-05 | The value travels with the request; statement kind `agent_typed_change` binds `operation_digest` = HMAC(K_opd, value); popup asks "did you ask this agent to replace the value of `<name>`?"; earlier versions kept (SA 6.6) | M to M | H | **High (6).** The popup cannot show whose credential it is; restore does not recall data sent. | AC-50; popup red-team review | Accepted (PD-08) |
| T-056 | An agent-supplied place or second secret is approved without scrutiny. | E-01, E-05 | Place marked pending and unusable until one owner action; rendering rules of T-015 (SA 5.1 Place, 6.7 step 5) | M to M | H | **High (6).** Owner misreading. | AC-50 | Accepted (PD-08) |
| T-057 | Vault-generated password divergence locks the owner out of a service. | E-01, E-10 | Pending generated passwords are always versions; `confirm_change{false}` only marks "not confirmed"; nothing deleted (SA 4.5, 6.7) | M to L | M | **Low (2).** | EC-27 scenarios; `F4/S6` style pages | Mitigated |
| T-058 | Agent-write growth fills the database and every backup. | E-01, E-04, E-13 | L-1 to L-3 (SEC 4.6); agent-caused changes go out as change deltas within 60 seconds with at most one snapshot a day (DP-10); segments; owner-only clearing | H to M | M | **Medium (4).** Reaching the limit blocks honest agents' writes too (T-110). | `F5/SP-3` hostile load | Mitigated (ADR 0028 proposed) |

### 8.8 Backup, recovery and the recovery key

| ID | Threat | Components | Controls in the design | L | I | Residual | Verification | Status |
|---|---|---|---|---|---|---|---|---|
| T-059 | Any owner process or a cloud attacker copies every backup and attacks it offline. | E-13, E-22 | age v1 to a secret `mlkem768x25519` recipient derived from the 130-bit RK; manifest HMAC; padding to 1 MiB (SA 5.2, 5.4) | H to H | L | **Medium (3).** Size and timing leak activity; strength capped at the 130-bit key. PD-46: score unchanged; the strength rests on standard age and the 130-bit key, and the review was verification, not the control. | SP-18 (`F5/SP-6`); `F5/SP-11` internal review (M1 entry gate and release gate, ADR 0042) | Mitigated |
| T-060 | Recovery-key phishing: a look-alike window, a fake "re-enter your key" alert, a fake support contact. With any backup copy the key opens every secret offline, forever. | E-16, E-05, E-13, E-17 | RK typed only at setup type-back, re-issue and restore; no break-glass; in the first release re-enrolment is a restore on this Mac, so RK is typed there in that rare event (PD-45, `F1 RT-3` residual, accepted); no local slot R; the unauthenticated "newer vault" signal never prompts for RK; every screen says the vault asks only in owner-started flows (SA-D4, SA 5.6, 6.16) | M to M | C | **High (8).** Routine typing is gone, which lowers the success rate, but one success still exposes every secret with no revocation of copies taken. Not lowered to Low because any owner process can copy backups and draw windows. PD-45 note: with no device code, every fingerprint change or missing-keys event adds an RK typing on this Mac (T-081); score kept. | Phishing usability test; review of every screen that accepts RK | Mitigated in part; open (SW-4) |
| T-061 | RK captured while displayed or written (screen capture, PDF, photo, print spool). | E-16, E-05 | Shown only in the vault window at setup and re-issue; never clipboard or file; "Save as PDF" warning (SA 6.2 step 7); quiet setup: known agent hosts must be quit before RK is shown (no DC in the first release, PD-45), override logged; views hidden from assistive technology and excluded from window sharing where macOS honours it (SEC 4.10, 6) | M to M | C | **High (8).** Setup is agent-assisted (D-16). Quiet setup removes the known agent hosts, but detection is best effort and the owner can override, so an unknown program with Screen Recording or Override can still capture RK. Not lowered for that reason. No capture claim. | SP-05; AC-29 | Accepted (PD-20) |
| T-062 | Deleting the newest backups or every reachable copy; rollback to an older genuine backup. From the design review (review SEC-06): replacing a validly named file with a FIFO or a symlink to `/dev/zero` so the unlock rollback check hangs and Free never returns. | E-13, E-05, E-01 | Names bound to manifests by `K_name` tags; supersession markers; ciphertext hashes of the newest three files checked; a missing newest backup triggers a fresh snapshot; warnings after 2 hours (copy 1) and 7 days (copy 2); 30-day retention (SA 5.4, 5.6); files opened `O_NOFOLLOW` and `O_NONBLOCK`, regular files of the recorded size only, re-checked by the core; rollback check with a timeout that never holds the unlock; hourly re-list of copy 1 (SEC 7) | M to M | M | **Medium (4).** Only an unplugged drive survives a determined deleter; a new Mac cannot know the newest backup (owner confirms). Hostile file types cost a warning and a fresh snapshot, not the unlock. | `F5/SP-7`, SP-14 (`F5/SP-5`) | Mitigated |
| T-063 | The backup courier (now the owner app, same uid) is killed or starved, or "checks it leaves the Mac" cannot be proven. | E-05, E-26, E-13 | The core trusts the app for availability only; ciphertext integrity does not depend on it; the core tracks acknowledgements and warns; Dropbox reported as "written, upload not confirmable" unless SP-14 finds otherwise (SA 5.4 Courier) | M to M | M | **Medium (4).** PD-18's upload check stays conditional. | SP-13 (`F3/S8`, `F5/SP-4`), SP-14 (`F5/SP-5`) | Depends on spike (PD-18 wording) |
| T-064 | Forged backup planted to induce a restore. | E-13, E-01, E-22 | Secret recipient; manifest HMAC under `K_auth` verified before parsing; name-to-manifest match; HMAC'd supersession markers (SA 5.4, 5.6) | L to L | H | **Medium (3).** Rests on the reviewed composition. **PD-46 re-score (2026-12-08): L to M, High (6).** The composition is now reviewed internally with test vectors, not by an independent cryptographer (ADR 0042). | SP-18 (`F5/SP-6`), `F5/SP-11` (internal review, ADR 0042) | Mitigated |
| T-065 | After recovery or re-issue the old RK still opens surviving old backups. | E-16, E-13 | Re-issue is a full rotation; reachable old-epoch files deleted after the new backup verifies; copy 2 marked stale until mounted; owner told (SA 6.15) | L to L | H | **Medium (3).** | AC-35, AC-54, `F5/SP-7` | Accepted (stated limit) |
| T-066 | Backups become unrestorable (draft KEM, library drift). | E-22, E-13 | Pinned reference age binary built in our pipeline; pinned vectors; published derivation decrypts with stock `age` (SA 3.10, 5.4) | L to L | H | **Medium (3).** | SP-18 (`F5/SP-6`) | Mitigated |

### 8.9 Import and setup

| ID | Threat | Components | Controls in the design | L | I | Residual | Verification | Status |
|---|---|---|---|---|---|---|---|---|
| T-067 | The Bitwarden export is copied while it exists or survives in Time Machine. From the design review (review SEC-03): an agent with Screen Recording reads the passphrase from the vault window, or one with Input Monitoring captures it and the Bitwarden master password as typed; with the copied file this is the plaintext of every secret before the vault protects anything, plus the Bitwarden cloud vault kept alive by PD-01; or the agent swaps the export for its own records. | E-15 | Password-protected export only; seven-word vault-shown passphrase typed by hand (SA 6.2 hand step 5); quiet setup: known agent hosts quit before the passphrase is shown, override logged, hand steps before the agent's part; the app moves the export to the Trash after import and shows item counts by type to compare with Bitwarden's (SEC 4.10) | H to M | C | **High (8).** Impact re-rated from Low to Critical (every secret). Quiet setup removes the known agent hosts, but detection is best effort and the owner can override. | AC-30; `F5/SP-8`; setup usability test | Mitigated in part |
| T-068 | A crafted export exhausts resources or exploits the parser. | E-02, E-21 | Whole import in a helper job: KDF bounds, memory reserved up front (at most 1,088 MiB) or refused, attempt delays, MAC verified before decryption, 64 MiB cap, 10-minute timeout (SA 3.2, 4.3, 9.2) | L to L | M | **Low (2).** A helper compromise is T-096. | `F5/SP-8`, `F2/S-1` | Mitigated |
| T-069 | The setup agent misconfigures agent hosts or reports success it did not achieve. | E-17, E-05 | Setup completes only in the vault window; restore verified by the core; task list (SA 6.2). "Setup finished" is shown only after the agent's connection test reaches the core, and the window lists every program that connected during setup with its signing identity and path from the core's admission records (SA 6.2 steps 11 and 12; IND-05, IND-09) | M to M | H | **High (6), unchanged until tested.** The summary lets the owner spot an unexpected program; it does not stop an agent from misconfiguring a host it was allowed to configure, and it works only if the owner reads it. | Setup with a hostile setup script; setup usability test | Mitigated in part |
| T-070 | Fake installer from a typosquatted page or malvertising. | E-14, E-20 | Official page only, in a browser no agent drives; published SHA-256 checksum with the reproducible-build attestations, and the guide tells the owner to check the file against it; build-from-source steps; Open Anyway once for the named file, never Gatekeeper off (SA 6.1, PD-47). Since PD-47 the Installer shows no project signer to check | M to H | C | **Critical (12).** PD-47 raised it from High (8), likelihood M to H: a look-alike unnotarized build meets the same macOS block and the same Open Anyway step as the genuine one, the attacker needs no Developer ID, and the owner's check moves from a signer shown by macOS to a checksum compared by hand. Owner habit remains (T-118). | Documentation review | Mitigated in part; open |
| T-071 | Admin-password fake dialog during setup. | E-14, owner | The only admin prompt is the Installer the owner opened; the product never asks for the admin password otherwise (SEC 9) | M to M | C | **High (8).** Owner habit. Per-update prompts are T-107. | SP-02 (`F3/S1`) counts prompts | Mitigated in part; open |

### 8.10 Install, update and supply chain

| ID | Threat | Components | Controls in the design | L | I | Residual | Verification | Status |
|---|---|---|---|---|---|---|---|---|
| T-072 | Release compromise ships a malicious signed `.pkg` (all components) to every user. | E-20, E-14 | Offline keys on a release Mac that runs no agents; hardware-key 2FA; protected environments; pinned actions; no `pull_request_target` with secrets; two independent unsigned builds compared; attestations and SBOM; tag-only releases (SEC 8) | M to M | C | **High (8).** Controls are designed but are process controls not yet operating; a malicious core `.pkg` is root-equivalent once installed. PD-46: score unchanged; the external review was verification of these controls, not a control itself. PD-47: score unchanged at High (8) but the control set is weaker: with no Developer ID, an offline signing key no longer anchors the package, so anything that can build and publish a release can ship one; the independent build comparison, the attestations and the published checksums remain; a swap after the release process is T-119. | SP-23; release drill; internal release-process review (no paid security assessment in the first release, PD-46, ADR 0042) | Mitigated in part; open (SW-3) |
| T-073 | Malicious dependency at build time or in the product. | E-20 | Allowlist of two vendored C code bases (SQLCipher, Argon2), age Go source with vendored modules and cgo off, no Sparkle (DP-3); no SwiftPM plugins or macros; amalgamation regenerated and compared (SEC 8) | M to L | C | **Medium (4).** Residual from Apple frameworks and the pinned code bases. Store-channel compromise is T-103. | `F2/S-5`; CI policy checks | Mitigated |
| T-074 | Sparkle root-installer privilege escalation in the system-domain topology. | E-14, E-05 | **Removed by design:** Sparkle is not shipped (CTO ruling DP-3, ADR 0041). Apple Installer is the only installer. | M to L | C | **Low (removed by design).** | None needed (`F3/S6` retired) | Removed by design |
| T-075 | Downgrade by replaying an older signed `.pkg` or update manifest. | E-14, E-01 | Core floor set at every unlock; an older core relocks; peer floor; the core never accepts a manifest whose build or issue time is older than the last one accepted (SA 4.1, 6.17, 3.11) | M to L | H | **Medium (3).** | `F3/S7` | Mitigated |
| T-076 | Agent-runnable install paths bypass the owner download. | E-14, E-17 | Core floor stops old builds; every install needs the admin password in Apple Installer; no official Homebrew cask (CTO ruling, 2026-12-07; PD-24; R6 R-7) | M to L | H | **Medium (3).** The prompt itself is phishable (T-107). | `F3/S7`; documentation | Mitigated |
| T-077 | Malicious contributor change or maintainer account takeover. | E-20 | Two-person review on security paths; tag-only releases; no generated files outside git (SEC 8) | L to L | C | **Medium (4).** | Release checklist audit | Mitigated |
| T-078 | Launch problems: quarantine or plist tamper. | E-14, E-21, E-26 | Root-owned plists from the `.pkg`; `SpawnConstraint` per binary (SA 3.1, 3.2) | L to L | H | **Medium (3).** Availability. | SP-20 (`F3/S1`, `F3/S2`, `F3/S5`) | Mitigated |

### 8.11 Availability and lock-out

| ID | Threat | Components | Controls in the design | L | I | Residual | Verification | Status |
|---|---|---|---|---|---|---|---|---|
| T-079 | Cut-off denial of service by any owner process. | E-01 | Persisted count; distinct `approvals_paused` refusal; alert names sessions including exited ones; exited-requester popups stay visible (SA 6.12, 4.12) | H to H | M | **High (6).** The owner's correct denials complete it. | AC-12; scripted repeat attack | Accepted (PD-07, CTO ruling) |
| T-080 | Forced lock by logging the owner out or forcing a restart. | E-31, E-01 | Logout locks by design (SA-D1); "vault locked since" notice; Free resumes after one Touch ID | M to M | M | **Medium (4).** | SP-25, `SA/S-1` | Accepted (PD-04) |
| T-081 | Keychain deletion destroys the Secure Enclave key references. | E-06, E-05, E-28 | "Touch ID keys missing" without data loss; re-enrolment with the device code, not RK; the vault never asks for a paper secret on its own. If DC is also lost, restore from backup on this Mac with RK. (SA 6.16, 8) | M to M | M | **Medium (4).** Each forced ceremony is a DC-typing (or RK-typing) opportunity for T-098 and T-060. PD-45 note (2026-12-08): in the first release there is no device code, so missing keys mean a restore from backup with RK on this Mac (SA 6.16), and each forced ceremony is an RK-typing opportunity (T-060, `F1 RT-3`). PD-45 treats that typing as rare; that holds only if `F1/SP-8` and SP-03 show other owner processes cannot delete or invalidate the keys. Score kept, not lowered. | `F1/SP-8`, SP-03 | Mitigated; depends on spike |
| T-082 | The app is killed or its LaunchAgent disabled. | E-05, E-26 | `KeepAlive` relaunch; disappearance logged and shown; open popup ends `no_answer` (counts); Free continues (SA 3.3, 3.4) | M to M | M | **Medium (4).** Whether the owner can `launchctl bootout` the global LaunchAgent without admin is UNVERIFIED. | `F3/S13`, SP-20 | Mitigated; depends on spike |
| T-083 | Touch ID unavailable after a restart, so the vault never unlocks and Free stops. | E-07, E-28, E-05 | Break-glass with the device code unlocks Free only; under E-1 a dead sensor is fixed by pairing a Touch ID keyboard; distinct refusal (SA 6.16, 4.12) | M to M | M | **Medium (4).** Changed from v1: the fix no longer raises T-060; it raises T-098 and T-100 instead. PD-45 re-score note (2026-12-08): break-glass is out of first release; the vault stays locked, Free included, until Touch ID works again (for example pairing a Magic Keyboard with Touch ID) or the owner restores from backup; an unplugged or unpaired Touch ID keyboard is Touch ID temporarily unavailable (PD-05, PD-40), with no separate state. The outage now costs availability of Free as well; score kept at Medium (4), accepted by the founder. | `F1/SP-10` (two scenarios: lid closed with a non-Touch ID keyboard, 5 failed matches), `F1/SP-13`, SP-22 | Accepted (PD-45 (a), (d)) |
| T-084 | Disk fill makes the core unable to write. | E-04, E-01 | `storage_error` for any use that releases a value or signature; refusals buffered; slot rotation keeps the old slot (SA 8) | M to M | M | **Medium (4).** Availability only. | Disk-fill test under load | Mitigated |
| T-085 | Popup queue starvation. | E-01 | Round-robin across sessions; 3 per session, 64 vault-wide; 15-minute unshown expiry not counted (SA 7.3) | M to L | L | **Low (1).** Cheap session creation is T-110. | Queue test with two agents | Mitigated |

### 8.12 Physical access, other accounts and root

| ID | Threat | Components | Controls in the design | L | I | Residual | Verification | Status |
|---|---|---|---|---|---|---|---|---|
| T-086 | A thief with a powered-off or restarted Mac. | E-04, E-07 | Locked at start; slot D needs the Secure Enclave and an enrolled finger (C2) | M to L | L | **Low (1).** With the device code as well: T-099 (no device code in the first release, PD-45). | SP-22 (`F1/SP-9`) | Mitigated |
| T-087 | A thief with a sleeping Mac who knows the login password uses Free secrets. | E-01, E-17 | Free works while unlocked by design; `biometryCurrentSet` means adding a finger invalidates the keys, so Ask, view and copy stay closed (F1 ruling, `F1 RT-2`) | L to L | H | **Medium (3).** Free secrets exposed until erase and rotation; admin password gives root (T-023). | `F1/SP-4`, `F1/SP-13` | Accepted (D-07) |
| T-088 | A thief obtains the Mac or a backup and the paper RK. | E-16, E-13 | RK opens backups only; the thief still needs a backup copy (cloud folder or drive) | L to L | C | **Medium (4).** Total, by design. | Documentation | Accepted (FS-09) |

### 8.13 Owner mistakes

| ID | Threat | Components | Controls in the design | L | I | Residual | Verification | Status |
|---|---|---|---|---|---|---|---|---|
| T-089 | The owner sets valuable secrets to Free or switches hand-over on unnecessarily. | E-05, E-01 | Owner actions with Touch ID; FR-49 warnings; `reveal` and hand-over warnings say where the value goes (SA 4.5) | M to M | H | **High (6).** | Usability review | Accepted (owner choice) |
| T-090 | The owner grants agent hosts Full Disk Access, Accessibility or Override broadly, enables Touch ID for sudo or automatic login. | E-17, E-05 | Setup checks automatic login and makes turning it off a hand step (SA 6.2, environment checks); setup and the status page check for `pam_tid.so` in the sudo PAM files and for broad privacy grants to known agent hosts, terminals and IDEs, warn and log, never block; fixed guidance with a link to the System Settings pane where a grant cannot be read (SEC 4.10, CTO ruling) | H to M | H | **High (6).** Warnings inform the owner; they do not change his settings. If SP-25 shows neither the sudo files nor other apps' grants are readable without Full Disk Access, the checks become guidance only: **Critical (9)**. | SP-25 (detection feasibility, new cases) | Mitigated in part (warnings only); depends on spike |
| T-091 | Readable copies remain elsewhere. | E-17 | FR-47 cleanup list; RSA keys replaced by fresh Ed25519 keys (SA 6.2 steps 10 and 13) | H to H | H | **Critical (9).** The vault protects only secrets with no copy elsewhere. | AC-59 | Accepted |
| T-092 | Secret material in names. | E-01 | FR-44 warning | M to M | M | **Medium (4).** | Doc review | Accepted |
| T-093 | The owner never connects the drive or loses RK and does not re-issue. | E-13, E-16 | Warnings at 7 days for copy 2; re-issue flow | M to M | H | **High (6).** One Mac failure from total loss. | AC-32 | Accepted (owner choice) |
| T-094 | The owner reads a code or a key to an agent. | owner | PD-17 guidance | M to M | H | **High (6).** | Documentation | Accepted |

### 8.14 Threats introduced by the design (new in version 2)

| ID | Threat | Components | Controls in the design | L | I | Residual | Verification | Status |
|---|---|---|---|---|---|---|---|---|
| T-096 | **Parser helper compromise.** A parser bug (in a request field, ssh-agent frame, native-messaging JSON, WebAuthn options, backup name, fallback HTTP framing or the Bitwarden import) gives code execution inside one helper job. From there it can (a) send the whole decrypted Bitwarden export, or an echoed key on the fallback path, off the Mac if the sandbox's network denial fails; (b) lie in its replies; (c) reach other helper jobs, which share the helper uid (TB-14): signal them, or read or tamper with another session's request fields if the sandbox and hardened runtime do not stop it; (d) crash or hang to deny service. | E-02, E-21, E-01, E-03 | Own role account with no files, home or shell, so `data/`, the core and its signals are out of reach by uid rules even if the sandbox fails; sandbox with no network, file or IPC rights and zero rlimits entered before reading; one process per job and per session; the core treats replies as hostile and re-checks by byte comparison; never sends the VMK, values (except echoes on the fallback path), RK, DC or the backup identity; per-job timeouts; failures refuse one request only (SA 3.2, 4.3, SEC 7). Network denial is a gate (FND-02): if no sandbox mechanism denies the network, a packet-filter rule blocks all network for the helper account's uid, and import decryption stays in the helper (CTO ruling DP-9; whether `pf` matches by user is UNVERIFIED and part of `SA/S-2`) (SEC 13.1) | new: L | H | **Medium (3).** Import plaintext and fallback echoes are the exposed data; cross-job reach is untested. If `SA/S-2` fails and no fallback ships: **High (6)**. | `SA/S-2`, `F2/S-3` (gate), `F2/S-1`; **SP-28 (proposed)** cross-job isolation | Mitigated; depends on spike |
| T-097 | **Helper isolation silently lost on a macOS update.** `sandbox_init` is deprecated ("No longer supported", `F2 RT-5`) and launchd's `inetdCompatibility` "should be avoided" (VERIFIED (local) in SA 3.2). A future macOS could drop sandbox enforcement (helper keeps uid separation but gains network and IPC) or stop launching the job (every parse-dependent path refused). | E-21, E-02 | Uid separation is the primary control and does not depend on the sandbox; App Sandbox entitlement evaluated next to `sandbox_init`; `Wait` true accept-and-spawn fallback decided; test matrix macOS 15, 26, 27 (SA 3.2, 11) | new: L | H | **Medium (3).** A silent loss of the sandbox is only visible if each OS release re-runs the isolation test. | `SA/S-2` on every new macOS release (proposed as a release gate, not only a pre-build spike) | Depends on spike (SW-7) |
| T-098 | **Device-local unlock code exposure.** DC is a second paper secret, printed at setup and typed at break-glass, re-enrolment and its own re-issue. It is phished by a look-alike window, captured by an agent with Input Monitoring or Override while typed, captured on screen at setup (D-16 setup is agent-assisted), or found on paper. Alone it unlocks Free after a restart (an agent with Accessibility can type it into the genuine window) and opens re-enrolment (which still needs a finger through the genuine app). With one read of `slot_l.bin` (root, a local APFS snapshot, or Full Disk Access if SP-01 fails) it yields the VMK with no finger. | E-28, E-04, E-05, E-17 | DC typed only in the locked vault window on the owner's initiative, never by popup, notification or agent reply; break-glass accepted only while Touch ID cannot unlock in this boot, at most 3 uses before re-issue, and agents refused after the next Touch ID unlock until DC is re-issued; attempts rate-limited; every use logged with a persistent banner; mandatory DC re-issue after any break-glass or re-enrolment; slot L never in backups; `data/` excluded from Time Machine; 130-bit code (SA 5.2, 6.16, `F1 RT-3`, SEC 4.9) | new: L | C | **Medium (4).** If SP-01 shows FDA reads `data/`: **High (8)**. | `F1/SP-10` (break-glass only from the vault window), `F1/SP-13`, SP-01, `SA/S-4` | **Out of first release (PD-45):** there is no device code, slot L or break-glass, so this threat does not exist in the first release and its spike cases are removed; it returns with any later ADR that adds break-glass (E-7 decided as PD-31) |
| T-099 | **Thief with the Mac, the login password and the device code.** "Device-local" invites storing the code with the Mac. The thief logs in, adds a finger (password suffices), which invalidates the keys under `biometryCurrentSet`; the vault shows "fingerprints changed"; the thief re-enrols with DC and his own finger and then holds every owner power: view and copy every secret, lower levels, re-issue RK. This revives the `F1 RT-2` theft path that `biometryCurrentSet` was chosen to close. | E-28, E-06, E-05, E-01 | Setup tells the owner to keep RK and DC apart and "Never keep the device code with the Mac. With the Mac and your login password it gives full control."; a 24-hour wait, with a persistent banner and a log entry, before new keys are enrolled when the biometry domain state changed (an added finger), which gives the owner time to erase the Mac with Find My (SEC 4.9, IND-04, CTO ruling) | new: L | C | **Medium (4).** Total loss when the three coincide and the thief keeps the Mac offline through the wait. **PD-45 re-score (2026-12-08): Low (removed by design for the first release, rule 0.2 (a)).** In the first release there is no device code and no 24-hour wait. A thief with the Mac and the login password who adds a finger invalidates the keys; new keys come only from a restore from backup with the recovery key (SA 6.16), and the thief has no recovery key, so he cannot re-enrol. With the recovery key as well, this is T-088. | `F1/SP-4`, `F1/SP-13` (with the T-099 case: the only path to new keys is a restore with the recovery key); documentation review | Removed by design (PD-45 (b); the wait of PD-31 is gone) |
| T-100 | **Break-glass ceremony abuse.** An agent induces or fakes a Touch ID outage (lid closed with an external keyboard, unpairing a keyboard if that needs no admin, deleting keychain items so the app shows "keys missing"), or an Accessibility agent clicks "Touch ID not working?" in the genuine window and then tells the owner the vault needs his code. Each ceremony trains the owner to type DC; break-glass leaves the vault in Free-only mode until DC is re-issued; every restart in an outage needs DC again. | E-28, E-07, E-05, E-06 | Break-glass restores Free only; Ask, hand-over, owner actions, view and copy refused; LocalAuthentication reason shown first with "re-pair or reconnect the keyboard"; persistent banner; no keys or slots change; the field is offered and the code accepted only while Touch ID cannot unlock in this boot, so a click on "Touch ID not working?" while Touch ID works does nothing; at most 3 uses before re-issue; DC re-issue required before agents are served once Touch ID returns (SA 6.16, 7.1, SEC 4.9, review SEC-09) | new: L | M | **Low (2).** The agent must first induce a real outage (T-081, lid or keyboard); each ceremony is capped and logged. Feeds T-098. **PD-45 note (2026-12-08):** the break-glass part is out of first release. The induced-outage part remains: an outage now stops Free as well until Touch ID returns or the owner restores, and missing or invalidated keys push the owner to a restore that types RK on this Mac (T-060, T-081). Score kept at Low (2) while `F1/SP-13` and `F1/SP-8` are pending. | `F1/SP-13` (an agent cannot induce a Touch ID outage without the admin password; after keys are invalidated or missing the only path to new keys is a restore with the recovery key), `F1/SP-8` | Mitigated; depends on spike |
| T-101 | **Unix-socket gateway (day two).** The per-session token is printed by `vault env`; when the agent itself runs that command the token enters its model context and transcripts; the token sits in shell environments that any owner process can read (UNVERIFIED for environments, SP-27); any owner process can connect to the socket (the ACL admits the owner uid). Request heads are parsed in a per-connection helper job (T-096). | E-23, E-08, E-17 | Socket in core-owned `run/` with node ACL and `getpeereid`; token per session, ends with the session; not returned by the MCP `session` tool; `Origin` refused; egress rules of T-035 to T-039 shared (SA 3.9, 4.10, 4.5) | new: H | M | **High (6)** once shipped; same class as T-034. The claim "tokens stay out of model context" (`F4 RT-14`) holds only when the human, not the agent, runs `vault env`. | `F4/S2` gate for the gateway; SP-27 | Accepted (day two); claim wording settled in SEC 11.2 |
| T-102 | **`vault run` child injection is disclosure to a tricked agent.** The agent chooses the command after `--`, so `vault run --env K=<ref> -- printenv K` (or any script that echoes, logs or posts the value) returns the value to the agent and its model context. Separately, a value in a child's environment can be read by other owner processes if macOS returns the environment block of a same-user process (arguments are readable, VERIFIED; environment UNVERIFIED), is inherited by grandchildren, and can land in crash reports or the child's own logs. | E-29, E-08, E-01 | Hand-over needs the owner's switch (owner action, Touch ID) and, on Ask, a popup whose statement kind is `handover` saying the program will receive the value; the version gets the agent-exposed flag; the CLI wipes its copy before waiting; `--stdin` exists (SA 6.11, 4.6) | new: M | H | **High (6).** "The value never reaches the agent's own stdout or the model context" (SA 6.11 step 5) is true only for an honest agent; against a tricked one, hand-over is disclosure, as PD-11 already labels it. | **SP-27 (proposed)** environment exposure; claim review against NFR-08 | Accepted within PD-11; claim wording settled in SEC 11.1 and 11.2 (prefer `--stdin`); SA 6.11 step 5 and ADR 0024 still to be reworded to match |
| T-103 | **Chrome Web Store channel compromise.** A hijacked publisher account, a stolen upload key, a Google-side compromise or a store policy action changes or removes the extension. A malicious update reads every page in the agent profile, forges every fill and passkey reply, requests passkey assertions for any origin (one owner touch each; passkey parts out of first release, PD-45), and receives every filled value. It arrives outside the `.pkg` train and the floors, and the core cannot check the extension's version (`hello` is unauthenticated). | E-25, E-10, E-20, E-11 | Verified CRX uploads (VERIFIED: once opted in, uploads not signed by the developer's key are rejected) with the key offline on the release Mac; reproducible extension builds with published hashes; extension only in the agent's profile; channel already treated as agent-reachable, so nothing beyond Free logins and owner-touched passkey assertions passes through it (SEC 2 TB-13, 8; `F4 RT-9`) | new: L | H | **Medium (3).** Google re-signs and distributes the package, so the store remains in the trust path; a takedown stops fill for every user (availability). If the owner installs the extension in a personal profile, impact covers his own browsing. | SP-23 (reproducible extension build compared with the store package); SP-10 | Mitigated (E-8 pending founder, OQ-36) |
| T-104 | **age child.** (a) A compromised age build or Go module (supply chain) sees the plaintext snapshot, including `K_val`, and can send it off the Mac, because no supported way to deny the child network access is known (UNVERIFIED, `F5 RT-9` d); the one-stanza header check catches an added recipient, not exfiltration. (b) A hostile file in an agent-writable destination is parsed by age while it runs with core-account file access: at setup read-back, at restore, and at same-Mac restore after a fingerprint change or missing keys (PD-45; TB-12). (c) If the descriptor form of `-R` fails, the recipient travels by another path (argv is readable by same-user processes only; the child runs as the core account). | E-22, E-01, E-04, E-13 | Signature and pinned SHA-256 checked before each exec; built from pinned source with vendored modules, cgo off, reproducibly; clean environment, only the needed pipes, `RLIMIT_CORE` zero; recipient on descriptor 3, identity on stdin; exactly one `mlkem768x25519` stanza required; HMAC verified before parsing decrypted output; 10-minute timeout; the age decrypt path fuzzed with hostile backup files (SA 3.10, 4.11, SEC 7, 8). Fallback recorded (FND-06, SEC 13.1): if `F5/SP-6` or SP-29 forces the vendored Go wrapper, it speaks the helper frame protocol and runs under the helper account | new: L | C | **Medium (4).** Exfiltration by a malicious build is the open part; part (b) is a stated residual until the wrapper fallback is taken. | SP-18 (`F5/SP-6`), SP-23; **SP-29 (proposed)** child network and file reach | Mitigated in part; open (network denial or move to a helper-account wrapper, as SA 3.10 lists) |
| T-105 | **Trust-anchor MAC and plaintext hints.** Anchors are inside the SQLCipher database, authenticated by page HMACs under a VMK-derived key and checked after every unlock. Three gaps remain: (a) `owner.hint` and `floor.hint` are plaintext and drive pre-unlock admission, the app's non-owner exit rule and the socket ACL; (b) page HMACs do not detect a whole-file rollback of `vault.db` to a copy with older anchors (older peer floor, older access-group version, older approval key); (c) a corrupted anchor fails closed, which is denial of service. All need write access to `data/`. From the design review (review SEC-05): (d) page HMACs give no freshness, so the older pages holding one item's policy row can be written back (a Never secret made Free again) without touching the log, and the design used the page HMAC in place of the anchor MAC the F1 ruling asked for. | E-30, E-04, E-01, E-24 | Pre-unlock only the compiled-in floor is used and the only non-refusal reply is `outer`; after unlock the hint is compared with the anchor and a mismatch relocks; effective floor = max(compiled, stored), so a rolled-back stored floor cannot go below the running core's constant; old Secure Enclave keys are deleted after group bumps and re-enrolment, so an old approval key anchor points at a key that no longer exists; rollback detection by authenticated backup names puts the vault in `held`; anchor MAC under K_anchor over the anchors, a digest of every policy row and the latest policy-change log entry, verified at every unlock against the log chain, failing closed (SA 4.1, 5.1, 5.6, 7.1, SEC 5.8) | new: L | H | **Medium (3).** Page replay of policy rows is detected by the anchor MAC; rollback of the database and the log together is detected only when a newer authenticated backup is visible (T-025). | **SP-26 (proposed)** anchor and hint tamper, whole-file rollback and policy page replay; `F1/SP-6` | Mitigated; depends on spike (SP-26) |
| T-106 | **Slot D snapshot plus a decrypt oracle** (`F1 RT-1`, `F1 RT-5`). One read of `slot_d.bin` (root once, FDA if SP-01 fails, a local APFS snapshot) gives `K_e` and `outer`. Later, one owner touch through any binary that carries the access group (an old genuine build with a bug, a same-team Apple Development build on a team Mac, a compromised current app; in the first release, any binary the key confinement admits, decided by `F1/SP-14`, PD-47) decrypts `outer`, and `K_e` opens the inner layer: VMK. The stolen pair stays usable until the unlock key or the VMK rotates. | E-04, E-06, E-05, E-20 | `K_e` rotates at every unlock, so the stolen pair dies at the next successful unlock only if the unlock key also rotates (`SA/S-6`); access-group version bump per security release (without a Team ID, its replacement is decided by `F1/SP-14`, PD-47); designated requirement pins the Developer ID chain (in the first release, a requirement pinned without a Team ID, `F1/SP-15`); development certificates never on Macs that run a production vault (SEC 3, 8; SA 6.3 steps 6 and 9) | new: L | C | **Medium (4).** If SP-01 fails: **High (8)**. If `SA/S-6` shows the unlock key cannot rotate per unlock, the pair stays usable until the next group bump. If `F1/SP-14` fails, any owner process is an oracle: see T-010 (Critical). | `SA/S-6`, `F1/SP-1` (`F1 RT-5` case), `F1/SP-14`, SP-01 | Depends on spike |
| T-107 | **Admin-prompt phishing at every update** (`F3 RT-4`). Every update needs the admin password in Apple Installer. Right after the genuine notice, an agent with no screen control opens a look-alike `.pkg` (before PD-47, notarized under the attacker's own Developer ID; since PD-47, ad hoc signed and unnotarized like the genuine update, so macOS shows both the same way); one typed password gives the attacker's postinstall root. | E-14, E-05, owner | Notice names the expected file name, size and SHA-256 checksum from the signed manifest (`file_sha256`, ADR 0041 amendment) and tells the owner to check the downloaded file against it before opening it (PD-47); no other admin prompt is ever raised; non-security changes batched so prompts stay rare (SA 3.11, 6.17, SEC 9) | new: H (M before PD-47) | C | **Critical (12).** PD-47 raised it from High (8): the genuine update no longer shows a project signer in the Installer, so a look-alike is told apart only by a checksum the owner compares by hand, and a stolen manifest key can name the attacker's checksum (T-112). The control is an owner check at the moment of habit. | Usability test of the update notice; `F3/S7` | Mitigated in part; open (founder: "one administrator approval" becomes one per install and one per update) |
| T-108 | **Logout predicate failure** (SA-D1). The core detects logout by the absence of the owner's `loginwindow`. If a non-root daemon cannot read another user's executable path, or an owner process can keep the predicate true after logout, the vault stays unlocked after logout (the same exposure as a screen-locked session, which D-07 accepts for Free). A spurious result locks the vault (denial of service). The fallback root watcher adds root code. | E-31, E-01, E-27 | Two consecutive checks every 2 s plus console-user notifications; app disconnect never locks; the session `loginwindow` pinned at unlock by pid and start time (owner uid, parent launchd, started before the app), and the vault locks when that process exits, so a suspended copy at the same path (`POSIX_SPAWN_START_SUSPENDED`, review SEC-08) cannot keep it unlocked; pre-approved fallback `<id>.sessiond` whose only input is the kernel audit session device (SA 3.1, SEC 4.9) | new: L | M | **Low (2).** | `SA/S-1` gate, with the suspended-spawn case | Depends on spike (fallback pre-approved by the CTO as fallback only, FND-01) |
| T-109 | **Passkey origin forgery by a hand-run native host** (`F4 RT-2`). Any owner process starts the genuine host, fetches a real challenge from a relying party, and sends `passkey_get` with that origin; one owner touch on a vault-written popup yields a valid assertion for any origin, used from the attacker's own client. | E-11, E-01, E-05 | Origin labelled "reported by the browser channel"; passkey sign-in refused unless the host's reported parent is a signed, supported browser (racy); notice on a non-browser parent or two channels; WebAuthn client checks (SA 4.8.3, 6.10) | new: M | H | **High (6).** The parent check removes the cheapest path (a shell starting the host), not a process that launches a real browser binary as the parent. | `F4/S6`, SP-24, SP-10 | Accepted (PD-22; SEC-09 wording decided as PD-34 (b)); passkey part out of first release (PD-45): no passkey sign-in until passkey support ships. The browser-parent residual still applies to Ask login pinning (SEC 4.7) |
| T-110 | **Capacity exhaustion.** Any owner process fills shared vault-wide caps: 32 helper processes, 64 queued popups, 120 fills per hour, the agent write limits, the agent-caused backup cadence. Sessions are cheap to create (`vault run -- <cmd>` registers a new session root), so per-session caps do not bound one attacker. Honest agents then get `vault_busy`, `rate_limited` or `agent_write_limit`. | E-01, E-02, E-21, E-08 | Caps are independent of vault contents and never counted toward the cut-off; round-robin queue; 2-second wait then `vault_busy`; raising limits is an owner action (SA 3.2, 4.4 step 2, 7.3) | new: H | L | **Medium (3).** Visible and stops when the process stops. | Load test with many sessions (`F5/SP-3` hostile load, `SA/S-2` caps) | Accepted |
| T-111 | **Remote Login sessions use Free.** If Remote Login is on, a person with the owner's password, or an agent that planted a key in `~/.ssh/authorized_keys`, logs in over the network as the owner and uses Free blind API calls and SSH signing from anywhere. | E-01, E-17 | Non-console audit sessions get no Free hand-over and no fill by default; every request logs its audit session; owner setting to change (SA 4.8.2, 5.1 Vault) | new: L | H | **Medium (3).** Free `http_request` and SSH signing still serve non-console sessions. | `F4/S3` (audit session reported); documentation | Accepted (`F4 RT-18`; defaults decided as PD-35 (d)) |
| T-112 | **Update notice steering or suppression.** A stolen manifest signing key announces a fake build or marks a release as security-critical to rush the owner; a compromised or blocked host freezes the manifest to hide a security release. Re-rated after CTO ruling DP-3: the earlier path, Sparkle's XML parsing inside the app that holds Secure Enclave key access, is removed by design. | E-14, E-01, E-02, E-20 | No Sparkle; the core verifies the Ed25519 signature over the raw bytes before anything parses them and the helper parses them (DP-1); the notice carries no URL, the download page is compiled in (there is no signer Team ID since PD-47), so a stolen key cannot redirect the owner; build and issue-time high-water mark; warning when the newest valid manifest is older than 45 days; key held offline (SEC 8, 9; SA 3.11; ADR 0041) | new: L | C (H before PD-47) | **Medium (4).** A frozen host can still hide a security release for up to 45 days. PD-47 raised the impact from H to C: the manifest now carries the expected checksum (`file_sha256`), so a stolen key can name the checksum of an attacker's package and turn the owner's check at an update into a pass for it (T-107), which gives root through the Installer. | SP-16 (re-scoped by DP-3); release-key controls (SP-23) | Mitigated |
| T-113 | **Hostile response on the core's manifest fetch** (new with DP-3). An on-path attacker or a compromised host returns an oversize, slow, malformed or replayed response to the core's update-manifest fetch, to exhaust the core or reach a parser. | E-01, E-02, E-14 | System TLS; fixed URL, no redirect to another host; response cap of a few KiB and a per-request deadline; the signature is split at a fixed offset and verified before any parse, so unsigned bytes reach no parser; only verified bytes go to the helper; the fixed 32-byte `file_sha256` field (PD-47, ADR 0041 amendment) is parsed under the same caps and typed errors, and a missing or malformed checksum fails closed: the manifest is refused and no update is offered; high-water mark refuses replays; a failure only logs an operational event and never changes the vault state (SA 3.11, SEC 9) | new: M | L | **Low (2).** At worst no update notice is shown; the 45-day warning covers a long outage. | SP-16 (re-scoped); update test cases (TESTING_STRATEGY IA-10, REG-UPDATE); manifest hostile-input corpus with missing, short, long and malformed `file_sha256` fields (PD-47) | Mitigated |
| T-114 | **Owner absence revealed by `owner_away`** (new with PD-29). An Ask request made while the screen is locked, from a session with no live approval for that secret, is refused at once with `owner_away`. Any agent that can name an Ask secret learns whether the owner is away, and can time Ask requests, popups or other actions to the owner's absence or return. | E-01, E-08, E-05 | Decided at the level and grant step after visibility (SA 4.4 step 7, SEC 4.3), so it applies only to Ask secrets, whose names and levels agents already learn (PD-10); Never and unknown secrets keep `nothing_available`, identical to an empty place in code, length, timing and log side effects; fixed-width reason-code field in the refusal entry (ADR 0014); not counted toward the cut-off, so it cannot spend the owner's three answers (T-079); refusal rate limits apply (SEC 4.6) | new: H | L | **Medium (3).** Stated limit of PD-29: presence is a metadata leak; it reveals nothing about Never secrets. | `F4/S7`, `F5/SP-2` (new case: Never and unknown requests while the screen is locked match an empty place) | Accepted (PD-29) |
| T-115 | **Ask silently unavailable when no Touch ID hardware is reported** (new with PD-40). When the app reports no biometric hardware at all, an Ask request is refused at once with `touch_id_unavailable`, without a popup and without counting, so the owner sees no popup. If a Mac whose only sensor is a Touch ID keyboard reports "no hardware" when the keyboard is unplugged (UNVERIFIED), Ask stops without a popup until the keyboard is back. | E-05, E-07, E-01 | Hardware status comes only from the genuine app over `hello` (SA 4.2), so an agent cannot report it; the refusal applies only to Ask secrets, after visibility (SA 4.4 step 7, SEC 4.3), so Never and unknown secrets keep `nothing_available` (PD-10); fixed-width reason code (ADR 0014); when Touch ID exists but is temporarily unavailable, the popup waits, ends without a yes and counts (PD-05); Free still works | new: M | L | **Low (2).** Availability of Ask only; nothing is disclosed. | `F1/SP-10` (new case: no biometric hardware versus temporarily unavailable; an unplugged Touch ID keyboard is not a separate case, it is temporarily unavailable, PD-45 (d)) | Accepted (PD-40) |
| T-116 | **Spike or test build harms the founder's daily Mac** (new with PD-46). With no dedicated test Mac, spikes and T3 tests run on the founder's own Mac. A separate macOS user account does not contain system-wide changes: installer spikes create role accounts, `/Library` launchd jobs and root postinstalls, and may add the DP-9 packet-filter rule, so a faulty spike can damage his real account, data or system settings. A same-team development build or Apple Development identity left on that Mac becomes a decrypt oracle for a real vault there (`F1 RT-5`, T-106). | E-01, E-04, E-05, E-06, E-14 | Separate macOS user account used only for testing; spike or test identity with its own identifier prefix, role accounts, install root, plists and Mach services; ad hoc signing; installer and system spikes that need no Touch ID run in a local macOS virtual machine; full Time Machine backup before the first spike; generated throwaway secrets only; once a real vault exists on that Mac, T3 runs only in the test account, and no Apple Development signing or same-team development build is on that Mac, so the `F1/SP-1` `F1 RT-5` case runs before a real vault exists (ADR 0042, F1 RT-5) | new: M | M | **Medium (4).** The backup restores the founder's data; damage is limited to his Mac and does not reach users. | Spike records (date, steps, outcome) per AGENTS.md section 6; backup checked before the first spike | Mitigated in part (ADR 0042 revisit: if a spike damages the account or data, stop spikes on that Mac and escalate) |
| T-117 | **Secrets leak from early testing** (new with PD-46). Real secrets put into an unproven, not independently audited build leak through a bug: a log line, a crash report, a plaintext spill, a wrong host, or a test fixture. | E-01, E-04, E-05, E-13 | Order of real data: generated throwaway secrets only until the tests pass, then a few low-value real secrets, then important ones (PD-46 (b)); no secrets in logs, tests, fixtures, errors, crash reports or commits (AGENTS.md section 3 rule 4); secret-hygiene and plaintext-spill gates (`F2/S-2`, `F5/SP-2`) | new: L | H | **Medium (3).** Important secrets enter only after the tests pass; a defect found later still exposes what is stored by then. | `F2/S-2`, `F5/SP-2`, SP-17 | Mitigated (PD-46 (b)) |
| T-118 | **Open Anyway habituation** (new with PD-47). Every owner learns at install, and possibly at updates (whether each update `.pkg` is blocked again is UNVERIFIED), to override the macOS block through System Settings, Privacy and Security, Open Anyway. The trained step then carries a look-alike vault build, or another unnotarized program an agent or a web page puts in front of the owner, past the same check; an owner who finds the step tedious may turn Gatekeeper off altogether. | E-14, E-05, owner | Open Anyway once per downloaded file, for the exact file the guide names with its SHA-256 checksum; the guide and the app never tell the owner to turn Gatekeeper off and say not to (PD-47, AC-55); download only from the official page in a browser no agent drives; build-from-source steps; checksums with the reproducible-build attestations (SEC 8) | new: M | C | **High (8).** The control is owner habit, and the product itself teaches the override. | Usability test of the install guide and update notice; documentation review against AC-55 | Mitigated in part; open (PD-47; ADR 0043 revisit: a paid account restores notarization) |
| T-119 | **Substituted unnotarized download** (new with PD-47). An attacker who takes over the download host, the release page, a release asset or the account that publishes them replaces the app or `.pkg` with his own build after the release process has finished. With no notarization and no Developer ID there is no Apple-held signer identity for macOS to show and no notarization to revoke: the substitute meets the same block and the same Open Anyway step as the genuine build. A checksum published on the same page can be swapped with it. | E-14, E-20, E-19 | Checksums published with the reproducible-build attestations, which are bound to the CI workflow that built the artifact; for updates, the same checksum in the signed manifest (`file_sha256`) under a key held offline; two independent builds compared; build-from-source steps; hardware-key 2FA on every account that can publish (SEC 8, 9) | new: M | C | **High (8).** Checksums let an owner detect a swapped download only if he checks them against a copy the attacker did not also change; an attacker who also controls the CI that makes the attestations is T-072. | Release drill: swap a release asset and confirm the attestation and the manifest checksum disagree with it; documentation review | Mitigated in part; open (SW-3) |

## 9. Attack trees (updated to the design)

Notation: **OR** means any child achieves the parent; **AND** means all children are needed. Leaves name register threats. "Cheapest path" is the lowest-cost route for ACT-01 to ACT-03.

### AT-1 Exfiltrate a secret value

- **OR** Through the vault's own interfaces
  - Free website login or code: hand-run host or fake channel (T-046), DevTools (T-048), in bulk up to the fill rate limit (T-053). By design under PD-22.
  - Hand-over: **AND** the owner switched it on (T-089) **AND** (Free **OR** an approved Ask popup, T-021, T-020, T-015) **AND** the agent names a child that prints the value (T-102) or calls `reveal`
  - Blind use that leaks: upstream echo or key minting (T-037); host confusion (T-035) and redirects (T-036) now need a spike failure
  - Never secret: no route; existence leak closed by T-008 controls
- **OR** Around the vault: clipboard (T-054), readable copies (T-091), export file (T-067), screen capture of a viewed value or of RK (and DC, not in the first release, PD-45) at setup (T-061), environment of a `vault run` child (T-102, UNVERIFIED)
- **OR** Against the core
  - Parser exploit: now needs a core decoder bug (T-007); a helper exploit reaches import plaintext only (T-096)
  - **AND** a read of `data/` (root, or FDA if SP-01 fails, T-022) **AND** (a decrypt oracle, T-106 **OR** the device code, T-098, which is out of first release, PD-45)
  - Plaintext spill (T-026); malicious age build (T-104); root (T-023)
- **OR** Offline: **AND** a backup copy (T-059, trivial) **AND** RK (phishing T-060 **OR** capture T-061 **OR** found with the Mac T-088)
- **OR** Physical: Mac **AND** login password **AND** device code (T-099, removed by design in the first release, PD-45: re-enrolment needs RK, so the path is Mac **AND** login password **AND** RK **AND** a backup, T-088); Mac **AND** login password gives Free only (T-087)
- **OR** Supply chain: malicious release (T-072), dependency (T-073), store channel (T-103), age build (T-104), update phishing for root (T-107)

**Cheapest path to Ask and Never secrets:** still the recovery key (T-060, T-061). The design removed routine typing, but every backup remains readable by any owner process and one disclosure is permanent. Second: a tricked agent with hand-over switched on (T-102).

### AT-2 Use a secret without the owner's approval

- **OR** Forge an approval: send a flag (impossible, T-004); use the keys from another process (T-010, gated by SP-03 and, without a Team ID, `F1/SP-14`, PD-47); a same-team development build or old build as signing oracle (T-106 path, needs an owner touch on its sheet; in the first release, any build the key confinement admits); replay (T-017); pin an own key (T-095, needs `uninitialized` or DC, T-098; in the first release `uninitialized` or a restore with RK, PD-45); fallback (T-018); inject into the app (T-013)
- **OR** Get a real touch for the wrong thing: habituation (T-021), pre-emption (T-020), staged owner action (T-011), misleading text (T-015, T-002), forged passkey origin (T-109, out of first release, PD-45)
- **OR** Ride an existing grant: same session within the hour (T-016), gateway token (T-034, T-101)
- **OR** Lower the guard level: staged through the window (T-011), rollback (T-025, T-105), root (T-023)
- **OR** Take over enrolment physically: Mac, password and DC (T-099); in the first release Mac, password and RK (PD-45, T-088)

**Cheapest path:** a real touch obtained by habituation or timing (T-021, T-020). Every cryptographic path is closed if SP-03, SP-04, SP-06 and `SA/S-6` pass.

### AT-3 Silence or forge the log

- **OR** Act where the vault cannot see (T-091, D-02)
- **OR** Bury: refusal flood, aggregated (T-029); overflow the locked-period buffer (T-029)
- **OR** Distort: injection (T-028), attribution (T-002), screen-driven owner actions (T-030)
- **OR** Alter or truncate: root or core account (T-023, T-031), rollback (T-025, T-105), restore of an older backup after deleting newer ones (T-062, now visible through authenticated names)

**Cheapest path:** misattribution (T-002, T-030).

### AT-4 Lock the owner out or destroy data

- **OR** Temporary: cut-off (T-079), logout or restart (T-080), killing the app (T-082), capacity caps (T-110), disk fill (T-084), Touch ID outage after a restart (T-083, T-100), spurious logout lock (T-108), store takedown of the extension (T-103)
- **OR** Force a ceremony: delete keychain items (T-081), after which the owner types DC (T-098) or, without DC, RK (T-060); in the first release there is no DC, so the owner restores with RK (PD-45)
- **OR** Permanent loss: **AND** destroy the local vault (FDA T-022 **OR** root T-023 **OR** hardware) **AND** (every backup gone T-062 **AND** no recent drive copy T-093 **OR** unrestorable T-066)
- **OR** Lock the owner out of a service: generated-password divergence (T-057)

**Cheapest path:** the cut-off (T-079).

### AT-5 Swap a credential for the attacker's

- **OR** Agent-typed value approved (T-055); agent-supplied place approved (T-056); silent passkey registration (T-051, removed)
- **OR** Change the destination: wrong recorded host key (T-042)
- **OR** Restore something old or forged (T-064, T-062, T-025); a compromised import helper plants chosen records during import (T-096; levels are assigned by the core, all at Ask or Never)
- **OR** Root (T-023)

**Cheapest path:** a plausible agent-typed value (T-055).

### AT-6 Compromise every user

- **OR** Malicious signed `.pkg` (T-072); poisoned dependency or age module (T-073, T-104); malicious contributor (T-077); store-channel update to the extension (T-103); manifest steering or freeze (T-112, bounded by the compiled-in download page; since PD-47 a stolen key can also name the checksum of an attacker's package, T-107); downgrade (T-075, bounded by floors); fake download page (T-070); substituted unnotarized download (T-119); the Open Anyway habit (T-118)

**Cheapest path:** CI compromise or a poisoned dependency, because both reuse real signing. The Chrome Web Store is a second channel with its own keys and Google in the path.

## 10. MFA fatigue and denial of service through the cut-off

### 10.1 Mechanics in the design

- One popup slot vault-wide; 5 minutes from display (C-2); owner actions use the same slot with priority; round-robin across sessions (SA 7.3).
- Counting: `denied`, `no_answer` and `touch_id_unavailable` after display (Touch ID present but temporarily unavailable, PD-05) count; never-shown expiry, `vault_locked`, `approvals_paused`, `owner_away` (PD-29, T-114) and the immediate `touch_id_unavailable` when no biometric hardware is reported (no popup, PD-40, T-115) do not; only a signed yes resets (SA 7.2). A popup whose requester exits stays visible, marked, and still counts (`F4 RT-11`).
- Re-calls for the same (session, ref, purpose) join the open request, with or without the id (C-3, `F4 RT-7`).
- C-1 popups (passkey sign-in when it ships, PD-45; agent-typed value) are refused during a cut-off.
- During break-glass every non-Free path is refused without a popup and without counting. Not in the first release: there is no break-glass (PD-45).
- Owner actions in the vault window are not agent popups and are not blocked by the cut-off (SA 7.3); `resume_popups` is itself an owner action with one Touch ID.

### 10.2 Fatigue variants and what stops them

| Variant | Does the design stop it? | Residual and what is missing |
|---|---|---|
| Flood | Yes: three popups, then the cut-off and one alert. | T-079 only. |
| Slow drip between legitimate yeses | Partly: daily approved, denied and unanswered counts per reported program on the status page (SEC 4.10). | The owner must look at the counts (T-021). |
| Pre-emption | Yes for timing: owner actions take priority and re-queue an on-screen agent popup (DP-2); the Touch ID sheet is the only yes; 4-character code; about 1.5 s non-activation delay; "N more waiting" in the popup (SEC 5.4). | An owner who waits and then touches without reading (T-020, T-015). |
| Habituation after import | Partly: guided sorting is the first step of the first session after import (SEC 4.10). | The owner can defer sorting; still the highest human-factors risk (T-021, SW-6). |
| Misleading content | Text rules (SEC 5.4). | Owner misreading (T-015, T-002, T-109). |
| Scope creep after one yes | Not applicable. | T-016: popup says "for this program, for up to one hour". |
| Staged owner action | One fingerprint, one named change; no click path. | T-011, accepted under PD-23. |
| Polling | Yes: auto-join. | T-009. |
| Exited requester | Popup stays visible and marked, still counts. | An attacker can still spend the owner's three answers (T-079). |

### 10.3 Denial of service through the cut-off

Unchanged in substance from version 1 and accepted by the CTO ruling as a fail-safe property of PD-07. Who: any owner process, three requests. Cost: immediate if the owner denies three bad requests. What stops: every Ask approval, passkey sign-in and agent-typed value. What continues: Free and owner-initiated actions. The design adopted two of version 1's three mitigations: the distinct `approvals_paused` refusal (SA 4.12) and the alert listing the sessions with reported programs. **Not adopted:** a count of cut-offs today with a warning when a second cut-off follows within an hour of a resume. Founder-level options from version 1 (per-program block on resume; not counting explicit denials) remain listed and not recommended.

## 11. Limits on agent-driven growth

Version 1's proposal is adopted unchanged in SEC 4.6 and SA 5.1 (ADR 0028, accepted with provisional constants by CTO ruling DP-6, final after F5/SP-3): L-1 64 KiB per value; L-2 200 agent-originated writes per rolling 24 hours; L-3 5,000 agent-originated records or 32 MiB retained. Log growth: aggregation within 60 s (reading of FR-31 decided as PD-36), 10 refusals per second per connection, group commit within 20 ms, immutable segments, a size notice at 256 MiB. New in the design and relevant here: agent-caused changes are captured in encrypted change deltas within 60 seconds, with a full snapshot at most daily (CTO ruling DP-10, replacing the `F5 RT-14` cap of 3 per hour then one per 10 minutes), and log-only entries ride with the next snapshot or delta or at most hourly, so up to about an hour of log-only entries can be lost with the Mac (E-5). Shared vault-wide caps make growth limits a denial-of-service lever (T-110), accepted.

## 12. Answers the PRD asked the threat model for

### 12.1 SEC-01: where the boundary sits

| Actor capability | Core files and memory | Forging an approval | Free | Ask | Never | Log |
|---|---|---|---|---|---|---|
| Owner process, no special permissions (ACT-01 to ACT-03) | Cannot read, change, delete or signal (kernel uid rules); cannot reach `helper/parse.sock` | Cannot, if SP-03, SP-04, SP-06 pass | All, by design | Only with the owner's touch | Not through the vault | Cannot edit; can bury, inject display text, spoof attribution |
| Plus Accessibility or Override | Same | Same, but can stage owner actions, including window edits of a place, an injected header or a value and item deletion, each of which now needs the owner's touch (T-011, SEC 4.4); drive break-glass with a known DC only while Touch ID cannot unlock (T-100, SEC 4.9; no break-glass in the first release, PD-45) | Same | Plus staged approvals | Can stage a level change for the owner's touch | Plus staged actions logged as the owner's |
| Plus Screen Recording or Override capture | Same | Same | Same | Same | Can read values the owner views; RK, DC (not in the first release, PD-45) and the Bitwarden export passphrase at setup unless quiet setup removed the agent host (T-061, T-067, T-098) | Same |
| Plus Input Monitoring | Same | Same | Same | Same | Same | Can capture DC or RK as typed (T-098; in the first release only RK, typed at setup, re-issue and restore, PD-45), and the Bitwarden export passphrase and master password at setup unless quiet setup removed the agent host (T-067) |
| Plus Full Disk Access (ACT-04) | Unknown until SP-01. Under C2 a read yields ciphertext and slot files, useless without a decrypt oracle (T-106) or DC (T-098, not in the first release, PD-45); deletion loses the local vault until restore | Same | Same | Same | Same | Possibly delete |
| Another local account | Cannot connect (T-005) | Cannot | Cannot | Cannot | Cannot | Cannot |
| Root or admin (ACT-05) | Everything on disk; the VMK at the next unlock or from memory (core memory protection UNVERIFIED) | Can bypass the core | Everything | Everything | Everything | Everything |

The PRD's statement that software with administrator control is outside SEC-01 is confirmed. Narrowings: the approval trust anchor lives in the owner account (WA-03); Full Disk Access is unresolved (SP-01); and an admin password is now requested at every update (T-107).

**Note for PRD section 17 acceptance criteria.** Version 1's list of routes an owner process has is still required, with these additions: `vault run` children and their environment (T-102), `vault env` output (T-101), the break-glass and re-enrolment screens driven through Accessibility (T-100; in the first release only the restore screen, PD-45), update packages it can open (T-107), and the Chrome Web Store channel for the extension (T-103).

### 12.2 SEC-14: can a thief open the stolen copy?

| State of the stolen Mac | Can the thief get secrets? | Why |
|---|---|---|
| Powered off, or restarted since theft | No, without the owner's finger or the recovery key plus a backup | C2: slot D needs the Secure Enclave and an enrolled finger. No device code or slot L in the first release (PD-45). FileVault is still recommended for everything else on the Mac. |
| Asleep or screen-locked, password unknown | No new access | Agents already running keep using Free (D-07), and Ask secrets whose approval is still live, for up to the hour (PD-29); other Ask requests get `owner_away` (T-114). |
| Asleep or screen-locked, password known | Free secrets; and if the owner's account is an admin account, root (T-023) | The vault has not restarted. Adding a finger invalidates the keys (`biometryCurrentSet`), so Ask, view and copy stay closed for the thief. |
| Password known and the device code found | Not applicable in the first release: there is no device code (PD-45) | T-099: an added finger invalidates the keys, and new keys need a restore with the recovery key, which the thief does not have. With the recovery key found as well, the next row applies. |
| Recovery key found | Everything in any backup the thief can reach | T-088. |

Working rule: after a theft, treat every Free secret as exposed if the thief could know the login password, and every secret as exposed if the recovery key could have been found with the Mac. Erase with Find My, recover (PD-19), change secrets at each service, starting with Free ones.

### 12.3 SEC-19: how the owner checks what the setup agent did

Version 1 asked for a setup summary built only from what the core observed. The design delivers items 1 to 3 and 5 (restore verified with time, backup place and last verified backup, import counts, levels and places) through the setup flow and the status page (SA 6.2, 10). **Item 4 is missing:** a list of every program that connected to the core during setup, with signing identity and executable path from the code-signing check. Without it T-069 stays open. What the vault cannot verify is unchanged: which MCP server each agent host launches and which base URL an SDK uses.

### 12.4 Verdicts on PRD section 11 (SEC-01 to SEC-21), changes from version 1 only

| Row | Version 2 verdict |
|---|---|
| SEC-01 | As 12.1. Add: admin prompts at every update (T-107). |
| SEC-02 | Holds for `http_request` once `F2/S-6` (or `SA/S-3`) passes; gateway on day two with the token caveat (T-101). Not blind against echo (T-037). |
| SEC-03 | Exact-host fill by default improves website matching (T-049). SSH as good as host-key recording (T-042). |
| SEC-04 | Add forged passkey origins (T-109) and staged break-glass (T-100); both out of first release (PD-45), the induced-outage part of T-100 stays. |
| SEC-05 | Holds. Rollback of levels now detected when a newer authenticated backup is visible (T-025, T-105). |
| SEC-08 | Confirmed: any owner process, at up to 120 fills per hour (T-046). |
| SEC-09 | Narrowed: the vault cannot verify which site a passkey sign-in is for (T-109). No passkey sign-in in the first release (PD-45). |
| SEC-11 | Attribution "as reported by macOS" (FR-12 and AG-07 wording decided as PD-35 (b)). |
| SEC-13 | Holds pending `F5/SP-11` (an internal review since PD-46, ADR 0042). Add: a malicious age build sees plaintext snapshots (T-104). |
| SEC-14 | Answered in 12.2, with the device-code case (T-099), which is removed by design in the first release (PD-45). |
| SEC-16 | Improved: RK is never typed for break-glass or re-enrolment. DC is a second solicitable secret (T-098). Changed by PD-45: no DC, so no second paper secret, but RK is typed on this Mac at re-enrolment, which is a restore (`F1 RT-3` residual, accepted as rare; T-060, T-081). |
| SEC-20 | "Genuine" means any build signed with the team's access group at or above the floor, including team development builds on team Macs as local oracles (T-106). In the first release there is no Team ID access group (PD-47): which builds count as genuine for the keys is decided by `F1/SP-14`, and for admission by `F1/SP-15`. |
| Others | Unchanged from version 1. |

## 13. Founder decisions that create technical problems

Rows from version 1 that a ruling settled are marked; the rest are carried forward.

| Decision | Technical problem | Handling | Status |
|---|---|---|---|
| PD-05 with PD-04 (E-2, E-7) | Touch ID unavailable after a restart stops Free. | Device-code break-glass, Free only (F1 ruling). Creates T-098, T-099, T-100. PD-45 (2026-12-08): no break-glass in the first release; the vault stays locked, Free included, until Touch ID works again or the owner restores (T-083). | Settled by ruling; E-2 and E-7 decided as PD-31, amended by PD-45 |
| `biometryCurrentSet` versus `biometryAny` | v1 favoured `biometryAny`. | `biometryCurrentSet` with DC re-enrolment (F1 ruling). The thief-with-DC case (T-099) needs guidance and the proposed re-enrolment delay. PD-45: re-enrolment only by restore with RK, no wait; any fingerprint change means a restore and RK typed on this Mac (`F1 RT-3`, accepted). | Settled by ruling; T-099 removed by design in the first release (PD-45) |
| PD-26 wording | False against root and admin; unknown against Full Disk Access. | SEC 11.1 wording: "without administrator rights"; narrows further after SP-01. | Pending SP-01 |
| PD-26 "one administrator approval" and PD-14 step 2 | Admin prompt at every update trains the fake-package pattern (T-107). | One per install and one per update; anti-phishing notice. | Decided as PD-32 (a) (`F3 RT-4`); T-107 stays open in part |
| PD-18 with PD-26 | The core cannot write the owner's cloud folder. | App courier (SA 5.4); Dropbox upload not confirmable; up to an hour of log-only entries can be lost (E-5). | Readings decided as PD-37; pending SP-13, SP-14 |
| PD-18 with PD-20 | Every backup readable by any owner process; RK is the single factor (T-060). | SW-4; routine RK typing removed. | Open |
| PD-20 re-issue | Old RK opens surviving old backups. | Full rotation; reachable old-epoch files deleted (SA 6.15). Re-issue may finish without copy 2 mounted; copy 2 is then marked stale and the owner is asked to plug it in (PD-37 (e)). | Settled |
| PD-07 with C-1 | Cut-off is a free denial of service. | Accepted by CTO ruling. | Settled |
| PD-03 | Attribution spoofable. | "As reported by macOS". | Settled: FR-12 and AG-07 wording decided as PD-35 (b) |
| PD-22 | Free website logins readable by any owner process; passkey origin unverifiable. | Free screen wording; origin "reported by the browser channel" (T-053, T-109). | Settled: wording decided as PD-34 (b) and (c), with (a) and (b) waiting for passkey support (PD-45); the public website-login wording stays broad until TM/SP-10 passes and an independent review confirms the fill pinning (roadmap, ADR 0042) |
| PD-23 with PD-28 (E-6) | Community builds lack the access group; team development builds carry it. In the first release the official build has no Team ID either (PD-47); whether ad hoc builds keep key confinement and peer admission is `F1/SP-14` and `F1/SP-15`. | Document; no development certificates on vault Macs (T-106). | E-6 pending founder (OQ-36) |
| PD-21 | Growth limits refuse honest writes once reached. | Accepted; owner lifts with Touch ID. | Settled |
| D-07 with PD-04 | Thief with the login password uses Free. | Accepted; `biometryCurrentSet` closes Ask, view and copy (T-087). | Settled |
| PD-29 (formerly OQ-29) and PD-02 | Approvals survive a screen lock for up to an hour (T-016); the immediate `owner_away` refusal tells an agent that the owner is away (T-114). | Grants end at session end, after one hour or at any vault lock; `owner_away` only for Ask, after visibility, so Never and unknown secrets keep the PD-10 answer; not counted. | Settled (PD-29); T-114 accepted |
| PD-40 with PD-05 | With no biometric hardware reported, Ask is refused at once without a popup (T-115). | Not counted; temporarily unavailable Touch ID keeps the popup and counts (PD-05). | Settled (PD-40); T-115 accepted |
| PD-24 | An agent can open an update package it fetched (T-107) or a cask (T-076). | Notice names file, size and SHA-256 checksum (PD-47; no Team ID); no official cask (CTO ruling, 2026-12-07). | Open (update-package phishing, T-107) |
| PD-47 (ADR 0043) | No paid Apple account: unnotarized, ad hoc signed builds train Open Anyway (T-118) and can be substituted unseen by macOS (T-119); T-070 and T-107 rise to Critical (12) and T-112's impact to Critical; key confinement and peer admission lose the Team ID (T-003, T-010, T-012, T-013, T-106). | Checksums with attestations, build-from-source steps, never Gatekeeper off; gate spikes `F1/SP-14` and `F1/SP-15`. If either fails, dependent work stops and the founder chooses between paying for the account and a stated weaker guard (SEC 11.2); no silent fallback. | Decided (PD-47); depends on `F1/SP-14` and `F1/SP-15` |
| PD-11 with F4 ruling | `vault run` hand-over is disclosure to a tricked agent (T-102). | Reword SA 6.11 step 5 and the hand-over claim; prefer `--stdin`. | New in v2; CTO to accept wording |
| E-8 | The extension updates through a channel outside the release train (T-103). | Verified uploads, reproducible builds, agent profile only. | Pending founder (OQ-36) |

## 14. Systemic weaknesses

Test used to rank: a weakness is systemic if, when it fails, the core promise ("an agent cannot use an Ask secret without the owner's finger, and cannot get a Never secret at all") fails for every user by design, not for one owner through one mistake. Status values: **open**, **mitigated**, **accepted**, **depends on spike**.

| ID | Weakness | Status | What changed in the design | What remains |
|---|---|---|---|---|
| SW-1 | The approval trust anchor lives in the agents' own account | **Depends on spike** (key isolation); human part **accepted** | Keys only in a versioned access group; designated requirement pins the Developer ID chain; peer floor; Touch ID sheet is the only yes; text rules. First release (PD-47): no Team ID, so the group and the Developer ID chain are replaced by the confinement and the pinned requirement that `F1/SP-14` and `F1/SP-15` must prove. | SP-03 (`F1/SP-1` with the development-build case; `F1/SP-14`), SP-06 (`F1/SP-15`), SP-04, SP-19 (`F1/SP-7`), `SA/S-6`. Team development builds as local oracles (T-106). Screen control and look-alike windows accepted under PD-23. Threats: T-010, T-011, T-013, T-014, T-020, T-106. |
| SW-2 | Role-account isolation is unproven against normal developer setups | **Depends on spike** | No Sparkle (T-074 removed by design, DP-3); C2 means a read of `data/` yields no key file; namespaced accounts with `GeneratedUID` markers; app outside `/Applications`. | SP-01 (`F3/S3`). Root remains a stated limit and is now requested at every update (T-107). Threats: T-022, T-023, T-098 (out of first release, PD-45), T-106, T-107. |
| SW-3 | The release and update channel can compromise every user at once | **Open** (controls designed, not yet operating) | Offline keys on a release Mac with no agents; attestations; reproducible builds; minimal dependency set; Ed25519-signed update manifest fetched by the core, compiled-in download URL (DP-3). | A second channel was added: the Chrome Web Store (T-103), with Google in the signing path. Process controls must be operating before the first release. No notarization or Developer ID in the first release (PD-47): published checksums and attestations are the owner's only check on a download, and the owner is trained to use Open Anyway. Threats: T-070, T-072, T-073, T-077, T-103, T-104, T-112, T-118, T-119. |
| SW-4 | The recovery key is a single factor, and every backup is readable by every agent | **Open** (reduced) | RK typed only at setup type-back, re-issue and restore (in the first release also a restore on this Mac after a fingerprint change or missing keys, PD-45); no local slot R; unauthenticated signals never prompt for RK. | Every backup is still copyable by any owner process and one disclosure is permanent. A second paper secret (DC) now exists, weaker in reach but phishable the same way. PD-45: no DC in the first release; instead RK is typed on this Mac whenever fingers change or keys go missing (`F1 RT-3`, accepted as rare). Threats: T-059, T-060, T-061, T-081, T-098 (out of first release). |
| SW-5 | Backups may not be writable or verifiable from the vault's own account | **Depends on spike** (upload confirmation) | App courier with descriptors; integrity and freshness verified by the core (hashes, authenticated names), availability only trusted from the app. | SP-13 (`F3/S8`, `F5/SP-4`), SP-14 (`F5/SP-5`) decide PD-18 wording. Threat: T-063. |
| SW-6 | The human approval is the last line, and the default trains it to fail | **Open** (reduced) | Cut-off, auto-join and text rules reduce noise and misdirection; guided sorting after import, daily counts per reported program, the non-activation delay and the queue count (SEC 4.10, 5.4). | Sorting can be deferred and counts must be read; no control proves the owner read a popup. Threats: T-021, T-020, T-015. |
| SW-7 | Platform drift | **Open** | Test matrix macOS 15, 26, 27. | New dependencies on deprecated or discouraged mechanisms: `sandbox_init` and `inetdCompatibility` (T-097), the `loginwindow` predicate (T-108), Chrome Web Store policy (T-103), the MCP protocol eras, Ego Lite (E-4). `SA/S-2` should re-run on every macOS release. |

### 14.1 Top 10 threats (version 2 scores)

Ranking rule (unchanged): score each row as likelihood times impact after controls; exclude rows whose status is Accepted or Removed by design; break ties by the systemic weakness the row feeds, SW-1 first.

| Rank | Threat | Score | Status | Feeds |
|---|---|---|---|---|
| 1 | T-107 Admin-prompt phishing at every update | 12 | Open in part | SW-2 |
| 2 | T-070 Fake installer | 12 | Open in part | SW-3 |
| 3 | T-071 Admin-password fake dialog during setup | 8 | Open in part | SW-2 |
| 4 | T-072 Release signing or CI compromise | 8 | Open in part | SW-3 |
| 5 | T-118 Open Anyway habituation | 8 | Open in part | SW-3 |
| 6 | T-119 Substituted unnotarized download | 8 | Open in part | SW-3 |
| 7 | T-060 Recovery-key phishing | 8 | Open in part | SW-4 |
| 8 | T-067 Bitwarden export and passphrase exposed during setup | 8 | Mitigated in part | none (setup) |
| 9 | T-090 Owner grants agents Full Disk Access, Accessibility or Override, or enables Touch ID for sudo | 6 | Mitigated in part (warnings only) | SW-1, SW-2 |
| 10 | T-015 Popup content manipulation | 6 | Mitigated in part | SW-1 |

PD-47 (2026-12-08, revision 2.7): T-107 and T-070 rise from High (8) to Critical (12) and take ranks 1 and 2 (tie broken SW-2 before SW-3); new rows T-118 and T-119 (8) enter; T-022 (6, SW-2) and T-021 (6, SW-6) leave the ten on the tie-break and stay just outside it. T-112 rises from 3 to 4 (impact C) and stays below the ten. T-003, T-010, T-013 and T-106 keep their scores only while `F1/SP-14` and `F1/SP-15` are expected to pass; T-003 and T-010 become Critical if they fail.

Just outside the ten: T-069 (setup summary now designed, score kept at 6 until tested), and the depends-on-spike rows that become High if SP-01 fails (T-106; T-098 is out of first release, PD-45) or that rise if a spike fails (T-090 to 9 if SP-25 finds nothing readable; Ask logins in T-046 to 6 if the SP-10 rogue-host case fails). PD-46 (2026-12-08): T-017 and T-064 rise to High (6) because the independent cryptographer is replaced by an internal review (ADR 0042); they tie with ranks 7 to 10 on score but feed no systemic weakness, so the tie-break leaves them just outside the ten, and the table is unchanged. New rows T-116 (4) and T-117 (3) are below the ten. Accepted rows with Critical residual, which must be stated next to the claims: T-038, T-043, T-046 (Free part), T-048, T-053, T-091. Changes from the design-review fixes (2026-12-07): T-020 leaves the list (activation delay and queue count, now 3); T-090 and T-021 fall from 9 to 6 (setup checks, guided sorting and daily counts); T-067 enters (impact re-rated to Critical, review SEC-03); T-102 is no longer "claim wording open" because SEC 11.1 carries the corrected wording. Compared with version 1: T-046 and T-074 leave the list (accepted, and removed by design); T-010 and T-023 leave it (depends on spike, and accepted); T-071, T-107 and T-070 enter it.

## 15. Security claims

This document keeps no claims list. **[SEC 11](SECURITY_ARCHITECTURE.md#11-security-claims) is the only claims list** for the product (IND-01, CTO ruling). The corrections version 2 made (the device-code wording on the restart and file-copy claims, the `vault run` hand-over wording, the gateway-token caveat, the two "must not" claims for hand-over and the extension) were applied to SEC 11 on 2026-12-07, together with the claim changes from the design review (Ask website logins, owner-window edits, the anchor MAC, quiet setup, the device code with the Mac). The setup guidance "Never keep the device code with the Mac. With the Mac and your login password it gives full control." applies only if a device code is added later; in the first release there is no device code (PD-45), so SEC 4.9 no longer carries it and SA 6.2 hand step 4 shows only the recovery key. Revision 2.5 (PD-45) changed SEC 11 as follows: the restart claim lost its device-code clause and now states that the vault stays locked, Free included, while Touch ID cannot unlock; the file-copy claim lost "or the device code" and its device-code limit; the 11.2 device-code row is marked not applicable and the passkey row applies only when passkey support ships. No new claim was added. Revision 2.6 (PD-46, ADR 0042) changed SEC 11 as follows: the website-login claim keeps its broad wording, and its condition for the narrower Ask limit now reads "until TM/SP-10 passes and an independent review confirms it (roadmap, ADR 0042)" in place of the external security review (RG-08); 11.2 gains one row, "Independently audited", "externally reviewed" or any warranty, with the stated limit that the project is not independently audited, comes with no warranty (AGPL-3.0) and is used at the user's own risk. The backup claim's "5.7 review" condition now means the internal review. The re-scores of T-017 and T-064 and the new rows T-116 and T-117 change no claim. No new claim was added. Revision 2.7 (PD-47, ADR 0043) changed SEC 11 as follows: no claim of Apple notarization or Developer ID signing remains; 11.2 gains one row, "Apple-notarized", "signed with a Developer ID" or "verified by Apple", with the reason that the first release is ad hoc signed and not notarized. Claims that rest on key confinement or peer admission without a Team ID are conditioned on the new gate spikes: the approval claim on `F1/SP-14` and `F1/SP-15` (its limit now says which builds besides the genuine app can use the keys is decided by `F1/SP-14`, keeping the team-build limit for a paid account); the file-copy claim on `F1/SP-14`; the Never claim on `F1/SP-15`; the delete-and-versions claim on `F1/SP-14` and `F1/SP-15`. Left unchanged on purpose: the restart claim (the key still needs a touch), the blind HTTP, `vault run`, SSH, role-account, backup, log and website-login claims, which do not rest on a Team ID. No new claim was added.

Rule: every revision of this threat model ends with a diff of its register against SEC 11 (11.1 claims and stated limits, 11.2 claims we must not make), and any claim change is made in SEC 11, never here.

## 16. Verification spikes and the mitigations that depend on them

All spikes are describe-only in this phase and become pre-implementation spikes in the blueprint. Each TM spike keeps its ID and meaning from version 1; the architecture spikes that carry it are listed so SEC 12 and this table stay one plan. Gate status is as SEC 12 states it.

| Spike | What it decides | Carried by (SEC 12) | Gate | Threats |
|---|---|---|---|---|
| SP-01 | Whether Full Disk Access or Override lets a non-root process read, rename or delete `data/` | `F3/S3`, `F1/SP-11` | Gate (claim wording) | T-022, T-098, T-106, SW-2 |
| SP-02 | Account creation by `.pkg`, admin prompt count, Background Items toggle | `F3/S1`, `F3/S2`, `F3/S12` | Gate | T-071, T-078 |
| SP-03 | Whether another owner process (unsigned, ad hoc, other team, the vault CLI, a same-team development build) can use the approval or unlock key; what keychain deletion does. Without a Team ID (PD-47): whether the ad hoc signed app's keys stay unusable by a second ad hoc app, an unsigned binary and the vault CLI, including copied blobs and `DYLD_INSERT_LIBRARIES`, and survive an app update | `F1/SP-1` (with `F1 RT-5` case; its "Developer ID app with profile succeeds" criterion is replaced by `F1/SP-14` until a paid account exists), `F1/SP-14` (Wave 1), `F1/SP-8` | Gate | T-010, T-081, T-106 |
| SP-04 | Biometry only; `biometryCurrentSet` invalidation including removing every finger | `F1/SP-2`, `F1/SP-4` | Gate | T-018, T-087, T-099 |
| SP-05 | Synthetic input, window reading, capture exclusion, Touch ID sheet naming, look-alike sheets, popup text rules | `F1/SP-12` | Informs | T-011, T-014, T-015, T-020, T-030, T-060, T-061 |
| SP-06 | XPC requirement matrix, other accounts, old build below the floor, look-alike services; without a Team ID (PD-47), requirements pinned without one, re-signed or modified copies refused, genuine peers admitted after an update | `F1/SP-5`, `F3/S4`, `F4/S3`, `F3/S7`, `F1/SP-15` (Wave 1) | Gate | T-001, T-003, T-004, T-005, T-012, T-095 |
| SP-07 | What attribution survives each launch method | `F4/S3` | Informs | T-002 |
| SP-08 | Shim lifetime and tool timeouts per host | `F2/S-4`, `F4/S1` | Gate | T-009 |
| SP-09 | Gateway attacks (day two); host parsing, redirects and echo for `http_request` | `F4/S2`; `F2/S-6`, `SA/S-3` for `http_request` | Gate for the gateway; `F2/S-6` gates the blind HTTP claim | T-032 to T-039, T-101 |
| SP-10 | Ego Lite extension and native messaging; manifest precedence; spoofed host; parent check | `F3/S10`, `F4/S5` | Gate for browser fill (E-4) | T-046, T-047, T-053, T-103, T-109 |
| SP-11 | DevTools reach in Ego Lite | `F4/S5` (CDP part) | Informs | T-048, T-053 |
| SP-12 | SSH bind coverage, forwarding, differential test | `F4/S4` | Gate for the SSH claim | T-041, T-044 |
| SP-13 | Whether the core can write cloud folders (confirms the courier) | `F3/S8`, `F5/SP-4` | Gate | T-063 |
| SP-14 | Upload status, eviction, delete propagation | `F5/SP-5` | Decides PD-18 wording | T-062, T-063 |
| SP-15 | **Retired.** It tested a non-biometric Secure Enclave key in the role-account daemon for custody option C1. The F1 ruling chose C2 with a software inner key, so nothing depends on it. The ID is not reused. | none | n/a | none |
| SP-16 | Re-scoped by CTO ruling DP-3 (Sparkle dropped, `F3/S6` retired). Update path with registered daemons: install and update through the Installer, `unregister` then `register`, reboot, replay of an older `.pkg` or manifest; the core's manifest fetch refuses unsigned, oversize, slow and older responses before any parse | `F3/S7` | Gate | T-075, T-112, T-113 |
| SP-17 | SQLCipher build guard and plaintext spill | `F5/SP-1`, `F5/SP-2` | Gate | T-024, T-026 |
| SP-18 | age interoperability, vectors, descriptor inputs, header check, identity never on disk; plus the internal cryptographic review with test vectors checked against independent implementations (ADR 0042) | `F5/SP-6`, `F5/SP-11` | Gate; the review is an M1 entry gate and a release gate | T-031, T-059, T-064, T-066, T-104 |
| SP-19 | Hostile attach and injection against the app; secrets left in memory; library injection into the ad hoc signed app (PD-47) | `F1/SP-7`, `F2/S-2`, `F1/SP-15` | Gate | T-013, T-026 |
| SP-20 | Install tree tamper resistance; app outside `/Applications`; plist tamper | `F3/S5`, `SA/S-5` | Gate | T-006, T-078, T-082 |
| SP-21 | Sandboxed agents reach the shim (usability only) | `F3/S11` | Informs | none |
| SP-22 | Lifecycle: reboot, logout, update, sleep over an hour, password change, Migration Assistant; Touch ID unavailable | `F1/SP-9`, `F1/SP-10`, `SA/S-1` | Gate | T-019, T-083, T-086, T-108 |
| SP-23 | Reproducible unsigned builds and attestations, including the age binary and the extension compared with the store package; published SHA-256 checksums (PD-47) | Release controls (SEC 8) | Release gate | T-072, T-103, T-104, T-119 |
| SP-24 | Native host launched directly; passkey override, WebAuthn client checks, conditional pass-through | `F3/S10` (native messaging row of SEC 12); `F4/S6` for the passkey part | Gate for browser fill (E-4); `F4/S6` gates passkeys, out of first release (PD-45) | T-046, T-050, T-051, T-109 |
| SP-25 | Logout, restart and login-item control without admin; detection of sudo Touch ID and automatic login | `F3/S12`, `F3/S13`, `F1/SP-13` | Gate | T-023, T-080, T-082, T-090, T-100 |
| SP-26 | Anchor and hint tampering: as root in a test harness, edit `owner.hint` and `floor.hint`, replace `vault.db` with an older copy (older peer floor, access-group version, approval key), corrupt an anchor row, and write back only the older pages holding one item's policy row (review SEC-05). Pass: no approval accepted against a stale anchor, relock on mismatch or on an anchor MAC failure, `held` when a newer authenticated backup is visible, no state below the compiled-in floor. | SEC 12 row "Anchor and hint tampering" (extends `F1/SP-6`) | Gate | T-025, T-105 |
| SP-27 | `vault run` exposure: whether another same-user process can read a child's environment (`KERN_PROCARGS2`, `ps -E`) on macOS 15, 26, 27; whether `--stdin` avoids it; grandchild inheritance; crash-report contents. Also confirms the gateway token exposure for T-101. | SEC 12 row "`vault run` child environment" | Decides hand-over guidance and the SEC 11.1 hand-over row | T-101, T-102 |
| SP-28 | Helper cross-job isolation: from one helper job, try to signal, attach to, or read the memory of another helper job under both launch shapes. | SEC 12 row "Helper cross-job isolation" (extends `SA/S-2`) | Gate | T-096 |
| SP-29 | age child reach: whether a supported mechanism denies the child network access when started by a launchd daemon; which files it can open during restore. | SEC 12 row "age child network and file reach" (extends `F5/SP-6`) | Decides whether the helper-account wrapper replaces the core child | T-104 |

**ID collision with the research record.** [TECHNICAL_RESEARCH](../research/TECHNICAL_RESEARCH.md) section 6 also defines SP-26 to SP-37, written before this version, and its SP-26 to SP-29 are different tests (in-bundle core overwrite, peer-token handoff, role-account lifecycle, `SIGUSR1` to Node hosts). The IDs are not renumbered. In this document and SEC, `SP-26` to `SP-29` (or `TM/SP-nn`) mean the rows above; the research catalogue's tests are cited as `TR/SP-nn`. IMPLEMENTATION_PLAN section 2 maps each `TR/SP-nn` test to the architecture spike that carries it.

Architecture spikes with no TM counterpart that this register still depends on: `SA/S-1` (T-080, T-108), `SA/S-2` (T-007, T-096, T-097), `SA/S-4` (T-098; removed with slot L, PD-45), `SA/S-6` (T-106), `F2/S-1` (T-004, T-007, T-045, T-068), `F2/S-6` (T-035, T-036, T-039), `F4/S7` with `F5/SP-2` (T-008), `F4/S8` (T-049), `F5/SP-3` (T-029, T-058, T-110), `F5/SP-7` (T-025, T-062, T-065).

Mitigations resting on UNVERIFIED facts rather than a spike: hardened runtime against same-user memory reads (T-013); network denial for a daemon's child (T-104); environment readability of same-user processes (T-101, T-102); whether `proc_pidpath` returns another user's path to a non-root daemon (T-108); print spool retention (T-061).

## 17. Founder-level items raised by this document

This document keeps no founder list. Every open founder-level item is in the single register, [PRD section 21](../product/PRD.md#21-open-questions) (IND-03), which wins; decided items are in PRD section 0. The register's source notes cite the item numbers of the list this section used to hold; they map as follows. On 2026-12-07 the founder accepted the CTO recommendation on every item below except items 7 and 12.

| Former item | Register entry |
|---|---|
| 1 (PD-26 wording, one admin prompt per update, T-107) | Decided as [PD-32](../product/PRD.md#0-how-to-read-this-document) (a) (formerly OQ-33) |
| 2, 3 (device code storage and re-enrolment wait, T-099; theft with a known login password, T-087, listed, not recommended) | Decided as [PD-31](../product/PRD.md#0-how-to-read-this-document) (formerly OQ-32): no automatic master-key drop; amended by [PD-45](../product/PRD.md#0-how-to-read-this-document) (2026-12-08): no device code or 24-hour wait in the first release |
| 4 (approvals surviving a screen lock) | Decided as [PD-29](../product/PRD.md#0-how-to-read-this-document) (formerly OQ-29): approvals survive a screen lock; `owner_away` refusal (T-114) |
| 5 (cut-off options) | Settled: listed, not recommended; noted at the end of PRD section 21 |
| 6 (agent write limit notice) | Decided as [PD-38](../product/PRD.md#0-how-to-read-this-document) (formerly OQ-40); numbers provisional until `F5/SP-3` |
| 7, 12 (open-source builds and PD-23, Chrome Web Store, T-103) | Open: [OQ-36](../product/PRD.md#21-open-questions) |
| 8 (PD-18 promise) | Decided as [PD-37](../product/PRD.md#0-how-to-read-this-document) (formerly OQ-39) |
| 9 (Homebrew cask, R6 R-7) | Settled by CTO ruling (Also line, 2026-12-07): no Homebrew cask (PD-24) |
| 10 (FileVault at setup) | Decided as [PD-30](../product/PRD.md#0-how-to-read-this-document) (formerly OQ-31): advised, with a warning at setup, not required |
| 11, 13 (hand-over wording, T-102; Remote Login defaults, T-111) | Decided as [PD-35](../product/PRD.md#0-how-to-read-this-document) (c) and (d) (formerly OQ-37) |

Items from version 1 settled by rulings are closed: the `biometryCurrentSet` choice (F1 ruling), the E-2 break-glass trade (now DC, E-7; no break-glass in the first release, PD-45), the PD-20 re-issue extension (F5 ruling), and agent reconnection after recovery (SA 6.14 step 7).

## 18. Change log

| Version | Date | Change |
|---|---|---|
| 1 | 2026-12-06 | First version, design phase, strawman architecture. |
| 2 | 2026-12-07 | Re-mapped to the integrated design (SA, SEC). Components E-21 to E-31 and flows F-23 to F-30 added; E-09, E-12 and F-09 superseded; TB-12 and TB-13 adopted from SEC; TB-14 added. Residual rating rule and status values defined. T-001 to T-095 re-rated with design controls; T-027, T-032, T-033, T-051 and T-074 removed by design. New threats T-096 to T-112. Systemic weaknesses carry a status. Top 10 recomputed. SP-15 retired; SP-26 to SP-29 proposed as additions to SEC 12. Claims corrections in section 15. |
| 2.1 | 2026-12-07 | Design-review fixes: section 15 now points to SEC 11 as the only claims list (IND-01). Ratings and controls updated for review SEC-01 (T-046), SEC-02 (T-011), SEC-03 (T-067 to High 8; T-061), SEC-05 (T-105), SEC-06 (T-062), SEC-07 (T-039), SEC-08 (T-108), SEC-09 (T-098, T-100 to Low), SEC-10 (T-016), SEC-11 (T-007); IND-04 (T-099 mitigated); T-020 (to Medium), T-021 and T-090 (to High 6); FND-02 (T-096), FND-06 (T-104), FND-07 (T-037), FND-08 (T-112). Sections 10.2, 14 (SW-6) and 14.1 recomputed. |
| 2.2 | 2026-12-07 | Design-review closure check (DESIGN_REVIEW.md): T-069 updated for the designed setup summary; SP-26 to SP-29 now carried by SEC 12; `TR/SP-nn` disambiguation for the research catalogue; section 17 mapped to the PRD section 21 register. |
| 2.3 | 2026-12-07 | CTO rulings on the blueprint decision points: Sparkle dropped for a core-fetched Ed25519-signed manifest (DP-3): T-074 removed by design without a spike condition, T-112 re-rated to Medium (3) as manifest key and host steering, T-113 added for the core's fetch, F-19 re-scoped, SP-16 re-scoped and carried by `F3/S7`. Helper network fallback is the packet-filter rule (DP-9; T-096, TB-05). Stale SA step references (SA 6.2 and 6.3 renumbering) corrected. Section 17 replaced by links to PRD section 21. Identifier table gains `TR/SP-nn` and DP-n. |
| 2.4 | 2026-12-07 | Founder decisions PD-29 to PD-43 (answers to OQ-29, OQ-31 to OQ-35, OQ-37 to OQ-45): status text updated (WA-01, WA-09, WA-11, sections 13 and 17, register rows citing E-2, E-5, E-7, FR-31 and attribution wording); E-6 and E-8 stay open as OQ-36. T-114 added for the `owner_away` refusal (PD-29) and T-115 for the immediate no-hardware `touch_id_unavailable` refusal (PD-40); T-016 and WA-11 say a screen lock does not end a grant; section 10.1 counting updated (neither refusal counts). Diff against SEC 11: the PD-29 limit added to the approval claim, PD-31, PD-34 (c), PD-35 (a) to (e), PD-36 and PD-37 (c) stated limits carried; no new claim. |
| 2.5 | 2026-12-08 | Founder decision PD-45 (v1 cut list, ADR 0010 option 3): no device code, slot L, break-glass or 24-hour re-enrolment wait, and no passkey sign-in in the first release; an unplugged or unpaired Touch ID keyboard is Touch ID temporarily unavailable. Marked out of first release: E-28, AS-18, the DC part of F-27 and ACT-11, T-098, the break-glass part of T-100, T-050, T-051 and the passkey part of T-109, `SA/S-4`. Re-scored or noted: T-099 to Low (removed by design: no recovery key, no re-enrolment); T-083 Accepted (vault stays locked, Free included, until Touch ID works or a restore); T-081, T-060, SW-4 and SEC-16 note that RK is now typed on this Mac at a restore after a fingerprint change or missing keys (`F1 RT-3` residual, accepted as rare; T-081 depends on `F1/SP-8`); T-095, T-022, T-086, ACT-04, ACT-06, AT-1, AT-2, sections 12.1, 12.2, 12.4, 13, 14, 16 and 17 updated. Section 10.1: the break-glass counting line is marked not in the first release; no other counting rule changed. Diff against SEC 11: restart claim loses the device-code clause and gains the PD-45 (a) limit; file-copy claim loses "or the device code", its device-code limit and `SA/S-4`; 11.2 device-code row marked not applicable; 11.2 passkey row applies when passkey support ships; no new claim. |
| 2.6 | 2026-12-08 | Founder decision PD-46 (zero budget, ADR 0042): no dedicated test Mac, spikes and T3 on the founder's Mac in a separate test account after a full backup, T2 in a local virtual machine then free GitHub macOS runners, throwaway secrets first, no paid cryptography review or security assessment. Re-scored: T-017 and T-064 from Medium (3) to High (6), L to M, because they rested on the independent composition review, now internal with test vectors. Unchanged with a note: T-059 and T-072 (the review was verification, not the control); T-031 and T-066 cite only `F5/SP-6`. `F5/SP-11` is the internal review in T-017, T-059, T-064, SEC-13 and SP-18 (M1 entry gate and release gate). New threats T-116 (spike or test build harms the founder's daily Mac, Medium 4) and T-117 (secrets leak from early testing, Medium 3). Section 13 PD-22 row and section 14.1 updated; Top 10 table unchanged. Diff against SEC 11: website-login condition now "until TM/SP-10 passes and an independent review confirms it (roadmap, ADR 0042)" with the broad wording kept; one 11.2 row added for "independently audited" or any warranty, with the not-audited, no-warranty stated limit; no new claim. |
| 2.7 | 2026-12-08 | Founder decision PD-47 (no paid Apple Developer account, ADR 0043): app and installer ad hoc signed with the hardened runtime, not notarized, no Developer ID and no Team ID; owner uses Open Anyway once and never turns Gatekeeper off; SHA-256 checksums with attestations and build-from-source steps; the signed update manifest gains `file_sha256` (ADR 0041 amendment), new parsed input that fails closed when missing or malformed. New gate spikes `F1/SP-14` (key confinement without a Team ID) and `F1/SP-15` (peer admission and hardened runtime without a Team ID) added to SP-03, SP-06 and SP-19; SP-23 adds checksums. Updated text: WA-02, WA-04, WA-10, E-06, E-14, E-20, TB-02, TB-03, TB-09, ACT-01 to ACT-03, AT-2, AT-6, sections 12.4 (SEC-20), 13 (PD-23 with PD-28, PD-24, new PD-47 row), SW-1, SW-3. Re-scored: T-070 and T-107 from High (8) to Critical (12), likelihood to H; T-112 from Medium (3) to Medium (4), impact to C. Controls changed with scores kept and spike-fail ratings added: T-003 (Critical if `F1/SP-15` fails), T-010 (Critical if `F1/SP-14` fails), T-012, T-013 (High if `F1/SP-15` fails), T-095, T-106; T-072 kept at High (8) with the lost Developer ID anchor noted; T-113 adds the `file_sha256` corpus cases. New threats T-118 (Open Anyway habituation, High 8) and T-119 (substituted unnotarized download, High 8). No score lowered. Top 10 recomputed (T-022 and T-021 leave on the tie-break). Diff against SEC 11: no notarization or Developer ID claim remains; one 11.2 row added ("Apple-notarized", "signed with a Developer ID", "verified by Apple"); approval claim conditioned on `F1/SP-14` and `F1/SP-15`, file-copy claim on `F1/SP-14`, Never claim on `F1/SP-15`, delete-and-versions claim on `F1/SP-14` and `F1/SP-15`; other claims unchanged; no new claim. |
