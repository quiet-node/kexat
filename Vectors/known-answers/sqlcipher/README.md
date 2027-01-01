# A database from another build of SQLCipher

`other-build.db` is a small encrypted database that no build of Kexat made. A test build of `kexat-store` has to read it, which shows that this build decrypts and checks the pages of another build of SQLCipher (ADR 0013, amendment "conditions and checks for the SQLCipher pin", item 9, as point 4 of the amendment of 2026-12-25 corrects it). The release build of `kexatd` has never read it. The test is `crates/kexat-store/src/database/tests/known_answer.rs`. The key and the rows are made up and belong to nothing real.

| | |
|---|---|
| SHA-256 of the file | `0370812b9d04646ea7f3b30508dfbe32b7a0d25fb41c9b524f642b7906273059` |
| Length | 8192 bytes, two pages |
| Key, made up | `ffeeddccbbaa9988776655443322110000112233445566778899aabbccddeeff` |
| Table | `known (id INTEGER PRIMARY KEY, value TEXT NOT NULL) STRICT` |
| Rows | 1 `made-up row one`, 2 `made-up row two`, 3 `made-up row three` |

## The other build

Ubuntu compiled it, from another version of SQLCipher and with other compiler flags than Kexat uses. Its crypto provider is OpenSSL; Kexat uses CommonCrypto on macOS.

- **Packages:** `sqlcipher` and `libsqlcipher1`, 4.5.6-1build2, Ubuntu 24.04, amd64. `other_build.sh` holds their SHA-256. On 2027-01-01 both equalled the package index of the archive, whose signature `gpgv` accepted.
- **What it says about itself:** SQLCipher `4.5.6 community`, provider `openssl`, `OpenSSL 3.0.13 30 Jan 2024`, compiler `gcc-13.2.0`.
- **Source:** `sqlcipher_4.5.6.orig.tar.gz`, SHA-256 `e4a527e38e67090c1d2dc41df28270d16c15f7ca5210a3e7ec4c4b8fda36e28f`, with the changes in `sqlcipher_4.5.6-1build2.debian.tar.xz`, SHA-256 `5ccfdb4199aed3694a5e86f21acd70bcdf12b2bae0be3dcf8ced1d5861fb855f`. Both values are from the `.dsc` file of the package on Launchpad.
- **Compiler flags:** `debian/rules` in the second archive sets them. The script prints the options that the library reports.

## Settings

The script sets those that ADR 0013 fixes. The test only asks Kexat for them:

- The key is given raw, as `x'`, 64 hexadecimal digits and `'`.
- AES-256-CBC, with HMAC-SHA512 for each page.
- Pages of 4096 bytes. Each ends with 80 reserved bytes: 16 for the initialization vector, then 64 for the authentication code.
- No plaintext header. The file starts with its random salt of 16 bytes.
- The authentication key comes from PBKDF2-HMAC-SHA512 with 2 iterations and the salt, each byte of it combined by exclusive or with `0x3a`. The page number enters the code in little-endian order.

## Changed bytes

The second page is the whole table, so it is a leaf and no overflow page. The test changes one byte in a copy of the file, a new copy for each place, counted from 0:

| Place | What it is | Result |
|---|---|---|
| 8111 | The last encrypted byte of the first row | The first read of the page fails and gives no row |
| 8112 | The initialization vector | The same |
| 8128 | The authentication code | The same |
| 0 | The salt | The open fails |

A wrong key makes the open fail too.

## The run

Run 53128440128 of 2027-01-01, at commit `12df07a10e3418a57ce163954be5d68d56298ff8` of pull request #731, which existed for this run only and is never merged. All three jobs passed:

1. **`make`** (job 164519253756, `ubuntu-24.04`, image 20261129.29.1) made the file with `other_build.sh make` and printed it.
2. **`core`** (job 164519317728, macOS 26.7.3, build 25G342) ran the four tests of `known_answer.rs` on that file, with CommonCrypto. This was a test build of `kexat-store`, which then wrote a database with the same key, table and rows. Its SHA-256 is `bc4b096d525718d2a131660f9975dd5579735db9ac949e3743c31a3dc82cd9d9`.
3. **`read`** (job 164519498303, `ubuntu-24.04`) read that database with `other_build.sh read`: the three rows, and no page with a wrong authentication code.

The four tests run in CI with all others. The second direction was tried in this run only, and its database is not stored.

## Make it again

Do not simply repeat this. ADR 0054 (amendment "a second SQLCipher for the known-answer file") admits the two packages for one run, and that run is done. It could be repeated only if it had failed for a technical reason, so any new run needs a new decision of the maintainers first. Without another place in that decision, it happens only as the first one did:

- on GitHub-hosted machines, with the packages only on `ubuntu-24.04`, and never on the Mac of a person;
- by a workflow on a branch of its own, which is never merged;
- with made-up data only.

The step that makes the file is then:

```bash
bash Vectors/known-answers/sqlcipher/other_build.sh make new.db
```

The salt and the initialization vectors are random, so a new file has other bytes and another SHA-256. Its rows, layout and settings are the same. For the other direction, `.github/workflows/known-answer.yml` at the commit above has the test that writes the database.
