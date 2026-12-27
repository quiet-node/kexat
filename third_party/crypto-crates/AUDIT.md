# Audit record: build-time code of the cryptography crates

This record covers the code that runs on the build machine when the crates of [ADR 0045](../../docs/adr/0045-rust-cryptography-library-set.md) are built: build scripts, macros and the libraries inside them. It says what this code runs, which files and environment variables it reads, and whether it can reach the network, as [ADR 0044](../../docs/adr/0044-rust-core-swift-app-local-socket.md) asks. It also names the source files that a program wrote (AGENTS.md section 3 rule 5). It is no review of the cryptography.

## Scope

The record covers one build: the target `aarch64-apple-darwin` and the 140 packages that [packages.sha256](packages.sha256) lists with the SHA-256 of each published package. They were resolved from the crates.io index on 2026-12-26 for 13 crates that ADR 0045 names (`chacha20poly1305`, `hkdf`, `sha2`, `hpke`, `x25519-dalek`, `ed25519-dalek`, `p256`, `subtle`, `zeroize`, `getrandom`, `age`, `hmac` and `sha1`), with default features off and these features on: `alloc` and `zeroize` of `chacha20poly1305`; `fast` and `zeroize` of `ed25519-dalek`; `chacha`, `getrandom` and `x25519` of `hpke`; `ecdsa` of `p256`; `precomputed-tables` and `zeroize` of `x25519-dalek`; `alloc` of `zeroize`; `zeroize` of `hmac`, `sha1` and `sha2`; none of `age`, `getrandom`, `hkdf` and `subtle`. `sha1`, and `hmac` as an entry of its own, come from the amendment of ADR 0045 on one-time codes (2026-12-22), which is Proposed. SQLCipher through `rusqlite` is not in this record; [the SQLCipher record](../sqlcipher/AUDIT.md) covers it.

In this build debug assertions are off, no variable of the last row of the table of variables is set, and no `--cfg` is given in the compiler flags, except `sha1_backend="soft"`, which no build script and no macro reads. The record does not cover another build. This is a limit of the record and not a fact about the build of Kexat, which does not exist yet.

## How the versions were chosen

The choice of 2026-12-26 followed one rule: the newest version that the packages asking for it accept and that was at least three weeks old, which means published on or before 2026-12-05. A younger version needed a written reason, and the rule gives way when a version fixes a security fault. No accepted record states this rule yet. A build that resolves to other versions than those of [packages.sha256](packages.sha256) is not covered by this record.

Five versions of the set are younger than the limit:

| Version | Published | Reason |
|---|---|---|
| `block-buffer` 0.12.2 | 2026-12-07 | Closes GHSA-5pq6-3fh2-3h7f: other crates could call a function that reads memory without a check, and needed no `unsafe` for it |
| `ecdsa` 0.17.1, `p521` 0.14.1 | 2026-12-09, 2026-12-10 | Fix RUSTSEC-2026-0662; 0.17.0 and 0.14.0 were withdrawn from crates.io |
| `getrandom` 0.4.4, `libc` 0.2.192 | 2026-12-07, 2026-12-20 | No security fault is fixed. The lock files of `experiments/F2-S-5` and `experiments/F5-SP-6` hold these versions. `getrandom` 0.4.4 is three weeks old on 2026-12-28. Taking `libc` 0.2.192 before 2027-01-10 is an exception that is proposed and not decided |

For 23 of the 140 packages, a newer version of the same compatible series was published between 2026-12-06 and 2026-12-26 (compared by script with a copy of the crates.io index read on 2026-12-26). None was taken. The two tables and the list below say what each newer version fixes, from its change log or, where the package has none, from reading the differences to the version of the set. Those differences were read in part.

Security fixes, and why the exception for them was not used:

| Version of the set | What a newer version fixes | Why it was not taken |
|---|---|---|
| `crypto-bigint` 0.7.11 | 0.7.12 has an entry under "Security" in its change log: in `BoxedMontyParams::new`, a branch that depends on the modulus, and a limit on a count of leading zeros that is not constant time. No advisory names it | No other package of the set calls that function, or `BoxedUint::pow_mod`, which calls it |
| `smallvec` 1.16.6 | 1.16.7 fixes GHSA-qh3p-ghwg-hcr4. It also changes the iterator of `drain_filter`, and `Drain` now keeps the rest of the vector when a destructor panics | The advisory is about a feature that is off, see "Security notices", and the feature `drain_filter` is off too. The change to `Drain` is not a security fix |
| `ml-kem` 0.3.4, `module-lattice` 0.2.4 | `ml-kem` 0.3.5 and 0.3.7 and `module-lattice` 0.2.6 remove timing that depends on secrets on Arm Cortex-M3 and on plain RV32I | The covered target is `aarch64-apple-darwin`, which is neither |

Other fixes:

