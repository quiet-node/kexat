# Sealed bytes from libsodium

`seals.json` holds the last step of the two seals of release 0.1, which `Vectors/0.1/` leaves out because it has no cipher. libsodium makes it (ADR 0042, amendment of 2026-12-30, item 4; ADR 0054, amendments of 2026-12-31). The folder `wycheproof/` holds published tests of the same construction.

For each seal input in `value-seal.json`, `kval-wrap.json` and `canary-item.json` of `Vectors/0.1/`, `seals.json` gives:

- `stored`: the format byte, the nonce, the ciphertext and the tag. A form of more than 1024 bytes is given by its `size` and its `sha256`.
- `refused_changes`: how many changed inputs libsodium refused. The field of the same name at the top of the file says which changes these are.

Every key, nonce and plaintext is made up. Several cases use one key with one nonce, so that they are easy to compare. A real seal draws a new random nonce each time (ADR 0013).

## What the bytes show

They are the work of one implementation. libsodium is checked with published vectors, and the inputs come from the second implementation in `Vectors/0.1/`. The bytes become a comparison of two implementations when the known-answer test on the `chacha20poly1305` crate gives the same ones. Until then the verdict on both layouts stays provisional, and these bytes open no gate (ADR 0042).

## How they were made

The job `seal-check` of the harness workflow printed them on 2026-12-31, in run 52898919506 (job 163768752630) at commit `e0e2d938b4a25ae633c34d4a8379b1aae16e2175`. It used the Ubuntu package `libsodium23` 1.0.18-1ubuntu0.24.04.1 with the SHA-256 `74d6f8fbd65f7f71b6f4f4223bef5fb57c1c14cd4e9ce788ead2b88e8c3ee236` and loaded the unpacked file by its full path. In that run the library first gave the published result of draft-irtf-cfrg-xchacha-03, appendix A.1. The job was red, because this file did not exist yet.

A changed or new seal input in `Vectors/0.1/` needs new bytes here. They come from that job too.
