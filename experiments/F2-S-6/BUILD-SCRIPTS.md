# Build scripts and proc macros of the outside crates

ADR 0044 asks that the `build.rs` and the proc macros of every dependency are read before a pin is accepted, because they run on the machine that compiles, with the rights of the account that starts the compiler. This is that reading for `Cargo.lock` of this folder. It was done on 2026-12-25 by reading the files as text; nothing was compiled or run for it.

It covers what runs while the crates are compiled. It is not a review of the code that the crates add to the programs.

## The files that were read

For each crate, the SHA-256 of the downloaded `.crate` file is the checksum in `Cargo.lock`, and every file of the unpacked source that Cargo compiles is the same as in that file. The unpacked folder holds one file more, `.cargo-ok`, which Cargo itself writes.

| Crate | SHA-256 | Build script | Proc macro |
|---|---|---|---|
| `getrandom` 0.4.4 | `5f75376cdd048a779756122d303fbc591883b726d51683b0d6f681990d188f3f` | `build.rs`, SHA-256 `662faa06d7b2a9c5bea2c17a127a90e00b9f9b31105b0360da516e47cf816e95` | none |
| `cfg-if` 1.0.5 | `4e7648175b45a9a48536d676f68d918270699102aa8dab5496df06904c914600` | none (`build = false`) | none |
| `r-efi` 7.2.0 | `985ede7b27e96936c369ba18787c9178af0ef38d130792fc88e936242a7071c4` | none (`build = false`) | none |
| `libc` 0.2.192 | `8cccbe505377e09edd634cc071be482879f2a2c6e8503a71693da34dba924308` | read in `../SA-S-12/BUILD-SCRIPTS.md` | none |
| `zeroize` 1.9.2 | `85ccff8a4805aba1eaa4cd4afcd49f7557dd2cf5fd79ffc37f8959466effc5aa` | none; see `../SA-S-12/BUILD-SCRIPTS.md` | none |

`r-efi` is in `Cargo.lock` because `getrandom` names it for UEFI targets. Cargo downloads it but does not compile it for the Linux and macOS targets of the experiments. The other packages in `Cargo.lock` are the crates of the experiments. None of them has a build script or is a proc macro.

## `getrandom` 0.4.4, `build.rs`

- **Reads:** one environment variable, `CARGO_CFG_SANITIZE`, which Cargo sets. It opens no file.
- **Writes:** one or two lines for Cargo on its standard output: `rerun-if-changed=build.rs`, and `rustc-cfg=getrandom_msan` when the memory sanitizer is on. It writes no file.
- **Starts:** nothing.
- **Contacts:** nothing.

## Files that the source includes while it is compiled

A macro such as `include_str!` can read a file of the machine during compilation. `getrandom` includes its own `README.md` as documentation, and its `env!` reads only `CARGO_PKG_VERSION`. `cfg-if` and `r-efi` include nothing. Every `#[path]` attribute in `getrandom` names a file inside the crate.

## Result

No finding. Second reader: a separate reading of the same files on 2026-12-25 came to the same result. The readers of `libc` and `zeroize` are the same two, with the roles exchanged.

The crates of the TLS part (`tls/`) are not covered here. They are not downloaded or compiled on this machine, and ADR 0044 has its own condition for them.