| Version of the set | What a newer version fixes | Why the covered build does not depend on it |
|---|---|---|
| `ctutils` 0.4.8 | 0.4.9: the index overflow of a lookup | No other package of the set calls the lookup |
| `cpufeatures` 0.3.1 | 0.3.2: faults in the detection of processor features, among them the stop on a query that macOS refuses | The covered build does not ask macOS; see the faults below. The other fixes are for other targets |
| `hpke` 0.15.2 | 0.15.3: a panic when the export-only mode is set up with a SHAKE or TurboSHAKE key derivation | No other package of the set uses that mode |
| `rand` 0.10.4 | 0.10.5: an overflow in `WeightedIndex::update_weights`, and a panic in `index::sample_weighted` for very large counts | No other package of the set names either |
| `memchr` 2.8.3 | 2.8.4: the build for x86-64 targets without SSE2 | Another target |
| `ml-kem` 0.3.4 | 0.3.8: ciphertext coefficients of 12 bits in custom parameter sets are changed when decoded if their value is 3329 or more. (0.3.6 repairs a fault that 0.3.5 brought in and 0.3.4 does not have) | The fault is in custom parameter sets only |
| `proc-macro2` 1.0.107 | up to 1.0.112: printing deeply nested tokens no longer recurses, and more invalid literals and reserved prefixes are refused | The package runs at build time, on source of the build |
| `thiserror`, `thiserror-impl` 2.0.21 | up to 2.0.24: the reading of format strings | Build time |
| `proc-macro-error3`, `proc-macro-error-attr3` 3.1.1 | 3.2.0: quotes, backslashes and newlines in error messages | Build time |

No fix to library code was seen in these newer versions: `autocfg` 1.5.2 (a fix in a test), `block-buffer` 0.12.3, `cipher` 0.5.3, `hybrid-array` 0.4.16, `keccak` 0.2.3 and 0.2.4, `rustc-hash` 2.1.5, and `serde`, `serde_core` and `serde_derive` 1.0.230.

85 of the 140 packages are in the set only because of `age`. In the tables "(`age`)" marks them.

The record also names faults in product code that the readers came across. They did not look for all of them.

## Result

- No code of the set that runs during a build uses the network. "Findings" names a case in which rustup could.
- 13 packages have a build script. Ten of them start the Rust compiler. No script starts another program for this target.
- The build scripts write only below `OUT_DIR`.
- 12 packages are macro crates. Three of them read files, and only files of the package `age`.
- Two of the 140 versions have an open security notice: `basic-toml` 0.1.10 and `smallvec` 1.16.6. See "Security notices".
- No package is admitted on this record. Two readers read all build-time code of the set, as ADR 0044 asks for the packages of its two experiments; "How it was read" has the details.
- Eleven packages hold compiled source files that a program wrote, `mime_guess` only in part. Rule 5 of AGENTS.md section 3 does not allow them as it stands. How the rule is to be read for them is open with the maintainers, and these packages cannot be admitted before they decide.

## Build scripts

| Package | Starts the compiler | Files |
|---|---|---|
| `curve25519-dalek` 5.1.0 | for its version, through `rustc_version` | none |
| `getrandom` 0.4.4 | no | none |
| `libc` 0.2.192 | for its version | none |
| `mime_guess` 2.0.5 (`age`) | no | writes `mime_types_generated.rs` |
| `num-traits` 0.2.19 | for its version and for test compilations, through `autocfg` | the compiler writes test files |
| `parking_lot_core` 0.9.12 (`age`) | no | none |
| `proc-macro2` 1.0.107 | for its version and for test compilations | the compiler reads `src/probe/` of the package and writes test files |
| `quote` 1.0.47 | for its version | none |
| `rustversion` 1.0.23 (`age`) | for its version | writes `version.expr` |
| `serde` 1.0.228 (`age`) | for its version | writes `private.rs` |
| `serde_core` 1.0.228 (`age`) | for its version | writes `private.rs` |
| `thiserror` 1.0.69 (`age`) | for test compilations | the compiler reads `build/probe.rs` of the package and writes test files |
| `thiserror` 2.0.21 (`age`) | for its version and for test compilations | as 1.0.69, and writes `private.rs` |

## Macros

| Package | Files it reads |
|---|---|
| `i18n-embed-fl` 0.10.1 (`age`) | `Cargo.toml`, `i18n.toml` and `i18n/en-US/age.ftl` of `age` |
| `i18n-embed-impl` 0.8.4 (`age`) | `Cargo.toml` and `i18n.toml` of `age` |
| `rust-embed-impl` 8.14.0 (`age`) | every file in the folder `i18n/` of `age`; it follows links |

The other nine read no file: `zeroize_derive` 1.5.0, and only through `age` also `displaydoc` 0.2.7, `futures-macro` 0.3.34, `pin-project-internal` 1.2.0, `proc-macro-error-attr3` 3.1.1, `rustversion` 1.0.23, `serde_derive` 1.0.228 and `thiserror-impl` 1.0.69 and 2.0.21.

