# Packages from outside

The script `check_allowlist.py` reads these tables (ADR 0054, amendment of 2026-12-30, the package check, item 9). Every change of them needs the maintainers (AGENTS.md section 8). Kexat's own packages are the members that the root `Cargo.toml` names, and the fuzz package. Each row names one exact version with the checksum that the lockfile holds for it: `Cargo.lock`, or `fuzz/Cargo.lock` for the table "Test only (fuzz)". The file has one exact form: the title, this one paragraph and the three tables in this order, each under its heading. The text holds only letters, digits and marks that hide nothing on the page. So the rows that a reader sees are the rows that count. "Key or secret" says whether ADR 0044 (amendment of 2026-12-30, item 6) counts the package as one that handles a key or a secret. "Features" holds every feature that the build switches on, as `cargo tree` prints them, separated by a comma and a space, or `none`.

## Product

| Package | Version | SHA-256 | Key or secret | Reason | Declared licence | Features |
|---|---|---|---|---|---|---|
| `aead` | 0.6.1 | `1973cfbc1a2daf9cf550e74e1f088c28e7f7d8c1e1418fb6c9dc5184b7e84c99` | yes | Interface of `chacha20poly1305` for sealing and opening | MIT OR Apache-2.0 | alloc |
| `block-buffer` | 0.12.2 | `b0f73270c90b44a606fe795a9343b4dcdde2ba004e100a2657480afc6c70dfd7` | yes | Buffer for one block of a hash or a cipher | MIT OR Apache-2.0 | zeroize |
| `cfg-if` | 1.0.5 | `4e7648175b45a9a48536d676f68d918270699102aa8dab5496df06904c914600` | no | Macro that picks code for the platform at build time | MIT OR Apache-2.0 | none |
| `chacha20` | 0.10.2 | `65c35e4b699c7e15ccbe7ee35c005e4fc0a278d22238a2857e6ce2dadeda1b06` | yes | Stream cipher inside `chacha20poly1305` | MIT OR Apache-2.0 | cipher, xchacha, zeroize |
| `chacha20poly1305` | 0.11.0 | `9b89e1c441e926b9c82a8d023f6e1b7ae0adcfaa7d621814e4d60789bac751cb` | yes | Value seal: locks and unlocks a stored value (ADR 0013) | Apache-2.0 OR MIT | alloc, zeroize |
| `cipher` | 0.5.2 | `e8cf2a2c93cd704877c0858356ed03480ff301ee950b43f1cbe4573b088bfa6c` | yes | Interface of `chacha20`; named by Kexat only to switch on its wipe (ADR 0045) | MIT OR Apache-2.0 | block-buffer, stream-wrapper, zeroize |
| `cmov` | 0.5.4 | `0c9ea0ac24bc397ab3c98583a3c9ba74fa56b09a4449bbe172b9b1ddb016027a` | yes | Selection and comparison without a branch, for `ctutils` | Apache-2.0 OR MIT | none |
| `cpufeatures` | 0.3.1 | `5ca28b0ae3115b884660db4118d803791fd6756b6e88f39c0f3f7859060d7566` | no | Asks the system which instructions the processor has, for `sha2` | MIT OR Apache-2.0 | none |
| `crypto-common` | 0.2.2 | `ce6e4c961d6cd6c9a86db418387425e8bdeaf05b3c8bc1411e6dca4c252f1453` | yes | Common types for keys and nonces of the packages here | MIT OR Apache-2.0 | zeroize |
| `ctutils` | 0.4.8 | `261af4dc7a06ea8a527a8717d8cbba3417530d6ea14e1edb3de6b67806be474f` | yes | Comparison in constant time inside `digest` and `universal-hash` | Apache-2.0 OR MIT | none |
| `digest` | 0.11.3 | `f1dd6dbb5841937940781866fa1281a1ff7bd3bf827091440879f9994983d5c2` | yes | Interface of `sha2` and `hmac` | MIT OR Apache-2.0 | block-api, default, mac, zeroize |
| `getrandom` | 0.4.4 | `5f75376cdd048a779756122d303fbc591883b726d51683b0d6f681990d188f3f` | yes | Random bytes from the system for keys and nonces (ADR 0045) | MIT OR Apache-2.0 | none |
| `hkdf` | 0.13.0 | `4aaa26c720c68b866f2c96ef5c1264b3e6f473fe5d4ce61cd44bbe913e553018` | yes | Derives keys from the main key (ADR 0016) | MIT OR Apache-2.0 | none |
| `hmac` | 0.13.0 | `6303bc9732ae41b04cb554b844a762b4115a61bfaa81e3e83050991eeb56863f` | yes | Part of `hkdf`, and the anchor MAC (ADR 0016) | MIT OR Apache-2.0 | zeroize |
| `hybrid-array` | 0.4.15 | `27f864f10dfb56725ce5ce5472bc52252c8f93a4ab86327122cebf62c5f59a17` | yes | Arrays with a length fixed by the type, for all packages here | MIT OR Apache-2.0 | zeroize |
| `inout` | 0.2.6 | `3a580c13f0ffc335ef42dd3f6b1a41b726051c5e1656d9a3aa6fddb3c5dfbbf9` | yes | Input and output buffers of the ciphers | MIT OR Apache-2.0 | none |
| `libc` | 0.2.191 | `65cd87c9a6d60536580b316ad985726104730a5151c99845f2490428ef91240a` | no | Declares the system calls that `kexat-sys` makes (ADR 0044) | MIT OR Apache-2.0 | none |
| `poly1305` | 0.9.1 | `6e2d0073b297041425c7c3df6eb4792d598a15323fe63346852b092eca02904c` | yes | Tag inside `chacha20poly1305`; named by Kexat only to switch on its wipe (ADR 0045) | Apache-2.0 OR MIT | zeroize |
| `sha2` | 0.11.3 | `820083d430c52864bf834423fc988cbcf61685d6f9d22a765a64e3f6cfe3521c` | yes | SHA-256 for digests, `hkdf` and `hmac` (ADR 0045) | MIT OR Apache-2.0 | zeroize |
| `subtle` | 2.6.1 | `13c2bddecc57b384dee18652358fb23172facb8a2c51ccc10d74c157bdea3292` | yes | Comparison in constant time in Kexat's own code (ADR 0045) | BSD-3-Clause | none |
| `typenum` | 1.20.1 | `b6f5e870be6c3b371b77fe0ee0bafb859fa4964b4404c27de1d380043c4dda20` | no | Numbers as types, for `hybrid-array` | MIT OR Apache-2.0 | const-generics |
| `universal-hash` | 0.6.1 | `f4987bdc12753382e0bec4a65c50738ffaabc998b9cdd1f952fb5f39b0048a96` | yes | Interface of `poly1305` | MIT OR Apache-2.0 | none |
| `zeroize` | 1.9.2 | `85ccff8a4805aba1eaa4cd4afcd49f7557dd2cf5fd79ffc37f8959466effc5aa` | yes | Wipes keys and secrets from memory (ADR 0044, ADR 0045) | Apache-2.0 OR MIT | alloc |

## Never built

| Package | Version | SHA-256 | Key or secret | Reason | Declared licence | Other licences in its files | Brought in by |
|---|---|---|---|---|---|---|---|
| `r-efi` | 7.2.0 | `985ede7b27e96936c369ba18787c9178af0ef38d130792fc88e936242a7071c4` | no | `Cargo.lock` names it for UEFI systems, for which Kexat is not built | MIT OR Apache-2.0 OR LGPL-2.1-or-later | none | `getrandom` |

## Test only (fuzz)

| Package | Version | SHA-256 | Key or secret | Reason | Declared licence |
|---|---|---|---|---|---|
