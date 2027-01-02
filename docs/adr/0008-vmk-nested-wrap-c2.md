# ADR 0008: VMK custody: nested wrap with per-unlock inner key rotation

## Status

Accepted 2026-12-07 (decision panel F1: option C2 with every red-team change). Pending spikes F1/SP-1, F1/SP-3, SA/S-6; internal cryptography review (ADR 0042). Amended 2026-12-07 (REL-01, see Amendment). Amended 2026-12-08 (PD-45, see Amendment). Amended 2026-12-08 (PD-46, see Amendment). External review gate superseded by ADR 0042 (2026-12-08, PD-46); the no-custom-cryptography rule stands. Amended 2026-12-08 (PD-47, see Amendment): access group barrier pending F1/SP-14. Amended 2026-12-09 (PD-50, PD-51, see Amendment): Rust core; the outer seal has no library in ADR 0045 yet. Amended 2026-12-11 (see Amendment): what the M0 outer-seal decision must record about verification by the core. Amended 2026-12-22 (see Amendment; its content is Proposed): byte layout of the 0.1 key file. Amended 2026-12-21 (see Amendment, agent-first 0.1 scope; accepted with ADR 0059 on 2026-12-21): in 0.1 the key that opens the vault is held in a key file, with no Secure Enclave wrap and no per-unlock inner key rotation. Amended 2026-12-27 (see the note in the amendment on the byte layout of the 0.1 key file; Proposed): the exact permission bits of the key file and the order of its checks. Amended 2026-12-30 (see Amendment, the nonce of the inner layer; PRD PD-180): in 0.2 the inner layer of slot D takes XChaCha20-Poly1305 with a random 24-byte nonce. Amended 2026-12-30 (see Amendment, no access control list on the files that open the vault; accepted 2026-12-31 by the CTO session, PRD PD-112, PD-144): any access control list refuses the key file, an empty one too, the folders `data/` and `g<n>/` are checked for type, owner, permission bits 0700 and such a list, and the message names the way out. A folder is flushed with `F_FULLFSYNC` too; a test on a hosted Mac still has to show that this works. In force only together with the amendment of 2026-12-22 on the key file, which is Proposed. Amended 2027-01-01 (see Amendment, the key file under a master password; the master password itself accepted 2027-01-01 by the maintainers' decision of that day, recorded on ticket #744, the rest Proposed until the CTO session's approval comment, PRD PD-112): in 0.0.x the key file has format version 2 and 113 bytes, and holds MK encrypted under a key from Argon2id and HKDF; 0.1 keeps version 1.

## Date

2026-12-07

## Context and problem

PD-04 requires that after any start the vault master key (VMK) does not exist anywhere until a fresh Touch ID. The core is a system-domain daemon that cannot use the data protection keychain, Touch ID or biometric keys (TN3137); the Secure Enclave and LocalAuthentication live in the owner-session app. The decision is where the VMK is held and how it is released.

## Requirements and constraints

- PD-04, FR-40, AC-42 (restart lock as a cryptographic property), PD-05, PD-23, PD-26, PD-19.
- G3 and G4 in SA 1.2: the VMK never exists in the owner session; nothing an agent does can crash the process that holds it.
- No custom cryptography: only standard primitives already chosen (CryptoKit, Security framework).

## Options considered

| Option | Summary |
|---|---|
| A | App unwraps the VMK with Touch ID and sends it to the core. VMK passes through a long-running owner-session process at every start. |
| B | Policy gate: the core keeps the VMK in a 0600 file and refuses service until a valid signature arrives. Restart lock is policy only; fails under Full Disk Access, Time Machine copies and one-shot root. |
| C1 | Nested wrap, inner layer to a core-owned non-biometric Secure Enclave key. Relies on an unsupported daemon Secure Enclave path (DTS threads 804612, 799625, 786171). |
| C2 (chosen) | Nested wrap: inner layer ChaCha20-Poly1305 under a random key `K_e` held by the core and rotated at every unlock; outer layer sealed to the app's Secure Enclave unlock key (public key only, so the core can produce it alone). |

Rejected without full evaluation: core in the owner account (overturns PD-26), VMK as a biometric keychain item, passphrase-derived unlock (violates PD-05), hand-built ECDH plus HKDF plus AEAD (custom cryptography), any slot D without biometry.

## Trade-off analysis

C2 keeps the VMK out of the owner session entirely, makes the restart lock cryptographic, and avoids C1's reliability risk (an OS update that breaks daemon Secure Enclave use would leave every Mac unable to unlock). Its cost is one atomic slot rewrite per unlock and a correct epoch protocol. Red-team finding F1 RT-1 showed that a one-time copy of `slot_d.bin` plus one later finger-gated decrypt by any build with the access group yields the VMK permanently; the mitigations are keychain access-group versioning on security releases (ADR 0009), MAC-protected trust anchors (ADR 0016) and, if SA/S-6 passes, an unlock key rotated at every unlock. Ratings "strong" for offline and one-shot-root cases hold only while no build with the access group can be used as a decrypt oracle.

## Security and operational implications

- Slot D file `{epoch e, K_e, outer = Seal_unlockPub(ChaChaPoly_{K_e}(VMK, aad = vault id || e))}`. At unlock the app removes `outer` with one Touch ID (fresh `LAContext`, reuse 0, empty fallback title) and returns the inner ciphertext; the core opens it, derives subkeys, opens the database, verifies every trust anchor, writes `{e+1, K_{e+1}, new outer}` atomically, then forgets `K_e`.
- If the slot write fails the core keeps serving, logs a security event and shows a Kexat window notice until a rotation succeeds.
- "Never usable again" holds only after a successful unlock; a suppressed delivery keeps the captured ciphertext valid (F1 RT-9). APFS snapshots and SSD blocks may retain old `K_e` (root only).
- Persistent root or the owner's admin password defeats this design after the owner's next unlock (stated, E-5).
- A compromised app can still obtain approvals one fingerprint at a time by showing one thing and signing another (ADR 0011).

## Evidence

