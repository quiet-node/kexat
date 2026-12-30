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

## Never built

| Package | Version | SHA-256 | Key or secret | Reason | Declared licence | Other licences in its files | Brought in by |
|---|---|---|---|---|---|---|---|

## Test only (fuzz)

| Package | Version | SHA-256 | Key or secret | Reason | Declared licence |
|---|---|---|---|---|---|
