# Reading record: product code of 28 cryptography crates

This record says what a reading of the product code of 28 packages of [packages.sha256](packages.sha256) found: 18 packages read for how Kexat calls them, 7 that wipe, compare or hash, and 3 small helpers under them (`ctutils`, `cmov`, `crypto-common`), which the first 25 readings left open. [ADR 0045](../../docs/adr/0045-rust-cryptography-library-set.md) names them or brings them in. [AUDIT.md](AUDIT.md) covers the code of the set that runs during a build. This record admits nothing.

## Scope and limits

- **Build read:** target `aarch64-apple-darwin`, release, debug assertions and overflow checks off, no `--cfg` except `sha1_backend="soft"`, and the features that each entry names. Another build is not covered.
- **Date and method:** 2026-12-27, and 2026-12-30 for the three helpers. AI agents read the published packages as text, one reader per package, and no second reader checked the result. Nothing was built and nothing from a package was run. This is no independent review (ADR 0042).
- **Files:** every source file that this build compiles was read in full, except where an entry says otherwise. Each entry names the files left out and the condition that leaves them out. Tests, benches, examples and test vectors were not checked. The source files of a package are those that `tar -tzf <name>-<version>.crate | grep '/src/.*\.rs$'` lists, 225 in the 25 packages of the first date and 24 in the three helpers. The files that the entries name as left out were compared with the `mod` declarations of each package and their conditions (2026-12-27).
- **Not shown for any package:** that the arithmetic is right for every input, that an operation takes constant time, that a wipe in the source survives in the built program, and that the output matches known-answer vectors.
- **Not covered:** the other packages that these 28 call. The curve arithmetic and most of the field arithmetic are in `curve25519-dalek`, `primeorder`, `primefield`, `wnaf`, `crypto-bigint` and `elliptic-curve` (`p256` holds its own field and scalar reduction, `src/arithmetic/field/field64.rs` and `src/arithmetic/scalar/scalar64.rs`). Single lines of some packages were read to follow a call.
- **No finding stated in this record asks for another version or another feature.** No code of these packages opens files, uses the network, starts processes or reads the environment when the program runs. Only `getrandom` has a build script. An entry without a line "Unsafe" compiles no `unsafe` block.
- **Places** are lines of the published package of the named version. The calls that Kexat's code may make are the subject of ticket [#366](https://github.com/quiet-node/kexat/issues/366).

