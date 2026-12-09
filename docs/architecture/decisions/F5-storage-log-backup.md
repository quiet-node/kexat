# F5: Storage engine, audit log, backup format and recovery

Decision owner: Principal Software Architect. Date: 2026-12-06. Status: proposed for CTO acceptance. Design phase only: nothing here was built or run.

Labels: VERIFIED means a primary source was read on 2026-12-06 (in research R1 to R6 or in this panel's own fetches). UNVERIFIED means not confirmed against a primary source. Section 8 of each research file overrides its earlier sections, and this document follows section 8 wherever they differ.

Working assumptions taken from other forks and escalations (not decided here):

- E-1: Apple silicon Mac with Touch ID, macOS 15 or later.
- R6 R-1: the core, CLI and app are written in Swift with Apple frameworks first. The language fork is still open; section 7 says what changes if it picks Rust.
- F1 owns custody of the master key (Secure Enclave wrap in the owner-session app, or a policy lock in the system context; R5 R2 correction). This document needs only "a random 256-bit master key is available to the core after the PD-04 unlock".
- C-6: the core is installed root-owned from a signed, notarized .pkg and runs as the separate vault account (PD-26).

## 1. Problem and requirements

The vault needs one storage design that keeps every secret and every earlier version, records a full log, survives crashes, writes an encrypted backup off the Mac after every change, restores from a 26-character recovery key on a new Mac, rotates keys after recovery, and imports a Bitwarden export. All of it must work while the core runs under a separate system account that cannot reach the owner's cloud folders or the Secure Enclave.

| Requirement | Source | What it forces on storage |
|---|---|---|
| Every earlier version kept until the owner clears it with Touch ID; never dropped automatically; one vault-wide growth limit; same-value changes recorded | FR-30, PD-21, D-12 | Append-only versions; no automatic pruning; a growth limit enforced by storage, with the number set by the threat model |
| Agents may change only a value; place, guard level, label, hand-over are owner-only | FR-28, PD-08 | Value history separate from owner-only metadata |
| "Agent can see this" label clears only when the vault replaces the value with one no agent received | FR-49, PD-09 | The label belongs to a value version, not to the item |
| Agents learn only name and guard level by place of use; Never secrets invisible on every path | FR-44, PD-10, FR-16 | Names and places must not leak through any file an agent can read, including backups and Time Machine copies |
| Full log of what happened, when, which agent, every change and refusal; the log records the truth | FR-31, D-13, SEC-11 | Durable log, written before the action it records is released |
| Clearing old versions or the log, changing recovery, lifting a cut-off need fresh Touch ID; rules stored where agents cannot edit | FR-42, PD-06 | Rules live in the core-owned store; no automatic log pruning |
| Cut-off of 3, vault-wide; only the owner resumes popups | FR-18, PD-07 | Cut-off state must survive a core restart |
| Locked after every start until fresh Touch ID; every request refused while locked | FR-40, PD-04 | The store cannot be opened before unlock, yet refusals during the locked period must still be logged (FR-31) |
| Core under its own system account; agents cannot read, change or delete its files | DEP-11, PD-26, SEC-01 | Core-owned data directory; the core cannot write the owner's cloud folders (R5 risk 1) |
| Recovery key: 26 Crockford base32 characters, shown only in the vault window, read forgivingly; re-issue with Touch ID replaces the backup key | FR-33, PD-20 | 130-bit key, fixed decoding, HKDF derivation, re-issue flow |
| Copy 1 in the owner's iCloud Drive or Dropbox, checked that it leaves the Mac, rewritten after every change; copy 2 on an unplugged drive; each day's last backup kept 30 days; warnings | FR-35, PD-18 | Immutable backup files, retention, a writer in the owner's session |
| Setup finishes only after the first backup restores with the typed-back key | FR-36, P-08, PD-14 | Restore test at setup |
| Restore on a new Mac; fresh keys after every recovery; old backups deleted where reachable | FR-37, FR-38, PD-19, P-07 | Restore flow, full key rotation |
| No backdoor; Mac plus key lost means no recovery | FR-39, D-11 | Nothing but the recovery key opens a backup |
| Only Bitwarden's password-protected export; never written decrypted to disk | FR-34, PD-16 | Exact KDF and cipher handling, parameter bounds |
| No vendor server; open source; no claim stronger than section 11 | NFR-03, NFR-04, NFR-08, PD-28 | Backups readable with standard tools (no lock-in); honest limits |
| Nothing may block multiple users later | NFR-06 | Vault id in every key derivation and record binding |
| No targets for vault or log size | A-17 | Sizes are measured in a spike, not assumed |

### 1.1 Technical problems created by founder decisions (stated, not overturned)

1. **PD-26 with PD-18.** The core runs under a separate account, and the owner's iCloud Drive and Dropbox folders belong to his login (R5 risk 1, UNVERIFIED that the core is blocked, but no evidence it can write there). Consequence: the vault app in the owner's session must write the backup files. That app runs where a tricked agent also runs, so backup availability depends on a process and a folder an agent can disturb. Ciphertext integrity does not.
2. **PD-18 "checks it really leaves the Mac".** iCloud exposes `ubiquitousItemIsUploadedKey`, whose meaning is vague (R5 F11, 8.2 item 36). No Dropbox upload-status API was found (R5 8.4). The promise is not achievable as written for Dropbox on current evidence. See founder item 1.
3. **PD-18 "rewritten after every change".** Each agent use of a Free secret appends a log entry. Writing a full backup for every log append would upload the whole vault many times a minute. This design coalesces writes (section 6.6), so the newest log entries can be lost with the Mac. See founder item 2.
4. **PD-04 with FR-31.** While the vault is locked the store cannot be opened (the key is not yet available), but refusals must be logged. This design holds locked-period refusals in memory and appends them at unlock, so they are lost if the core restarts again before unlock (section 6.4).
5. **PD-06 and PD-21 with PD-18.** Versions and log entries are never pruned automatically, and every backup carries the whole vault, so backup size grows without bound (A-17). See founder item 5.
6. **PD-20 re-issue.** A lost key that is later found still opens every old backup made with it. The vault can delete only the copies it can reach. See founder item 4.
7. **E-1 floor (macOS 15) with the backup format.** CryptoKit's X-Wing KEM exists only from macOS 26.0 and follows a different draft than age (section 5), so the recommended backup format needs a bundled reference age implementation rather than CryptoKit.

## 2. Options

The decision has two linked parts: at-rest storage and the backup container. The audit log, rollback detection and import are designed on top of the chosen pair.

### 2.1 At-rest storage

- **S-A. SQLCipher only.** One SQLite database encrypted page by page (AES-256-CBC plus HMAC-SHA512 per page, page number bound into the HMAC), raw 256-bit key, WAL mode. This was R5's original recommendation (R5 R1, R3).
- **S-B. Plain SQLite with per-record AEAD.** Apple's system SQLite; every sensitive field sealed with ChaCha20-Poly1305 (CryptoKit); names and places hidden only if each is encrypted and looked up through keyed HMAC indexes.
- **S-C. Both layers (recommended).** SQLCipher for the whole file, plus one ChaCha20-Poly1305 seal over each value version's sensitive fields, with AAD binding vault id, item id and version id (R5 8.3 C2).
- **S-D. Single encrypted file (KDBX style).** Whole file rewritten on every save.
- **S-E. File per item.** One encrypted file per item and version.
- **S-F. Store items in a macOS keychain.** The core can only use the file-based keychain, which Apple calls "on the road to deprecation" (R6 F-2.1, TN3137). Listed for completeness.

### 2.2 Backup container

- **B-1. age with the hybrid post-quantum recipient (`mlkem768x25519`, recommended),** identity seed derived from the recovery key by HKDF, produced by a bundled reference age implementation.
- **B-2. age with the classic X25519 recipient,** derived the same way; implementable from CryptoKit primitives.
- **B-3. age with the scrypt recipient,** passphrase derived from the recovery key by HKDF and kept by the core.
- **B-4. Own envelope** from CryptoKit parts (random data key wrapped by an HKDF key, ChaCha20-Poly1305 payload).
- **B-5. Copy of the SQLCipher file** as the backup.

## 3. Comparison

### 3.1 At-rest storage

| Criterion | S-A SQLCipher only | S-B SQLite + per-record AEAD | S-C both layers | S-D single file | S-E file per item | S-F keychain |
|---|---|---|---|---|---|---|
| Security | Hides values and all metadata in the file and in Time Machine copies. Every value sits decrypted in the page cache while unlocked, and any query, log or export bug can return plaintext. A SQLCipher plaintext spill exposes values. | Values sealed, but names, places, guard levels and times are plaintext unless every field is sealed and indexed by keyed HMAC. Leaks Never-secret names (breaks PD-10 intent) if metadata is left plain. | Metadata hidden as in S-A. Values are decrypted only at the moment of use, so a query or export bug, or a SQLCipher spill, exposes metadata but not values. AAD catches a value attached to the wrong item or version. | Good confidentiality, header public. | Directory listing leaks count and timing. | Policy lock only; unknown for versions and logs. |
| Correctness | SQL transactions, foreign keys. | Same, plus a record layer and index layer to get right. | Same as S-A plus a small record layer. | Simple but no partial update. | No multi-item atomicity. | No transactions across items. |
| Reliability | SQLite crash safety with `synchronous=FULL` and `fullfsync` (R5 F5). | Same. | Same. | Atomic rename; whole-file rewrite on every change. | Hard to keep consistent. | Unknown. |
| Performance | Fine at single-user scale. | Fine. | One AEAD per value use; negligible. | Degrades as PD-21 history grows. | Fine. | Unknown. |
| Operational and maintenance cost | Build and patch SQLCipher; 4.x to 5.x cliff. | Smallest dependency set, largest own crypto surface. | S-A cost plus one record format with test vectors. | Low code, poor growth fit. | High. | Deprecated path. |
| Complexity | Low. | High (field sealing, blind indexes). | Low to medium. | Low. | High. | Medium. |
| Reversibility | Data leaves through the backup format, which is plain SQLite (section 6.6), so the engine can be swapped. | Same. | Same. | Format lock-in. | Same as S-B. | Hard. |

### 3.2 Backup container

| Criterion | B-1 age hybrid | B-2 age X25519 | B-3 age scrypt | B-4 own envelope | B-5 SQLCipher file copy |
|---|---|---|---|---|---|
| Security | Hybrid: confidentiality holds if either ML-KEM-768 or X25519 holds. Safe against harvest-now-decrypt-later. Core never holds the backup decryption key. | Broken by a future quantum computer; age's author says X25519 keys are no longer "up to that job" and asks users to re-encrypt. Core never holds the decryption key. | Symmetric, quantum-resistant. Core holds the decryption key, so a core compromise opens every surviving backup, including versions the owner has since cleared. | Standard primitives, unreviewed composition. | Tied to the live database key; rotation needs a re-encrypt of the file. |
| Correctness | Byte compatibility by construction with the reference implementation. | Simple stanza. | Simple stanza. | All ours to get right. | Simple. |
| Reliability (readable in 10 years) | Pinned in the age v1 spec as draft-ietf-hpke-pq-03; readable by stock age 1.3 or later. Draft risk is format churn, not security. | Stock age will block encrypting to X25519 in future versions; decrypting is still supported in 1.4.0. | Readable by stock age; age says scrypt "is not recommended for automated systems". | Only our tool reads it. | Needs the same SQLCipher major version and key. |
| Performance | Fast. | Fast. | One scrypt run per write; work factor wasted on a 256-bit input. | Fast. | Fast. |
| Operational and maintenance cost | Bundle and sign a pinned age binary (Go). | Swift port of STREAM, or the same binary. | Same binary. | Own spec, own review, own reader. | SQLCipher version coupling. |
| Complexity | Medium (subprocess). | Low to medium. | Low. | Medium. | Low. |
| Reversibility | High: backups roll over within 30 days, so changing recipient type later costs one retention cycle. | High, same reason. | High, same reason. | Low. | Low. |

## 4. Failure modes and edge cases

### 4.1 Storage options

- **S-A.** (1) SQLCipher writes a plaintext temp or spill file. Mitigation: build with `SQLITE_TEMP_STORE=3` (always memory; SQLCipher's design page says 2, 3 is stricter because the runtime pragma cannot override it) and run spike SP-2. Whether 4.21 can still spill a journal in plaintext is UNVERIFIED (R5 8.3 C3). (2) Whole-file rollback to an older copy under the same key is not detected by SQLCipher (R5 8.3 C6). (3) A bug in an agent query path returns a value column. (4) System `libsqlite3` loaded in the same process by a framework collides with SQLCipher's symbols, and the database opens unencrypted or fails (UNVERIFIED for this build; SP-1 checks it). (5) The whole vault sits decrypted in core memory during every backup export.
- **S-B.** (1) A field added later is forgotten in the sealing list and stored in plaintext. (2) Keyed indexes leak equality patterns. (3) Time Machine copies expose metadata, including names of Never secrets.
- **S-C.** All S-A cases except (3) and (5) degrade to metadata-only exposure. New cases: (1) the value key is lost while the database key survives (both derive from one master key, so they live and die together); (2) a value sealed under the wrong AAD fails to open, which is the intended detection of a wrong binding but must surface as a clear error, never as an empty value; (3) rotation must reseal every version, and a crash mid-rotation must leave the old database usable (rotation builds a new file; section 6.7).
- **S-D.** Write amplification grows with history; a crash during rename on a full disk.
- **S-E.** Partial multi-item updates after a crash; count and timing visible to anyone listing the directory (root only here, but also in Time Machine).
- **S-F.** Keychain APIs unavailable or changed in a future macOS.

### 4.2 Backup options

- **B-1.** (1) A future age release changes or retires the `mlkem768x25519` stanza. Mitigation: the age v1 spec pins the construction to draft-03, the bundled binary is pinned, test vectors live in the repository, and a pinned reference decryptor stays buildable (R5 8.3 C4). (2) Anyone who knows the recipient can create a file that decrypts (no sender authentication). Mitigation: keep the recipient secret, plus the manifest HMAC (section 6.6). (3) The bundled binary is replaced. Mitigation: it lives in the root-owned install (C-6) and is signed under the vault's Team ID. (4) Identity material passed to the subprocess lands on disk. Mitigation: pass it over a pipe or inherited descriptor only (SP-6).
- **B-2.** Harvest now, decrypt later: cloud providers and anyone who breaches them hold copies for years, and SSH keys and passkeys live that long. Stock age will stop encrypting to X25519.
- **B-3.** A core compromise opens all surviving backups. Owner-cleared versions survive in backups for up to 30 days.
- **B-4.** Any mistake in nonce handling, chunking or truncation detection is ours alone.
- **B-5.** Restore fails after a SQLCipher major upgrade; rotation requires rewriting the file.

### 4.3 Cross-cutting edge cases (apply to the recommendation)

- iCloud evicts an old backup; restore must call `startDownloadingUbiquitousItem` and wait with a bound (R5 R7).
- A conflict copy (`name 2.age`, Dropbox "conflicted copy") appears; it is a separate candidate, never an error.
- A tricked agent deletes the newest backups so restore picks an old one (R5 8.3 C5).
- A tricked agent writes junk files with valid-looking names into the backup folder.
- The vault app is quit or killed; backups stop.
- The disk fills; a backup is half written. Files are written under a temporary name and renamed only when complete.
- The Mac clock is wrong or changed. Ordering uses the log count, never the clock.
- Time Machine or Migration Assistant brings back an older vault database on the same or a new Mac.
- A restore happens on a new Mac that has no memory of the newest backup.
- The owner types a key with a typo; decoding rejects characters outside the alphabet, and a wrong key fails decryption.
- An import file declares a 1024 MiB Argon2 cost or garbage parameters.

## 5. Evidence

From the research files (all checked 2026-12-06):

- SQLCipher design, page HMAC binds page number, raw key, journals and WAL encrypted, other transient files not: R5 F4 and 8.2 items 8, 9, 10. https://www.zetetic.net/sqlcipher/design/, https://github.com/sqlcipher/sqlcipher/blob/master/src/sqlcipher.c
- `temp_store` pragma overridden by compile-time `SQLITE_TEMP_STORE`: R5 8.2 item 10. https://sqlite.org/pragma.html#pragma_temp_store
- `fullfsync` and WAL with `synchronous=FULL` are durable: R5 F5, 8.2 item 14. https://sqlite.org/pragma.html, https://sqlite.org/atomiccommit.html
- `sqlite3_serialize` of an on-disk SQLCipher database is ciphertext; export must go through `ATTACH ':memory:'`: R5 8.2 item 42, 8.3 C7. https://sqlite.org/c3ref/serialize.html
- Per-value layer on top of SQLCipher: R5 8.3 C2.
- Random 96-bit nonce collision bound about n squared over 2^97: R5 F7, 8.2 item 20 (arithmetic).
- Crockford base32 alphabet and decoding: R5 F8, 8.2 item 23. https://www.crockford.com/base32.html
- HKDF: full Extract plus Expand for the 17-byte non-uniform input: R5 R5 correction, 8.2 item 24. https://www.rfc-editor.org/rfc/rfc5869. CryptoKit `HKDF.deriveKey` doing both steps is UNVERIFIED (R5 8.2 item 46; SP-10).
- age format, X25519 stanza, STREAM, header MAC: R5 F10, 8.2 items 29, 30. https://c2sp.org/age
- age provides no sender authentication; secret recipient gives limited authentication: R5 8.2 item 34. https://words.filippo.io/age-authentication/
- Core cannot use the Secure Enclave or Touch ID (data protection keychain is user-context only): R5 8.2 item 27, R6 F-2.1. https://developer.apple.com/documentation/technotes/tn3137-on-mac-keychains
- Bitwarden export format, KDF, salt rules, HKDF-Expand stretch, EncString type 2, MAC input, parameter bounds: R5 F1, F2, 8.2 items 1 to 7. https://github.com/bitwarden/sdk-internal/blob/main/crates/bitwarden-crypto/src/keys/kdf.rs, https://github.com/bitwarden/clients/blob/main/libs/legacy-crypto/src/models/kdf-config.ts, https://github.com/bitwarden/sdk-internal/blob/main/crates/bitwarden-crypto/src/hazmat/symmetric_encryption/aes256_cbc_hmac_sha256_ae.rs
- iCloud eviction, upload key, Dropbox File Provider: R5 F11, 8.2 items 36, 37.
- Time Machine exclusion must be set on every save: R5 F12, 8.2 item 38.
- Swift as the language, few dependencies, dependency allowlist: R6 R-1, R-8, R-9.

New in this panel (fetched 2026-12-06):

- SQLCipher 5.0.0 is a release candidate "not for production use"; 4.21.0 is the current 4.x release (2026-12-01); "The default v5 database settings are not backwards-compatible with SQLCipher 4 databases"; Community Edition uses Common Crypto on Apple platforms and ships through Swift Package Manager. VERIFIED, https://www.zetetic.net/blog
- SQLCipher's design page recommends `SQLITE_TEMP_STORE=2`; this document uses 3. VERIFIED, https://www.zetetic.net/sqlcipher/design/
- age 1.4.0: `age-keygen` defaults to post-quantum keys; "`age` now warns on any use of legacy non-PQ keys"; the author writes that X25519 keys are no longer "up to that job" and "you need to re-encrypt files that were encrypted with legacy non-PQ keys". VERIFIED, https://github.com/FiloSottile/age/releases
- age Go package: "Future versions of age will block encrypting with legacy non-PQ keys"; `ScryptRecipient` "use is not recommended for automated systems, which should prefer HybridRecipient or X25519Recipient"; `HybridRecipient` "is the standard age public key" and "is safe against future cryptographically-relevant quantum computers". VERIFIED, https://pkg.go.dev/filippo.io/age
- age spec: `mlkem768x25519` uses "MLKEM768-X25519 from draft-ietf-hpke-pq-03", HPKE SealBase, HKDF-SHA256, ChaCha20Poly1305, info `age-encryption.org/mlkem768x25519`, identity is 32 random bytes with HRP `AGE-SECRET-KEY-PQ-`; files SHOULD NOT mix PQ and non-PQ recipients. VERIFIED, https://c2sp.org/age
- CryptoKit `XWingMLKEM768X25519` is available from macOS 26.0 and implements draft-connolly-cfrg-xwing-kem-06, a different draft from the one age pins. VERIFIED, https://developer.apple.com/tutorials/data/documentation/cryptokit/xwingmlkem768x25519.json. Byte compatibility with age: UNVERIFIED and not relied on.
- X-Wing is still an Internet-Draft (draft-connolly-cfrg-xwing-kem-11, September 2026); no RFC found. VERIFIED by search, https://datatracker.ietf.org/doc/draft-connolly-cfrg-xwing-kem/
- age passphrase files: the author describes only a "sender authentication expectation" in the passphrase UX, not a guarantee. VERIFIED, https://words.filippo.io/age-authentication/
- CryptoKit has no Argon2 (only HKDF as a KDF). VERIFIED by search of Apple's CryptoKit documentation index, medium confidence (absence), https://developer.apple.com/documentation/cryptokit
- libsodium's Argon2id salt is fixed at 16 bytes (`crypto_pwhash_argon2id_SALTBYTES 16U`) with no length parameter, so it cannot take Bitwarden's 32-byte SHA-256 salt. VERIFIED, https://raw.githubusercontent.com/jedisct1/libsodium/master/src/libsodium/include/sodium/crypto_pwhash_argon2id.h
- The Argon2 reference implementation takes `saltlen` (minimum 8), defines `ARGON2_VERSION_13 = 0x13`, and is dual-licensed CC0 1.0 or Apache-2.0. VERIFIED, https://raw.githubusercontent.com/P-H-C/phc-winner-argon2/master/include/argon2.h

Still UNVERIFIED and load-bearing (each has a spike): SQLCipher 4.21 plaintext journal spill; cross-account writes to cloud folders; iCloud upload-status semantics; Dropbox upload status; age CLI reading the identity from standard input or a descriptor; passkey `keyValue` encoding; Time Machine exclusion of the core's directory; `fullfsync` latency per request.

## 6. Recommendation

**Storage: S-C, SQLCipher 4.21.x plus one ChaCha20-Poly1305 seal per value version. Backup: B-1, an age file to a hybrid post-quantum recipient derived from the recovery key, carrying a plain SQLite snapshot and an HMAC-authenticated manifest, written by a bundled reference age binary and placed in the cloud folder by the owner-session vault app. Log: a hash chain inside the encrypted database, anchored in every backup. Rollback: the log count, carried in authenticated backup file names and compared at every unlock.**

### 6.1 Key hierarchy

| Key | Origin | Held by | Purpose |
|---|---|---|---|
| Recovery key RK | 130 bits from the system CSPRNG at setup, rotation or re-issue | Paper only; in core memory only while being shown, typed back or used for restore | Root of all backup keys |
| Backup identity seed | HKDF-SHA256 Extract and Expand: IKM = RK as 17 bytes big-endian (top 6 bits zero), salt = fixed published constant `recovery-salt/v1` (final string fixed with the product name, OQ-13), info `backup-age-identity/v1`, 32 bytes | Never stored; derived at restore | age `AGE-SECRET-KEY-PQ-` identity |
| Backup recipient | Computed from the seed at setup | Core database only (secret; never in file names, logs or the app) | age encryption target |
| Backup auth key K_auth | Same HKDF, info `backup-auth/v1`, 32 bytes | Core database | Manifest HMAC, verifiable on a new Mac from the recovery key alone |
| Reserved label | Same HKDF, info `break-glass-wrap/v1` | Not used in v1 | Reserved for F1 if E-2's recovery-key break-glass unlock is adopted |
| Name key K_name | 256 bits from the CSPRNG at setup and at every PD-19 rotation; retired keys kept in a list | Core database (so it travels inside every backup and survives re-issue) | File-name tags (section 6.5). An HMAC key only: it decrypts nothing, so keeping retired ones costs nothing and lets the vault recognise its own old files |
| Master key MK | 256 bits from the CSPRNG | Custody per F1 | Root of local keys |
| Database key K_db | HKDF-SHA256(IKM = MK, salt = vault id, info `sqlcipher-key/v1`), 32 bytes, passed to SQLCipher as a raw key | Core memory after unlock | SQLCipher page encryption |
| Value key K_val | HKDF-SHA256(MK, salt = vault id, info `item-payload/v1`), 32 bytes | Core memory after unlock; also inside each backup manifest | Per-version value seal |

Decoding the typed key: uppercase, map O to 0 and I, L to 1, remove hyphens and spaces, reject any other character (including U), require exactly 26 symbols, convert to the same 17 bytes, and reject a value whose top 6 bits are not zero. No check character (R5 R5; PD-20 is silent on this, R5 8.3 C10). All derivations, encodings and labels are published in a format document with test vectors (R6 R-1), so an owner can derive the age identity with a short published script and run stock `age -d` without this product.

### 6.2 At-rest storage

- **Engine:** SQLCipher Community Edition 4.21.x (BSD-style licence, R5 F4), Common Crypto provider (no OpenSSL), compiled from pinned source with `SQLITE_TEMP_STORE=3`, statically linked into the core. Apple's system SQLite is not used by vault code.
- **Settings at open:** raw key `x'...'` (no password KDF), `journal_mode=WAL`, `synchronous=FULL`, `fullfsync=ON`, `secure_delete=ON` (so owner-cleared versions do not linger in free pages), `foreign_keys=ON`, `cipher_memory_security=ON` unless SP-3 shows an unacceptable cost.
- **Why 4.21 and not 5.0:** 5.0.0 is a release candidate that Zetetic says is not for production. Pinning 4.21 is conditional on SP-2 finding no plaintext spill. The move to 5.x after its final release is a `sqlcipher_export` into a new file under 5.x settings, and the backup format does not depend on SQLCipher at all, so the choice is reversible.
- **Value layer:** every item version has one sealed payload holding all its sensitive fields (password, username, authenticator seed, passkey private key, SSH private key, API key, card fields, note body, custom fields). Seal = CryptoKit `ChaChaPoly` with a random 12-byte nonce; stored as format byte `0x01`, nonce, ciphertext, 16-byte tag. AAD = `item-payload/v1` followed by vault id, item id and version id (16 bytes each). Each payload is sealed once per key, so nonce collisions are negligible (R5 F7). Plaintext exists only in core memory at the moment of use. The payload's internal field encoding is a length-prefixed list published with test vectors.
- **Why the second layer is worth its cost:** the core answers agent lookups all day (PD-10) and writes an export for every backup. With SQLCipher alone, every value is plaintext in the page cache and in each in-memory export. With the layer, a query bug, a log bug, the backup export buffer, and any SQLCipher spill hold metadata but no values. It reuses CryptoKit, adds no dependency, and does not change the file format SQLCipher sees.
- **Location:** a directory owned by the vault account, mode 0700, path set by the install fork. Excluded from Time Machine (`tmutil addexclusion` on the directory, and `isExcludedFromBackupKey` re-set after every open). Reason: an excluded database cannot be revived by a Time Machine or Migration Assistant restore, so those cases become a normal recovery from the vault's own backup (PD-19). This is hygiene, not a control; section 6.5 is the backstop.
- **Log before act:** a Free use, a hand-over or a fill commits its log entry durably before the result is released to the agent. A crash can lose a use that did not happen, never a use that did. SP-3 measures the cost of one `F_FULLFSYNC` per request; if it fails the budget, entries are group-committed within a few milliseconds, still before release.

### 6.3 Data model (entities, not schemas)

| Entity | Key contents | Notes |
|---|---|---|
| Vault | vault id (random 128-bit), schema version, key epoch, owner uid, approval public key and app signing requirement (from F1 and F3), minimum accepted app and core version (R6 R-6), backup recipient, K_auth, current and retired K_name, backup places, vault-wide agent write limit (PD-21; number from the threat model) | One row per vault. Vault id is in every derivation and AAD so a second vault (NFR-06) never shares keys. |
| Item | item id, type (website login, passkey, API key, SSH key, card, note, identity), name (agent-readable; PD-10), guard level (Free, Ask, Never), hand-over switch, current version id, created by, status (active, or pending owner confirmation for an agent-supplied place) | Guard level and hand-over are owner-only (PD-08). Changes to them are log entries with old and new values. |
| Item version | version id, item id, per-item version number, created at, origin (owner, agent-typed, vault-generated, import), creating session, sealed payload, agent-exposed flag and the log entry that set it, cleared at | Append-only. The "agent can see this" label of an item is the exposed flag of its current version (PD-09): a hand-over, fill or agent-typed value sets it; a new vault-generated version starts clear. Clearing (owner, Touch ID) removes the payload and keeps the row as a tombstone. |
| Place of use | place id, item id, kind (exact API host per C-4, website site, SSH host plus recorded server key fingerprint), value, status (owner-set, agent-supplied pending, approved), approving log entry | Queried by the agent lookup path (PD-10, FR-07). |
| Session | session id, agent program identity as verified (signing identity or path, team id), pid and start time, parent chain summary, audit session id, started, ended | Per PD-03 and R1. Persisted so log entries can refer to it. |
| Approval | approval id, session, item, kind (use, hand-over, agent-typed change, place confirmation, owner action), vault-written request text hash, Secure Enclave signature, given at, expires at (given plus one hour, PD-02), ended at | Recorded for the log. Live approval state is in memory only: a core restart locks the vault (PD-04) and every approval must be given again. |
| Popup queue | request id, session, item, shown at, deadline | In memory only (C-2, C-3). |
| Cut-off state | consecutive no-yes count, cut-off active, sessions that asked | **Persisted.** If it lived in memory, a crash of the core would lift a cut-off without the owner (PD-07). |
| Log entry | sequence number, time, actor (session, owner, vault, import), event type, item, version, place, outcome and refusal reason code, approval reference, agent's stated reason (bounded length, marked untrusted), previous hash, entry hash | Append-only, never holds a value (section 6.4). |
| Backup record | name, log count, epoch, ciphertext SHA-256, size, written at, destinations acknowledged by the app, upload confirmed at, restore-tested at | Drives the PD-18 warnings and retention. |
| Settings | owner-only rules not covered above | Stored in the database where agents cannot write (PD-06). |

### 6.4 Audit log

- **Structure:** an append-only table in the encrypted database. Entry hash = SHA-256 over the domain label `log-entry/v1`, the previous entry hash, and a fixed, length-prefixed encoding of the entry's fields (published with test vectors). Entries never contain secret values. The agent's stated reason is stored as untrusted text with a length cap.
- **Anchors:** every backup manifest records the log count and head hash, authenticated by K_auth. The log count also appears in the authenticated backup file name (section 6.5).
- **Checks:** at each unlock the core walks the chain in the background from the start (linear time is fine for one user; R5 R9) and shows the result in the vault window. At every restore the restored chain must reach exactly the manifest's head. The owner can run "check log against backups" by typing the recovery key; the core then compares the live chain with the heads in every backup it can read.
- **Locked period:** refusals while locked (PD-04) are held in a bounded memory buffer with a dropped-entry counter and appended at unlock. Stated limit: they are lost if the core restarts again before unlock.
- **What it proves:** (1) entries 1 to n, where n is the count in a backup the checker holds, were not changed, removed or reordered afterwards, because any such edit breaks the match with that backup's authenticated head; (2) the live log was not truncated below a count recorded in a surviving backup; (3) accidental corruption and naive edits made without recomputing the chain are visible at every unlock.
- **What it does not prove:** anything about entries after the newest surviving backup; anything against someone who holds the database key (root, the vault account, or a compromised core) for entries they write or rewrite before the next backup; anything against someone with the recovery key, who can forge backups; completeness (events that never reached the vault, or that a compromised core omitted); the truth of agent-supplied text. Agent identity is only as good as PD-03 attribution. These limits are what the product may say about the log (NFR-08).
- **Rejected:** a Secure Enclave-signed checkpoint (the signer would have to live in the owner-session app and sign only while he is logged in; the authenticated manifest already carries the head; R5 8.3 C8); a Merkle tree (no third-party auditor; linear verification is cheap; R5 R9); a software signing key in the same database (adds nothing).

### 6.5 Rollback detection

- **The anchor is the log count.** Every change and every use appends an entry, so the count only rises. It survives rotation (the restored log continues).
- **Authenticated file names:** `<vault id short>-e<epoch>-<log count>-<UTC time>-<tag>.age`, where tag = first 16 bytes of HMAC-SHA256(K_name, `backup-name/v1` followed by vault id, epoch, log count, time), hex encoded. The core can verify a name without decrypting the file, which it cannot do because it holds only the recipient. K_name is a random key stored in the database rather than derived from the recovery key, so it survives re-issue (PD-20) and a database that predates a re-issue can still verify the newer names. Retired name keys from earlier rotations stay in the database, so the vault recognises its own old-epoch files on copy 1 and on copy 2 whenever that drive is mounted. Contents are authenticated separately by the manifest HMAC at restore. File names reveal backup count and timing to anyone who can list the folder; accepted.
- **At every unlock** (the owner is present, PD-04) the core asks the app for the names in copy 1 and, if mounted, copy 2, and checks each tag against the current and retired name keys:
  - A valid name with a higher log count or a higher epoch than the live database: the live database is older than a backup it wrote. Typical causes are a revived Time Machine copy or a restored old disk. Agent requests stay refused with "vault locked" until the owner, in the vault window with Touch ID, either restores the newer backup (recovery key needed) or accepts the older vault. Both choices are logged.
  - A name with this vault id and a higher epoch whose tag does not verify (it was written after a PD-19 rotation this database never saw): shown as an unauthenticated warning, "a newer vault may exist", with the same two choices. This is the only unauthenticated signal in the scheme, and it can be forged by anyone who can write the folder; it never deletes or restores anything by itself.
  - The newest valid name is older than the last backup the core recorded writing: newer backups are missing (R5 8.3 C5). The window warns and the core writes a new backup at once.
  - Files whose tags verify under no known name key are reported and never deleted or restored automatically.
- **Restore on a new Mac has no anchor.** The window shows the newest candidate's date, log count and epoch, compares with copy 2 if plugged in, and the owner confirms. Stated limit (R5 risk 5).
- **No hardware monotonic counter:** no public macOS API for one was found (UNVERIFIED as an absence). Root or the vault account can still roll the database back together with its keys; that is outside the PD-26 boundary (R5 8.3 C6) and is a stated limit.

### 6.6 Backup format and writing

- **Container:** an age v1 file encrypted to the vault's secret `mlkem768x25519` recipient (one recipient only). Plaintext inside age is a ustar archive with exactly three members in this order: `manifest.json`, `manifest.hmac` (hex HMAC-SHA256 with K_auth over the exact bytes of `manifest.json`, domain label `backup-manifest/v1`), `vault.sqlite`. With stock tools: `age -d -i identity.txt file.age | tar -x`, then open `vault.sqlite` with `sqlite3` and decrypt payloads with the published record format and the K_val in the manifest.
- **Manifest:** format version, vault id, epoch, log count, log head hash, UTC time, schema version, SQLite and SQLCipher versions, SHA-256 of `vault.sqlite`, K_val.
- **No compression.** Agents can put chosen text in the log (stated reasons, names of secrets they add) and can watch backup sizes in the folder, which is the setting for a compression length oracle. Values are sealed, so the exposure would be metadata, but the safe default is no compression. Revisit only if SP-3 sizes demand it.
- **Why the hybrid recipient (the justification the brief asks for):** (1) the format's author has deprecated X25519 keys, says they are no longer adequate, and says future age versions will block encrypting to them; (2) the same author says the scrypt recipient is not recommended for automated systems; (3) backups sit with a cloud provider for years, which is the harvest-now-decrypt-later case; (4) the hybrid is never weaker classically than X25519, so the draft dependency is a format-stability risk, not a security risk; (5) the age v1 spec freezes the construction at draft-03 and stock age 1.3 or later reads it; (6) 30-day retention means a future change of recipient type costs one retention cycle. The quantum strength is capped by the 130-bit recovery key (about 65 bits of Grover work, judged impractical; R5 R6), and this is stated.
- **Implementation:** a pinned, vendored reference age (Go) binary, built in CI, signed with the vault's Developer ID and hardened runtime, installed inside the root-owned bundle (C-6). The core runs it as a child process under the vault account: plaintext on standard input, ciphertext to a core-owned temporary file. For restore the identity goes over a pipe or inherited descriptor, never a file (SP-6). CryptoKit cannot do this on the macOS 15 floor (X-Wing needs macOS 26 and follows a different draft), and a Swift port would mean hand-written STREAM nonce and counter code, which R5 R4 forbids. This adds Go to the build toolchain under R6 R-8 controls.
- **Who writes backups:** the core builds and encrypts every backup; the owner-session vault app only moves ciphertext and deletes files. The core passes a read-only file descriptor of the finished ciphertext over its authenticated XPC connection; the app copies it to a temporary name in the chosen folder, flushes, then moves it to the final name with a coordinated write, never editing a file in place. The app also writes copy 2 when the designated drive (volume identifier recorded at setup) is mounted. The app is already required (Touch ID and the Secure Enclave run only in the owner's session, TN3137), so no new helper is added. The core trusts the app for nothing but availability: it records acknowledgements and warns (PD-18) when copy 1 has not been acknowledged within a set time or copy 2 is over 7 days old. A tricked agent can kill the app, delete files, or fill the cloud quota; only copy 2 survives a hostile program (PD-18 stated limit).
- **Export step:** inside a read transaction, `ATTACH ':memory:' AS plain KEY ''`, `sqlcipher_export('plain')`, `sqlite3_serialize` of `plain`. Never attach a file path (R5 8.3 C7). The export contains metadata and sealed payloads, no plaintext values.
- **Cadence:** a change to items, versions, places of use or settings schedules a backup within 60 seconds, coalescing further changes in that window. Log-only appends ride along with the next backup, or trigger one at most once an hour. Founder item 2.
- **Upload check:** iCloud: report "uploaded" only from `ubiquitousItemIsUploadedKey` once SP-5 confirms its meaning. Dropbox: report "written, upload not confirmable" unless SP-5 finds the same key works through File Provider. Founder item 1.
- **Retention (PD-18):** among valid files of the current epoch, keep the newest two, plus the last backup of each of the previous 30 local calendar days; the app deletes the rest when the core tells it to. Files of an older epoch (recognised by the current or a retired name key) are deleted by the rotation and re-issue flows, and again whenever copy 2 is mounted. Files that verify under no known name key are never touched.
- **Reading from cloud folders:** before reading, check the downloading status and call `startDownloadingUbiquitousItem` with a bounded wait; treat conflict copies as separate candidates (R5 R7).

### 6.7 Setup, restore and key rotation

- **Setup (PD-14 step 4, FR-36):** the core generates RK and vault id, derives the identity, recipient and K_auth, and sends RK to the app over XPC for display only. The owner picks the folder. The core writes backup 1 through the app. The owner types RK back into the app's secure field; the app sends it to the core. The core checks that the typed key derives the same recipient, has the app read backup 1 back from the folder, decrypts it, verifies `manifest.hmac` before parsing anything else, checks the SQLite hash, `PRAGMA integrity_check` and the log head, then shows "restore verified" in the vault window and wipes RK and the identity from memory.
- **Restore on a new Mac (FR-37, PD-19):** the owner points the app at the folder; the app lists candidates (newest by valid tag, conflict copies included) and fetches evicted files. The owner types RK. The core decrypts in memory, verifies the HMAC first, then the payload hash, integrity check, log chain to the manifest head, and schema version, and shows date, log count and epoch for the owner to confirm. Touch ID enrollment and new approval keys follow (F1, F3).
- **Rotation after every recovery (PD-19):** new MK (so new K_db and K_val, under F1 custody), new K_name (the restored one moves to the retired list), new SQLCipher file built from the restored snapshot with every payload resealed under the new K_val and its AAD, log continued with a "restored from backup" entry, epoch increased, new RK shown and typed back, new recipient and K_auth, new backup written and test-restored, then old-epoch files the app can reach are deleted. The old database or snapshot is discarded only after the new backup passes. Cost: one open and one seal per version, seconds at single-user scale (SP-7 measures). Stated limit: the old key still opens any old backup that survives.
- **Re-issue on a working Mac (PD-20, Touch ID):** new RK, identity, recipient and K_auth; MK and K_name unchanged; epoch increased; new backup written and verified with the typed-back key; old-epoch files the app can reach deleted, and old-epoch files on copy 2 deleted the next time that drive is mounted. The owner is told that a drive never mounted again, and any copy outside the vault's reach, stays readable with the old key. Founder item 4.

### 6.8 Bitwarden import (PD-16)

- **Entry point:** the vault window only. The app reads the file the owner chose and streams its bytes to the core; the passphrase is typed into the app's secure field. No agent API reaches import. All decryption runs in core memory and nothing decrypted is written to disk.
- **Accept** only JSON with `encrypted: true` and `passwordProtected: true`. Refuse plain JSON, CSV and the account-restricted variant, each with its own message telling the owner to choose "password protected" (R5 F3). Cap the file size and JSON nesting depth before parsing.
- **Bounds checked before any allocation:** `kdfType` 0 or 1 only. PBKDF2 iterations 5,000 to 2,000,000 (Bitwarden importer floor and account ceiling). Argon2id iterations 2 to 10, memory 16 to 1,024 MiB, parallelism 1 to 16. Anything outside is refused (R5 F2, 8.2 item 6). Warn when PBKDF2 is below 600,000 or Argon2id is below Bitwarden's defaults (32 MiB, 6 iterations, 4 threads), noting the passphrase the vault generated (seven EFF long-list words, about 90 bits; R5 R10) is the main protection.
- **Key derivation (R5 8.2 items 1, 2):**
  - `kdfType` 0: PBKDF2-HMAC-SHA256, password = UTF-8 passphrase, salt = UTF-8 bytes of the base64 salt string exactly as stored (not decoded), iterations = `kdfIterations`, 32-byte output. CommonCrypto `CCKeyDerivationPBKDF`.
  - `kdfType` 1: Argon2id version 0x13, password = UTF-8 passphrase, salt = SHA-256 of the UTF-8 bytes of the base64 salt string (32 bytes), t = `kdfIterations`, m = `kdfMemory` times 1024 KiB, p = `kdfParallelism`, 32-byte output. Library: the Argon2 reference implementation (CC0 or Apache-2.0, takes `saltlen`). libsodium is ruled out because its Argon2id salt is fixed at 16 bytes. CryptoKit has no Argon2.
  - Stretch: HKDF-Expand only (no Extract), SHA-256, PRK = the 32-byte output, info `enc` gives the 32-byte encryption key, info `mac` gives the 32-byte MAC key.
- **Decryption:** parse each EncString `2.<iv>|<ct>|<mac>`; compute HMAC-SHA256(mac key, iv followed by ciphertext, no length prefixes) and compare in constant time before decrypting; then AES-256-CBC with PKCS#7 (CommonCrypto). Decrypt `encKeyValidation_DO_NOT_EDIT` first; a failure means a wrong passphrase. Then decrypt `data`.
- **Rate limiting and resources:** one derivation at a time; after each wrong passphrase a growing pause (for example 1, 2, 4 seconds, capped at one minute) to absorb typos and stop a driven window from looping 1 GiB allocations; refuse to start an Argon2 derivation when the core cannot reserve the declared memory. This adds no resistance to guessing, because anyone with a copy of the file guesses offline (PD-16 stated limit), and the design claims none.
- **Mapping:** logins with username, password and authenticator seed into one sealed payload at Ask; passkeys as P-256 software keys at Ask (`keyValue` encoding to confirm in SP-8); SSH-key items as agent-usable SSH keys at Ask (PD-12); cards, notes and identities at Never with every field (PD-12); custom fields owner-only; Bitwarden password history kept as owner-only fields in the payload. The whole import is one transaction with one log entry per item, followed by a backup.

### 6.9 Reasons for rejecting each alternative

- **S-A (SQLCipher only):** leaves every value in plaintext in the page cache and in each per-minute backup export, so one query or export bug, or one SQLCipher spill, exposes values. The value layer removes that for one small, dependency-free record format.
- **S-B (plain SQLite plus per-record AEAD):** to keep Never-secret names and places out of files and Time Machine copies (PD-10), every field would need sealing plus keyed indexes, which is more of our own crypto than one maintained dependency. With metadata left plain it fails PD-10's intent.
- **S-D (single file):** PD-21 keeps every version forever, so rewriting a growing file on every change is the wrong shape (R5 R1).
- **S-E (file per item):** no atomic multi-item update and leaks counts (R5 R1).
- **S-F (keychain):** the only keychain the core can use is on Apple's deprecation path, and it has no versions or log.
- **B-2 (age X25519):** deprecated by the format's author, to be blocked for encryption in future age versions, and exposed to harvest-now-decrypt-later for years-long cloud copies of SSH keys and passkeys.
- **B-3 (age scrypt with a derived passphrase):** draft-free and quantum-resistant, but the format's author advises against it for automated systems, and the core would hold a key that opens every surviving backup, including versions the owner has cleared. Kept as the fallback only if the hybrid recipient itself fails SP-6.
- **B-4 (own envelope):** a home-made container, against the "no custom cryptography" rule and R6 R-3, and readable only by our tool.
- **B-5 (SQLCipher file copy):** ties every backup to one SQLCipher major version and to the live key, which PD-19 rotation replaces (R5 R6).

## 7. Consequences and accepted compromises

- **Two cryptographic code dependencies plus one tool:** SQLCipher (C, BSD-style), the Argon2 reference implementation (C, CC0 or Apache-2.0), and the age binary (Go, BSD-3-Clause, VERIFIED at https://github.com/FiloSottile/age/blob/main/LICENSE). Each goes on the R6 R-8 allowlist with a named owner and a pinned revision. The core is no longer "Apple frameworks only".
- **Go in the build.** If the language fork picks a Rust core, use the `rage` library instead of a subprocess (its post-quantum support from v0.13.0 is UNVERIFIED, R5 8.2 item 32) and keep the same file format.
- **The whole vault metadata is plaintext in core memory during each export,** and the value key travels inside every backup. Both are bounded by the core's own memory protection and the backup's age encryption.
- **Backup size grows without bound** with versions and log (no automatic pruning by PD-06 and PD-21; no targets by A-17). SP-3 measures it; founder item 5.
- **Rollback is detected only while a newer authenticated backup name is visible.** A new Mac cannot tell that a backup is stale; root or the vault account can roll back silently.
- **The log is tamper-evident only up to the newest surviving backup,** and only against people without the database key or the recovery key.
- **Refusals during a locked period can be lost** if the core restarts again before unlock.
- **Backup availability depends on the owner-session app and on folders an agent can modify.** Only copy 2 survives a hostile program.
- **The newest log entries (at most about an hour) and changes from the last minute can be lost with the Mac.**
- **Upload to Dropbox cannot be confirmed** on current evidence.
- **Excluding the database from Time Machine** means Time Machine and Migration Assistant never carry the vault; every move to a new Mac goes through the PD-19 recovery path, which rotates every key.
- **Every recovery reseals every version,** a one-off cost proportional to history size.

### 7.1 Founder-level items (raised, not decided here)

1. **PD-18 "checks it really leaves the Mac".** Not achievable for Dropbox on current evidence and only partly for iCloud. Recommendation: the vault window shows "uploaded" only where the system confirms it, and "written, upload not confirmable" otherwise; or copy 1 is limited to iCloud Drive. Decide after SP-5.
2. **PD-18 "rewritten after every change".** Recommendation: secret and rule changes are backed up within 60 seconds; log-only activity at most hourly. Consequence: up to about an hour of log entries and the last minute of changes can be lost with the Mac.
3. **PD-26 with PD-18.** The core cannot write the owner's cloud folders, so the owner-session app writes them and backups stop if it is not running. The vault warns; no design removes this while both decisions stand.
4. **PD-20 re-issue.** The vault deletes old backups it can reach, which also removes up to 30 days of backup history. Old copies on copy 2 are deleted the next time that drive is mounted; a drive never mounted again, and any copy outside the vault's reach, stays readable with the old key. Confirm this is the intended meaning of "replaces the backup key".
5. **Backup growth (PD-06, PD-21, A-17).** Nothing is pruned automatically, so backup size grows for ever. Recommendation: after SP-3, set a size alarm and offer an owner-only, Touch ID-gated log archive.
6. **Stale backup on a new Mac.** A restore cannot detect that the chosen backup is not the newest; the owner must check the date and count. Stated limit to add to the recovery documentation.

## 8. Spikes that must pass before build

| ID | Spike | Pass criteria |
|---|---|---|
| SP-1 | SQLCipher 4.21.x build into a Swift launchd daemon: Common Crypto provider, `SQLITE_TEMP_STORE=3`, static link | Inside the running daemon `PRAGMA cipher_version` and `cipher_provider` return SQLCipher and Common Crypto; `PRAGMA temp_store=FILE` has no effect; no system `libsqlite3` symbols resolve into vault code paths; a file opened without the key reads as random data |
| SP-2 | Plaintext spill and tamper scan | With canary values and canary names: large queries, `VACUUM`, transactions bigger than the page cache, the backup export, and `kill -9` at random points. Zero canary hits in the data directory, the vault account's temporary directories and `/private/var/folders`. A swapped page and a truncated file both fail to open. If any hit appears, move to SQLCipher 5.x final or block the build |
| SP-3 | Durability, latency and size | Thousands of random kills and simulated power loss during writes and exports: `integrity_check` passes, the log chain verifies, no acknowledged entry is lost. Record p50 and p95 for one Free-use log commit with `fullfsync` on the baseline Mac; pass if p95 fits the agent-surface latency budget (default 50 ms until that fork sets one), else group commit is adopted and re-measured. Record database and backup size for a simulated year of heavy use (for example 2,000 log entries a day) and the cost of `cipher_memory_security` |
| SP-4 | Cross-account backup writing | Confirm the core cannot write the iCloud Drive and Dropbox folders and the app can; file-descriptor passing over XPC works for 100 MB; record which TCC prompts appear and what an owner-account process can do to the app and the files |
| SP-5 | Upload status and eviction | iCloud: `ubiquitousItemIsUploadedKey` turns true only after the file is downloadable on a second device; eviction and `startDownloadingUbiquitousItem` recover the file within a bounded time. Dropbox: record whether the same keys work through File Provider. The result decides the PD-18 status wording |
| SP-6 | age hybrid end to end with the bundled binary | Test recovery key to seed to `AGE-SECRET-KEY-PQ-` identity to `age1pq` recipient matches pinned vectors; encrypt 100 MB from standard input; decrypt with stock age 1.4.x and with the published derivation script; the identity never touches disk (pipe or descriptor accepted by the CLI); a truncated, altered or wrongly addressed file fails; vectors committed and checked in CI. If the CLI cannot take an identity without a file, replace it with a small vendored Go wrapper around the `filippo.io/age` library that reads key material from a descriptor; the file format does not change. B-3 is the fallback only if the hybrid recipient itself fails (for example, stock age cannot decrypt the vectors) |
| SP-7 | Full setup, restore and rotation drill on a second Mac | Setup verifies backup 1 with the typed key; restore on a clean Mac yields identical values; every payload resealed under new keys; new backup restores; old-epoch files deleted; log chain continuous across the restore; a database older than a visible backup keeps the vault refusing agents until the owner chooses |
| SP-8 | Bitwarden import vectors | The sample in `libs/importer/src/importers/spec-data/bitwarden-json/password-protected.json.ts` and fresh PBKDF2 and Argon2id exports from Bitwarden Desktop decrypt; wrong passphrase is reported as such; out-of-range parameters are refused before allocation; a 1,024 MiB Argon2id derivation completes inside the daemon under its launchd limits; an imported passkey signs a WebAuthn assertion accepted by a test relying party |
| SP-9 | Time Machine exclusion | `tmutil isexcluded` reports the core directory excluded after install, update and database rewrite; a real Time Machine run contains no database file |
| SP-10 | CryptoKit vectors | `HKDF` matches RFC 5869 test vectors for Extract plus Expand and for Expand only (Bitwarden stretch); `ChaChaPoly` default nonce is 12 bytes; Crockford decoding matches the published vectors |
| SP-11 | Independent cryptographic review | A cryptographer outside the team reviews the key hierarchy, HKDF labels, value record format, K_name file-name tag, manifest HMAC and the age usage, with no blocking findings open |

## 9. Revisit conditions

- SQLCipher 5.0 reaches a final release, or SP-2 finds a plaintext spill in 4.21: plan the move to 5.x.
- age changes or retires the `mlkem768x25519` stanza, or the HPKE post-quantum work becomes an RFC with a different construction: switch the recipient type; old files expire within 30 days.
- The macOS floor rises to 26 and a maintained Swift age implementation exists, or the core moves to Rust: replace the bundled Go binary.
- SP-3 shows backups too large or too frequent for the owner's cloud quota or network: consider an owner-approved, Touch ID-gated log archive (PD-06 allows clearing with Touch ID), and only then compression of the log segment.
- SP-4 shows the core can write the cloud folders itself: reconsider whether the app should move files.
- SP-5 shows upload status is unreliable for iCloud as well: escalate PD-18 wording again.
- F1 adopts E-2's break-glass unlock: activate the reserved `break-glass-wrap/v1` label.
- Teams or multiple users are scheduled (NFR-06): one database per vault id, shared nothing.
- A public monotonic-counter or sealed-storage API appears that the core can use: anchor rollback detection in hardware.
- Owners report that losing locked-period refusals matters: add sealed, append-only pre-unlock log records.

## 10 Red-team review (2026-12-06)

Reviewer: independent red team, design phase only. Method: read sections 1 to 9, F1 sections 6 and 7, R5 section 8, PRD section 0 and sections 7, 8 and 11, and the CTO worklog; re-checked key claims with fresh fetches on 2026-12-07. Nothing was built or run. Labels follow the convention at the top of this document. Verdict strings: "recommendation survives", "must change", "must add mitigation".

### 10.1 Fresh checks made in this review

- age CLI reads an identity from standard input: the age manual says `-i` accepts "`-`", "causing one of the options above to be read from standard input", and that the input argument must then be given as a path. VERIFIED, https://github.com/FiloSottile/age/blob/main/doc/age.1.ronn. This resolves the section 5 UNVERIFIED item "age CLI reading the identity from standard input" (ciphertext from a file path, identity on standard input). Descriptor paths such as `/dev/fd/3` are still UNVERIFIED.
- age `mlkem768x25519` stanza: two arguments (the fixed type string and the encapsulated key) and a body (the HPKE ciphertext); the recipient public key is not a stanza field; a header holds "one or more recipient stanzas". VERIFIED, https://c2sp.org/age.
- SQLCipher: 4.21.0 and 5.0.0-rc posted 2026-12-01; 5.0.0-rc "should only be used for testing at this time, not in production"; 5.0.0-beta.1 (2026-10-22) says "Journal spill behavior is now locked down to prevent plaintext writes", which implies a plaintext spill path existed before 5.x. VERIFIED, https://www.zetetic.net/blog.
- SQLCipher runtime guard: Zetetic's guidance is that a build which links system SQLite first runs without encrypting, and that `PRAGMA cipher_version` returns an empty result when SQLCipher is not the loaded library. VERIFIED as vendor forum guidance (Xcode 8 and 9 era, possibly dated), https://discuss.zetetic.net/t/important-advisory-sqlcipher-with-xcode-8-and-new-sdks/1688.
- iCloud free tier is 5 GB; paid tiers start at 50 GB. VERIFIED, https://support.apple.com/en-us/108047.
- Time Machine local snapshots are whole-volume APFS snapshots and include items on the exclusion list; Apple removes them after 24 hours or under space pressure. Secondary source (Eclectic Light), https://eclecticlight.co/2025/05/02/what-isnt-backed-up/; Apple's guide for the 24-hour rule, https://support.apple.com/guide/mac-help/about-time-machine-local-snapshots-mh35933/15.0/mac/15.0. Treated as likely, not VERIFIED from Apple for the exclusion detail.
- `F_FULLFSYNC` cost on internal Apple SSDs: one forum report of about 58 flushes per second (roughly 17 ms each) on an M1-era internal drive. UNVERIFIED (forum figure, 2022, method unclear), https://mjtsai.com/blog/2022/02/17/apple-ssd-benchmarks-and-f_fullsync.

### 10.2 Challenges

#### RT-1 (high). Agents can grow the log, and therefore every backup, without limit

- **Attack.** A tricked agent, running as the owner, sends refusal-producing requests in a loop: unknown places, Never places, wrong places. PD-07 says these are "logged, not counted", so no popup appears and no cut-off ever stops them. PD-21's vault-wide limit covers versions, not log entries. PD-06 forbids automatic log pruning. Honest heavy use has the same shape: every request made through the middleman with a Free API key is one logged use, and a coding agent can make thousands of API calls an hour.
- **Consequences.** (1) The vault account's data directory grows on the system volume with no ceiling. (2) Every backup carries the whole vault, and retention keeps up to 32 copies (newest two plus 30 dailies) on copy 1; at a few hundred MB per backup that passes iCloud's free 5 GB (VERIFIED) within months, after which copy 1 "cannot be written" and the only off-Mac copy goes stale. (3) The export runs `ATTACH ':memory:'`, `sqlcipher_export` and `sqlite3_serialize` in core memory, so peak memory is a multiple of the database size on every backup. (4) With one `F_FULLFSYNC` per committed entry, a flooding agent queues ahead of every other agent's Free uses; at the UNVERIFIED figure of about 17 ms per flush the vault serves roughly 58 durable commits per second in total. (5) While locked, the same flood fills the bounded memory buffer, so real locked-period entries are dropped (section 6.4).
- **Evidence and contradictions.** SP-3's sizing load of "2,000 log entries a day" is an assumption, not evidence, and one agent loop can exceed it in minutes. Section 6.9 rejects S-D because "rewriting a growing file on every change is the wrong shape", yet section 6.6 does the same thing to the backup: a full rewrite and upload of the growing vault on every change. A-17 forbids invented size targets; that rules out a target, not an analysis of worst-case growth.
- **Required mitigation.** (a) Repeated identical refusals (same session, same reason code, same place, inside a short window) become one counted summary entry, still hash-chained, still recording the truth. (b) Group commit is the default for refusals and log-only entries, not a fallback; uses that release a value or a signature stay log-before-act. (c) The log is stored in closed, immutable segments (for example monthly). A closed segment is written once as its own age file, kept for as long as any retained snapshot refers to it, and never rewritten, so each backup uploads only the live state plus the open segment. This is still the full log with nothing pruned, so PD-06 holds. Each manifest lists the SHA-256 of every closed segment it depends on; a missing or altered segment at restore produces a flagged log gap in the vault window, never a failed restore of values, because an agent can delete old segment files in copy 1. (d) A size alarm in the vault window, plus a per-backup size figure in the backup record. (e) SP-3 adds a hostile load (a refusal loop and a proxied-API loop at the highest rate the agent surface allows) and passes only if a year of that load fits the 5 GB iCloud tier with 30-day retention, or the founder accepts a paid tier.
- **Verdict:** must add mitigation. (a) needs a founder reading of FR-31 (see 10.4).

#### RT-2 (high). Re-issue (PD-20) does not retire the old recovery key's power

- **Attack.** The owner loses the paper key and re-issues it with Touch ID. Section 6.7 keeps MK and K_name unchanged and replaces only RK, the identity, the recipient and K_auth. Every pre-re-issue backup still contains K_name (it lives in the database) and K_val (it lives in the manifest). Whoever finds the lost key and has any old backup (agents can copy copy 1; cloud breaches keep copies) therefore holds: (1) the current K_val, so any later leak of sealed payload bytes is readable; (2) the current K_name, so they can mint file names that verify as current-epoch backups with a higher log count. A junk file under such a name triggers the authenticated "live database is older" branch in section 6.5. Agents are then refused until the owner acts, and the vault offers "restore the newer backup", which needs the recovery key. That is an attacker-induced reason to type the key, and F1 6.3 calls routine recovery-key typing the largest exposure in the design.
- **Seam with F1.** F1 6.1 keeps `slot_r.bin` (the VMK sealed under HKDF of the recovery key, label `vault/slot-R/v1`) in the core directory in every option, and F1 6.6 says the recovery key "opens slot R in every cloud backup". F5's backups contain no slot R, and F5 marks `break-glass-wrap/v1` as unused in v1. Neither document says that re-issue reseals slot R. If slot R is not resealed while MK stays unchanged, the found key plus read access to the vault account's files (root, or a stolen Mac with the volume unlocked) opens the live vault, which breaks F1 6.7's claim that a read-only root process "gets nothing usable".
- **Required change.** Re-issue runs the same rotation as PD-19 recovery: new MK (so new K_db and K_val, with every payload resealed), new K_name (old one moved to the retired list), slot R resealed under the new key, epoch raised. Section 6.7 already costs this at "seconds at single-user scale". F1 and F5 must use one published registry of HKDF salts and labels, and one statement of where slot R lives and what the recovery key opens.
- **Verdict:** must change.

#### RT-3 (high). The unauthenticated "a newer vault may exist" signal is an agent lever

- **Attack.** The vault id prefix is in every backup file name, so any agent can create `<vault id short>-e<epoch+1>-...-<junk tag>.age` in copy 1. Section 6.5 then shows "a newer vault may exist" with "the same two choices" as the authenticated branch, which reads as keeping agents refused until the owner chooses. Result: (1) any agent can stop every Free use on demand (a denial of service PD-04 does not intend); (2) the vault itself presents the owner with a restore path that needs the recovery key, on a Mac where an agent may capture keystrokes (F1 6.6 cites support article 149699 for that capability).
- **Required change.** Drop the unauthenticated branch as a blocking or restore-offering state. Replace it with an authenticated supersession marker: when rotation or re-issue raises the epoch, the vault writes a small marker file in each destination, named and tagged under the retired K_name, saying "epoch e superseded by e+1 at log count n". A revived older database still holds the retired key, so it can verify the marker. Any untagged newer-looking file is listed as "unrecognised file" with no action attached. The vault never offers the recovery-key path from a signal it cannot authenticate; restore stays owner-initiated from the vault window.
- **Verdict:** must change.

#### RT-4 (high). Backup size reveals whether a place holds a Never secret (PD-10)

- **Attack.** PD-10 says Never secrets are invisible "on every path" and the answer must equal an empty place, while FR-31 says the log records the truth. The log entry for a refused request on a Never secret carries an item id, a version and a place id; the entry for an empty place carries nulls. SQLite stores nulls in zero bytes and 16-byte blobs in 16, so the two entries differ by tens of bytes. An agent sends a few hundred requests for place X, then the same number for a place it knows is empty, and compares the sizes of the next backups in the cloud folder, which it can list. Refusals are uncounted and popup-free (PD-07), so the probe is free. Turning off compression (section 6.6) does not help, because this is a raw length difference, not a compression oracle. Any other outcome-dependent side effect (an extra entry, an earlier backup, a different file-name log count) is the same channel.
- **Required mitigation.** (a) Refusal entries use one fixed-length encoding whatever the outcome. SQLite stores integers at variable width (0 and 1 take no payload bytes, larger values take more), so reason codes differ in length too. Every outcome-dependent field (item, version, place, reason code) is therefore a fixed-width blob, zero-filled when empty, so a Never refusal and an empty-place refusal produce identical row lengths and identical entry counts. Zero-filled fixed-width blobs are the simpler choice; SQLCipher already encrypts them at rest, and a separate sealed field adds nothing here. (b) Every outcome of a lookup has identical side effects on backup scheduling and the log count. (c) The serialized snapshot is padded to a size bucket (for example the next MiB) before encryption, as defence in depth against channels not yet found. (d) SP-2 adds a test: probes of a Never place and an empty place yield byte-identical database growth.
- **Verdict:** must add mitigation. Without it, the recommendation breaks a founder decision.

#### RT-5 (high). A file name can be valid while the content is an older backup

- **Attack.** The agent can read and write copy 1. It copies the content of an older genuine backup over the newest file, keeping the newest file's valid name, or deletes the newest file's content and renames an old file to the newest name. The unlock check in section 6.5 looks only at names, so it reports nothing missing; the C5 rollback mitigation is bypassed. At restore the candidate list is "newest by valid tag", so the owner is offered the newest name with old content. Section 6.7 checks the manifest HMAC, payload hash, integrity, chain and schema, but never says the manifest's epoch, log count and time must equal the fields in the file name.
- **Required mitigation.** (a) The manifest carries the exact name fields (vault id, epoch, log count, time) and restore rejects a file whose manifest disagrees with its name. (b) At every unlock, the app computes SHA-256 of the newest few files in each destination, and the core compares them with the ciphertext SHA-256 it recorded in the backup record. A mismatch is treated like a missing backup: warn, then write a fresh backup at once.
- **Verdict:** must add mitigation.

#### RT-6 (high). After re-issue, copy 2 is useless until it is next mounted

- **Scope.** After a PD-19 rotation the owner still holds the old key (he just typed it to restore), so copy 2 is stale, not dead. Only re-issue makes it unreadable.
- **Attack and failure.** After re-issue, every file on the unplugged drive is encrypted to the old key, which by definition the owner has lost. Copy 1 is the only usable backup, and an agent can delete it (PD-18 stated limit). PD-18's only hostile-program-proof copy therefore does not exist until the owner happens to mount the drive. The section 6.5 warning fires only once copy 2 is over 7 days old. Section 6.7 also says old-epoch files on copy 2 are deleted when the drive is mounted, without fixing the order of writing the new backup, verifying it, and deleting the old one. The wrong order leaves the drive with nothing.
- **Required mitigation.** The vault marks copy 2 stale immediately after any epoch change and asks the owner to mount it. On mount, the order is fixed: write the new backup, read it back, verify its hash, then delete the old-epoch files. Whether re-issue may finish without copy 2 mounted is a founder question (10.4).
- **Verdict:** must add mitigation.

#### RT-7 (medium). The log check proves less than section 6.4 implies and invites recovery-key typing

- K_auth sits in the core database, so anyone holding the database key (root, the vault account, a compromised core) can rewrite the whole chain and write new backups whose manifests carry the forged head. Only backups they cannot reach, in practice an unplugged copy 2, still contradict them. Section 6.4 states this limit, so the property claim survives. SQLCipher's page HMAC already rejects edits made without the key, so the "check at every unlock" mostly duplicates protection that exists already; it does catch software bugs.
- The only cross-check, "check log against backups", needs the owner to type the recovery key, which adds routine key typing (F1 6.3).
- **Mitigation.** Include the log head hash in the HMAC input of the file-name tag and in the visible name (truncated). The core can then check its chain against every visible backup name at each unlock without the recovery key. Keep the recovery-key check for restore only.
- **Verdict:** must add mitigation.

#### RT-8 (medium). The export buffer and the age child process see K_val

- Section 6.2 says the value layer means that "the backup export buffer" holds "metadata but no values". The manifest that goes into the same tar stream carries K_val, so the buffer and the age child process together hold every value. The claim is wrong as written (NFR-08).
- **Mitigation.** At setup, rotation and re-issue, while the recovery key is present, compute `Wrap(K_bk, K_val)` with ChaChaPoly, where K_bk is HKDF of the recovery key with a new label. Store only the wrapped value in the database, then forget K_bk. The manifest carries the wrapped K_val. The core never again holds anything that unwraps it, and the export buffer and child process see only sealed values plus a sealed key. Otherwise correct the claim in 6.2.
- **Verdict:** must add mitigation (the wrap) or must change (the claim).

#### RT-9 (medium). The bundled age binary is trusted with everything, and its output is not checked

- Supply chain: a compromised age build, or a Go module dependency, sees the full plaintext tar on standard input (including K_val, see RT-8) and can add a second recipient stanza for an attacker. Stock age accepts "one or more recipient stanzas" (VERIFIED), so the file still restores normally, and the attacker opens every backup from the cloud. The core cannot detect this today, because it never inspects the header.
- **Mitigation.** (a) After each encryption the core parses the age text header and requires exactly one stanza of type `mlkem768x25519`, refusing the file otherwise. This is parsing, not cryptography. (b) The core verifies the binary's code signature and pinned hash before each run. (c) Pass the recipient by descriptor (`-R` with a descriptor path such as `/dev/fd/3`), never in argv; standard input already carries the plaintext. That the CLI accepts a descriptor path is UNVERIFIED and is added to the SP-6 pass criteria, with the vendored Go wrapper from SP-6 as the fallback. Whether other local users can read a vault-account process's arguments on macOS is UNVERIFIED. (d) Run the child without network access if a supported mechanism exists for a launchd daemon's child (UNVERIFIED). (e) Reproducible build of the age binary in CI with a published hash.
- **Verdict:** must add mitigation.

#### RT-10 (medium). The setup restore test runs on an empty vault

- PD-14 orders recovery (step 4) before the Bitwarden import (step 5). Backup 1 therefore contains no sealed payloads, and the FR-36 test never exercises K_val, the record format or the AAD binding. The first backup that holds real secrets is never restore-tested, because the core cannot decrypt backups without the recovery key.
- **Mitigation.** Seal a canary payload (random bytes, vault-generated, never shown) under K_val in a canary item before backup 1, and require the test to decrypt it with the K_val taken from the restored manifest and the published record format. State that later backups are verified only structurally (name tag, ciphertext hash, header stanza check from RT-9).
- **Verdict:** must add mitigation.

#### RT-11 (medium). SQLCipher fail-open and spill evidence

- A build or a framework that pulls in system SQLite can run unencrypted (Zetetic guidance, VERIFIED as vendor forum text). SP-1 checks this once at build time. It must also be a runtime guard: at every open the core asserts a non-empty `PRAGMA cipher_version` and the expected `cipher_provider`, and refuses to start otherwise.
- The 5.0.0-beta.1 note that journal spill is "now locked down to prevent plaintext writes" is evidence that 4.x has such a path. SP-2 must drive the conditions that cause a spill (transactions larger than the cache, in both WAL and rollback-journal modes, plus statement journals), not just large queries.
- **Verdict:** must add mitigation. The engine choice survives.

#### RT-12 (medium). Time Machine exclusion does not cover local snapshots

- Section 6.2 says an excluded database "cannot be revived by a Time Machine or Migration Assistant restore". Local snapshots are whole-volume APFS snapshots that include excluded items for up to 24 hours (secondary source, see 10.1). A root process, or an admin restoring from a local snapshot, can revive a recent database. This sits within the root stated limit, so the security impact is small, but the sentence overstates (NFR-08) and SP-9 tests only the backup destination.
- **Mitigation.** Reword the claim. Add to SP-9: list local snapshots and confirm what a snapshot restore of the core directory brings back. Rollback detection (section 6.5) is the backstop, as the document already says.
- **Verdict:** must add mitigation (wording and spike).

#### RT-13 (medium). New-Mac restore cannot rank candidates "by valid tag"

- On a new Mac, K_name lives only inside the encrypted backups, so tags cannot be checked before the first decryption. Conflict copies also get new names: iCloud appends " 2", and Dropbox adds "(conflicted copy ...)". Under section 6.5 these fail to parse and become "files that verify under no known name key", which are never restored automatically.
- **Mitigation.** Rank candidates by the parsed name, decrypt the top candidate, confirm its name against its manifest (RT-5), then use its K_name list to verify the remaining names and re-rank. The parser strips known conflict suffixes before reading the fields.
- **Verdict:** must change (procedure wording).

#### RT-14 (medium). Agents can force a full backup every minute

- PD-08 lets an agent ask for a vault-generated new value on a Free secret with no popup. Each such change schedules a full backup within 60 seconds, so an agent can force about 1,440 full uploads a day, which costs bandwidth, battery, SSD wear and provider rate limits. The PD-21 vault-wide limit caps versions, not backup frequency.
- **Mitigation.** An adaptive cap on backups caused by agents (for example at most one every 10 minutes after the third agent-caused backup in an hour). Owner changes are still backed up within 60 seconds. This sits inside founder item 2's existing reading of "after every change".
- **Verdict:** must add mitigation.

#### RT-15 (low). The emergency decrypt path writes the identity to a file

- Section 6.6 documents `age -d -i identity.txt file.age`. That puts full recovery-key power in a file any agent can read, which is against the spirit of PD-20 ("never ... in a file"). Since `-i -` is VERIFIED, document a form that pipes the published derivation script's output into `age -d -i - file.age`.
- **Verdict:** must change (documentation only).

#### RT-16 (low). Stated limits that need sharper wording

- Owner-cleared versions survive in WAL frames until checkpoint, in APFS copy-on-write blocks, in backups for 30 days, and on copy 2 until it is next mounted. The UI should say "cleared", never "erased" (PD-15).
- Retention counts "local calendar days" taken from the time in file names, while section 4.3 says ordering never uses the clock. Only root can change the clock, so this is harmless, but the text should say that retention, unlike ordering, uses the clock.
- Locked-period refusal loss: an agent gains little, because every request is refused while locked. The stated limit is adequate. The recommendation survives.
- B-2's harvest-now-decrypt-later argument is weaker than written, because the recipient is secret and not in the file (VERIFIED stanza fields). Whether X25519 wrapping binds the recipient into its key derivation was not re-checked (UNVERIFIED). B-1 still wins on the deprecation evidence alone.
- **Verdict:** must add mitigation (wording).

### 10.3 Lines of attack the recommendation survives

- **Thief with the Mac powered off or locked.** The database is SQLCipher under a key from MK. MK is under F1 slot D (Secure Enclave and Touch ID) or slot R (recovery key). Backups need the 130-bit recovery key. Survives.
- **Thief with a backup file only.** The age hybrid recipient plus a 130-bit key. Survives.
- **Malware with Full Disk Access, running as the owner.** Full Disk Access is a TCC (privacy permission) grant. It does not bypass POSIX ownership, so a 0700 directory owned by the vault account stays closed. This is reasoning, not a test. Such malware equals a tricked agent for this decision, and RT-1 to RT-6 and RT-14 apply to it unchanged.
- **Root.** Out of the PD-26 boundary and already a stated limit (section 6.5, F1 6.7). No extra claim is made here, but RT-2 must be fixed so that F1 6.7's read-only-root claim stays true.
- **S-C over S-A and S-B.** The value layer is cheap and contains query and export bugs. RT-8 narrows its benefit inside backups but does not reverse the choice.
- **B-1 over B-2, B-3, B-4 and B-5.** Any age recipient type needs the same bundled binary, so B-3 saves no dependency, and only B-1 keeps the backup decryption key out of the core. Survives.
- **No compression; HMAC checked before parsing; plain SQLite inside the backup for portability.** Survives.
- **SQLCipher 4.21 rather than 5.0-rc.** The vendor says 5.0-rc is not for production (VERIFIED), and the choice is conditional on SP-2. Survives, with RT-11.

### 10.4 Founder-level items raised by this review

1. **FR-31 and repeated refusals (RT-1).** Does "every refusal" allow one counted, hash-chained summary entry for identical refusals in a short window? Without it, any agent can grow the log, and every backup, without limit.
2. **PD-20 re-issue scope (RT-2).** Recommendation: re-issue performs a full key rotation (new MK, K_val, K_name, slot R), not only a new backup key. This goes beyond the PD-20 wording without overturning it.
3. **Re-issue and copy 2 (RT-6).** Should re-issue finish only with the external drive mounted? If not, accept a window in which the only usable backup is one any agent can delete.
4. **Backup quota (RT-1).** On current numbers, an owner on iCloud's free 5 GB tier will likely run out under heavy agent use. Either accept a paid tier as a requirement for agent-heavy owners, or approve the segmented-log backup in RT-1 (c). PD-18 describes copy 1 as "an encrypted file"; a backup made of a snapshot file plus log segment files needs the founder's reading of that phrase.

### 10.5 Final verdict

Final verdict: the recommendation survives in its main choices (S-C, B-1 age hybrid, hash-chained log, no compression), but it must change before acceptance. Re-issue must become a full key rotation that also reseals F1 slot R (RT-2). The unauthenticated "newer vault" path must stop blocking agents and stop offering a recovery-key restore (RT-3). Backup names must be bound to manifest contents and ciphertext hashes (RT-5). Refusal log entries must be fixed-length (RT-4). Log growth must be controlled by refusal aggregation, group commit and immutable log segments (RT-1). RT-6 to RT-14 are required mitigations that do not change the architecture.
