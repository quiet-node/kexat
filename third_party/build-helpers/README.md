# Audit records of the build helpers

A build helper is a crate that runs inside a build script, on the machine that builds Kexat. ADR 0044 ("Dependency rule for Rust") asks for an audit of the build script and the procedural macros of every dependency before its version is accepted. The helpers run as part of build scripts, so their own code is read as well. The records have the form that the amendment of 2026-12-25 to ADR 0044 ("Before the first build"; Proposed) sets for two experiments: what the code runs, which files and environment variables it reads, and whether it can reach the network. This folder holds one record for each package and version. Any other record that needs one of these packages cites the file here.

| Package | Version | SHA-256 of the published package | Record | Compiled into the build script of |
|---|---|---|---|---|
| `cc` | `=1.14.0` | `e2c83b047f9bcb5587644e37662f4d130495e397921920a78a9f7508bb9f9fc9` | [cc-1.14.0.md](cc-1.14.0.md) | `libsqlite3-sys` in the product (ADR 0013, amendment of 2026-12-31 on the versions of `cc` and `sqlite-wasm-rs`) |
| `cc` | `=1.15.0` | `6bcc41d6ea6a5a81790848dd0b869637a838ca83a3947105d9d9e415cb25f915` | [cc-1.15.0.md](cc-1.15.0.md) | `libsqlite3-sys`; `aws-lc-sys` (ADR 0044), whose build the record does not cover |
| `find-msvc-tools` | `=0.1.18` | `4bdf85a5bc8b49a7a104626cda0d7687a65acf630529b5486b88f92a0d1160c1` | [find-msvc-tools-0.1.18.md](find-msvc-tools-0.1.18.md) | Wherever `cc` is |
| `shlex` | `=2.0.1` | `f8fadd59c855ef2080decdef8ff161eb6661b86933c9d82e5ba29dc602a55aba` | [shlex-2.0.1.md](shlex-2.0.1.md) | Wherever `cc` is |
| `pkg-config` | `=0.3.34` | `f6b464fbc74e149a392436b17d523f769e057cb6877f6a5c4618bc6f11800548` | [pkg-config-0.3.34.md](pkg-config-0.3.34.md) | `libsqlite3-sys`; `aws-lc-sys` (ADR 0044) |
| `vcpkg` | `=0.2.15` | `accd4ea62f7bb7a82fe23066fb0957d48ef677f6eeb8215f372f52e48bb32426` | [vcpkg-0.2.15.md](vcpkg-0.2.15.md) | `libsqlite3-sys` only |

Each checksum was computed from the downloaded package. The one of `cc` 1.14.0 equals the one in the crates.io index (read on 2026-12-31), each other one the one in the lock files of F5/SP-1 and F2/S-5. Which of these packages the SQLCipher build uses, and through which feature, is in [the record of the SQLCipher packages](../sqlcipher/AUDIT.md#the-build-helpers).

The manifests state the licence `MIT OR Apache-2.0`; the one of `vcpkg` writes it as `MIT/Apache-2.0`.

A record here admits nothing. The allowlist entry of a package needs the maintainers (AGENTS.md section 8).

## A build script outside the helpers

[libc-0.2.191.md](libc-0.2.191.md) records the build script of `libc` 0.2.191, the version that `experiments/F5-SP-1/Cargo.lock` pins. `libc` is no build helper of the SQLCipher build. Two agents read the script on 2026-12-27, the second before it read the record; the method under "Who read them, and how" does not apply to it.

## How to read a record

- A number with a colon, such as (:224), is a line of the file that the text names, in the published package.
- "This build" means the build of `libsqlite3-sys` 0.41.0 with the feature `bundled-sqlcipher`, on an Apple computer for `aarch64-apple-darwin`.
- Many variables exist in four spellings. For a name `X` and a native build for `aarch64-apple-darwin` they are, in this order: `X_aarch64-apple-darwin`, `X_aarch64_apple_darwin`, `HOST_X`, `X`. In a cross build `TARGET_X` takes the place of `HOST_X`. A record says "four spellings" for such a name.

## Who read them, and how

`cc` 1.14.0 has a method of its own, which its record states. Two separate AI agents read each other package of the table on 2026-12-26: every source file in full, line by line, and the manifest. One exception is the table in `src/target/generated.rs` of `cc`: only two of its rows were read for their content. The second reader did not see the first reading. A script compared every quoted line with the package. The rows that decide what a build runs were read again in the source. This is no independent human review (ADR 0042).

## What these records do not cover

- **A real build.** Nothing was compiled or run. What a build does stays UNVERIFIED until a spike or a build in CI shows it.
- **The programs that a helper starts.** The compiler, the archiver, `xcrun`, `pkg-config` and their configuration files are outside the packages.
- **The public repositories.** The packages were not compared with them, with one exception: the generated files `src/target/generated.rs` of `cc` and `src/windows_sys_bindings.rs` of `find-msvc-tools` equal the ones in their repository, as their records state. No generated file was generated again.
- **Files that Cargo does not compile here.** Tests, examples, change logs and workflow files were not read, unless a record says so.
- **Other helpers.** `jobserver`, `cmake` and `dunce`, which only the web part uses, have no record in this folder yet. `libc` is no helper of the SQLCipher build but has a build script of its own; its version 0.2.191 is under "A build script outside the helpers" and its version 0.2.192 is in [the record of the cryptography crates](../crypto-crates/AUDIT.md).