**Unwiped copies.** "Unwiped" means that the source has no wipe for the value. Whether a compiled program keeps the copy cannot be seen in the source; that is for the memory search of `F2/S-2`. The copies are listed in ticket [#432](https://github.com/quiet-node/kexat/issues/432). An entry gives the numbers of that list, "kind only" and "no planned call" for its two lists without numbers, and the place itself where the ticket does not list it. No feature wipes any of these copies.

## `chacha20poly1305` 0.11.0

- SHA-256 `9b89e1c441e926b9c82a8d023f6e1b7ae0adcfaa7d621814e4d60789bac751cb`. Features `alloc`, `zeroize`. Left out: no file; the aliases for 8 and 12 rounds (`reduced-round` off).
- **63 lengths panic where an error is documented.** For 274,877,906,817 to 274,877,906,879 bytes the length check passes (`src/cipher.rs:58`, `src/cipher.rs:81`) and the keystream call panics (`src/cipher.rs:66`, `src/cipher.rs:93`). A length cap before the call, such as the 1 MiB of the proposed layout of ADR 0013, keeps this out of reach; without one it is a panic of the vault. On opening, the tag is checked first, so only a holder of the key reaches it.
- **Its feature `zeroize` is not enough.** The feature wipes the package's own key on drop (`src/lib.rs:301-304`) and its local copy of the one-time key (`src/cipher.rs:40-43`), and turns on `chacha20/zeroize`. It turns on neither `poly1305/zeroize` nor `cipher/zeroize` (`Cargo.toml:62-65`). The `Poly1305` state is wiped only with the feature `zeroize` of `poly1305`. The keystream buffer, whose first block is the one-time key (`src/cipher.rs:25-26`, `src/cipher.rs:36-37`), is wiped only with the `zeroize` of `block-buffer`. `cipher/zeroize` turns that on, and so does `digest/zeroize`, which the `zeroize` of `sha2`, `sha1` and `hmac` turns on in a program that contains them. Kexat names the feature of `cipher` so that the wipe does not depend on another crate (ADR 0045, amendment of 2026-12-26 on exact versions, Proposed). A missing wipe shows no message.
- **Reduced rounds are not closed off.** `ChaChaPoly1305<C, N>` is public (`src/lib.rs:217`, `src/lib.rs:258-262`), so a manifest that names `chacha20` can build it with `ChaCha8` although `reduced-round` is off.
- **The tag is checked before any decryption** (`src/cipher.rs:85-97`), in a comparison through `ctutils`. After a failure the buffer still holds the ciphertext. Nothing in the types prevents a repeated nonce; a repeat under one key repeats the keystream and the one-time key.
- Caller rules: check the length cap before sealing and opening. Use only `ChaCha20Poly1305` or `XChaCha20Poly1305`, as PRD OQ-109 is ruled, never the generic type. Seal and open in place on the secret buffer. Derive no meaning from the one opaque error. Keep the object short-lived and do not clone it (`src/lib.rs:283-294` copies the key).
- Unwiped: 8, kind only.

## `chacha20` 0.10.2

- SHA-256 `65c35e4b699c7e15ccbe7ee35c005e4fc0a278d22238a2857e6ce2dadeda1b06`. Features `cipher`, `rng`, `xchacha`, `zeroize`; `rng` is on only because of `age`. Left out: `src/legacy.rs` (feature `legacy`), `src/backends/soft.rs` (this target takes the NEON branch, `src/backends.rs:27-30`; read all the same), `avx2.rs`, `avx512.rs` and `sse2.rs` (x86).
- Unsafe: 4 blocks (`src/lib.rs:291`, `src/rng.rs:85`, `src/backends/neon.rs:139`, `src/backends/neon.rs:147`) and 8 private `unsafe fn`. Sound as read: NEON is chosen at compile time, every load and store has a fixed size inside its array, and no safe public call can pass another size. It relies on `vst1q_u64` accepting a pointer aligned to 4 bytes (`src/backends/neon.rs:85-88`, `src/backends/neon.rs:106-109`), which was not checked in the standard library.
- **One block of keystream produces eight.** `gen_ks_block` (`src/backends/neon.rs:132-142`) fills 512 bytes, uses 64 and wipes none. In the AEAD these are the one-time key and the pad of the first 448 bytes of the message. For a secret of up to 448 bytes, which covers most passwords and tokens, that memory and the stored ciphertext give the plaintext without the key.
- **`hchacha` leaves a state that leads back to the key** (`src/xchacha.rs:114-140`), and the subkey (`src/xchacha.rs:59`). This is stated as a fact and decides nothing on PRD OQ-109.
- **Block-level calls repeat keystream without a message.** There the 32-bit counter of the IETF variant wraps to 0 (`src/backends/neon.rs:33`), and the keystream repeats from the block that carries the one-time key. The checked calls of `cipher` stop before that.
- **Random generators are compiled in.** They give out their seed as plain bytes (`src/rng.rs:282-313`), can be set back to repeat output (`src/rng.rs:224-267`), compare seeds with a test that is not constant time (`src/rng.rs:176-182`) and accept a 64-bit seed. `SeedableRng` for `ChaChaCore` with the IETF variant panics on every call (`src/rng.rs:35-42`, `src/lib.rs:158`).
- **Fewer rounds need no feature.** `ChaCha8`, `ChaCha12` and their XChaCha forms are public (`src/lib.rs:22`, `src/lib.rs:34`), and `Rounds` is open to foreign types, a count of 0 included (`src/lib.rs:53-56`).
- An unknown value of the `cfg` `chacha20_backend` is not refused; NEON is used.
- Caller rules: do not call this package directly, neither the cipher types nor `hchacha`, `ChaChaCore`, `set_block_pos` or a generator. Do not use `StdRng` of `rand`, which is `ChaCha12Rng`. Random bytes come from `getrandom` only.
- Unwiped: 3, 7, kind only.
- Not judged: whether registers that hold key rows reach the stack at a thread switch or a signal; the NEON output for each batch size, for which vectors should cover lengths around 64, 448, 512 and 576 bytes.

## `poly1305` 0.9.1

- SHA-256 `6e2d0073b297041425c7c3df6eb4792d598a15323fe63346852b092eca02904c`. Features `zeroize`. Left out: `src/backend/autodetect.rs` (read all the same), `src/backend/avx2.rs` and `avx2/helpers.rs` (x86), `src/fuzz.rs` (x86 with AVX2, fuzzing or test). This target always uses the soft code.
- Unsafe: 1 block (`src/lib.rs:126-128`), sound: it wipes a state of 14 plain `u32` values, for which zero is valid.
- **The wipe depends on the one feature.** Without `zeroize` the destructor is empty (`src/lib.rs:122-130`) and the one-time key stays.
- **One-time use is not enforced.** The type is `Clone` (`src/lib.rs:60`) and `new` takes a key any number of times; two tags under one key for different messages let an attacker work out the key.
- The plain additions and multiplications of the state were followed with their size bounds; none can wrap.
- Caller rules: do not call it. Never compare a tag with `==`: `Tag` is a plain array, and that comparison is not constant time.
- Unwiped: 8.
- Not judged: whether 32-by-32-bit multiplication has a fixed duration on every Apple core in use.

## `cipher` 0.5.2

- SHA-256 `e8cf2a2c93cd704877c0858356ed03480ff301ee950b43f1cbe4573b088bfa6c`. Features `alloc`, `block-buffer`, `stream-wrapper`, `zeroize`. Left out: `src/dev.rs` and `src/dev/` (feature `dev`), the padding functions of `src/block.rs` (feature `block-padding`).
- **A call that promises an error can panic.** `try_seek` with a negative `i32` that is no multiple of 64 stops at an `expect` (`src/stream.rs:310`). The AEAD seeks only with a constant `u64`, and Kexat does not seek.
- **The keystream buffer keeps all but the first byte of the one-time key until the drop,** or until a tail block overwrites it: the buffer keeps its position in that byte, and a `seek` to a block boundary changes nothing else in the buffer (`src/stream/wrapper.rs:153-159`). The drop wipes it only with the `zeroize` of `block-buffer`, which `cipher/zeroize` turns on, as other crates of this set can; with `cipher/zeroize` the compiler also checks the wipe (`src/stream/wrapper.rs:222-228`).
- **Calls without a limit check are public** and repeat keystream after the end without a message: `unchecked_*` (`src/stream.rs:58-106`) and the block-level calls (`src/stream/core_api.rs:52-92`). `apply_keystream`, `write_keystream` and `seek` panic at the end; `try_apply_keystream`, `try_write_keystream` and `try_seek` return an error and leave the data unchanged, apart from the panic above.
- Caller rules: do not call it; a stream cipher alone gives no integrity. If a later change needs seeking, use `u64` positions and the `try_` calls.
- Unwiped: 7.

## `aead` 0.6.1

- SHA-256 `1973cfbc1a2daf9cf550e74e1f088c28e7f7d8c1e1418fb6c9dc5184b7e84c99`. Features `alloc`. Left out: `src/dev.rs` (feature `dev`); the parts under `bytes`, `arrayvec` and `getrandom`.
- **`decrypt` returns the secret in an ordinary `Vec<u8>`** (`src/lib.rs:207-216`): not locked, not wiped on drop, able to grow, which AGENTS.md section 7.2 does not allow. `encrypt` copies the plaintext into a `Vec` first (`src/lib.rs:195-205`) and frees it unwiped after an error. `decrypt` also copies the whole input before the tag check (`src/lib.rs:213`), so only a cap before the call limits the memory; a failed allocation ends the process.
- **Associated data can be left out without a message.** A bare slice becomes a `Payload` with empty associated data (`src/lib.rs:432-436`). If both sides make this mistake, everything works and the value is bound to no vault, item or version.
- **`{:?}` of a `Payload` prints the message** (`src/lib.rs:420-430`).
- **A full buffer leaves a half-finished seal.** `encrypt_in_place` encrypts first and then appends the tag (`src/lib.rs:275-279`). If the append fails, as it can in a buffer of fixed capacity, the buffer holds ciphertext without a tag and the nonce is used. A second attempt with the same buffer and nonce turns it back into plaintext and tags that.
- `decrypt_in_place` refuses an input shorter than the tag (`src/lib.rs:299`), changes nothing when the tag is wrong and shortens the buffer only on success (`src/lib.rs:314`). A `Buffer` whose length and slice disagree makes it panic (`src/lib.rs:309`).
- Caller rules: never call `encrypt` or `decrypt`; the feature `alloc` cannot be relied on to remove them, because `age` asks for it too. Use `encrypt_inout_detached` and `decrypt_inout_detached` on the secret buffer and store the tag separately. With `encrypt_in_place`, reserve 16 bytes first and treat every error as final for that buffer and nonce. Never build a `Payload` from a bare slice and never format one. Wrap the AEAD in one function that takes the associated data as a required typed argument. Do not use the deprecated `AeadInPlace`.
- Unwiped: 13.

## `universal-hash` 0.6.1

- SHA-256 `f4987bdc12753382e0bec4a65c50738ffaabc998b9cdd1f952fb5f39b0048a96`. It has no features. Left out: nothing.
- The tag comparison goes over all 16 bytes through `ctutils`, with one branch on the result (`src/lib.rs:137`). After a refused forgery the right tag for the attacker's message stays in memory, which matters only to someone who can read that memory.
- Caller rules: do not call it. `update_padded` (`src/lib.rs:100-110`) pads with zeros, so messages that differ only in trailing zeros give the same value unless the lengths are authenticated, which the AEAD does. Never compare the result of `finalize` with `==`.
- Unwiped: 11.

## `inout` 0.2.6

- SHA-256 `3a580c13f0ffc335ef42dd3f6b1a41b726051c5e1656d9a3aa6fddb3c5dfbbf9`. No features. Left out: no file; with `block-padding` off, `PadError` and the padding code of `src/reserved.rs:161-261`, which were read all the same.
- Unsafe: 24 blocks (`src/inout.rs` 10, `src/inout_buf.rs` 10, `src/reserved.rs` 4) and 3 `unsafe fn from_raw`. Sound for any safe caller, as read: every safe constructor starts from one `&mut` or from `&` and `&mut`, and checks the lengths; every offset is asserted or derived from the length. It relies on `Array<T, N>` having the layout of `[T; N]`. The package allows undocumented `unsafe` blocks (`src/lib.rs:11`), so these reasons are the reader's and not the author's.
- **Plaintext passes through unwiped locals** (`src/inout.rs:189-198`, `src/inout.rs:212-223`), up to 512 bytes at a time with NEON, when sealing and when opening. Even with a locked, wiped buffer and calls in place, opening a value can leave plaintext on the stack.
- `get`, `split_at` and `xor_in2out` assert their bounds, and `into_chunks` with an array size of 0 divides by zero. The callers in this set pass fixed sizes and matching lengths.
- Caller rules: build buffers only from `&mut [u8]` or with `InOutBuf::new`, and handle its error. Never call `from_raw`, which would be a new `unsafe` site.
- Unwiped: 12.
- Not judged: agreement with the unsettled aliasing rules of Rust in every case; a run under Miri would show more.

## `hkdf` 0.13.0

- SHA-256 `4aaa26c720c68b866f2c96ef5c1264b3e6f473fe5d4ce61cd44bbe913e553018`. No features; it has none named `zeroize`. Left out: no file; the `Kdf` implementation (dependency `kdf` off).
- **The pseudorandom key is unwiped** (`src/lib.rs:61-65`, `src/lib.rs:94-97`). Whoever finds its 32 bytes can derive every key of that input and salt, for every `info` label.
- **Every derived key is left in a second place.** `expand_multi_info` keeps each output block in plain arrays (`src/lib.rs:135`, `src/lib.rs:157-162`); for a 32-byte key with SHA-256 one block is the whole key. Expanding into the secret buffer does not avoid this.
- **An ignored error gives a key of zeros.** Above 8,160 bytes for SHA-256, `expand` returns `InvalidLength` before it writes (`src/lib.rs:138-140`), so a buffer that was zero stays zero.
- **The build cannot assert the wipe.** Neither `GenericHkdf` nor `Hmac` implements `ZeroizeOnDrop`, although their fields are wiped with the `zeroize` features of the hash crate and of `digest` on.
- An empty input key, an empty output and an empty `info` are accepted. No `expect` in the package can fire.
- Caller rules: use `Hkdf<Sha256>`, never `SimpleHkdf`, which never wipes its key. Check that the input key has its fixed length and is not empty. Never drop the `Result` of `expand`. Salt and input have the same type, so a swap compiles: wrap derivation in one function with typed arguments and the registered label (ADR 0016). Pass one encoded `info`, because `expand_multi_info` joins its parts without lengths. Use `from_prk` only for uniform keys; it checks the length only. Run each derivation inside the function with the stack wipe that ADR 0045 names (Proposed).
- Unwiped: the two places above, whose kinds the records name already; no planned call.

## `hmac` 0.13.0

- SHA-256 `6303bc9732ae41b04cb554b844a762b4115a61bfaa81e3e83050991eeb56863f`. Features `zeroize`. Left out: nothing.
- **The key is unwiped after setup, with the feature on.** The padded key stays in a local, at the end XORed with 0x5C (`src/block_api.rs:54-68`, `src/block_api.rs:153-169`; `src/utils.rs:10-31`). The feature only passes on to `digest/zeroize` (`Cargo.toml:44`). Each TOTP code can leave the seed, and each HKDF step the salt or the pseudorandom key. A memory search for the seed alone misses this residue; it has to look for the seed XOR 0x5C and XOR 0x36 too.
- **`SimpleHmac` and `SimpleHmacReset` never wipe the key,** which they hold for their whole life. In this set `rfc6979` uses `SimpleHmac` for ECDSA signing, which ADR 0045 does not admit for Kexat.
- **The hash states are wiped only by the hash crate:** `HmacCore` has no destructor (`src/block_api.rs:14-17`), so the wipe needs `zeroize` of `sha2` and of `sha1`.
- **Any key length is accepted** (`src/utils.rs:15-16`). An empty key works, a key with zero bytes added up to the block size gives the same MAC, and a key longer than the block gives the same MAC as its hash.
- Caller rules: use `Hmac`, not the `Simple` types and not `block_api`, where a second `finalize_fixed_core` gives a wrong result (`src/block_api.rs:81-90`). Refuse an empty TOTP seed. Check a tag as the entry of `digest` says.
- Unwiped: the first finding, whose kind the records name already; the inner hash output in a local of each finalization (`src/block_api.rs:82`, `src/block_api.rs:182`), which the corrections amendment of ADR 0045 names; kind only; no planned call.

## `sha1` 0.11.0

- SHA-256 `aacc4cc499359472b4abe1bf11d0b12e688af9a805fa5e3016f9a386dc2d0214`. Features `zeroize`, with `--cfg sha1_backend="soft"`. Left out: `aarch64_sha2.rs`, `x86_sha.rs` and `loongarch64_asm.rs` in `src/compress/` (the `cfg` is taken first, `src/compress.rs:2-4`).
- **The choice of the backend fails without a message.** If the `cfg` is missing or misspelt, `aarch64_sha2.rs` is compiled and used after detection (`src/compress.rs:33-63`): `unsafe` code that this record does not cover. Item 5 of the ADR 0045 amendment on exact versions, which asks for exactly this argument in every command for `sha1`, is therefore needed. Only the recorded compiler command shows that a build passes it.
- **The state can be taken out as plain bytes** with `serialize` of `Sha1` (`src/block_api.rs:112-121`); `Hmac` does not offer it.
- The length counter wraps at 2^61 bytes without a message (`src/block_api.rs:47`, `src/block_api.rs:57`). No input of Kexat comes near this.
- Caller rules: use it only as `Hmac<Sha1>` for TOTP. SHA-1 is broken for collisions: never use it for a hash, an identifier or a signature. Do not call `compress`, `serialize` or `deserialize`.
- Unwiped: message block and schedule (`src/compress/soft.rs:196-205`, `src/compress/soft.rs:245-255`; for HMAC the TOTP seed XOR the pad) and a copy of the last state (`src/block_api.rs:59`); the records name both kinds already.

## `p256` 0.14.0

- SHA-256 `d2c9239b2dbc807adbbe147e8cf72ea7450c3a0aabe62cb8e75ff4ec22e1f72a`. Features `arithmetic`, `digest`, `ecdh`, `ecdsa`, `ecdsa-core`, `sha2`, `sha256`. Left out: `src/arithmetic/tables.rs` (feature `precomputed-tables`; read all the same), `hash2curve.rs` (feature `hash2curve`), `field32.rs` and `scalar32.rs` (32-bit targets), `src/test_vectors*` (tests).
- No `unsafe` block, but also no `forbid(unsafe_code)`: a later version could add one without a change of a lint line. The same holds for `hpke` and `x25519-dalek`.
- **High-S signatures are accepted** (`NORMALIZE_S` is `false`, `src/ecdsa.rs:60`). For every valid `(r, s)` the pair `(r, n - s)` is valid too, and anyone who sees one can write the other. A rule such as "this signature was seen before" therefore stops no replay; single use rests on `request_id` (ADR 0011). Kexat must not refuse high-S either: whether the Secure Enclave gives only low-S signatures is not known from the package.
- **Signing, key generation and key agreement are in the build** (`src/ecdsa.rs:65`, `src/lib.rs:116-138`, `src/ecdh.rs:46-54`), and `p256::elliptic_curve` reaches them by a second path (`src/lib.rs:31`). "Verify only" is a rule for Kexat's code and not a property of the build.
- `Debug` of `Scalar` prints the number (`src/arithmetic/scalar.rs:662-666`).
- Recomputed with separate arithmetic and correct: the curve constants, the reduction constant, that one subtraction in the scalar reduction is enough (`src/arithmetic/scalar/scalar64.rs:69`; its comment names a wider range and is wrong), and the exponent of the square root. A compressed key without a point is refused.
- Caller rules: use only `VerifyingKey`, `Signature` and the call of the entry of `ecdsa`. No `SigningKey`, `SecretKey`, `Scalar`, `NonZeroScalar`, `ecdh`, `elliptic_curve`, `PublicKey`, `ProjectivePoint` or `AffinePoint`. Never compare, deduplicate or identify by a P-256 signature.
- Unwiped: none in verification.
- Not judged: the point operations, which are in other packages; the code that macros of `primefield`, `elliptic-curve` and `wnaf` write into this one; whether real Secure Enclave signatures and keys pass. One wrong carry on a rare input is what reading misses, so edge-case vectors from an independent implementation are needed.

## `ecdsa` 0.17.1

- SHA-256 `b31635845eb6b8be1cc614f7362b617641f5cac177e88da15cc759461c832d53`. Features `algorithm`, `der`, `digest`. Left out: `src/dev.rs` (feature `dev`); the parts under `alloc`, `pkcs8`, `pem`, `serde` and `sha2`.
- **A prehash of any length is accepted, and for an empty or all-zero one anyone can forge a signature.** `verify_prehash` (`src/verifying.rs:161-163`) and `hazmat::verify_prehashed` (`src/hazmat.rs:138`) have no length check, although the documentation of the trait promises an error. For the number 0, a valid signature for any public key can be made without a secret. Of a longer input only the first 32 bytes count (`src/hazmat.rs:174`), and all statements of one vault under ADR 0011 share theirs; a shorter one counts as a small number. A buffer not yet filled, or the statement in place of its digest, would become a forged approval without an error. `Verifier::verify` does not reach this.
- **Key recovery does not verify.** `recover_from_prehash`, `recover_from_msg` and `recover_from_digest` (`src/recovery.rs:320-393`) return some key, without checking it, in nearly every case where `r` is the x coordinate of a curve point and the recovery id is not the reduced kind: for about half of arbitrary pairs of message and signature, and for nearly every real signature.
- **The caller's types choose the digest** in `verify_digest` (`src/verifying.rs:141-155`), a weak or truncated one included, and `SignatureWithOid::new` accepts any identifier under the ECDSA arc (`src/lib.rs:530-536`).
- **One key has up to three spellings.** `from_sec1_bytes` accepts 65 bytes with tag `04`, 33 bytes with `02` or `03`, and, against its documentation (`src/verifying.rs:81-84`), 33 bytes with `05`, which for some keys decodes to the negated key. This gives no forgery, but comparing key bytes and comparing decoded keys can disagree, and a `key_id` is the hash of one encoding. Hybrid tags, trailing bytes, coordinates out of range, points off the curve and the identity are refused.
- The DER decoder (`src/der.rs:90-114`) accepts only the minimal form. Every constructor of `Signature` refuses `r` or `s` that is zero or not below the group order (`src/lib.rs:237-246`). `der::Signature` (`DerSignature`) checks only the form and a length of at most 32 bytes for each number; its verify calls convert it to `Signature` first (`src/verifying.rs:274`, `src/verifying.rs:288`). Kexat must not take a parsed `DerSignature` as checked. No panic is reachable with P-256 and hostile bytes.
- Caller rules: verify only with `Verifier::verify` and the complete stored statement bytes. Check an approval key, and a P-256 host key of `session-bind`, for 65 bytes and tag `04` before decoding. Read an approval signature with `Signature::from_der` only. For `session-bind`, refuse negative, over-long and non-minimal numbers, pad to 32 bytes on the left and call `Signature::from_scalars`. Do not name this package in Kexat's manifest. Tests: the forged signature for the empty prehash fails, `(r, n - s)` of a consumed approval does not work again, and every refused form has a case.
- Unwiped: no planned call; verification holds no secret.
- Not judged: whether the DER output of the Secure Enclave always passes this strict decoder; nonce generation (`rfc6979`).

## `ed25519-dalek` 3.0.0

- SHA-256 `6ebaa1a2bf1290ab3bfe5a7b771d050ebffab2711c19a81691c683a5144a25de`. Features `fast`, `zeroize`. Left out: `src/batch.rs` and `src/batch/` (feature `batch`), `src/context.rs` (feature `digest`), `src/verifying/stream.rs` (feature `hazmat`); the parts under `pkcs8`, `serde`, `rand_core` and `legacy_compatibility`.
- **The non-strict check accepts forgeries for weak keys.** `verify`, `multipart_verify` and their `async` forms (`src/verifying.rs:567-586`) and `SigningKey::verify` (`src/signing.rs:337`) refuse neither a key nor an `R` of small order. `VerifyingKey::default()` is the identity (`src/verifying.rs:67`), for which one signature fits every message. With such a key, a manifest or a `session-bind` signature could be forged. `verify_strict` (`src/verifying.rs:367-390`) refuses both. All of them check that `S` is below the group order and `R` canonical; none refuses a key with a small-order part added to a normal point.
- **`verify_strict` accepts a key in a non-canonical encoding,** although the comment at `src/verifying.rs:64-65` says otherwise. Nobody is known to hold a private key for the points concerned, so this gives no forgery, but "accepted" does not mean "canonical": the check of the compiled-in key (ADR 0041) has to be separate code. For `session-bind`, comparing the host key bytes with the recorded bytes settles it.
- **Every key load and every signature leaves the expanded key unwiped** (`src/signing.rs:866`, `src/hazmat.rs:86-93`), and every signature also its nonce and the product with the key (`src/signing.rs:924`, `src/signing.rs:933`), and a copy of the nonce prefix, which is passed by value (`src/signing.rs:921`). Each of these, with the signature and the signed message, gives the signing scalar, which is enough to sign, even if Kexat dropped `SigningKey` at once. The feature wipes `SigningKey` and `ExpandedSecretKey` only.
- **The interface invites seed copies.** `SecretKey` is a plain `[u8; 32]` with `Copy` and `Debug` (`src/signing.rs:70`); `try_from`, the by-value `From`, `to_bytes`, `to_keypair_bytes`, `to_scalar` and `Clone` each leave or return another copy.
- Signing needs no random source, and no public call takes a foreign public key (`src/signing.rs:149-158`, `src/signing.rs:919-935`), which closes the known attack with one. No panic is reachable. All errors look alike, so the log cannot name a reason.
- Caller rules: verify only with `verify_strict`; never `VerifyingKey::default()` or a key built from an `EdwardsPoint`. A test checks that `from_bytes` accepts the compiled-in key, that `is_weak()` is false, that `to_edwards().is_torsion_free()` is true (`is_weak` tests only for a small order, `src/verifying.rs:200-202`) and that `to_edwards().compress()` gives the same bytes. Keep `legacy_compatibility`, `batch`, `hazmat` and `digest` off; the first loosens the check of `S` in every verify call. Create `SigningKey` with `from_bytes` on a reference into the locked buffer, sign with `try_sign` and drop it at once. Cap the length of the data to sign. Give `verify_strict` every byte of the manifest response after the 64 of the signature.
- Unwiped: 1, 2, kind only.
- Not judged: whether `verify_strict` refuses a signature that a real SSH server makes; faults during signing, against which Kexat could verify its own signature before sending it.

## `ed25519` 3.0.0

- SHA-256 `29fcf32e6c73d1079f83ab4d782de2d81620346a5f38c6237a86a22f8368980a`. No features. Left out: `src/pkcs8.rs` (feature `pkcs8`); the parts under `alloc`, `serde`, `zerocopy` and `zeroize`.
- **A `Signature` is not a checked signature.** The constructors check the length and nothing else (`src/lib.rs:327-352`); `R` and `S` are checked only in the verify call. No log text or comment may call a parsed value valid.
- Caller rules: use `from_bytes` or `from_slice` with its error; the SSH signature blob holds exactly 64 bytes. Do not use the text parser (`src/hex.rs:49-87`), which accepts two spellings.
- Unwiped: none.

## `signature` 3.0.0

- SHA-256 `28d567dcbaf0049cb8ac2608a76cd95ff9e4412e1899d389ee400918ca7537f5`. Features `digest`, `rand_core`. Left out: no file; the parts under `alloc`.
- **One trait stands for the wanted and the unwanted check.** `Verifier::verify` (`src/verifier.rs:9-18`) is the P-256 call that Kexat plans and also the non-strict check of Ed25519. A check of allowed items by path cannot tell them apart. It needs the receiver type, or a rule that only the one module that verifies P-256 imports the trait and that this module does not name `ed25519_dalek`. Whether a tool can see the receiver type was not tried.
- **`sign` and the other short names panic on an error** (`src/signer.rs:15-17` and later). For the Ed25519 key the error never happens; `try_sign` avoids the question.
- `async` forms of `Signer`, `RandomizedSigner`, `Verifier` and `MultipartVerifier` exist by blanket implementation (`src/signer.rs:278`, `src/signer.rs:340`, `src/verifier.rs:77`, `src/verifier.rs:96`) and are further names for the same calls.
- Caller rules: `Signer::try_sign` for Ed25519 and `Verifier::verify` for P-256, and nothing of `hazmat` or of the digest, multipart, random and `async` traits. Never write a function that is generic over `Verifier<S>`: it hides which check runs.
- Unwiped: none.

## `hpke` 0.15.2

- SHA-256 `34d620bb85b79e01a3447fa82ac496a7b8e1c4e63d961c18593f0a80f2f4741b`. Features `alloc`, `chacha`, `getrandom`, `hkdfsha2`, `mlkem`, `nistp`, `shake`, `x25519`; those that Kexat does not ask for come from `x25519` and `age`. Left out: `src/aead/aes_gcm.rs` (feature `aes`), `src/kat_tests.rs` and `src/test_util.rs` (tests). The Base and X-Wing paths were followed call by call; the files of the NIST and pure ML-KEM KEMs were read once, without their calls into other packages.
- No accepted record gives Kexat's own code a use of this package or of `x25519-dalek` in the first release: only slot L uses HPKE, and it is not in that release (ADR 0016). Both are in the program because of `age`.
- **Checked and holding on the X25519 Base path:** an all-zero shared secret is an error on both sides (`src/dhkex/x25519.rs:150-159`); private keys are clamped (`src/dhkex/x25519.rs:88-112`); the encapsulated key enters the derivation as received; the message counter cannot wrap (`src/aead.rs:108-111`, `src/aead.rs:292-294`); a failed open does not move it (`src/aead.rs:303-306`); wrong lengths give typed errors. No hostile input was found that makes this path panic.
- **The derived X25519 private key stays in a plain array** (`src/kdf/two_stage_kdf.rs:195-206`, `src/dhkex/x25519.rs:172-178`), although the same step wipes it for the NIST curves and X-Wing. For an encapsulation the copy opens that message; for a generated key pair it is the whole key.
- **Four HKDF pseudorandom keys over secrets are dropped unwiped** (`src/kdf/two_stage_kdf.rs:39`, `src/kdf/two_stage_kdf.rs:149-150`, `src/kdf/two_stage_kdf.rs:200`, and `src/kdf/two_stage_kdf.rs:235`, which only the key derivation of the NIST curves reaches). The one at `src/kdf/two_stage_kdf.rs:149-150` is computed for every backup file key that `age` wraps or unwraps, and it opens that file key. The HMAC contexts are wiped only because `zeroize` of `sha2` is on; Kexat, `age` and `age-core` ask for it, `hpke` does not (`Cargo.toml:205-208`).
- **A failure of the random source is a panic** in `setup_sender`, the single-shot seals and `gen_keypair` (`src/setup.rs:101`, `src/single_shot.rs:56`, `src/single_shot.rs:124`, `src/kem.rs:76`, and `encap` at `src/kem.rs:137`), and no call gives a typed error for it. It fails closed.
- **Every 32-byte string is a valid private key,** 32 zero bytes included (`src/dhkex/x25519.rs:88-112`, `src/kem/xwing.rs:90-102`). A caller that ignored an error while filling the buffer gets no second warning.
- **Nothing limits the suite or the mode:** they are types and an enum of the caller, and no peer can choose them. The single-shot functions show the suite only in their type arguments, and `to_bytes` is one trait method for public and private keys, so a check of allowed items by path sees neither; the variants `Psk`, `Auth` and `AuthPsk` have to be told apart from `Base`.
- **A small-order recipient key is found at encapsulation, or with X-Wing not at all** (`src/dhkex/x25519.rs:60-68`, `src/kem/xwing.rs:365-376`). `age` checks it when it parses a recipient, and the ML-KEM part still protects the X-Wing secret without that check. The two X-Wing types share one identifier (`src/kem/xwing.rs:184`, `src/kem/xwing.rs:316`).
- **Errors tell failures apart:** a small-order key, a wrong tag and a wrong length differ (`src/lib.rs:161-203`), which matters where PD-10 asks for refusals that cannot be told apart.
- **`seal`, `open`, `single_shot_seal` and `single_shot_open` need the feature `alloc`,** which Kexat does not ask for: they compile only while `age` is in the build. The `inout_detached` forms do not need it.
- Not used by Kexat or `age`: an empty PSK is accepted, authenticates nobody and is not the same as Base (`src/op_mode.rs:28-29`, `src/op_mode.rs:43-44`, `src/op_mode.rs:109`); the authenticated modes with X-Wing or ML-KEM panic; export-only contexts panic on `seal` and `open`, and at setup with a SHAKE or TurboSHAKE derivation; that derivation panics on an `info`, PSK or PSK id of 65,536 bytes or more (`src/kdf/one_stage_kdf.rs:236-237`) and leaves its whole output unwiped.
- Caller rules, if a later record admits a use: name the suite once as types (`X25519HkdfSha256`, `HkdfSha256`, `ChaCha20Poly1305`), with `Base` only. Encapsulate once per message with the single-shot `inout_detached` calls. Never call a `_with_rng` function (a fixed generator makes the encapsulation deterministic), `derive_keypair`, `gen_keypair`, `encap`, `decap`, `danger`, `export`, `write_exact` (it panics on a wrong length, `src/util.rs:125-134`), the export-only type or the SHAKE derivations. Refuse an all-zero private key. Map every error to one code. Keep no `PrivateKey` longer than one call: it is `Clone` and not locked. Start `info` with a registered label (ADR 0016). Base mode does not show who sent a message, so never treat an opened one as authentic.
- Unwiped: 4, 5, 9, 13, kind only, no planned call; also the X-Wing private key by value and in temporaries (`src/kem/xwing.rs:54`, `src/kem/xwing.rs:98`, `src/kem/xwing.rs:107`, `src/kem/xwing.rs:329`), which for backups is the identity that the records name.
- Not judged: agreement with the RFC 9180 vectors (the labels were compared only with the pseudocode that the package quotes) and with the drafts of X-Wing and ML-KEM, which were not opened.

## `x25519-dalek` 3.0.0

- SHA-256 `e7e8131a03190127fb2263afc72b322ecadae46b6ff8c6f399ff5d02f5559af6`. Features `default`, `precomputed-tables`, `static_secrets`, `zeroize`. Left out: no file; `ReusableSecret` (feature `reusable_secrets`), the two `random` functions (feature `getrandom`), the `serde` derives.
- **A zero shared secret is not an error** (`src/x25519.rs:212-214`). The package's only check for it is `was_contributory` (`src/x25519.rs:335-337`), and nothing warns when that call is missing. `hpke` compares the bytes itself (`hpke` `src/dhkex/x25519.rs:154`), and the X-Wing type of `age` has its own check.
- **The function `x25519` checks nothing and wipes nothing** (`src/x25519.rs:390-392`).
- **Two different encodings can be equal** with `==` on `PublicKey` (`src/x25519.rs:31`), and on the public key type of `hpke`: a comparison with a recorded key has to compare the 32 bytes.
- Every multiplication clamps the key, every 32-byte public key gives a result without a panic, and the secret types have no `Debug` and wipe on drop.
- Caller rules: Kexat calls nothing of this package. If a later record adds a use: check `was_contributory` before using the secret, run a key derivation over the result, and never call `x25519`, `to_bytes` of a secret, `Clone` of `StaticSecret` or `==` between public keys.
- Unwiped: 5, 10, no planned call. At a restore and at each backup check, 5 and 10 apply to the X25519 half of the backup identity; that half alone opens no backup.

## `getrandom` 0.4.4

- SHA-256 `5f75376cdd048a779756122d303fbc591883b726d51683b0d6f681990d188f3f`. Features `std`, `sys_rng`. Left out: every file of `src/backends/` except `apple.rs` (another system or processor, or `--cfg getrandom_backend`, by the chain in `src/backends.rs:10-189`), `src/utils/`, which only those files name, and the block for the memory sanitizer (`src/lib.rs:124-127`). `build.rs` was read.
- Unsafe: 14 blocks and 2 `unsafe fn`, sound as read. `src/backends/apple.rs:10` calls `CCRandomGenerateBytes` with the pointer and length of one exclusive slice. `src/lib.rs:131` treats the buffer as initialized after success, which rests on the system filling all of it. The others are byte views of the same size and a non-zero integer that cannot be zero. Nothing was found that speaks against `safe-to-deploy`.
- **Failure is an error,** with no weaker source and no retry (`src/backends/apple.rs:11-15`). There is no partial result, no stored state that a fork could copy, and no panic in `fill`.
- **The buffer is undefined after an error** (`src/lib.rs:68-69`): a caller that ignores the error goes on with the zeros it put there.
- **An empty buffer is a success without a call** (`src/lib.rs:120-122`).
- **The source can be replaced** at build time only by `--cfg getrandom_backend`, by a replaced package or by another library that gives the linker the symbol `CCRandomGenerateBytes`. No feature and no dependency can set that `cfg` for macOS. The recorded compiler commands show the `cfg`, and the symbol table of the program shows the symbol. Whether another library can take its place when the program runs was not judged.
- Caller rules: call `getrandom::fill` on the secret buffer itself with a fixed length, and return its error as a typed error. Use no value drawn before the result was checked. No `SysRng` with `UnwrapErr` in Kexat's own code: it turns the error into a panic. No `u32` or `u64` for secrets or for a choice in a range, since a remainder is not uniform.
- Unwiped: the number that `u32` or `u64` returns (`src/util.rs:42-51`, `src/util.rs:57-66`). `fill` makes no copy.
- Not judged: the quality of the random bytes of macOS, after a fork or a sleep, early in the start of the system, or inside the sandbox of the courier or the parser helper.

## `zeroize` 1.9.2

- SHA-256 `85ccff8a4805aba1eaa4cd4afcd49f7557dd2cf5fd79ffc37f8959466effc5aa`. Features `alloc`, `default`, `zeroize_derive`; Kexat asks for `alloc` only. Left out: `src/x86.rs` (x86); the parts under `std` and `serde`.
- Unsafe: 15 blocks (`src/lib.rs` 9, `src/bulk.rs` 4, `src/barrier.rs` 1, `src/aarch64.rs` 1) and 2 `unsafe fn`. Sound for any caller of the safe functions. The public `zeroize_flat_type` (`src/lib.rs:786`) puts real duties on its caller.
- **The compiler may not remove the wipe,** by the rules of the language and of inline assembly: single values get volatile writes, and slices a fill followed by an `asm!` statement that counts as reading the memory (`src/barrier.rs:68-72`). The compiled result was not seen.
- **It wipes one place, once.** A move leaves the old bytes (`src/lib.rs:599-601`, `src/lib.rs:622-624`): `Zeroizing::new(derive_key())` does not cover the array that was returned. A `Vec` or `String` that grows or shrinks can leave old copies on the heap (`src/lib.rs:501-504`).
- **Wiping on drop needs the drop** (`src/lib.rs:686-688`). It does not run after `mem::forget`, `Box::leak` or `ManuallyDrop`, for a `static`, on `process::exit` or on an abort. The design ends the process on a panic (ADR 0055), so no wipe runs then.
- **`Zeroizing` hands out its content.** `*wrapped` makes a plain copy, whose `Debug` prints the bytes (`src/lib.rs:627-669`), `Clone` makes a second wrapped copy (`src/lib.rs:604-615`), and `==` is not constant time (`src/lib.rs:582`). It cannot be the secret buffer type of AGENTS.md section 7.2. No check by item name catches `==`, `{:?}` or `*wrapped`, here or on the types of `hybrid-array`, `block-buffer` and `subtle`: they need a lint or a review rule.
- **`Zeroize` alone wipes nothing by itself,** and `ZeroizeOnDrop` is an empty marker that can be written by hand for a type that wipes nothing (`src/lib.rs:260`).
- **`zeroize_stack::<N>` overflows the stack** if `N` is larger than what is left (`src/stack.rs:50`). A derived wipe does not cover the padding of a struct; byte arrays have none.
- Caller rules: allocate the secret buffer once at its final size and write into it; never grow, shrink or convert it. Pass `&mut [u8]`, never a secret by value or as a return value. Wipe explicitly before a normal exit. Never compare secrets with `==`. Call `zeroize_stack` only from the caller of an `#[inline(never)]` function (`src/stack.rs:18-28`); the package calls the wipe best effort and `#[inline(never)]` only a hint (`src/stack.rs:43-47`). Call it with an `N` that fits the smallest thread. Do not call `zeroize_flat_type` outside the one reviewed `unsafe` crate.
- Unwiped: 14, 15, 16.
- Not judged: the `N` that is needed, since a few bytes at the top of the old frame may stay; what `Option::zeroize` leaves in the payload of the `None` it writes last (`src/lib.rs:405`).

## `zeroize_derive` 1.5.0

- SHA-256 `3c50655cbb0fe3fc43170059e702f1ce5e19b84cec58dc87b037a09935c2f328`. It has no features. Left out: the test module. It runs in the compiler and writes no `unsafe` code.
- **`derive(Zeroize)` alone gives no wipe on drop** (`src/lib.rs:69-71`); `derive(ZeroizeOnDrop)` does, and the build fails for a field type that has neither trait.
- **A skipped field or variant keeps its content without a warning** (`src/lib.rs:335-341`, `src/lib.rs:389`).
- **An enum keeps the bytes of a larger earlier variant** (`src/lib.rs:351-391`) when a value changes in place, for example through `mem::replace`, from a variant with a key to an empty one.
- The generated call finds an inherent method `zeroize` before the trait method (`src/lib.rs:357`). A text search over the 140 packages found no such method outside the trait.
- Caller rules: do not use these macros; the `Drop` of the secret buffer type is written by hand. If a later decision allows them: always `ZeroizeOnDrop`, never `skip` on a field that can hold a secret, and no secret as enum payload.
- Unwiped: no planned call.
- Not judged: the exact output of `quote` and `syn` for unusual input; which types of other packages derive these traits.

## `block-buffer` 0.12.2

- SHA-256 `b0f73270c90b44a606fe795a9343b4dcdde2ba004e100a2657480afc6c70dfd7`. Features `zeroize`. Left out: no file.
- **A block size of 0 writes outside the buffer.** `set_pos` of the eager buffer kind is a safe function that writes one byte at the last place of the block (`src/sealed.rs:50-58`). With a block size of 0 that place is in front of the block. Code outside the package can call the function through the public trait `BufferKind`. The authors closed this in 0.12.3 of 2026-12-18, where the function accepts sizes from 1 to 255 only ([pull request 1642](https://github.com/RustCrypto/utils/pull/1642), [pull request 1643](https://github.com/RustCrypto/utils/pull/1643)). It does not reach Kexat: the buffer types that `digest` and `cipher` use accept only sizes from 1 to 255 (`src/sealed.rs:106`), no package of the set was seen to call the function itself, and Kexat does not name this package. This point was added on 2026-12-30, when the fix was public.
- Unsafe: 19 blocks.
- **The wipe on drop depends on the feature.** With `zeroize` the drop wipes the whole block (`src/lib.rs:426-441`, `src/read.rs:181-187`); without it the `Drop` of `BlockBuffer` does nothing, without a warning.
- **`reset` does not wipe** (`src/lib.rs:217-222`), nor does processing a block or, in most cases, padding: the old bytes stay until they are overwritten or the object is dropped. A long-lived hasher or MAC that is reset keeps the last block of its last message.
- **`Debug` prints the buffered bytes** (`src/lib.rs:118-126`), which for HKDF is the input key. The hasher types of `sha2` hide it.
- Caller rules: do not name this package. Drop a hasher or MAC after a secret message instead of resetting it.
- Unwiped: no planned call; also the old place of a buffer that is moved, up to one block of message.
- Not judged: whether the hash object is copied in memory before it is dropped.

## `subtle` 2.6.1

- SHA-256 `13c2bddecc57b384dee18652358fb23172facb8a2c51ccc10d74c157bdea3292`. Features `const-generics`, `default`, `i128`, `std`; Kexat asks for none. Left out: only an import (feature `core_hint_black_box`).
- Unsafe: 2 blocks. The volatile read (`src/lib.rs:225-233`) is sound. The conversion to `Ordering` (`src/lib.rs:564`) is not sound for every caller: `Choice::from` does not check its number in a release build (`src/lib.rs:236-245`), and with 2 the selection between `Equal` and `Less` gives an invalid value, which is undefined behaviour. As far as was searched, nothing in the set makes such a call; an entry for `cargo-vet` has to name it.
- **The comparison of slices returns early only when the lengths differ** (`src/lib.rs:313-331`): each byte pair passes through a volatile read. The package calls itself a best effort (`src/lib.rs:28-41`), so the release binary has to be inspected.
- **Two empty slices are equal** (`src/lib.rs:322-330`), a stored and a received tag of length 0 for example.
- **`Debug` prints secrets** of `Choice`, `CtOption` (also the value that counts as `None`, `src/lib.rs:646`) and `BlackBox`. `CtOption` copies by value and wipes nothing, and its `unwrap` and `expect` panic on `None` (`src/lib.rs:691-704`).
- Caller rules: compare arrays of fixed size, or check the length before `ct_eq`. Join results with `&` and `|`, never `&&` or `||` on converted values, and turn them into `bool` once, at the end. Build a `Choice` only through `ct_eq` and the operators. For the TOTP truncation use `conditional_assign` on single bytes; no `conditional_swap` or array selection on secrets. No `CtOption`, `BlackBox`, `unwrap_u8` or selection of `Ordering`.
- Unwiped: no planned call.
- Not judged: whether the processor runs these instructions, and those of `sha2`, in constant time while its DIT bit is not set.

## `hybrid-array` 0.4.15

- SHA-256 `27f864f10dfb56725ce5ce5472bc52252c8f93a4ab86327122cebf62c5f59a17`. Features `ctutils`, `extra-sizes`, `subtle`, `zeroize`. Left out: `src/serde.rs` (feature `serde`); the parts under `alloc`, `arbitrary`, `bytemuck` and `zerocopy`. Of `src/sizes.rs` the macros were read and a script checked the tables: all 820 entries map a number to the type of the same number.
- Unsafe: 29 blocks (`src/lib.rs` 22, `src/flatten.rs` 3, `src/from_fn.rs` 4), the `unsafe impl` of `Send` and `Sync`, one more `unsafe impl` in a macro that is written out for each of the 820 table entries (`src/sizes.rs:26`), one `unsafe trait` and the public `unsafe fn assume_init`. Sound for any caller of the safe functions. They rely on `Array<T, U>` having the layout of `[T; N]` (`repr(transparent)`, `src/lib.rs:164-165`) with `N` equal to the type-level number, which the package checks only in a test and the script confirmed.
- **No byte array of this type wipes itself on drop,** whatever features are on (`src/lib.rs:165`, `src/lib.rs:1205-1211`). It is the type of keys, nonces, blocks and outputs in the AEAD, MAC and hash interfaces: `let out = hasher.finalize();` leaves the digest, tag or derived key in memory.
- **`Debug` prints the content, and `==` and the ordering are not constant time** (`src/lib.rs:697-705`, `src/lib.rs:888-941`): `computed_tag == received_tag` compiles.
- **Some conversions panic on a wrong length:** `from_slice`, `from_mut_slice`, `clone_from_slice` (`src/lib.rs:1062-1091`) and `collect` (`src/iter.rs:49-62`). With a length that a peer chooses, this ends the process. `TryFrom<&[u8]>` returns an error.
- **`split`, `concat`, `flatten` and `unflatten` copy** and leave the original unwiped, even for elements that wipe themselves; the comment at `src/lib.rs:244` says otherwise of `split`.
- Caller rules: do not name this package. Copy an `Array` that an API hands out into the secret buffer and call `.zeroize()` on it in the same function. Build keys and nonces with `TryFrom`. Never use `==` on an `Output`.
- Unwiped: 6, no planned call.
- Not judged: how many stack copies of an `Array` a release build makes.

## `sha2` 0.11.3

- SHA-256 `820083d430c52864bf834423fc988cbcf61685d6f9d22a765a64e3f6cfe3521c`. Features `alloc`, `default`, `oid`, `zeroize`; Kexat asks for `zeroize` only. Left out, in both folders: the `riscv_zknh` files and `soft/compact.rs` (`--cfg` only), and the files for LoongArch, WebAssembly and x86.
- Unsafe: 12 blocks: 2 calls into the hardware code (`src/sha256.rs:80`, `src/sha512.rs:77`), 4 loads and stores in each of the two hardware files, and 2 reads of constants in the portable code. Sound for any caller, given that the processor has the instructions. On this target SHA-256 and SHA-512 both use them; [AUDIT.md](AUDIT.md) ("Findings") says how SHA-512 is chosen.
- **The last block of every message is copied to the stack and not wiped** (`src/block_api.rs:67`, `src/block_api.rs:192`). For HKDF with a 32-byte input key, such as MK or the recovery key, it holds the whole key. For the outer hash of an HMAC it holds the inner result, and for Ed25519 signing the whole seed. A memory search has to look for it in plain byte order, 64 or 128 bytes long.
- **The inner state can be exported and restored** (`src/block_api.rs:106-137`, `src/block_api.rs:230-261`). After a key block the state stands for the key, and a restored one is accepted with any counter. `compress256` and `compress512` are public and wipe nothing.
- The state is wiped on drop with the feature `zeroize`; without it the same `Drop` does nothing. The length counters wrap after 2^61 and 2^125 bytes, which no real input reaches.
- A script computed the round constants and start values anew; all are equal.
- Caller rules: hash a secret only inside a function with the stack wipe that ADR 0045 names (Proposed) for TOTP, HKDF and direct HMAC; a direct hash of a secret and Ed25519 signing need the same. Cap hostile input before it is hashed. No `SerializableState`, `block_api`, `compress256`, `compress512`, `CoreProxy`, and no `Sha224`, `Sha384`, `Sha512_224` or `Sha512_256`, which no record names.
- Unwiped: 1, no planned call; also the last block outside Ed25519, and the message schedule and working state in registers or their stack slots (`src/sha256/aarch64_sha2.rs:21-75`, `src/sha512/aarch64_sha3.rs:21-152`), whose kinds the records name already for HKDF, HMAC and TOTP.
- Not judged: that the hardware rounds compute SHA-2 correctly, for which the vectors have to run on this target; a test on Linux x86_64 runs other code.

## `digest` 0.11.3

- SHA-256 `f1dd6dbb5841937940781866fa1281a1ff7bd3bf827091440879f9994983d5c2`. Features `alloc`, `block-api`, `default`, `mac`, `oid`, `zeroize`. Left out: `src/dev.rs` and `src/dev/` (feature `dev`), the re-export of `rand_core`.
- **For the `sha2` types, the full hash output stays in a local** (`src/block_api/ct_variable.rs:108-115`), and the array that `finalize` returns is a further copy (`src/lib.rs:102-106`): the pseudorandom key and output blocks of HKDF, the results of each HMAC over `sha2`, and for Ed25519 the scalar and the nonce prefix.
- **A truncated MAC check takes its length from the tag.** `verify_truncated_left` and `verify_truncated_right` accept 1 byte or more (`src/mac.rs:161-180`), and a tag of one byte is right with a chance of 1 in 256.
- **`verify_slice` leaves the right tag in memory** (`src/mac.rs:139-159`); `verify` wipes both sides (`src/mac.rs:118-124`). `verify_slice` refuses a wrong length first.
- **`CtOutput` gives its content away:** `into_bytes` returns a plain copy (`src/mac.rs:207-209`), and `==` on `as_bytes` is not constant time (`src/mac.rs:201-203`).
- **The wipe and its check can vanish together.** The macros prove at compile time that the fields of a hasher have `ZeroizeOnDrop` (`src/buffer_macros/fixed.rs:471-481`), but only under the feature `zeroize` of the hash crate. If that is off, nothing reports it.
- `finalize_boxed` and `read_boxed` allocate as many bytes as they are told (`src/lib.rs:136-140`, `src/lib.rs:172-176`); they are for hash functions with variable output only.
- Caller rules: use `finalize_into` with the secret buffer for a secret output, inside the function with the stack wipe. Check a MAC with `verify` and a tag of fixed size, or with `subtle` on two arrays of equal, fixed size; never with the truncated calls or `into_bytes`. No `DynDigest`, `block_api`, `CoreProxy`, `SerializableState` or traits for variable output. State `ZeroizeOnDrop` as a compile-time bound on the hash types that Kexat uses, so that a build without the feature fails; `Hmac` does not have the marker (see `hkdf`).
- Unwiped: 1, 11, no planned call; also the full output for HKDF, HMAC and TOTP, whose kind the records name already.
- Not judged: whether the marker is true for a type of another package; the bound proves the marker and not a wipe.

## `ctutils` 0.4.8

- SHA-256 `261af4dc7a06ea8a527a8717d8cbba3417530d6ea14e1edb3de6b67806be474f`. Features: none; `digest`, `hybrid-array` and `universal-hash` bring it in. No source file is left out. Left out inside the files: the parts under the features `alloc` and `subtle`, the branches for 32-bit ARM and `riscv32`, the variants for a pointer width of 16 or 32 bits, and the software count of zero bits (`src/primitives.rs:259-283`). No build script (`Cargo.toml:18`), and no source that a build generates.
- **`Choice` holds only 0 or 1 in this build.** The field is private to the package (`src/choice.rs:18`), every public constructor keeps the lowest bit only (`src/choice.rs:118-120`, `src/choice.rs:582-586`), and the comparison writes 1 over 0 or leaves 0 (`src/traits/ct_eq.rs:81-85`). `Choice::from(2)` is therefore false, without an error. The one conversion that takes a number unchecked needs the feature `subtle` (`src/choice.rs:619-625`).
- **A wrong tag does not pass, as far as the source shows.** The way of a Poly1305 tag is `verify` in `chacha20poly1305` (`src/cipher.rs:90`), `ct_eq` in `universal-hash` (`src/lib.rs:136-142`), `hybrid-array` (`src/lib.rs:1147-1156`), then `ct_eq_slice` here (`src/traits/ct_eq.rs:99-103`) and `cmov`. The message is decrypted only after the check. An HMAC tag takes the same way from `digest` (`src/mac.rs:118-145`, `src/mac.rs:229`), which refuses a wrong length first.
- **The comparison of byte slices returns early when the lengths differ** (`cmov`, `src/slice.rs:213-216`), and **two empty slices are equal**. The general version for other element types compares the shorter length and does not return early (`src/traits/ct_eq.rs:50-56`).
- Constant time: the equality and the selection rest on the assembly of `cmov`. Everything else is ordinary arithmetic with a best effort barrier in `Choice::to_u8` (`src/choice.rs:422-427`), which the package itself does not call a guarantee (`src/lib.rs:23-25`). The operators `and`, `or`, `xor` and `not` (`src/choice.rs:34-66`) and `ct_lt` (`src/traits/ct_lt.rs:30-31`) pass no barrier, so a compiler may turn them into a branch. `to_bool` is meant to branch (`src/choice.rs:398-418`).
- RUSTSEC-2026-0385 (before 0.4.4): both changes are in the source. The masks pass through the barrier (`src/choice.rs:460-506`), and the comparison of `u128` for 32-bit targets works on halves (`src/choice.rs:296-320`), which this build does not compile. No package of the set calls the masks or that comparison. `digest`, `hybrid-array` and `universal-hash` ask only for version 0.4, so the lock file is what keeps an older version out.
- **`Debug` prints the value** of `Choice` (`src/choice.rs:17`) and of `CtOption`, also when it counts as `None` (`src/ct_option.rs:42-46`).
- Panics: `unwrap`, `expect`, `expect_copied` and `expect_ref` of `CtOption` on `None` (`src/ct_option.rs:125-163`, `src/ct_option.rs:442-448`), and `ct_assign` on slices of different length (`src/traits/ct_assign.rs:41-48`). `ct_lookup` with an index type that is too small for the slice wraps in a release build and can return a later element (`src/traits/ct_lookup.rs:32-37`).
- Caller rules: do not name this package. Check a tag only through `decrypt` of the AEAD or `verify` and `verify_slice` of the MAC. Do not use `verify_truncated_left` or `verify_truncated_right` of `digest`: they accept a tag of one byte. If the package is ever called directly, compare arrays of fixed size, join results with `&` and `|`, and turn them into `bool` once, at the end. No `CtOption`, `ct_lookup` or `Choice::from` on a number.
- Unwiped: the copies that `ct_select` and `ct_swap` make (`src/traits/ct_select.rs:34-38`, `src/traits/ct_select.rs:69-73`, `src/traits/ct_select.rs:82-86`) and the value in a `CtOption`. No package of the set calls them.
- Not judged: the machine code. The package says that it has never been independently audited (`README.md:50`).

## `cmov` 0.5.4

- SHA-256 `0c9ea0ac24bc397ab3c98583a3c9ba74fa56b09a4449bbe172b9b1ddb016027a`. Features: none; the package has none. Left out: `src/backends/soft.rs` (compiled only where the processor is neither `aarch64` nor `x86` nor `x86_64`, or under `miri`) and `src/backends/x86.rs` (compiled only for `x86` and `x86_64`). Both were read as well. No build script (`Cargo.toml:18`), and no source that a build generates.
- Unsafe: 16 blocks (`src/slice.rs` 12, `src/lib.rs` 2, `src/backends/aarch64.rs` 2) and 4 private `unsafe fn` (`src/slice.rs:311`, `src/slice.rs:331`, `src/slice.rs:462`, `src/slice.rs:482`). Sound for any caller of the safe functions. The casts of slices are only between integer types of equal size and alignment, which the compiler checks (`src/slice.rs:140-154`, `src/slice.rs:312-315`); a cast from a `NonZero` type or from `Ordering` can only write back a value that came from the same type, because the move takes all of a value or nothing.
- **The assembly for `aarch64` is right as read** (`src/backends/aarch64.rs:5-43`). Two macros give 12 functions of 2 or 3 instructions (`tst` or `eor` with `tst` or `cmp`, then `csel`). They touch no memory and no stack, as the options `nomem` and `nostack` say. `preserves_flags` is not set, so the compiler knows that the flags change. Every input is read before the output register is written, and the scratch register is an early output that shares no register with an input.
- GHSA-3rjw-m598-pq24 (before 0.5.4): the fix covers every width. The upper bits of a register are undefined for a small value, and the code now ignores them: the condition is tested with `0xff` (`src/backends/aarch64.rs:46-57`), a 16-bit difference with `0xffff` (`src/backends/aarch64.rs:61-73`), 32 bits in the `w` register and 64 bits in the `x` register (`src/backends/aarch64.rs:76-103`), and the result is cut to 8 bits (`src/backends/aarch64.rs:41`). `u8` goes through `u16` (`src/lib.rs:74-90`, `src/lib.rs:116-126`), `u128` through two `u64` (`src/lib.rs:92-150`), signed, pointer-sized, `NonZero` and `Ordering` values through the integer of the same size (`src/lib.rs:154-337`), and slices and arrays through whole words or single elements (`src/slice.rs`, `src/array.rs`).
- RUSTSEC-2026-0003 (32-bit ARM): it concerns the portable version, which neither target compiles.
- **The equality of slices returns early only when the lengths differ** (`src/slice.rs:213-216`, `src/slice.rs:240-243`). Otherwise it visits every word, and no branch in the source depends on a value. Two empty slices are equal.
- Constant time: the compiler cannot look into the assembly, so it cannot turn the comparison or the move itself into a branch. It can still branch on the result afterwards. `cmovz` on slices, arrays, `usize`, `isize`, `NonZero` values and `Ordering` builds its mask with a best effort barrier instead (`src/lib.rs:47-50`, `src/macros.rs:16-28`); `ctutils` does not call it.
- Panics: `cmovnz` on slices of different length, also in a release build (`src/slice.rs:22-30`). A type that implements `CmovEq` and defines neither of its two functions recurses without end (`src/lib.rs:54-72`); no package of the set implements the trait.
- `x86_64`, compiled in CI only: other assembly with the same structure and 2 `unsafe` blocks (`src/backends/x86.rs:13-46`), right as read. A test that passes there says nothing about the `aarch64` code.
- Caller rules: do not name this package. A condition is true for every number other than 0, while `Choice::from` of `ctutils` looks at the lowest bit only; do not mix the two.
- Unwiped: copies of the compared or moved words in registers and local variables (`src/slice.rs:48-51`, `src/slice.rs:222-224`, `src/slice.rs:357-358`, `src/slice.rs:370-372`).
- Not judged: whether the processor runs `eor`, `tst`, `cmp` and `csel` in constant time while its DIT bit is not set. The package never mentions that bit and gives a statement of the manufacturer only for Intel (`README.md:61-65`). It says that it has never been independently audited (`README.md:67-70`).

## `crypto-common` 0.2.2

- SHA-256 `ce6e4c961d6cd6c9a86db418387425e8bdeaf05b3c8bc1411e6dca4c252f1453`. Feature `zeroize`. Left out: `src/generate.rs` (feature `rand_core`), and with it `generate_key`, `generate_iv` and `generate_key_iv` (`src/lib.rs:186-257`) and the export of `getrandom`. This build offers no function that makes a key or a nonce. No build script (`Cargo.toml:18`), and no source that a build generates. The package forbids `unsafe` code (`src/lib.rs:8`).
- **The feature `zeroize` wipes nothing by itself.** It only switches on the same feature of `hybrid-array`; no line of this package calls a wipe. `Key`, `Iv`, `Block` and `Output` are other names for `Array` (`src/lib.rs:34-50`), so they stay in memory on drop.
- **`Debug` of a `Key` prints the key**, and `==` on a `Key` or an `Output` is not constant time: both come from `Array` (`hybrid-array`, `src/lib.rs:697-705`, `src/lib.rs:888-941`).
- **`new_from_slice` and `new_from_slices` check the length exactly** and return an error, without a panic and without a copy of the key (`src/lib.rs:169-173`, `src/lib.rs:202-206`, `src/lib.rs:273-277`, `src/lib.rs:301-304`). An implementing type can replace the function, and HMAC does: it accepts a key of any length, also an empty one (`hmac`, `src/block_api.rs:53`).
- **There is no test for weak keys**, and nothing in the traits stops a nonce from being used twice.
- The error types carry no data (`src/lib.rs:373-398`, `src/hazmat.rs:16-26`).
- **`hazmat` writes out the internal state of a hash or MAC** as an unwiped array (`src/hazmat.rs:43-59`); the package warns that it can hold secrets. Of this module the traits and the parts for single numbers, bytes and arrays of `u16`, `u32` and `u64` were judged, and nothing in it is meant for Kexat's code.
- Caller rules: do not name this package. Use the traits that the AEAD, MAC and hash packages hand on. Check the length of a key before it goes to HMAC. Never format or compare a `Key` or an `Output`; keep the key in the secret buffer and pass it by reference. Take keys and nonces from `getrandom` in Kexat's own code. Do not use `hazmat`, `SerializableState`, `KeyExport` or `IvState`.
- Unwiped: the return values of `KeyExport::to_bytes` (`src/lib.rs:155`), `IvState::iv_state` (`src/lib.rs:310`) and `SerializableState::serialize` (`src/hazmat.rs:51`), the nonce copy in `SetIvState::peek` (`src/lib.rs:321-326`), and the array copies in the `hazmat` conversions (`src/hazmat.rs:73`, `src/hazmat.rs:98`).
- Saving or loading an array of `u128` in `hazmat` always panics, because the element size given there is 8 bytes and not 16 (`src/hazmat.rs:162-168`). The source on the main branch of the authors has the right size (read on 2026-12-30). No package of the set uses such an array.
- Not judged: how the packages that implement these traits treat the key.
