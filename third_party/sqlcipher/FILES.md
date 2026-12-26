# Reviewed files of `sqlcipher-src` 421.0.0

This is the reviewed list that ADR 0013 asks for in item 2 of the amendment of 2026-12-24 "the SQLCipher version and its source crate". The list itself is [`sqlcipher-src-421.0.0.sha256`](sqlcipher-src-421.0.0.sha256): one line per file with its SHA-256 and its path in the package, 440 files, in the format of `sha256sum`. This page says what kind each file is and how it was checked. The code of the package that runs at build time has its own record, [AUDIT.md](AUDIT.md).

| Package | Value |
|---|---|
| Version | `421.0.0+sqlcipher-4.21.0-sqlite-3.54.1-libtomcrypt-1.18.2` |
| SHA-256 of the published package | `dbcf02307df45f68565e0dcba007c21db0973d911f1fd5956b24a2cea3f3f899` (equals the checksum in the crates.io index) |
| Commit named in `.cargo_vcs_info.json` | `e8c24073ee136a07a6727b96612d2a6b5109fc68` |

## How the list is used

A file that is not on the list, is missing or has another hash fails the check (ADR 0013). `sha256sum -c` finds a missing file and another hash. It does not find an extra file, so a check also compares the set of paths.

A change of the pin needs a new list. A line of this one is never edited to make a package pass.

## What "reviewed" means here

- The hash of every file was computed from the published package, after the package itself had matched its checksum in the crates.io index.
- Every file was given a kind, and every kind was checked in the way that the table states.
- Every file is text: valid UTF-8 and without a NUL byte. The package holds no object file, no library and no other binary file.

It does not mean:

- that anyone read the C code of SQLCipher, SQLite or LibTomCrypt line by line, or looked for faults in it. The hashes show where the code comes from, not that it is free of faults;
- that a build was watched. What a build reads was found by reading the code that runs at build time, and stays UNVERIFIED until F5/SP-1 and ticket [#221](https://github.com/quiet-node/kexat/issues/221);
- that a person reviewed any file. AI agents of the project did the reading and wrote the scripts, which is no independent human review (ADR 0042).

## The kinds

"The build" is the build of `libsqlite3-sys` 0.41.0 with the feature `bundled-sqlcipher` and its default features, on an Apple host for an Apple target, without a setting that leads it elsewhere ([AUDIT.md](AUDIT.md), "Ways away from the compared file").

| Kind | Files | Which | How it was checked, or why it is harmless |
|---|---|---|---|
| Compiled C | 1 | `sqlcipher/sqlcipher.c` | Equals, byte for byte, the file that the signed SQLCipher release 4.21.0 generates. The [result of that comparison](https://github.com/quiet-node/kexat/issues/228#issuecomment-8088064737) is on ticket #228, and item 2 of the ADR 0013 amendment asks for it. It is the only C file of the package that the build compiles. |
| Headers of SQLCipher | 2 | `sqlcipher/sqlite3.h`, `sqlcipher/sqlite3ext.h` | Equal the generated files of the same release in the same way. `sqlcipher.c` includes neither. The build script names their folder to dependent crates. |
| Build-time Rust | 2 | `src/lib.rs`, `src/libtomcrypt_sources.rs` | Read in full by two separate AI agents: [AUDIT.md](AUDIT.md). `src/libtomcrypt_sources.rs` is generated source text, and its use waits for a ruling (AUDIT.md, "What this record does not cover"). |
| C of LibTomCrypt | 412 | every `.c` file under `sqlcipher/libtomcrypt/` | All 412 equal the files of the release archive `crypt-1.18.2.tar.xz` of LibTomCrypt, byte for byte. The build compiles none of them. |
| Headers of LibTomCrypt | 13 | every file under `sqlcipher/libtomcrypt/headers/` | All 13 equal the files of the same archive, and no file of its `src` folder with the ending `.c` or `.h` is missing. `sqlcipher.c` includes `tomcrypt.h` only when `SQLCIPHER_CRYPTO_LIBTOMCRYPT` is defined, which the build does not do. |
| Test | 1 | `tests/contents.rs` | Read in full. It compares names, version texts and include lines of the package with each other, and it only reads files. Cargo compiles the tests of a package only when that package itself is tested, not when it is a dependency. |
| Licence texts | 3 | `LICENSE`, `sqlcipher/LICENSE-sqlcipher`, `sqlcipher/LICENSE-libtomcrypt` | Plain text that no code reads. `LICENSE-libtomcrypt` equals the licence file of the LibTomCrypt archive. |
| Documentation | 1 | `README.md` | Read in full. `src/lib.rs` takes its text in as the documentation of the crate. Its two Rust examples run only when the documentation tests of the package itself are run. |
| Package data | 4 | `Cargo.toml`, `Cargo.toml.orig`, `Cargo.lock`, `.cargo_vcs_info.json` | Read in full. Cargo reads `Cargo.toml`: it sets `build = false`, names no dependency and defines no feature and no procedural macro. `Cargo.toml.orig` is the manifest before Cargo rewrote it, and equals the `Cargo.toml` of the package's repository. `Cargo.lock` lists the package alone. |
| Hash list of the package | 1 | `sqlcipher/SHA256SUMS` | 430 lines, one for every other file under `sqlcipher/`, and every hash is right. It comes from the author of the package, so it proves nothing by itself and this list does not rest on it. |

The package was also compared with its repository at the commit above: 437 of the 440 files equal the file with the same path there. Cargo writes the other three when it packs: `Cargo.toml` is its rewritten manifest and differs from the one in the repository, `Cargo.toml.orig` equals the `Cargo.toml` in the repository, and `.cargo_vcs_info.json` has no counterpart there.

## Evidence and limits

- VERIFIED 2026-12-26: hashes, kinds, text check and the comparisons above, by scripts that read the unpacked packages as data. Nothing from a package was run or built.
- The LibTomCrypt archive is `crypt-1.18.2.tar.xz` from the release page of that project, SHA-256 `96ad4c3b8336050993c5bc2cf6c057484f2b0f9f763448151567fbab5e767b84`. In the automatic archive of the tag `v1.18.2`, 473 of 533 files differ from it in one line, which `git` fills in when it exports, and 60 are equal. All 425 files used here differ in that one line only.
- UNVERIFIED: the signature of the LibTomCrypt archive. It was not checked. The build compiles none of these files.
