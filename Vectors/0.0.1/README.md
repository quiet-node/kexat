# Test vectors of the key file of Kexat 0.0.1

A second implementation of `vault.key` in format version 2, the key file under a master password. It is written from ADR 0008, amendment of 2027-01-01, and the texts that it cites, and has no part in the product. Product code that writes or reads this file has to match the vectors.

Every value is made up for the tests or copied from RFC 9106. None is or was a real password, key or secret. The made-up values are ASCII texts that say so; `key_file.py` shows them as text, `key-file.txt` in hexadecimal.

## Use

Python 3 and its standard library are enough for `check`. `write` also needs the OpenSSL version that the file names.

```bash
python3 -B key_file.py check   # make everything again that follows from the Argon2id outputs, run every refusal, compare each byte
python3 -B key_file.py write   # run Argon2id and write the file again after the layout has changed
```

`check` runs Argon2id again only where `openssl` is version 3.2 or later. Where it is not, the output says that this part was skipped.

## Where the values come from

- **Argon2id:** every value `p` is an output of `openssl kdf` of OpenSSL 3.5.5, from the package `openssl` 3.5.5-1ubuntu3.8 of Ubuntu. The comment lines of `key-file.txt` hold the output of `openssl version` and, for each output, the whole command with its byte strings in hexadecimal. The output for the inputs of RFC 9106 section 5.3 is also compared with the tag printed there.
- **Everything else:** `key_file.py`, with HKDF-SHA256 from `../0.1/codec.py`, ChaCha20 and Poly1305 written from RFC 8439, and HChaCha20 from `draft-irtf-cfrg-xchacha-03`.

## The file

`key-file.txt` has the text form that `../0.1/README.md` describes. There is no JSON file, since nothing reads one. The columns:

- `p` is the output of Argon2id, `k_file` the key K_file, `associated_data` the 77 bytes, and `bytes` the file.
- The two vectors of Argon2id alone also have `argon2_version`, `memory_kib`, `passes`, `lanes`, `argon2_secret` and `argon2_associated_data`, and no `bytes`. Every other `p` has the parameters of point 2 of the decision, with no secret value and no associated data.
- `result` is `ok` or the first check that fails, in the order of point 6 of the decision. `too_short` (fewer than 9 bytes), `magic`, `version` (not 2), `length` (not 113 bytes) and `zero_identifier` (a vault id of 16 zero bytes) come before Argon2id and are the same for every password, so these cases have none. In a case with `key_not_opened`, `p` is the output for the password and the salt of that case, and the tag is wrong.

Not here, because they are no bytes of this file: the checks on the open file, K_db and the vault id in the Vault row (steps 1, 2 and 10 of the opening), unchanged files after a wrong password, and the cases of setup.