- Decision panel F1 (findings RT-1, RT-4, RT-9), as summarised in this ADR; [R2 4.3, 8.2 C1, C2, F9, F10](../research/tech/R2-secure-enclave-approvals-keys.md); [SYSTEM_ARCHITECTURE 5.2, 5.3, 6.3, 7.1](../architecture/SYSTEM_ARCHITECTURE.md)
- TN3137 (daemons and the keychain): https://developer.apple.com/documentation/technotes/tn3137-on-mac-keychains
- DTS on daemon Secure Enclave use: https://developer.apple.com/forums/thread/804612 , /799625 , /786171 (statements exist; behaviour UNVERIFIED, F1 T1).
- Secure Enclave ECIES algorithm name: https://developer.apple.com/documentation/security/protecting-keys-with-the-secure-enclave (SE execution with biometry UNVERIFIED, F1/SP-3).
- Touch ID after restart, 48 hours, five failures: https://support.apple.com/en-gb/102356 .

## Decision

Adopt C2. The VMK is never stored in the clear, never sent to the app, and exists only in core memory (locked pages, no core dumps) after a successful unlock. Slot D is double-wrapped as above and its inner key is rotated at every unlock. Slot L (device code, ADR 0010) is the only other wrap. Trust anchors are protected as in ADR 0016. Spike SA/S-6 decides whether the unlock key itself is also rotated at each unlock.

## Consequences and accepted compromises

- The VMK is in core memory for the whole unlocked period; the core is the highest-value target on the Mac.
- The approval and unlock keys live in the owner's keychain where agents run; the access group is the only barrier (decision panel F1). If F1/SP-1 fails, PD-23 cannot be claimed under any option.
- Unlocking costs one extra file write with full fsync.

## Revisit conditions

- F1/SP-1 fails: stop and raise it in PRD section 21.
- Apple documents daemon access to biometric keys or the data protection keychain: move the keys into the core.
- Apple documents daemon Secure Enclave use and F1 T1 passes on two consecutive major releases: reconsider C1.
- PD-26 or PD-24 changes (for example the core moves into the app bundle): redo the downgrade argument.
- Multi-user or team features begin: keys are per owner and per Mac today.

## Amendment (2026-12-07)

Design-review concern REL-01 (SA-D10). The per-unlock rotation of slot D touches a file and a database anchor, so it is now two-phase.

1. In one database transaction with full fsync, record `pending_epoch = e+1` in the anchors.
2. Write and rename `slot_d.bin` at epoch e+1.
3. Commit `slot_epoch = e+1` and clear `pending_epoch`.

At unlock the core accepts a slot file whose epoch is `slot_epoch` or `pending_epoch`, rejects anything lower than `slot_epoch` (keeping rollback detection) or higher than `pending_epoch`, and completes or clears the pending state. When a release rotates the Secure Enclave keys to a new access group, the app deletes the old keys only after the core acknowledges that the new anchors and the re-wrapped slot D are durable. Fault injection at each of the three steps joins spike F1/SP-9.

## Amendment (2026-12-08, PD-45 cut list)

PRD PD-45 (2026-12-08) removes slot L from the first release (ADR 0010 amendment). The sentence "Slot L (device code, ADR 0010) is the only other wrap" no longer holds for the first release: slot D is the only wrap of the VMK, and a restore from backup with the recovery key is the only path to new keys. Nothing else in this ADR changes.

## Amendment (2026-12-08, PD-46 zero budget)

PRD PD-46 and ADR 0042 replace the external cryptography review gate of ADR 0033 with test vectors checked against independent implementations plus an internal adversarial review recorded before build (ADR 0042). A blocking internal finding blocks build and release. Where the Status and the Revisit conditions say external cryptography review, read internal review (ADR 0042). The nested wrap is unchanged. The no-custom-cryptography rule stands, and no guard changes.

## Amendment (2026-12-08, PD-47 no paid Apple account)

Read with ADR 0043. Where this ADR relies on the keychain access group as the only barrier and on rotating Secure Enclave keys to a new access group, there is no Team ID access group in the first release. Spike F1/SP-14 decides whether key confinement holds without one (ADR 0009 amendment). If F1/SP-14 fails, PD-23 cannot be claimed and dependent work stops until the maintainers choose between paying and a stated weaker guard.

## Amendment (2026-12-09, PD-50, PD-51)

Read with ADR 0044 and ADR 0045. The core is the Rust daemon `kexatd`; the app stays Swift and keeps the Secure Enclave keys. Nothing in the custody design changes: slot D stays double-wrapped, its inner key is rotated at every unlock, the VMK exists only in core memory after a successful unlock, and the two-phase rotation of the REL-01 amendment stands.

- **Inner layer.** ChaCha20-Poly1305 with the `chacha20poly1305` crate; `K_e` from `getrandom`; key material in the one zeroising, locked secret buffer type (AGENTS.md section 7.2). The constraint "standard primitives already chosen (CryptoKit, Security framework)" reads as the set in ADR 0045 for the core, and Apple frameworks in the app.
- **Transport.** The app returns the inner ciphertext to the core over the owner socket (ADR 0044) in place of XPC.
- **Outer layer: open.** The core produces `outer = Seal_unlockPub(...)` alone, from the unlock public key: ECIES cofactor X9.63 SHA-256 AES-GCM as the Secure Enclave key expects, or the HPKE `P256_SHA256_AES_GCM_256` fallback. ADR 0045 includes neither P-256 key agreement nor AES-GCM, so no library in the set produces this seal. Assembling ECDH, a KDF and an AEAD by hand is custom cryptography and is not allowed. The construction is decided at M0 by an amendment to ADR 0045 (a vetted crate for the exact construction) or by a new ADR that moves the public-key seal to the app; either goes through the ADR 0042 review and spike F1/SP-3 before build.

## Amendment (2026-12-11): what the outer-seal decision must record

This amendment changes no decision and makes no choice between the two M0 routes above (a vetted crate for the exact construction in the core, or a new ADR that moves the public-key seal to the app). It adds what that decision must record, because the two routes differ in what the core can check.

- **Core-side seal.** The core produces `outer` from the pinned unlock public key, so it knows `outer` is sealed to that key. A compromised app during one unlock learns only the inner ciphertext of epoch e, which the core retires at that unlock by rotating to e+1 (the F1 RT-9 suppression window above is the residual).
- **App-side seal.** The core hands the inner ciphertext of epoch e+1 to the app and receives back bytes it cannot open, so it cannot check that `outer` is sealed to the pinned unlock key, or sealed at all. `K_e` is kept in the slot file next to `outer` (Security and operational implications above). An app compromised during one unlock could therefore keep the inner ciphertext of e+1, or seal it to a key the attacker controls, and that ciphertext stays valid until the next successful rotation: a later admitted impostor could return it and unlock without Touch ID, and the genuine app could fail to open the slot, forcing a restore with the recovery key (TM T-060). Whether the core could verify an app-side seal by another means (for example a proof or a test decryption) is not analysed here and is UNVERIFIED.
- **Requirement on the M0 decision.** The ADR 0045 amendment or the new ADR that settles the outer seal states, for its chosen route, what the core can and cannot verify about `outer` at every rotation, the attacker that the difference admits, and how long a captured or substituted value stays usable; it names the TM rows it changes. It goes through the ADR 0042 review and spike F1/SP-3 as already required. Whether a vetted Rust crate exists for the Apple ECIES construction or for HPKE with P-256 is UNVERIFIED and is part of that decision.

