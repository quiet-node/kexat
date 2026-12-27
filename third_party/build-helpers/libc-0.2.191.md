# Audit record: `libc` 0.2.191

`libc` declares the functions, types and constants of the system C libraries. This record covers the code that the package runs when it is built. `libc` is no build helper of the SQLCipher build, and the lock file of F5/SP-1 holds no `jobserver`; The amendment of 2026-12-25 to ADR 0044 (Proposed) says of version 0.2.192, for two experiments, that its library source also runs inside the build script of `aws-lc-sys`, through `cc` and `jobserver`. SHA-256 of the package: `65cd87c9a6d60536580b316ad985726104730a5151c99845f2490428ef91240a`, computed from the downloaded package, equal to the checksum in the crates.io index and in `experiments/F5-SP-1/Cargo.lock`. Line numbers are lines of `build.rs`.

**Result.** The build script runs `rustc --version` and prints configuration switches for Cargo. It runs the compiler through `RUSTC_WRAPPER` when that is set. On an Emscripten target it can also start `emcc`, and on a FreeBSD target with `LIBC_CI` set `freebsd-version`. It contains no file access, no network code and no `unsafe` code.

| Question | Answer |
|---|---|
| Build-time code | `build.rs`, 630 lines. The manifest lists no procedural macro, no build dependency and no `links` key. Its one dependency, `rustc-std-workspace-core`, is optional |
| Programs it runs | The program that `RUSTC` names, with `--version` (:392-410), through `RUSTC_WRAPPER` when that is set and not empty; a second time when the first output starts with `clippy` (:433-437), then with `--rustc` before `--version` if a wrapper is used (:399-401). A bare program name in `RUSTC` or `RUSTC_WRAPPER` is looked up through `PATH` (:395-405). `freebsd-version`, found through `PATH`, only for a FreeBSD target with `LIBC_CI` set and `CARGO_CFG_LIBC_UNSTABLE_FREEBSD_VERSION` not set (:203-211, :558). `emcc -dumpversion` (`emcc.bat` on Windows), found through `PATH`, only for an Emscripten target (:226, :585) |
| Environment variables it reads | `RUSTC`, `RUSTC_WRAPPER` (:392-394), `LIBC_BUILD_VERBOSE` (:158), `LIBC_CI` (:165), `CARGO_CFG_TARGET_ENV`, `_OS`, `_POINTER_WIDTH`, `_ARCH`, `_ABI` (:166-170), `CARGO_FEATURE_RUSTC_DEP_OF_STD` (:193) and `CARGO_CFG_LIBC_UNSTABLE_FREEBSD_VERSION` (:203), both only for a FreeBSD target, `CARGO_CFG_LIBC_UNSTABLE_MUSL_V1_2`, `_MUSL_V1_2_3`, `_TIME64`, `_GNU_TIME_BITS`, `_GNU_FILE_OFFSET_BITS`, `_UCLIBC_TIME64` (:254-347), `RUST_LIBC_UNSTABLE_FREEBSD_VERSION`, `_MUSL_V1_2_3`, `_GNU_TIME_BITS`, `_GNU_FILE_OFFSET_BITS` (:184-311), `WIND_RELEASE_ID`, only for a VxWorks target (:607) |
| Files it reads or writes | None by its own code. It has no `include!` and no module in another file |
| Network | None in its own code. What a program that it starts does is outside the package |
| Output for Cargo | `rerun-if-changed=build.rs` (:155), `rerun-if-env-changed` for `LIBC_BUILD_VERBOSE` and `RUST_LIBC_UNSTABLE_FREEBSD_VERSION` only (:157, :183), `rustc-check-cfg` from fixed lists for Rust 1.80 or later (:370-378), `rustc-cfg` from the fixed set of names in the file (:618), and `warning` lines (:148, :186, :206, :258, :267, :306, :315). No line links a library or sets a variable for the compiler |
| Where it stops the build | When `rustc --version` cannot be run or read, for a `gnu_time_bits` value other than 32 or 64 (:320-327, checked on every target), for a FreeBSD version that is not a number or is below 10, when one of the variables read through `env_flag` is not valid Unicode (:623-630), when the version text does not start with `rustc 1.`, has no third part between dots (`rustc 1.90`, :456) or a minor part that is no number (:439-460), on an Emscripten target in a build with overflow checks when `emcc` reports a version number too large for the calculation at :600, and when its own check of the switches fails (:468-555) |

## For `aarch64-apple-darwin`

As read, with `LIBC_CI` not set, the script starts only the `rustc` command, through `RUSTC_WRAPPER` if that is set, and sets no `rustc-cfg` switch; it still prints the `rerun-if` and `rustc-check-cfg` lines. `LIBC_CI` set to anything but `0` adds `libc_deny_warnings`, which asks the compiler to deny warnings (`src/lib.rs` :211). Cargo passes `--cap-lints allow` when it compiles a dependency (rustc book, "Capping lints", read on 2026-12-27), so for `libc` taken from crates.io the switch should not stop a build. The sources, not the script, link system libraries on Apple targets: `iconv`, unless the feature `rustc-dep-of-std` is on (`src/unix/bsd/apple/mod.rs` :5545), and `c` and `m` only when the default feature `std` is off (`src/unix/mod.rs` :497-499, :622-623). This is the result of reading, not of a build.

## Security notices

Looked up on 2026-12-27 for version 0.2.191 in the OSV database (`api.osv.dev`, which includes the RustSec advisories) and in the security advisories that `rust-lang/libc` publishes on GitHub. Neither returned a notice. A notice published after that date is not covered, and a fix without a notice is not found this way.

## Difference from 0.2.192

`build.rs` of 0.2.192 (SHA-256 of the package `8cccbe505377e09edd634cc071be482879f2a2c6e8503a71693da34dba924308`) differs in one line: the list of extra `target_os` values for `rustc-check-cfg` also holds `qtee` (:128). The rest of the two packages was not compared for this record.

## How it was read, and limits

Two AI agents read `build.rs` in full on 2026-12-27, the second before it read this record; both also read parts of the manifest, among them those that name targets, features and dependencies. Apart from the lines cited above, the sources under `src/` were not read; they were only searched, `src/unix/mod.rs`, `src/unix/bsd/` and `src/new/` for `link(`, and all of them for `include!`, `include_str!`, `include_bytes!`, `env!`, `proc_macro` and `links`, which found no build-time code. Nothing was compiled or run, and the package was not compared with its repository (the package names commit `ccc2ff4aaab962f7fde7b8edda7379c045b1ca12`). This is no independent human review (ADR 0042). A record here admits nothing.
