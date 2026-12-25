# Build scripts and proc macros of the outside crates

ADR 0044 asks that the `build.rs` and the proc macros of every dependency are read before a pin is accepted, because they run on the machine that compiles, with the rights of the account that starts the compiler. This is that reading for `Cargo.lock` of this folder. It was done on 2026-12-25 by reading the files as text; nothing was compiled or run for it.

It covers what runs while the crates are compiled. It is not a review of the code that the crates add to the programs.

## The files that were read

For each crate, the SHA-256 of the downloaded `.crate` file is the checksum in `Cargo.lock`, and the unpacked source that Cargo compiles is the same as the content of that file.

| Crate | SHA-256 | Build script | Proc macro |
|---|---|---|---|
| `libc` 0.2.192 | `8cccbe505377e09edd634cc071be482879f2a2c6e8503a71693da34dba924308` | `build.rs`, 630 lines, SHA-256 `0f6725e20e70a9428852280e948d756a345a8f30772f9bf15e876c41c6164b53` | none |
| `zeroize` 1.9.2 | `85ccff8a4805aba1eaa4cd4afcd49f7557dd2cf5fd79ffc37f8959466effc5aa` | none (`build = false`) | none; its optional `zeroize_derive` is not turned on and is not in `Cargo.lock` |

The other packages in `Cargo.lock` are the crates of the experiments. None of them has a build script or is a proc macro.

## `libc` 0.2.192, `build.rs`

- **Reads:** environment variables only, each by its name: `RUSTC`, `RUSTC_WRAPPER`, `LIBC_BUILD_VERBOSE`, `LIBC_CI`, six `CARGO_CFG_TARGET_*` and `CARGO_FEATURE_*` values that Cargo sets, the `CARGO_CFG_LIBC_UNSTABLE_*` and `RUST_LIBC_UNSTABLE_*` switches, and `WIND_RELEASE_ID` when the target is VxWorks. It opens no file and does not list the environment.
- **Writes:** lines for Cargo on its standard output (`rerun-if-changed`, `rerun-if-env-changed`, `rustc-cfg`, `rustc-check-cfg`, `warning`). It writes no file.
- **Starts:** the compiler, as `$RUSTC --version`, and a second time if the first answer comes from clippy. If `RUSTC_WRAPPER` is set, it starts that program with the compiler as its argument (and `--rustc` the second time), so the variable decides which program runs. `emcc -dumpversion` starts only for an Emscripten target, and `freebsd-version` only for a FreeBSD target with `LIBC_CI` set and `CARGO_CFG_LIBC_UNSTABLE_FREEBSD_VERSION` not set. Neither applies to the Linux and macOS targets used here.
- **Contacts:** nothing. It has no network code.

## Files that the source includes while it is compiled

A macro such as `include_str!` can read a file of the machine during compilation. `zeroize` includes its own `README.md` as documentation. `libc` includes nothing. Every `#[path]` attribute in `libc` names a file inside the crate.

## Result

No finding. A second reader read the same files on 2026-12-25, `build.rs` in full, with the same result.
