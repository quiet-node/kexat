# Packages of Kexat and packages from outside

`check_allowlist.py` reads these tables (ADR 0054, amendment of 2026-12-30, the package check, item 9). Every change of a list of outside packages needs the maintainers (AGENTS.md section 8). Each row names one exact version with its checksum in `Cargo.lock`. "Key or secret" says whether ADR 0044 (amendment of 2026-12-30, item 6) counts the package as one that handles a key or a secret.

## Kexat

| Package | Folder |
|---|---|
| `kexat-types` | `crates/kexat-types` |
| `kexat-wire` | `crates/kexat-wire` |

## Product

| Package | Version | SHA-256 | Key or secret | Reason | Declared licence |
|---|---|---|---|---|---|
| `cfg-if` | 1.0.4 | `9330f8b2ff13f34540b44e946ef35111825727b38d33286ef986142615121801` | no | proof | MIT OR Apache-2.0 |
| `fastrand` | 1.9.0 | `e51093e27b0797c359783294ca4f0a911c270184cb10f85783b118614a1501be` | no | proof | Apache-2.0 OR MIT |
| `untrusted` | 0.9.0 | `8ecb6da28b8a351d773b68d5825ac39017e680750f980f3a1a85cd8dd28a47c1` | no | proof | ISC |

## Never built

| Package | Version | SHA-256 | Key or secret | Reason | Declared licence | Other licences in its files | Brought in by |
|---|---|---|---|---|---|---|---|
| `instant` | 0.1.13 | `e0242819d153cba4b4b05a5a8f2a7e9bbf97b6055b2a002b395c96b5ff3c0222` | no | proof | BSD-3-Clause | none | `fastrand` |

## Test only (fuzz)

| Package | Version | SHA-256 | Key or secret | Reason | Declared licence |
|---|---|---|---|---|---|