## Libraries inside them

Packages of the two tables above are used as libraries too and are not named again.

- **In the set without `age`:** `autocfg`, `rustc_version`, `semver`, `syn` 2.0.119, `unicode-ident`.
- **Only through `age`:** `arc-swap`, `basic-toml`, `block-buffer`, `cfg-if`, `const-oid`, `cpufeatures`, `crypto-common`, `digest`, `find-crate`, `fluent`, `fluent-bundle`, `fluent-langneg`, `fluent-syntax`, `hybrid-array`, `i18n-config`, `i18n-embed`, `intl-memoizer`, `intl_pluralrules`, `lock_api`, `log`, `memchr`, `mime`, `parking_lot`, `proc-macro-error3`, `rust-embed`, `rust-embed-utils`, `rustc-hash`, `same-file`, `scopeguard`, `self_cell`, `sha2`, `smallvec`, `strsim`, `syn` 3.0.10, `tinystr`, `toml`, `type-map`, `typenum`, `unic-langid`, `unic-langid-impl`, `unicase`, `walkdir`. Some of them are in the product without `age` too, but run during a build only because of it.

`autocfg` and `rustc_version` start the compiler for the build scripts above. `find-crate`, `i18n-config`, `i18n-embed`, `rust-embed-utils`, `same-file` and `walkdir` read or list the files of the table "Macros" for the macros. The others open no file and start no program.

## Environment variables

| | Variables that the code above reads |
|---|---|
| Set by Cargo, where there is a value | `RUSTC`, `OUT_DIR`, `TARGET`, `HOST`, `CARGO_ENCODED_RUSTFLAGS`, `CARGO_MANIFEST_DIR`, `CARGO_PKG_NAME`, `CARGO_PKG_VERSION_MAJOR`, `CARGO_PKG_VERSION_MINOR`, `CARGO_PKG_VERSION_PATCH`, and with the start `CARGO_CFG_TARGET_`: `ABI`, `ARCH`, `ENV`, `FEATURE`, `OS`, `POINTER_WIDTH` |
| Set by the build script of `mime_guess` | `MIME_TYPES_GENERATED_PATH` |
| Set by the build | `PATH`, `SOURCE_DATE_EPOCH` |
| Not set in the covered build | `RUSTC_WRAPPER`, `RUSTC_WORKSPACE_WRAPPER`, `RUSTC_BOOTSTRAP`, `RUSTC_STAGE`, `RUSTFLAGS`, `CARGO_TARGET_DIR`, `LIBC_CI`, `LIBC_BUILD_VERBOSE`, `WIND_RELEASE_ID`, `CARGO_FEATURE_RUSTC_DEP_OF_STD`, `CARGO_CFG_SANITIZE`, `CARGO_CFG_CURVE25519_DALEK_BACKEND`, `CARGO_CFG_CURVE25519_DALEK_BITS`; with the start `RUST_LIBC_UNSTABLE_`: `FREEBSD_VERSION`, `GNU_FILE_OFFSET_BITS`, `GNU_TIME_BITS`, `MUSL_V1_2_3`; with the start `CARGO_CFG_LIBC_UNSTABLE_`: the same four, `MUSL_V1_2`, `TIME64`, `UCLIBC_TIME64` |

## Generated source files

How each file was checked: (i) made again, or its values computed again, from the named source, with an equal result; (ii) equal by SHA-256 to the same file in the package's own repository at the commit of the release, which shows only that these two files are equal and nothing about the rest of the package; (iii) read in full, as "How it was read" says. The comparison was made on 2026-12-26, for `mime_guess` on 2026-12-27, and (ii) holds for every file of the table except as the row of `mime_guess` says. The repository and the commit are those that the package names.