## Amendment (2026-12-21): agent-first 0.1 scope (ADR 0059, Proposed)

ADR 0059 item 2 (PRD OQ-116) proposes that in 0.1 the key that opens the vault is held in a file inside the install root readable only by the vault role account and root, with no Secure Enclave wrap and no per-unlock inner key rotation, so the vault opens by itself after every restart. A copy of the vault files together with that key file opens the vault on any Mac, and this is a stated limit of 0.1. The original decision stays in force for 0.2, and for 0.1 too until ADR 0059 is accepted and OQ-116 is ruled.

## Amendment (2026-12-22): byte layout of the 0.1 key file (Proposed)

**Status of this amendment: Proposed.** It waits for the maintainers and for the internal cryptography review of ADR 0042. No code depends on it before both. It changes no guard and makes no security claim: SEC section 11 stays the only claims list. The choices that wait for a ruling are PRD OQ-133 (e) and (h) and OQ-137.

### Context

ADR 0059 item 2 (Accepted 2026-12-21) replaces `slot_d.bin` in 0.1 with a key file inside the generation directory `g<n>/`. The records fix its place, its owner and mode, when it is written and, in SEC 5.2, that it holds MK, the vault master key that this ADR calls the VMK. No record gives its bytes, its name or its decoder rules. ADR 0016 (amendment of 2026-12-13, rule 15) leaves each composition without a layout to its own ADR. The key file is not a covered input of rule 1 of that amendment, because its bytes enter no hash, HMAC, HKDF or AEAD input as a file; it is still a stored format, and SA 5.7 requires every format Kexat writes to carry a version. This amendment proposes the layout and borrows the field forms of ADR 0016 so that one encoding serves both.

### Scope

- **In scope:** the key file of release 0.1.
- **Out of scope:** slot D, its inner associated data, its nonce (PRD OQ-109), its epoch and its outer seal. They return in 0.2 with their own layout, under the M0 decision this ADR already requires. The migration from 0.1 to 0.2 is a full master-key rotation in a staged generation (ADR 0059, Consequences, M6), so a 0.2 build never re-wraps the MK of a 0.1 key file. It still reads the file by the rules below, to open the 0.1 generation it migrates (SA 5.7 items 2 and 8).

### What the file holds

| Value | In the file | Basis |
|---|---|---|
| MK | Yes | SEC 5.2, 0.1 note: the key file "holds MK with no further wrap". MK is 256 bits (SA 5.2). |
| Vault id | Yes (Proposed) | The records are silent. K_db, the key that opens the database, is derived from MK with the vault id as the HKDF salt (SA 5.2), and the vault id is recorded in the Vault row inside that encrypted database (SA 5.1). The core therefore needs the vault id before it can open the database, and no record names a place to read it from. The key file is written with the generation and read at the same moment as MK, so it adds no file and no new commit point. The vault id is an identifier, not a secret. |
| K_db, K_val, K_anchor | No | Derived from MK (SA 5.2). K_opd, also derived from MK, is not derived in 0.1 (ADR 0016, amendment of 2026-12-22, Proposed). |
| K_auth, the wrapped K_val copy, K_name and retired K_name | No | Held in the database (SA 5.1, SA 5.2; SEC 5.2, 0.1 note). |
| Key epoch | No | Held in the Vault row (SA 5.1). It is not needed to open the database. |
| Slot epoch, `pending_epoch`, K_e, outer seal | No | There is no slot D and no K_e in 0.1 (SEC 5.2, 0.1 note; ADR 0016, amendment of 2026-12-21). |

A field that only 0.2 needs is absent from this layout, not reserved or zero-filled. A later layout of this file takes a new format version.

### Decision (Proposed)

**File name:** `vault.key`, inside `g<n>/`. The records say only "the key file"; the name is a project choice.

**Construction, key, label and output:** none. The file is a plain fixed-length record. No label is registered for it.

| # | Offset | Field | Encoding | Width in bytes |
|---|---|---|---|---|
| 1 | 0 | Magic | The eight ASCII characters `KEXATKEY` (hex 4B 45 58 41 54 4B 45 59), no terminator | 8 |
| 2 | 8 | Format version | u8 (ADR 0016 rule 6), value 1 | 1 |
| 3 | 9 | Vault id | Identifier, 16 raw bytes (ADR 0016 rule 8) | 16 |
| 4 | 25 | MK | 32 raw bytes | 32 |

**Total length: exactly 57 bytes.** There is no length field, padding, trailing newline or text encoding. The magic and the format version are project choices. They let the decoder refuse a wrong file or an unknown layout early; they are not cryptography and prove nothing about who wrote the file.

**Writing.**

