# Packages from outside

The script `check_allowlist.py` reads these tables (ADR 0054, amendment of 2026-12-30, the package check, item 9). Every change of them needs the maintainers (AGENTS.md section 8). Kexat's own packages are the members that the root `Cargo.toml` names, and the fuzz package. Each row names one exact version with the checksum that the lockfile holds for it: `Cargo.lock`, or `fuzz/Cargo.lock` for the table "Test only (fuzz)". The file has one exact form: the title, this one paragraph and the three tables in this order, each under its heading. The text holds only letters, digits and marks that hide nothing on the page. So the rows that a reader sees are the rows that count. "Key or secret" says whether ADR 0044 (amendment of 2026-12-30, item 6) counts the package as one that handles a key or a secret. "Features" holds every feature that the build switches on, as `cargo tree` prints them, separated by a comma and a space, or `none`.

## Product

| Package | Version | SHA-256 | Key or secret | Reason | Declared licence | Features |
|---|---|---|---|---|---|---|
| `subtle` | 2.6.1 | `03c2bddecc57b384dee18652358fb23172facb8a2c51ccc10d74c157bdea3292` | yes | Throwaway proof of the fetch, never merged | BSD-3-Clause | none |

## Never built

| Package | Version | SHA-256 | Key or secret | Reason | Declared licence | Other licences in its files | Brought in by |
|---|---|---|---|---|---|---|---|

## Test only (fuzz)

| Package | Version | SHA-256 | Key or secret | Reason | Declared licence |
|---|---|---|---|---|---|