| Package | Files | What wrote them | Also checked | Commit |
|---|---|---|---|---|
| `syn` 2.0.119 | `src/gen/`: `clone.rs`, `debug.rs`, `eq.rs`, `hash.rs`, `visit.rs` | `syn-internal-codegen` of its repository | (iii) | `3295f9e9841785ac88a5e558c884854d5fb7d67f` |
| `syn` 3.0.10 (`age`) | `src/gen/`: `clone.rs`, `visit_mut.rs` | the same | (iii) | `97ec37dda8a893a460066da694fd1eb7cb30538a` |
| `typenum` 1.20.1 | `src/gen/`: `consts.rs`, `generic_const_mappings.rs`, `op.rs` | a build script that is not in the package | (i) except `op.rs`, (iii) | `0db9a0f731981f29266b63586c29fa07e4477b1a` |
| `unicode-ident` 1.0.27 | `src/tables.rs` | a program of its repository | (iii) | `c1ac3afb721f3cea6527bc2255340a04d0de3ca0` |
| `unicase` 2.10.0 (`age`) | `src/unicode/map.rs` | `scripts/mapgen.py`, which is not in the package | (iii) | `1e739ff80fe2297c52efda9d05f0bea1038a7eb9` |
| `intl_pluralrules` 7.0.2 (`age`) | `src/rules.rs` | not named in the file; concluded from `src/lib.rs` :62, which points to a generator | made again with a difference, see "Findings"; (iii) | `d0715d5b7cca72e228d6e6c4de154bd30dfdd06a` |
| `p521` 0.14.1 (`age`) | `src/arithmetic/field/p521_64.rs` | fiat-crypto | | `42d76c29f2663c334b344ed75310259d09223a96` |
| `curve25519-dalek` 5.1.0 | `src/backend/serial/u64/constants.rs` | not named in the file; concluded from `CHANGELOG.md` :216, which names an earlier generator | (i) | `d0d2dd7863decd4db8e05d7c575c16cdca94b83b` |
| `unic-langid-impl` 0.9.6 (`age`) | `src/layout_table.rs` | not named in the file; concluded from `src/bin/generate_layout.rs` of the package, which writes these tables from CLDR data that is not in it | (iii) | `4f37b35b55ab2354319abe11db6e84fe83abe895` |
| `memchr` 2.8.3 (`age`) | `src/arch/all/packedpair/default_rank.rs` | not named in the file; concluded from `scripts/make-byte-frequency-table` of its repository, which writes a table of this form | (iii) | `5fdb40c054e1fff359a2f7bdf7f87a13b34b465d` |
| `mime_guess` 2.0.5 (`age`) | `src/mime_types.rs` | in part a script that its header names; the header also describes changes by hand | (ii) only without the line ends, which are CRLF in the package and LF in the repository; (iii) | `805964fb54871f0154ee155bf21729b77ffd4a1c` |

Reading in full does not show that the values of a table are right. `tables.rs` and `map.rs` were compared with the Unicode 16.0 data of Python 3 and agree for every character assigned there. Not verified are their values for newer characters and the values of `layout_table.rs`, `default_rank.rs` and `mime_types.rs`; `p521_64.rs` was only compared by (ii) and searched.

The table lists the files that this target compiles. A search for file names and marks found more files that this target does not compile and that are generated in whole or in part. Nobody checked them: `fold.rs` and `visit_mut.rs` of `syn` 2.0.119; `debug.rs`, `eq.rs`, `fold.rs`, `hash.rs` and `visit.rs` of `syn` 3.0.10; `src/arithmetic/field/p521_32.rs` of `p521`; `src/likelysubtags/tables.rs` of `unic-langid-impl`; `src/db/generated.rs` of `const-oid` 0.10.3; and, in `libc` under `src/unix/linux_like/`, `linux/musl/b64/wasm32/wali.rs` and the constants in `linux/uclibc/arm/mod.rs`, `l4re/uclibc/x86_64/mod.rs` and `l4re/uclibc/aarch64/mod.rs`. `curve25519-dalek` has three more tables that this target does not compile: `constants.rs` in `src/backend/serial/u32/`, `src/backend/vector/avx2/` and `src/backend/vector/ifma/`. Those files name no generator; that they are generated is concluded as for the `u64` file above. Nobody checked them either. A generated file without a sign can be missing from this list too.

## How it was read

| Reading | Packages |
|---|---|
| Read in full by two readers | Every package of the tables "Build scripts" and "Macros" and of "Libraries inside them", without the library code that the next row names; `cmov`, `ctutils`, `rand_core`, `subtle` and `zeroize`, which run during a build only if Cargo joins the features of build and product |
| Only searched | Every other package of the set, and the library code of `curve25519-dalek`, `getrandom` and `num-traits` |

"In full" means every source file that this build compiles, without its comments. The second reader did not see the answer of the first, and the two answers were compared. For `libc` both also read what a build for `x86_64-unknown-linux-gnu` compiles. In the long tables of `intl_pluralrules`, `mime_guess`, `syn` and `typenum` a script checked that each row has the form of the others, and the rest was read. The search looked for access to files, variables, programs and the network and for signs of generated text, and the places found were read. A generated file without any such sign can be missing from the table above.

## Findings

