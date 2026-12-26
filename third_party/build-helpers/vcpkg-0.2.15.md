# Audit record: `vcpkg` 0.2.15

`vcpkg` looks for libraries that Microsoft's package manager of the same name has installed. It knows targets for Windows, macOS, Linux and iOS (:1317-1344). SHA-256 of the package: `accd4ea62f7bb7a82fe23066fb0957d48ef677f6eeb8215f372f52e48bb32426`. [README.md](README.md) states the method and the limits of this record. Line numbers are lines of `src/lib.rs`.

**Result.** The package starts nothing and downloads nothing. This build compiles it and never calls it, whatever the environment holds.

| Question | Answer |
|---|---|
| Source | One file, 1,946 lines. No build script, no dependency outside its tests, no feature. It turns off all compiler warnings for itself (:95) |
| Programs it runs | None |
| Environment variables it reads | `VCPKG_ROOT` (:297), `LOCALAPPDATA` (:303), `OUT_DIR` (:345, :1215), `VCPKGRS_TRIPLET` (:860), `VCPKGRS_DYNAMIC` (:986, :1122, :1312), `TARGET` (:1313), `CARGO_CFG_TARGET_FEATURE` (:1314). Switches that turn the search off: `VCPKGRS_DISABLE` (:885, :1089), `NO_VCPKG` (:890, :1094), and for one library `VCPKGRS_NO_<NAME>` (:895, :1099) and `<NAME>_NO_VCPKG` (:901, :1105) |
| Files it reads | The files of a `vcpkg` folder. It takes the folder from its caller (:292), from `VCPKG_ROOT`, from a file under `LOCALAPPDATA`, or from a search upwards from `OUT_DIR`. The search accepts a folder `vcpkg` only when it holds both `.vcpkg-root` and `downloads/cargo-vcpkg.toml` (:348-362) |
| Files it writes | Copies of Windows libraries (DLL files) into `OUT_DIR`, for a dynamic library only (:1221) |
| Network | None |
| Output for Cargo | Link lines for the library that it found (:1033, :1167), an `include` line only when the caller asks for it (:995, :1131), and one warning (:574). It prints no `rerun-if-env-changed` line, so Cargo hears of a variable only when the build script names it. That of `libsqlite3-sys` names one, `VCPKGRS_DYNAMIC`, for the Microsoft compiler (:516 of that file) |
| Generated source text | None |
| `unsafe` | None. No foreign function |

## In this build

`build.rs` of `libsqlite3-sys` 0.41.0 calls the package at one place (:573), behind a check that the target uses the Microsoft compiler (:571). The check reads `CARGO_CFG_TARGET_ENV` (:58), which Cargo sets from the target. Neither `aarch64-apple-darwin` nor `x86_64-unknown-linux-gnu` passes it.

## Other content of the package

The package carries a shell script, `setup_vcp.sh`, that downloads `vcpkg` with `git clone` and builds it (:16, :21 of that file). Only a test script of the package names it, and Cargo starts neither. The folder `test-data/` holds 813 files, among them ten `.a` files. Nothing in it is compiled, and it was not read.
