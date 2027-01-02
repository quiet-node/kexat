//! The files that the tests read, each pinned by its SHA-256 unless it grows with new seal inputs.
//!
//! `include_str!` makes a missing file an error of the build.

/// Short messages for SHA-256, by NIST.
pub const SHA256_SHORT: Pinned = Pinned {
    text: include_str!("../../../../Vectors/known-answers/cavp/SHA256ShortMsg.rsp"),
    sha256: "75e1cb83994638481808e225b9eb0c1ebd0c232d952ac42b61abce6363be283c",
};
/// A chain of SHA-256 computations, by NIST.
pub const SHA256_CHAIN: Pinned = Pinned {
    text: include_str!("../../../../Vectors/known-answers/cavp/SHA256Monte.rsp"),
    sha256: "29ea30c6bb4b84e425fb8c1d731c6bb852dac935825f2bd1143e5d3c4f10bfb9",
};
/// HMAC-SHA256, by Wycheproof.
pub const HMAC: Pinned = Pinned {
    text: include_str!("../../../../Vectors/known-answers/wycheproof/hmac_sha256_test.json"),
    sha256: "2d201cfa61d1bf95e6f5d07d96634b4a348b31e8eaa277ad7c8d09677b7a743f",
};
/// HKDF-SHA256, by Wycheproof.
pub const HKDF: Pinned = Pinned {
    text: include_str!("../../../../Vectors/known-answers/wycheproof/hkdf_sha256_test.json"),
    sha256: "bb2b462a38b251cb52a2aede706d6d4b62b26864f4e80c95497507ddb07c5f1e",
};
/// XChaCha20-Poly1305, by Wycheproof.
pub const XCHACHA: Pinned = Pinned {
    text: include_str!("../../../../Vectors/known-answers/wycheproof/xchacha20_poly1305_test.json"),
    sha256: "a79de072571b90eb40c3a63ce0c7f75dcb4b62323c8870228e1f61dcc61d63a9",
};
/// The examples of the draft that defines XChaCha20-Poly1305.
pub const DRAFT: Pinned = Pinned {
    text: include_str!("../../../../Vectors/known-answers/draft-xchacha-03.json"),
    sha256: "ee87abe04ff8feaab456c11ea37725d6882bc6008786f3afb031c9890d77f8c2",
};
/// HChaCha20, seen through the seal that uses it.
pub const HCHACHA20: Pinned = Pinned {
    text: include_str!("../../../../Vectors/known-answers/hchacha20-through-aead.json"),
    sha256: "6ccbf1e14fd59c97bd8688de947ba097f22c47566afdec5daeee4c9bf133d1a1",
};
/// The examples of RFC 8439 for ChaCha20-Poly1305.
pub const RFC_8439: Pinned = Pinned {
    text: include_str!("../../../../Vectors/known-answers/rfc-8439.json"),
    sha256: "8d8d5bce649f253c93b1603cad3971bb4ee3451cdd2b1594d04c6d0091e77c3c",
};
/// The vectors of the key file. Two of its lines are for Argon2id alone: the example of RFC 9106,
/// section 5.3, and one that OpenSSL made.
pub const KEY_FILE: &str = include_str!("../../../../Vectors/0.0.1/key-file.txt");
/// The sealed bytes that libsodium made from the inputs of the layouts.
pub const SEALS: &str = include_str!("../../../../Vectors/known-answers/seals.json");

/// Each layout with a seal: its file, the text of the file and the least number of seal inputs in it.
/// A new vector needs no change here.
pub const LAYOUTS: [(&str, &str, usize); 3] = [
    (
        "value-seal.json",
        include_str!("../../../../Vectors/0.1/value-seal.json"),
        4,
    ),
    (
        "kval-wrap.json",
        include_str!("../../../../Vectors/0.1/kval-wrap.json"),
        2,
    ),
    (
        "canary-item.json",
        include_str!("../../../../Vectors/0.1/canary-item.json"),
        4,
    ),
];

/// A file and the SHA-256 that it has to have.
pub struct Pinned {
    pub text: &'static str,
    pub sha256: &'static str,
}