- **The compiler is not checked.** Ten build scripts start the program that `RUSTC` names. No script checks which program that is.
- **Six packages hold a `rust-toolchain.toml`.** Those of `ff` and `group` name the compiler version 1.85.0 and the components `clippy` and `rustfmt`. Those of `proc-macro2`, `quote` and both versions of `thiserror` ask for the component `rust-src`. Cargo starts the compiler for a package of this set in the folder of that package, with or without a build script (`path_args` in `src/util/workspace.rs` of Cargo, branch `rust-1.100.0`), and the build scripts of the last four start it there too. If the compiler that is started is the rustup proxy and `RUSTUP_TOOLCHAIN` is not set, rustup reads the file of that folder (ADR 0054); whether it then loads a compiler or a component from the network is UNVERIFIED. None of the other 134 packages holds a `rust-toolchain` file.
- **The random source can be replaced.** With `--cfg getrandom_backend="custom"` or `"extern_impl"`, random bytes come from a function of other linked code and not from macOS, and nothing checks their quality. With `"rndr"` they come from the processor's random instruction, and with `"unsupported"` every call fails.
- **Every file in the folder `i18n/` of `age` ends up in the program.** The published package holds seven text files there. A file added to the unpacked folder would be built in without a message.
- **Without `SOURCE_DATE_EPOCH`, `age` puts the change and creation times of these seven files into its code.**
- **With debug assertions on, `age` reads these files at run time** from the folder of the build machine where its package was unpacked.
- **`pin-project-internal` writes `unsafe` code into `age`** in a way that the `forbid(unsafe_code)` of `age` does not report.
- **`proc-macro-error3` is a young copy of an older crate:** its first release is of 2026-06-08, and it was not compared with the original.
- **The plural rules in `intl_pluralrules` differ from CLDR 37,** from which it says they were made, for some numbers in 11 languages (cardinal) and 8 languages (ordinal). It has no effect on Kexat: the texts of `age` hold no text that depends on a number.
- **`cpufeatures` 0.3.1 stops the program when macOS refuses a query about the processor or does not know the name in it** (`src/aarch64.rs` :170-171). In this set only SHA-512 and Keccak can ask, for `hw.optional.armv8_2_sha512` and `hw.optional.armv8_2_sha3` (:121-127), and only if the compiler does not set `sha3` (:11-21). Rust 1.100.1 sets it for `aarch64-apple-darwin` (`rustc --print cfg`, 2026-12-27), so the covered build does not ask. For a build without it, what macOS answers to a role account or inside a sandbox is UNVERIFIED. 0.3.2 treats a refused query as a missing feature.
- **`libc` links the system library `libiconv` into every program for macOS that uses it** (`src/unix/bsd/apple/mod.rs` :5577). The linker finds it by its search path.
- **`curve25519-dalek` ignores a misspelt value of `curve25519_dalek_backend`** and chooses the backend itself, without a message (`build.rs` :80).
- **`subtle` 2.6.1 checks the number given to `Choice::from` only with debug assertions on** (`src/lib.rs` :238-244). In a release build a number other than 0 or 1 can make the selection between two `Ordering` values undefined behaviour (:557-564).
- **`derive(Zeroize)` alone writes no code that wipes a value when it is dropped** (`zeroize_derive` 1.5.0, `src/lib.rs` :60-71); `derive(ZeroizeOnDrop)` or the older `#[zeroize(drop)]` does.
- **Some functions of `libc` 0.2.192 do not return on some input:** a loop with `CMSG_NXTHDR` does not end when a control message states the length 0 (`src/unix/bsd/apple/mod.rs` :4621-4633), and `FD_SET`, `FD_CLR` and `FD_ISSET` stop the program for a descriptor outside the set (`src/unix/bsd/mod.rs` :539-564).

## Faults that no other package of the set reaches

Found in the packages that were read in full. Code of Kexat does not exist yet and was not considered.

| Package and place | What happens | Why it is not reached |
|---|---|---|
| `crypto-common` 0.2.2, `src/hazmat.rs` :125-131, :165 | Saving or loading a list of `u128` values stops the program | No other package of the set saves such a list |
| `ctutils` 0.4.8, `src/traits/ct_lookup.rs` :33-36 | The counter of a lookup overflows with an index of type `u8` and 256 entries or more; this stops a program built with overflow checks, and without them the result can be wrong from 257 entries on | No other package of the set calls the lookup. 0.4.9 corrects the overflow |
| `const-oid` 0.10.3, `src/parser.rs` :42-94 | A number with very many leading zeros can use up the stack | The other packages of the set pass only fixed texts |
| `parking_lot` 0.12.5 (`age`), `src/raw_rwlock.rs` :815-820, :835-840 | When other threads wait for the lock, the release of an upgradable read lock does not order the reads before it | No other package of the set takes such a lock |
| `lock_api` 0.4.14 (`age`), `src/rwlock.rs` :2052-2055, :2801-2805, :2969-2976 | Guards may be shared between threads although the lock below may not | The locks of `parking_lot` may be shared |
| `libc` 0.2.192, `src/new/apple/libpthread/sys/qos.rs` :7-16 | An unknown value from macOS in `qos_class_t` is undefined behaviour | No other package of the set uses the type |
| `fluent-syntax` 0.12.0 (`age`), `src/parser/expression.rs` :147-153, :176, `src/parser/pattern.rs` :64, `src/parser/core.rs` :268, `src/parser/helper.rs` :51-56 | Deeply nested text uses up the stack; an escape that breaks off before a character of more than one byte stops the program | Only message files reach it, see below |
| `fluent-bundle` 0.16.0 (`age`), `src/resolver/inline_expression.rs` :145 | A message that passes the limit of placeables inside a placeable nested in another, or inside a select expression whose selector is a literal, stops the program | Only message files reach it, see below |
| `fluent-bundle` 0.16.0 (`age`), `src/types/number.rs` :151-156 | A number format asks for memory without a limit | `i18n-embed` and `age` do not add the function `NUMBER` |
| `i18n-embed` 0.16.0 (`age`), `src/fluent.rs` :591 | A requested language without a file stops the program | `age` asks only for languages that it has (`src/i18n.rs` :19, :97) |
| `unic-langid-impl` 0.9.6 (`age`), `src/subtags/variant.rs` :18-21 | Wrong variants of four characters in a language name are accepted | The names come from the folder of `age` and from its fixed text `en-US` |