- The file is written once, when its generation is built, and is flushed with the rest of the generation before the `CURRENT` rename (ADR 0059 item 2; durability order of SA 5.3.1 step 4, itself Proposed in the ADR 0016 amendment of 2026-12-11). It is never rewritten in place, and an unlock does not write it.
- It is owned by `_kexat` with mode 0600 (ADR 0059 item 2). It is created with that mode by an exclusive create (`O_CREAT | O_EXCL`), so the mode is never wider and an existing file is an error. The mode alone is not enough on macOS, because a new file can inherit access control entries from its directory, and such an entry can let another account read a file of mode 0600. So right after the create, and before it writes any byte, the core reads the access control list from the open descriptor, as at opening below; if the list has an entry, or cannot be read, the operation fails, the empty file is deleted and no key byte is written (Proposed). It is created under its final name: the temporary name and rename that SA 5.3 sets for slot files protect a file that is replaced in a committed generation, and this file never is (Proposed).
- **Check before the commit (Proposed; an addition to SA 5.3.1 step 3).** After the flush and before the `CURRENT` rename, the core reads `vault.key` back from disk by the opening and decoding rules below, derives K_db from the decoded bytes, not from the MK in memory, and opens the new generation's database with it. If any step fails, the operation fails, the uncommitted generation is deleted and the previous generation, if any, stays in force.
- Setup generates the vault id and an MK (SA 6.2). A restore generates a new MK (SEC 5.3) and keeps the vault id of the restored snapshot: SA 6.14 step 5 does not list the vault id among the values it renews, and the names of older backups verify only under the same vault id (ADR 0015, ADR 0017). A schema migration within 0.1 rotates no key, so the new generation's file carries the same vault id and MK.
- **More than one key file.** Until the previous generation is deleted, its key file is a second file that opens a vault. After a migration both files hold the same MK, and SA 5.3.1 step 5 sets when the previous generation goes. After a restore on a Mac that still holds a previous generation, no record sets a deletion; Proposed here: the core deletes that generation, its key file first, once the new generation has opened from its own key file, its anchors have verified and the new backup of SA 6.14 step 6 has passed. For a restore in 0.1, the list of rule 3 of the ADR 0059 amendment of 2026-12-27 on a restore whose commit cannot be made durable (Proposed) decides instead, except for the two leftovers of an update, which are open (#445). No claim is made that a deletion erases the bytes from the disk.

**Opening (Proposed).** No record says what the core checks before it reads a file inside `data/`; the recorded open rules cover backup destinations and owner-chosen files (SA 5.6, SEC 7; ADR 0059 item 26 for the import file). The core opens `vault.key` read-only with `O_NOFOLLOW | O_NONBLOCK`, so a symbolic link is refused and a FIFO cannot block the start. It then runs `fstat` on that open descriptor and refuses anything other than a regular file, owned by the core's own account (`_kexat`), with permission bits exactly 0600 and a link count of 1. It then reads the access control list from the same descriptor (`acl_get_fd_np` with `ACL_TYPE_EXTENDED`) and refuses the file if the list has any entry, whatever the entry says. The call returns no list and the error `ENOENT` for a file that has none; any other error is a refusal. The call is an FFI site, so it lives in the one reviewed crate that ADR 0044 sets for OS calls without a safe binding. It reads only from that descriptor and never opens the path a second time. An open or read error is a refusal too.

Note (2026-12-27, Proposed): "permission bits exactly 0600" means that `st_mode & 07777` equals 0600, so a file with a set-user-ID, set-group-ID or sticky bit is refused. The checks run in the order in which the text names them: regular file, owner, permission bits, link count, access control list. The first one that fails gives the reason and its number (ADR 0060, state detail).

**Decoding.** The decoder is a total function: every input gives the vault id and MK, or one typed error (AGENTS.md section 7.3). It refuses, in this order:

1. Fewer than 9 bytes, too short to hold the magic and the format version. The read is bounded at 58 bytes, so a longer file is detected without reading it all.
2. A magic other than the eight bytes above.
3. A format version other than 1, the value 0 included.
4. A length other than 57 bytes, so trailing bytes are refused.
5. A vault id of 16 zero bytes, a value the core never issues as an identifier (ADR 0016 rules 16 and 17).

A refusal at opening or at decoding fails closed. The core repairs nothing (it changes no owner and no mode, and rewrites no byte), fills in no default and tries no other layout. The core does not open another generation, does not create a new key and does not enter `uninitialized`. It enters `degraded` with the reason "data missing" and offers restore, as the start-up rule of SA 5.3 already does when `CURRENT` names a generation that is missing or incomplete. Applying that rule to a key file that is present but refused is Proposed here; it matches the fail-closed result that TESTING_STRATEGY FZ-11 expects for slot files. The error names the failed check only and carries no byte of the file.

**Vault id check (Proposed).** The vault id of the key file is used only as the salt that opens the database. As soon as the database is open, and before it verifies the anchors, opens any value or serves any request, the core compares that vault id with the one in the Vault row (SA 5.1). If they differ, the core closes the database, wipes the keys and enters `degraded`, as for a refused key file; it corrects neither copy. This is the check that SA 5.3 already sets for `owner.hint`. After the check the Vault row's value is the one every other use takes.

**Memory.** The read buffer and the decoded MK follow AGENTS.md section 7.2 (the secret buffer type). This amendment adds no rule to it.

**No protection inside the file.** The file carries no confidentiality and no integrity construction: no wrap, no MAC and no checksum. ADR 0059 item 2 gives the reason: a wrap whose key sits beside it would be a construction with no gain (AGENTS.md section 3 rule 1). The same holds for a MAC, whose key would have to sit in the same file or be derived from the MK it protects. The file rests on its owner, its mode and an access control list with no entry, within the limits that ADR 0059 and SEC 11.3 state: root, a local APFS snapshot, and a copy of the disk taken with FileVault off obtain the key file and the database together. Whether a program of the owner account can read it is decided by TM/SP-01 and F3/S3.

**Relation to the anchors.** This amendment adds none. K_anchor is derived from the MK in this file, so in 0.1 the anchor MAC detects only a writer that cannot read the key file (SEC 5.8, 0.1 residual).

### Evidence

- **Access control lists.** The macOS manual page chmod(1) lists the inheritance flag `file_inherit`, "Inherit to files." In Apple's Libc source, `acl_get_fd_np` accepts only `ACL_TYPE_EXTENDED` and returns the list that `fstatx_np` read, and `filesec_get_property` sets `ENOENT` when there is none. VERIFIED (chmod(1) on macOS 27.0; https://github.com/apple-oss-distributions/Libc , files `posix1e/acl_file.c` and `gen/filesec.c` on the main branch; read 2026-12-22).
- **Record facts:** ADR 0059 item 2 and Consequences (M6); ADR 0016 amendments of 2026-12-13 and 2026-12-21; SA 5.1, 5.2, 5.3, 5.3.1 and 5.7; SEC 5.2, 5.3 and 5.8. Read 2026-12-22.
- **UNVERIFIED:** that the durability order of SA 5.3.1 holds on APFS across a real power cut (risk register R-63).
- **UNVERIFIED:** that no program of the owner account can read the file (TM/SP-01, F3/S3). If one can, 0.1 does not ship as written (ADR 0059).

### Consequences

- **Test vectors, later and not here:** one encode and decode vector with a generated throwaway MK, and refusal cases for 0, 56 and 58 bytes, a wrong magic, format versions 0 and 2, and an all-zero vault id; and, for the opening checks, a symbolic link, a FIFO, a directory, another owner, modes 0400, 0700, 0640, 0644, 04600, 02600 and 01600, a file that fails two checks (the first one in the order gives the reason), a second hard link, and a file of mode 0600 with one access control entry, set on the file and inherited from its directory; and, for the writer, a directory with an inheritable entry, where the operation fails, the empty file is deleted and no key byte is written. The decoder joins the fuzz target for on-disk control files (TESTING_STRATEGY FZ-11).
- **Accepted compromise:** a changed bit inside the vault id or MK passes the decoder. The derived K_db is then wrong and the database does not open, so the failure is closed, but the core cannot tell this case from a damaged database.
- **Dependents at acceptance:** SA 5.2 and SEC 5.2 (the key file also holds the vault id), SA 5.3 and SA section 11 (file name and content), SA 5.3.1 (the check before the commit in step 3, the restore case in step 5), SA 7.1 (a refused key file under "data missing"), IMPLEMENTATION_PLAN 6.1 (the file list), AGENTS.md section 7.1, the `rust-standards` skill, SA 3.13 item 5 and the `kexat-sys` row of IMPLEMENTATION_PLAN (their lists of FFI sites gain the read of the access control list), SA 5.7 and IMPLEMENTATION_PLAN 6.2 (the key file joins the list of versioned formats), TESTING_STRATEGY FZ-11 (the key file joins its inputs), and the format document that is derived from the ADRs (ADR 0016 rule 14).
- **Unchanged:** the custody design of this ADR for 0.2, every guard, and SEC section 11.

## Amendment (2026-12-30): the nonce of the inner layer (PD-180)

PRD OQ-109 is answered (PRD PD-180, 2026-12-30): XChaCha20-Poly1305 with a fresh random 24-byte nonce from `getrandom`. The inner layer of slot D takes this rule in 0.2, by an amendment that gives its layout before it is built. The 0.1 key file holds no AEAD and does not change.

## Amendment (2026-12-30): no access control list on the files that open the vault

**Status of this amendment: accepted 2026-12-31 by the CTO session (PRD PD-112, PD-144).** The maintainers left this check to it on that day, in chat, as they did with other technical questions whose answer weakens no protection. The decision covers the refusal of any list, the checks of the two folders, and two calls that the list of `unsafe` and FFI sites in AGENTS.md section 7.1 now names: the read of the access control list from an open descriptor, with its release, and the read of the own user id. Any other call is a new decision. The lint levels that let `kexat-sys` hold such a call are in force (ADR 0047, amendment of 2026-12-31). The amendment makes one check of the amendment of 2026-12-22 on the key file stricter, extends the checks to two folders and says how the owner gets out of a refusal. It counts only with a cryptography decision that covers it, and only together with the amendment that it changes.

**Context and problem.** The amendment of 2026-12-22 refuses `vault.key` when its access control list has an entry. To tell an empty list from one with entries, the code needs one more foreign function. The bytes of `CURRENT` (ADR 0016, amendment of 2026-12-30) take over the checks of the key file, but no record says what the core checks on the folders `data/` and `g<n>/`. A folder can hand an entry on to every file that is created in it.

**Options considered.**

1. **Refuse any list, an empty one too.** Chosen: one rule, one function less for these files, and nothing is let through that was refused before.
2. **Read the entries and refuse only a list that has one.** Rejected: more code for a case that no step of Kexat makes.
3. **Remove a list without asking.** Rejected: the owner would not learn that another account may have read the key.

**Decision.**

1. **No access control list at all.** Where the amendment of 2026-12-22 refuses a list with an entry, at the create and at the opening, read: any list. This holds for `vault.key`, for `CURRENT` and `CURRENT.tmp` (ADR 0016, amendment of 2026-12-30) and for the folders of point 3. The core calls `acl_get_fd_np` with `ACL_TYPE_EXTENDED`. Only the answer "no list" with the error `ENOENT` passes; the limits of that answer are stated below. A list that comes back is freed with `acl_free` and is a refusal. After any other error the core does not use the file or folder: for `CURRENT` that is a read error, as ADR 0016 says for an error at a check, and for everything else a refusal.
   - **Limit: no memory.** For a list with more than 16 entries the system library asks for a second, larger piece of memory. If it does not get it, it gives the same answer as for no list, and the core cannot tell the two apart. This holds for every file and folder that is checked. Only root and the core's account can put a list on them, and this check stops neither. A third foreign function that removes the doubt is not worth its cost for that case.
   - **Limit: the volume.** The checks mean something only on a volume that has access control lists and on which owners count. On another volume they pass without having checked that. The install root has a fixed place below `/Library`, on the startup disk, and only root can put another volume there.
2. **The checks run on what is open.** For a file, every check runs on the descriptor that the core then reads from, never on the path, so nobody can swap the file between the check and the read. For a folder, the checks cover the folder that is open at that moment. The files in it are opened by path. Once `data/` has passed, only the core's account and root can redirect that path, on one condition: only root can write in the install root and in every folder above it. That check belongs to the ADR 0036 amendment of 2026-12-22 (Proposed).
3. **The folders.** The core opens `data/`, and then `g<n>/`, read-only with the same two flags and without a slash at the end of the path, because a slash makes the system follow a link. It checks on that descriptor, in this order: a folder, owned by the core's account, permission bits exactly 0700, no access control list. It makes no check of the link count. It does so at every start, at every try of rule 2 of the ADR 0059 amendment of 2026-12-27 on a restore whose commit cannot be made durable, and at the start of every step that builds or opens a generation.
   - **The `g<n>/` that `CURRENT` names fails.** The core refuses it and enters `degraded` with "data missing", as for a missing generation (SA 5.3). At a start, at a try and while it serves, it opens no other generation, older or newer, and it deletes none because of the failure. So a change of one folder's mode can stop the vault but never takes it back to an older state.
   - **A restore.** The root step `restore` keeps rule 6 of that ADR 0059 amendment, by which it names the other generations and saves what they hold. The check of the folder is part of what "opens" means there: a generation whose folder fails does not open.
   - **A new `g<n+1>/` fails** right after its create: the step ends with an error before the rename of `CURRENT`, and the generation in force stays.
   - **`data/` fails or is missing.** This check comes before any read in `data/`, the crash-loop record included. The core is `degraded` with "data missing", never `uninitialized`. It reads and writes nothing in `data/`, so it does not count that start and does not store the reason, and it refuses a restore. If SQLCipher did not start, that reason is shown instead.
   - The state detail of ADR 0060 stays 0, because its numbers speak of the key file. The reply to `kexat status` on `run/owner.sock` names the entry and the failed check. Its layout comes with that reply, and `run/agent.sock` never carries them.
4. **The way out.** Kexat repairs nothing by itself. The message to the owner has these parts, in this order:
   - Another account or program may have read or changed the file or, for a folder, anything in it, and a repair does not undo that.
   - The command `/bin/ls -lde "<full path>"`, run through `sudo` in the form below, shows who is named in the list. The owner notes it first, because the repair deletes this trace.
   - The repair comes before a restore, because a restore can lose the newest changes. For a list: `/usr/bin/sudo -k /bin/chmod -h -N "<full path>"`. For the permission bits: the same with `0700`, or `0600` for a file, in place of `-N`. For a wrong owner of `data/` or of anything in it: installing the same package again, which sets the owners (ADR 0036, amendment of 2026-12-22, Proposed; UNVERIFIED until test IA-20). An open that was denied can come from any of the three. The message says so and names what the output of `ls` shows in each case: an owner other than `_kexat`, bits other than `0700` or `0600`, or an entry in the list. The owner uses the repair for that cause. After a repair the owner restarts the Mac, and the core checks again.
   - What no repair helps. For a link, another file type or a second hard link below `data/`, the message offers the restore. A folder at `CURRENT` or `CURRENT.tmp` is moved out of `data/` before that (ADR 0016). If `data/` itself is missing, a link or not a folder, the owner moves such an entry away and installs the same package again, which creates `data/`. Then a restore is possible.
   - If the owner does not know where the change came from: the step `new-recovery-key`, which gives the vault new keys, and new values for the saved secrets at their services.

   Every command, the `ls` command included, has the full form of the ADR 0059 amendment of 2026-12-22 on the cached credential of sudo: `/usr/bin/sudo -k` before the command, so that this command caches no administrator credential, and a separate `/usr/bin/sudo -k` after it, which removes a credential that an earlier use of sudo left in that terminal session. The commands run from `zsh -f` and have absolute paths, in quotes because the path holds a space. `-h` keeps `chmod` from following a link. The limit that the same amendment states for a credential that is already cached holds here too.
5. **Where a list can come from.** macOS gives a new file or folder no list of its own: it has one only when the program that creates it asks for one, or when the parent folder has an entry that is inherited. The core asks for none in `data/`. The install step that creates `data/` removes a list that the new folder has inherited, in the same run and before anything is in it. An install or update removes a list from `data/` only while the folder is empty, so that a first install that was interrupted can be repeated. Otherwise it leaves the list, and the core refuses the folder.

   For `data/` and everything in it, this replaces the sentence of the ADR 0036 amendment of 2026-12-22 (Proposed) that a reinstall restores owners, modes and access control entries inside the install root. There an install sets the owners only. It changes no permission bits and removes no list, except from an empty `data/`, so that the owner learns of both.
6. **The full flush of a folder.** The core flushes files and folders with the `sync_all` of the Rust standard library, which on macOS is `F_FULLFSYNC` for both. That is stricter than the plain fsync that ADR 0016 and SA 5.3.1 ask for on a folder. An error is an error of the step: the core never falls back to a weaker flush by itself.

**Security and operational implications.** No claim of SEC section 11 changes. Root can add a list at any time, also after the check; that stays outside of what a check can stop. If the full flush of a folder does not work, no setup and no restore can finish, so the test below comes before any code that rests on it.

**Evidence.** Read on 2026-12-30 as text; nothing was run.

- VERIFIED (Apple `xnu`, main branch, `bsd/kern/kern_authorization.c`, `kauth_acl_inherit`): with no list from the caller and no entry to inherit, the new object is created with no list at all. A list for the whole process, like a umask, is only planned there.
- VERIFIED (`xnu`, `bsd/vfs/vfs_syscalls.c`): the plain `mkdir` and `open` hand over the mode only; only the extended calls take a list.
- VERIFIED (Apple `Libc`, `posix1e/acl_file.c` and `gen/filesec.c`; the first read again on 2026-12-31): `acl_get_fd_np` reads from the descriptor, through `fstatx_np`, and gives `ENOENT` when there is no list. It gives `ENOENT` too when the list has more than 16 entries and the second allocation fails: `sys/statx_np.c` (`statx1`) then ends with the result 0 and without a list, and `gen/filesec.c` turns the missing list into `ENOENT` (all three read on 2026-12-31).
- VERIFIED (OpenSSH portable, `misc.c`, `safe_path`, read on 2026-12-31): the check that `sshd` makes on a key file and the folders above it looks at the owner and at the write bits for group and others, and at no access control list. So this rule goes further than that check.
- VERIFIED (Apple `file_cmds`, `chmod_acl.c`): `chmod -N` removes a list. It follows a link unless `-h` is given.
- VERIFIED (Rust 1.100.1, `library/std/src/sys/fs/unix.rs` :1266-1278): `sync_all` calls `F_FULLFSYNC` on Apple systems and hands an error on. `fcntl(2)` of macOS: `F_FULLFSYNC` does the same as `fsync` and then flushes the drive.
- VERIFIED (`xnu`, `bsd/kern/kern_descrip.c`): the kernel hands `F_FULLFSYNC` to the file system for a file and for a folder alike.
- VERIFIED (`xnu`, `bsd/vfs/vfs_lookup.c` :1041 and :1638): a slash at the end of a path makes the system follow a link.
- UNVERIFIED: that APFS carries it out for a folder. A test on the hosted Mac decides it: it creates a folder and a file in it, and flushes both with `sync_all` without an error. If it fails, plain `fsync` for folders needs its own row in the list of ADR 0045.
- UNVERIFIED: whether macOS keeps an empty list after its last entry is removed. A comment in `chmod_acl.c` says so. Under point 1 the answer changes nothing in the code.

**Tests.** On the hosted Mac: a file with an entry, a file that inherits one, and a folder with one are refused; after `chmod -N` each passes; a new file in a folder without a list has none. On both systems: wrong mode, a link, a FIFO and a file in place of a folder are refused. With two generations on the disk and a wrong mode on the one that `CURRENT` names, the core is `degraded`, opens neither and deletes neither. With a wrong mode on `data/`, nothing in it is read or written. A missing `data/` is `degraded`, not `uninitialized`. For a file of mode 0600 and a folder of mode 0700 that belong to another account, the message names all three causes.

**Dependents.** These change with this amendment: the start-up rule of SA 5.3, step 4 of SA 5.3.1 (the flush of a folder), rule 7 of SA 5.7 (a start that cannot be counted), the reasons in SA 7.1, the ADR 0036 amendment of 2026-12-22 with its test IA-20 (what a reinstall changes in `data/`), PRD OQ-137 (a), and the lists of `unsafe` and FFI calls in AGENTS.md section 7.1, SA 3.13 item 5, SEC section 6 and the implementation plan. The list of the amendment of 2026-12-22 waits for its own acceptance.

**Consequences and accepted compromises.** Software that puts an access control list on `data/`, on `g<n>/`, on `CURRENT` or on `vault.key` stops the vault until the owner removes the list. The check of `g<n>/` adds little while `data/` is sound; it stays because an entry there would be inherited by every file that is created later.

**Revisit conditions.** A version of macOS that gives new files a list by itself; a failed test of the full flush.

## Amendment (2027-01-01): the key file under a master password

**Status of this amendment.** That Kexat 0.0.1 gets a master password, that setup, add and list each ask for it, that nothing stays open between two commands and that a forgotten password means a lost vault is **accepted** 2027-01-01 by the maintainers' decision of that day, recorded on ticket #744. Everything else here is an engineering matter and **Proposed** until the CTO session accepts it under PRD PD-112, with an approval comment that names the head commit of the pull request that adds this section; accepted with that comment. It counts only with a cryptography decision that covers it. It holds for 0.0.x (ADR 0059, amendment "a master password in 0.0.1"). Code may follow this layout while the design pass of F5/SP-11 is open: point 6 of the ADR 0059 amendment "a master password in 0.0.1" allows it, accepted 2027-01-01 and recorded on ticket #744. Format version 2 belongs to 0.0.x. 0.1 keeps its key file of 57 bytes, format version 1, as the amendment of 2026-12-22 lays it out.

**Context.** The key file of format version 1 holds MK, the key that opens the vault, in the open. Whoever copies the vault folder can read every saved login. In 0.0.x MK is now encrypted with a key that is made from the master password.

**Options considered.**

1. **Make MK itself from the password.** Not chosen: every later change of the password would then need a new database key and a new seal of every value.
2. **Use the output of Argon2id directly as the key of the cipher.** Not chosen: a new derivation uses a registered label (AGENTS.md section 3 rule 1), and the vault id would be missing from it. One more HKDF step gives both, with a function that Kexat has already.
3. **Store the Argon2id parameters in the file.** Not chosen: whoever can write the file could then choose the memory and the time that Kexat spends. The format version fixes them.
4. **A random MK, encrypted under a key from Argon2id and HKDF.** Chosen.

**Decision.**

1. **Layout.** `vault.key` in format version 2 has exactly 113 bytes. There is no length field, padding or line end.

   | # | Offset | Field | Encoding | Width in bytes |
   |---|---|---|---|---|
   | 1 | 0 | Magic | The eight ASCII characters `KEXATKEY` (hex 4B 45 58 41 54 4B 45 59) | 8 |
   | 2 | 8 | Format version | u8, value 2 | 1 |
   | 3 | 9 | Vault id | 16 raw bytes, never all zero | 16 |
   | 4 | 25 | Salt | 16 raw bytes | 16 |
   | 5 | 41 | Nonce | 24 raw bytes | 24 |
   | 6 | 65 | Encrypted MK | 32 raw bytes | 32 |
   | 7 | 97 | Tag | 16 raw bytes | 16 |

2. **The wrapping key, in two steps.**
   - **P = Argon2id** (RFC 9106), version 0x13, memory 65,536 KiB (64 MiB), 3 passes, 4 lanes, output 32 bytes. The password is the typed ASCII bytes without a line end or a terminating zero. The salt is field 4. The optional secret value and the optional associated data of Argon2 are empty. A program may compute the four lanes one after the other; the result is the same.
   - **K_file = HKDF-SHA256** (RFC 5869, Extract then Expand) with P as input key, field 3, the vault id, as salt, the encoded label `key-file-wrap/v1` as info (16 ASCII bytes, then 0x00) and 32 bytes of output. K_file has no other use.
3. **The encryption of MK.** AEAD_XCHACHA20_POLY1305 as the ADR 0013 amendment of 2026-12-30 names it. The key is K_file, the nonce is field 5, the plaintext is the 32 raw bytes of MK. The associated data is always 77 bytes:

   | # | Field | Encoding | Width in bytes |
   |---|---|---|---|
   | 1 | Label `key-file/v1` | 11 ASCII bytes, then 0x00 | 12 |
   | 2 | Fields 1 to 5 of the file | The bytes at offsets 0 to 64, as they are in the file | 65 |

4. **Labels.** Two rows join the registry in SA 5.2. Both labels keep rule 3 of the ADR 0016 amendment of 2026-12-13, and with the 0x00 none is a prefix of another label there.

   | Label | Kind of use | Key | Purpose | Status |
   |---|---|---|---|---|
   | `key-file-wrap/v1` | HKDF info | P | Derives K_file | Proposed |
   | `key-file/v1` | AEAD associated data | K_file | The encryption of MK in the key file | Proposed |

5. **Writing.** Only setup writes the file. The password has to keep the rules of the ADR 0060 amendment "the master password in the messages of 0.0.1".
   - After its look has found no vault (ADR 0060, "the master password in the messages of 0.0.1", point 6), `kexatd` compares the two typed entries, before it writes anything and before Argon2id (ADR 0045, amendment "Argon2id for the master password"). Different entries end the setup with code 31, `entries_differ`, and nothing has changed.
   - The vault id, MK, the salt and the nonce each come fresh from `getrandom`. If one of these calls fails, setup ends with an error. A later version that writes the file again, with the same password too, draws a new salt and a new nonce each time.
   - The rules of 2026-12-22 and 2026-12-30 on the create, the mode, the access control list and the flush stay.
   - The check before the commit stays too: setup opens the new vault from the disk by point 6, with the same password, and so runs Argon2id a second time. If this opening fails, for whatever reason, a failed tag included, it is a storage error and the setup leaves no vault.
6. **Opening.** In this order; the first check that fails ends it:
   1. The checks of 2026-12-22 and 2026-12-30 on the open file: regular file, owner, permission bits, link count, access control list.
   2. The read, at most 114 bytes, so a longer file is known without reading it all.
   3. Fewer than 9 bytes.
   4. A wrong magic.
   5. A format version other than 2. Version 1 is refused like every other one.
   6. A length other than 113 bytes.
   7. A vault id of 16 zero bytes.
   8. Argon2id, then HKDF.
   9. The tag. Only when it is right is there an MK, and nothing decrypted is used before that.
   10. K_db from MK (ADR 0016), the opening of the database, and the comparison of the vault id with the one in the Vault row, as before.
7. **What a failure means.**
   - **Steps 1 to 7** do not depend on the password, so the answer is the same for every password and costs no Argon2id. The result is `degraded` with reason 4 and the detail that the check has today; each check keeps its number.
   - **Step 8** fails only when the system gives no memory or a package refuses its input. That is an error of the system (ADR 0060), never code 30, and it says nothing about the password.
   - **Step 9** has one error of its own, code 30 `key_not_opened` (ADR 0060). A wrong password and a changed file give the same failure, and nobody can tell them apart, so one message names both. It does not make the vault `degraded`, and nothing is changed or deleted. The owner can try again.
   - **Step 10** fails as before.
8. **Version 1.** A file of format version 1 is not converted. Only trial vaults with made-up secrets have one. The owner moves the vault folder away and runs setup again. Kexat deletes nothing.
9. **Memory.** The password, P, K_file and MK are in the secret buffer (AGENTS.md section 7.2). The password is wiped as soon as P exists or a step before it fails, P as soon as K_file exists, and K_file as soon as the tag was checked or, at setup, as soon as MK is encrypted; the opening before the commit derives it anew. At setup the password stays until the last opening with it has run Argon2id. MK, K_db and K_val are wiped and the database is closed before `kexatd` takes the next request. The working memory of Argon2id is not locked; the ADR 0045 amendment states what follows from that.

**What replaces older text for 0.0.x.** The layout, the decoder order and the paragraph "No protection inside the file" of the amendment of 2026-12-22. In its "Check before the commit", the previous generation does not exist in 0.0.x (ADR 0016, amendment of 2027-01-01). In point 1 of that ADR 0016 amendment, the sentence that the bytes of the two files stay those of 0.1 holds for the database only.

**Security and operational implications.** No guard is loosened and no claim of SEC section 11 is added. Stated limits:

- **Guessing.** Whoever has a copy of `vault.key` can try passwords without Kexat and without a limit on the number. Each try costs one Argon2id. A weak password is found.
- **No lock after wrong tries.** Kexat does not count them. Who can ask it can copy the file as well.
- **A replaced file.** XChaCha20-Poly1305 does not bind a ciphertext to one key: a file can be made on purpose so that more than one password opens it. Whoever can replace `vault.key` and see whether it opens could so test more than one guess at a time. In 0.0.x this gives nothing new: such a program runs in the owner's account, can read the real file and test guesses on it, and can pose as `kexat` and catch the password. Whoever can replace the file without reading it is no case of 0.0.x. By our own reasoning, UNVERIFIED, one file opens under very few passwords only, because all its lengths are fixed.
- **An older file.** An older `vault.key` of the same vault still opens with the password that it was made with. 0.0.x writes the file once, so there is none.
- **A lost password.** There is no second way in. The vault cannot be opened again.

**Evidence.**

- VERIFIED 2027-01-01 (RFC 9106, https://www.rfc-editor.org/rfc/rfc9106.txt): section 4 names Argon2id with 3 passes, 4 lanes, 64 MiB, a 128-bit salt and a 256-bit tag as the second recommended option, and section 7.4 suggests it for environments with little memory; section 3.1 lists the inputs and the version number 0x13.
- VERIFIED 2027-01-01 by reading the accepted text: rule 2 of the ADR 0016 amendment of 2026-12-13 asks for a registered label at the start of every associated data.
- UNVERIFIED: how long Argon2id takes on a Mac. The pull request with the code measures it on a hosted Mac. Until the first vault of this format exists, the values of point 2 may go up by an amendment; after that, other values take a new format version.

**Vectors and tests.** Both come in the pull request of the code that they cover. For the vectors of this key file that is an exception by the maintainers' decision of 2027-01-02 (ADR 0059, amendment "a master password in 0.0.1", point 6). Other programs than Kexat make these values, so that an error of Kexat cannot hide in them. One byte of difference between them and what Kexat makes stops the merge. Whoever writes the cryptography decision also traces how the values were made. The second implementation of Argon2id is that of OpenSSL, version 3.5.5: it gives the tag of RFC 9106 section 5.3 (VERIFIED 2027-01-01 by a run of `openssl kdf` on Linux). A person runs it by hand, and its output goes into the vector file together with what is needed to run it again. The tests read only this file, so they give the same result on a machine whose OpenSSL is older or missing.

- Argon2id alone: the test vector of RFC 9106 section 5.3, which has a secret value and associated data, and one with the parameters of point 2, both checked against OpenSSL.
- The whole file: one vector with a fixed made-up password, vault id, salt, nonce and MK, which gives P, K_file, the 77 bytes and the 113 bytes. An independent implementation written from this text gives the same bytes. Its password has the shortest allowed length; a second vector has one of the longest, with a space and the characters 0x20 and 0x7E at its ends.
- Refused before Argon2id, which a test shows by the error: 0, 8, 9, 112 and 114 bytes; a wrong magic; versions 0, 1 and 3; a whole file of version 1 with its 57 bytes; an all-zero vault id; and a file with two faults, where the first check in the order gives the reason.
- Refused with `key_not_opened`: a password that differs in one character, in letter case, or by one character more or less at the end; and one changed bit in each of fields 3 to 7.
- After a wrong password both files are unchanged byte for byte, and the right password opens the vault.
- Setup: different entries leave no folder; two setups with the same password give different salts, nonces and files; a key file damaged before the check before the commit leaves no vault and gives the storage error.
- The decoder joins the fuzz target FZ-11 in place of the one for version 1. The steps after it are not part of it.

**Consequences and accepted compromises.** Every command that needs the vault pays for one Argon2id, and setup for two. Vaults of earlier builds of 0.0.1 do not open any more.

**Revisit conditions.** The vault is to take a real secret, or 0.1 is to get a master password: then a file that binds itself to one key is judged again. A further way in, such as Touch ID or a recovery key, or a change of the password is built. The measurement shows that the values of point 2 are too slow or can go up.