`age` loads only the message files that the build put into the program (`src/i18n.rs` :10-11, :19, :97). The seven message files of the package do not trigger these faults: none holds an escape, a select expression or a placeable inside another, and no message has more than nine placeables, where the limit is 100 (counted on 2026-12-27). Product code can pass others in through `age::localizer()`; no record plans that call.

## Every package

One line for each package of [packages.sha256](packages.sha256). "Build script" and "macro crate" agree with the manifest of each published package. "Library" means that a build script or a macro uses the package. A line that says "build script" or "macro crate" does not add "library", even where the package is used as a library too. "In full" and "searched" are as under "How it was read"; a search can miss a generated file. The last column is explained under "Security notices".

| Package | Build-time code | Generated files | Read | Open notice |
|---|---|---|---|---|
| `aead` 0.6.1 | none found | none found | searched | none |
| `age` 0.13.0 (`age`) | none found | none found | searched | none |
| `age-core` 0.13.0 (`age`) | none found | none found | searched | none |
| `arc-swap` 1.9.5 (`age`) | library | none found | in full | none |
| `autocfg` 1.5.1 | library | none found | in full | none |
| `base16ct` 1.0.0 | none found | none found | searched | none |
| `base64` 0.23.1 (`age`) | none found | none found | searched | none |
| `base64ct` 1.8.3 (`age`) | none found | none found | searched | none |
| `basic-toml` 0.1.10 (`age`) | library | none found | in full | RUSTSEC-2026-0374 |
| `bech32` 0.12.0 (`age`) | none found | none found | searched | none |
| `block-buffer` 0.12.2 | library | none found | in full | none |
| `cfg-if` 1.0.5 | library | none found | in full | none |
| `chacha20` 0.10.2 | none found | none found | searched | none |
| `chacha20poly1305` 0.11.0 | none found | none found | searched | none |
| `cipher` 0.5.2 | none found | none found | searched | none |
| `cmov` 0.5.4 | only if Cargo joins the features of build and product | none found | in full | none |
| `const-oid` 0.10.3 | library | only in files that this target does not compile | in full | none |
| `cookie-factory` 0.3.3 (`age`) | none found | none found | searched | none |
| `cpubits` 0.1.1 | none found | none found | searched | none |
| `cpufeatures` 0.3.1 | library | none found | in full | none |
| `crypto-bigint` 0.7.11 | none found | none found | searched | none |
| `crypto-common` 0.2.2 | library | none found | in full | none |
| `ctutils` 0.4.8 | only if Cargo joins the features of build and product | none found | in full | none |
| `curve25519-dalek` 5.1.0 | build script | yes, see the table above | build script in full, library searched | none |
| `der` 0.8.3 | none found | none found | searched | none |
| `digest` 0.11.3 | library | none found | in full | none |
| `displaydoc` 0.2.7 (`age`) | macro crate | none found | in full | none |
| `ecdsa` 0.17.1 | none found | none found | searched | none |
| `ed25519` 3.0.0 | none found | none found | searched | none |
| `ed25519-dalek` 3.0.0 | none found | none found | searched | none |
| `elliptic-curve` 0.14.3 | none found | none found | searched | none |
| `ff` 0.14.0 | none found | none found | searched | none |
| `find-crate` 0.6.3 (`age`) | library | none found | in full | none |
| `fluent` 0.17.0 (`age`) | library | none found | in full | none |
| `fluent-bundle` 0.16.0 (`age`) | library | none found | in full | none |
| `fluent-langneg` 0.13.1 (`age`) | library | none found | in full | none |
| `fluent-syntax` 0.12.0 (`age`) | library | none found | in full | none |
| `futures` 0.3.34 (`age`) | none found | none found | searched | none |
| `futures-channel` 0.3.34 (`age`) | none found | none found | searched | none |
| `futures-core` 0.3.34 (`age`) | none found | none found | searched | none |
| `futures-executor` 0.3.34 (`age`) | none found | none found | searched | none |
| `futures-io` 0.3.34 (`age`) | none found | none found | searched | none |
| `futures-macro` 0.3.34 (`age`) | macro crate | none found | in full | none |
| `futures-sink` 0.3.34 (`age`) | none found | none found | searched | none |
| `futures-task` 0.3.34 (`age`) | none found | none found | searched | none |
| `futures-util` 0.3.34 (`age`) | none found | none found | searched | none |
| `getrandom` 0.4.4 | build script | none found | build script in full, library searched | none |
| `group` 0.14.0 | none found | none found | searched | none |
| `hkdf` 0.13.0 | none found | none found | searched | none |
| `hmac` 0.13.0 | none found | none found | searched | none |
| `hpke` 0.15.2 | none found | none found | searched | none |
| `hybrid-array` 0.4.15 | library | none found | in full | none |
| `i18n-config` 0.4.8 (`age`) | library | none found | in full | none |
| `i18n-embed` 0.16.0 (`age`) | library | none found | in full | none |
| `i18n-embed-fl` 0.10.1 (`age`) | macro crate | none found | in full | none |
| `i18n-embed-impl` 0.8.4 (`age`) | macro crate | none found | in full | none |
| `inout` 0.2.6 | none found | none found | searched | none |
| `intl-memoizer` 0.5.3 (`age`) | library | none found | in full | none |
| `intl_pluralrules` 7.0.2 (`age`) | library | yes, see the table above | in full | none |
| `io_tee` 0.1.1 (`age`) | none found | none found | searched | none |
| `keccak` 0.2.2 (`age`) | none found | none found | searched | none |
| `kem` 0.3.0 (`age`) | none found | none found | searched | none |
| `libc` 0.2.192 | build script | only in files that this target does not compile | in full | none |
| `lock_api` 0.4.14 (`age`) | library | none found | in full | none |
| `log` 0.4.35 (`age`) | library | none found | in full | none |
| `memchr` 2.8.3 (`age`) | library | yes, see the table above | in full | none |
| `mime` 0.3.18 (`age`) | library | none found | in full | none |
| `mime_guess` 2.0.5 (`age`) | build script | yes, see the table above | in full | none |
| `ml-kem` 0.3.4 (`age`) | none found | none found | searched | none |
| `module-lattice` 0.2.4 (`age`) | none found | none found | searched | none |
| `nom` 8.0.0 (`age`) | none found | none found | searched | none |
| `num-traits` 0.2.19 | build script | none found | build script in full, library searched | none |
| `p256` 0.14.0 | none found | none found | searched | none |
| `p384` 0.14.0 (`age`) | none found | none found | searched | none |
| `p521` 0.14.1 (`age`) | none found | yes, see the table above | searched | none |
| `parking_lot` 0.12.5 (`age`) | library | none found | in full | none |
| `parking_lot_core` 0.9.12 (`age`) | build script | none found | in full | none |
| `pbkdf2` 0.13.0 (`age`) | none found | none found | searched | none |
| `pin-project` 1.2.0 (`age`) | none found | none found | searched | none |
| `pin-project-internal` 1.2.0 (`age`) | macro crate | none found | in full | none |
| `pin-project-lite` 0.2.19 (`age`) | none found | none found | searched | none |
| `poly1305` 0.9.1 | none found | none found | searched | none |
| `primefield` 0.14.0 | none found | none found | searched | none |
| `primeorder` 0.14.0 | none found | none found | searched | none |
| `proc-macro-error-attr3` 3.1.1 (`age`) | macro crate | none found | in full | none |
| `proc-macro-error3` 3.1.1 (`age`) | library | none found | in full | none |
| `proc-macro2` 1.0.107 | build script | none found | in full | none |
| `quote` 1.0.47 | build script | none found | in full | none |
| `rand` 0.10.4 (`age`) | none found | none found | searched | none |
| `rand_core` 0.10.1 | only if Cargo joins the features of build and product | none found | in full | none |
| `rfc6979` 0.6.0 | none found | none found | searched | none |
| `rust-embed` 8.14.0 (`age`) | library | none found | in full | none |
| `rust-embed-impl` 8.14.0 (`age`) | macro crate | none found | in full | none |
| `rust-embed-utils` 8.14.0 (`age`) | library | none found | in full | none |
| `rustc-hash` 2.1.4 (`age`) | library | none found | in full | none |
| `rustc_version` 0.4.1 | library | none found | in full | none |
| `rustversion` 1.0.23 (`age`) | build script, macro crate | none found | in full | none |
| `salsa20` 0.11.0 (`age`) | none found | none found | searched | none |
| `same-file` 1.0.6 (`age`) | library | none found | in full | none |
| `scopeguard` 1.2.0 (`age`) | library | none found | in full | none |
| `scrypt` 0.12.0 (`age`) | none found | none found | searched | none |
| `sec1` 0.8.1 | none found | none found | searched | none |
| `secrecy` 0.10.3 (`age`) | none found | none found | searched | none |
| `self_cell` 1.3.0 (`age`) | library | none found | in full | none |
| `semver` 1.0.28 | library | none found | in full | none |
| `serde` 1.0.228 (`age`) | build script | none found | in full | none |
| `serde_core` 1.0.228 (`age`) | build script | none found | in full | none |
| `serde_derive` 1.0.228 (`age`) | macro crate | none found | in full | none |
| `sha1` 0.11.0 | none found | none found | searched | none |
| `sha2` 0.11.3 | library | none found | in full | none |
| `sha3` 0.12.0 (`age`) | none found | none found | searched | none |
| `shake` 0.1.0 (`age`) | none found | none found | searched | none |
| `signature` 3.0.0 | none found | none found | searched | none |
| `slab` 0.4.12 (`age`) | none found | none found | searched | none |
| `smallvec` 1.16.6 (`age`) | library | none found | in full | GHSA-qh3p-ghwg-hcr4 |
| `sponge-cursor` 0.1.0 (`age`) | none found | none found | searched | none |
| `strsim` 0.11.1 (`age`) | library | none found | in full | none |
| `subtle` 2.6.1 | only if Cargo joins the features of build and product | none found | in full | none |
| `syn` 2.0.119 | library | yes, see the table above | in full | none |
| `syn` 3.0.10 (`age`) | library | yes, see the table above | in full | none |
| `thiserror` 1.0.69 (`age`) | build script | none found | in full | none |
| `thiserror` 2.0.21 (`age`) | build script | none found | in full | none |
| `thiserror-impl` 1.0.69 (`age`) | macro crate | none found | in full | none |
| `thiserror-impl` 2.0.21 (`age`) | macro crate | none found | in full | none |
| `tinystr` 0.8.5 (`age`) | library | none found | in full | none |
| `toml` 0.5.11 (`age`) | library | none found | in full | none |
| `turboshake` 0.7.1 (`age`) | none found | none found | searched | none |
| `type-map` 0.5.1 (`age`) | library | none found | in full | none |
| `typenum` 1.20.1 | library | yes, see the table above | in full | none |
| `unic-langid` 0.9.6 (`age`) | library | none found | in full | none |
| `unic-langid-impl` 0.9.6 (`age`) | library | yes, see the table above | in full | none |
| `unicase` 2.10.0 (`age`) | library | yes, see the table above | in full | none |
| `unicode-ident` 1.0.27 | library | yes, see the table above | in full | none |
| `universal-hash` 0.6.1 | none found | none found | searched | none |
| `walkdir` 2.5.1 (`age`) | library | none found | in full | none |
| `wnaf` 0.14.1 | none found | none found | searched | none |
| `x-wing` 0.1.1 (`age`) | none found | none found | searched | none |
| `x25519-dalek` 3.0.0 | none found | none found | searched | none |
| `zeroize` 1.9.2 | only if Cargo joins the features of build and product | none found | in full | none |
| `zeroize_derive` 1.5.0 | macro crate | none found | in full | none |

## Security notices

Looked up on 2026-12-27 for the exact version of each of the 140 packages, in two sources: the query service of the OSV database (api.osv.dev), which includes the RustSec advisories, and the security advisories that the source repositories publish on GitHub (76 repositories). The three `rust-embed` packages have their repository elsewhere, so only OSV covers them. A notice published after that date is not covered. A fix without a notice is not found this way. What later versions fix is under "How the versions were chosen", among it entries that their change logs list under "Security" for `crypto-bigint`, `ml-kem` and `module-lattice`.

Two versions have an open notice. In this set both packages come in only through `age`.

- **`basic-toml` 0.1.10, [RUSTSEC-2026-0374](https://rustsec.org/advisories/RUSTSEC-2026-0374):** the package is no longer maintained. The notice names no fault. The package runs at build time, on one file that is part of the `age` package.
- **`smallvec` 1.16.6, [GHSA-qh3p-ghwg-hcr4](https://github.com/smallvec/smallvec/security/advisories/GHSA-qh3p-ghwg-hcr4):** a hostile length stops the program in the decoder for the `bincode` format. The notice names 1.16.7 as the fixed version. The notice does not reach this build because the decoder belongs to the feature `impl_bincode`, which is off: `smallvec` has no default feature, the resolution of the set turns none on, and no manifest of the set asks for `impl_bincode`. The feature also needs the packages `bincode` and `unty`, and neither is among the 140.

Two more advisories of the `smallvec` repository name a version range that covers 1.16.6 by number, but describe code of version 2 that 1.16.6 does not have. All files of the published 1.16.6 package were searched for `borsh` and `zeroize`, in any case of letters, with no match.

- GHSA-jqjp-p5r9-w9gv: a missing check in the Borsh decoder.
- GHSA-95wf-3g22-8397: `zeroize` leaves old bytes behind after the data moved to the heap. 1.16.6 also leaves old bytes in place when data moves to the heap, but offers no wipe; its two users in this set, `fluent-bundle` and `parking_lot_core`, store no secret in it.

## Limits

- AI agents did the readings, and another agent checked the main rows against the packages. This is no independent human review (ADR 0042). Nothing was built, and nothing from the packages was run.
