//! The known-answer tests. Every check panics on the first answer that differs. Where a published
//! file is a list of cases, its test also states how many ran, so that none can drop out unseen.

#![cfg(test)]

mod files;
mod json;
mod packages;

use std::panic::{UnwindSafe, catch_unwind};

use crate::files::{
    DRAFT, HCHACHA20, HKDF, HMAC, KEY_FILE, LAYOUTS, Pinned, RFC_8439, SEALS, SHA256_CHAIN,
    SHA256_SHORT, XCHACHA,
};
use crate::json::{Json, unhex};
use crate::packages::{
    argon2id, chacha_open, chacha_seal, hkdf_sha256, hmac_sha256, sha256, xchacha_open,
    xchacha_seal,
};

/// The first byte of every stored form.
const FORMAT_BYTE: u8 = 2;
/// The length of a nonce of XChaCha20-Poly1305.
const NONCE_SIZE: usize = 24;
/// The length of a tag of Poly1305.
const TAG_SIZE: usize = 16;

/// The largest stored form that `seals.json` gives in full.
const LISTED_MAX: usize = 1024;

/// How many cases of a file ran, by the result that the file gives.
#[derive(Debug, PartialEq)]
struct Ran {
    valid: usize,
    invalid: usize,
}

/// The text of a published file, when it is unchanged.
fn unchanged(file: &Pinned) -> &'static str {
    assert_eq!(
        sha256(&[file.text.as_bytes()])[..],
        unhex(file.sha256),
        "not the pinned file"
    );
    file.text
}

/// The values of a NIST response file that stand after this name, in their order.
fn values<'a>(text: &'a str, name: &str) -> Vec<&'a str> {
    text.lines()
        .filter_map(|line| line.strip_prefix(name)?.strip_prefix(" = "))
        .collect()
}

/// Hashes each message of the first NIST file and returns how many there are.
fn check_sha256_short(text: &str) -> usize {
    let (lengths, messages, digests) =
        (values(text, "Len"), values(text, "Msg"), values(text, "MD"));
    assert_eq!(
        (messages.len(), digests.len()),
        (lengths.len(), lengths.len())
    );
    for ((bits, message), digest) in lengths.iter().zip(messages).zip(digests) {
        let bits: usize = bits.parse().unwrap();
        // The file writes one zero byte for the empty message.
        let message = if bits == 0 { vec![] } else { unhex(message) };
        assert_eq!((message.len(), 0), (bits / 8, bits % 8));
        assert_eq!(
            sha256(&[&message])[..],
            unhex(digest),
            "SHA-256 of {bits} bits"
        );
    }
    lengths.len()
}

/// Runs the chain of the second NIST file, as `cavp/README.md` describes it, and returns the number
/// of its steps.
fn check_sha256_chain(text: &str) -> usize {
    let mut seed: [u8; 32] = unhex(values(text, "Seed")[0]).try_into().unwrap();
    let digests = values(text, "MD");
    for (step, digest) in digests.iter().enumerate() {
        let mut last = [seed; 3];
        for _ in 0..1000 {
            last = [last[1], last[2], sha256(&[&last[0], &last[1], &last[2]])];
        }
        seed = last[2];
        assert_eq!(seed[..], unhex(digest), "step {step} of the chain");
    }
    digests.len()
}

/// Runs each line of the file that is for Argon2id alone and returns how many there are.
fn check_argon2id(text: &str) -> usize {
    let lines: Vec<Vec<&str>> = text
        .lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| line.split('\t').collect())
        .filter(|cells: &Vec<&str>| cells[..2] == ["ok", "-"])
        .collect();
    for cells in &lines {
        assert_eq!(cells[4], "19", "the version is not 0x13");
        let output = argon2id(
            &unhex(cells[2]),
            &unhex(cells[3]),
            [cells[5], cells[6], cells[7]].map(|number| number.parse().unwrap()),
            &unhex(cells[8]),
            &unhex(cells[9]),
        );
        assert_eq!(output[..], unhex(cells[13]), "{}", cells[16]);
    }
    lines.len()
}

/// Runs a check on every test of a Wycheproof file. The check gets the group, the test and whether
/// the test is valid.
fn wycheproof(text: &str, check: impl Fn(&Json, &Json, bool)) -> Ran {
    let file = Json::read(text);
    let mut results = Vec::new();
    for group in file.get("testGroups").list() {
        for test in group.get("tests").list() {
            let valid = match test.get("result").text() {
                "valid" => true,
                "invalid" => false,
                other => panic!("the result {other}"),
            };
            check(group, test, valid);
            results.push(valid);
        }
    }
    assert_eq!(results.len(), file.get("numberOfTests").number());
    let count = |result| results.iter().filter(|valid| **valid == result).count();
    Ran {
        valid: count(true),
        invalid: count(false),
    }
}

/// Compares each tag at the size that its group gives. An invalid test has to give another tag.
fn check_hmac(text: &str) -> Ran {
    wycheproof(text, |group, test, valid| {
        // Half of the groups compare the first 16 bytes only.
        let size = group.get("tagSize").number() / 8;
        let tag = hmac_sha256(&test.get("key").bytes(), &test.get("msg").bytes());
        let same = tag[..size] == test.get("tag").bytes();
        assert_eq!(same, valid, "HMAC test {:?}", test.get("tcId"));
    })
}

/// Derives each output. An invalid test asks for more bytes than HKDF can give.
fn check_hkdf(text: &str) -> Ran {
    wycheproof(text, |_, test, valid| {
        let [input_key, salt, info] = ["ikm", "salt", "info"].map(|name| test.get(name).bytes());
        let output = hkdf_sha256(&salt, &input_key, &info, test.get("size").number());
        let expected = valid.then(|| test.get("okm").bytes());
        assert_eq!(output, expected, "HKDF test {:?}", test.get("tcId"));
    })
}

/// Opens and seals each test. An invalid one must not open, and its seal differs or is refused.
fn check_xchacha(text: &str) -> Ran {
    wycheproof(text, |_, test, valid| {
        let [key, nonce, associated_data, plaintext, ciphertext, tag] =
            ["key", "iv", "aad", "msg", "ct", "tag"].map(|name| test.get(name).bytes());
        let number = test.get("tcId");
        let opened = xchacha_open(&key, &nonce, &associated_data, &ciphertext, &tag);
        assert_eq!(
            opened,
            valid.then(|| plaintext.clone()),
            "test {number:?} opens"
        );
        let made = xchacha_seal(&key, &nonce, &associated_data, &plaintext);
        assert_eq!(
            made.is_some(),
            nonce.len() == NONCE_SIZE,
            "test {number:?}, nonce size"
        );
        assert_eq!(
            made == Some((ciphertext, tag)),
            valid,
            "test {number:?} seals"
        );
    })
}

/// How many tests of the file have a nonce that the package does not take, because its nonce is a
/// type of 24 bytes. They never reach the cipher (ADR 0045, amendment of 2026-12-31).
fn other_nonces(text: &str) -> usize {
    let file = Json::read(text);
    let groups = file.get("testGroups").list().iter();
    groups
        .flat_map(|group| group.get("tests").list())
        .filter(|test| test.get("iv").bytes().len() != NONCE_SIZE)
        .count()
}

/// Compares the example of the draft for the whole construction.
fn check_draft(text: &str) {
    let draft = Json::read(text);
    let example = draft.get("aead_xchacha20_poly1305");
    let [key, nonce, associated_data, plaintext, ciphertext, tag] = [
        "key",
        "nonce",
        "associated_data",
        "plaintext",
        "ciphertext",
        "tag",
    ]
    .map(|name| example.get(name).bytes());
    assert_eq!(
        xchacha_seal(&key, &nonce, &associated_data, &plaintext),
        Some((ciphertext.clone(), tag.clone()))
    );
    assert_eq!(
        xchacha_open(&key, &nonce, &associated_data, &ciphertext, &tag),
        Some(plaintext)
    );
}

/// Checks the HChaCha20 vector of the draft. The package does not hand out HChaCha20, so this is an
/// indirect check (ADR 0013): its key and nonce through XChaCha20-Poly1305, and its published subkey
/// through ChaCha20-Poly1305, have to give the same ciphertext and tag. The plaintext and the
/// associated data are those of RFC 8439, appendix A.5.
fn check_hchacha20(text: &str) {
    let file = Json::read(text);
    let inputs = |name| ["key", "nonce"].map(|part| file.get(name).get(part).bytes());
    let [key, nonce] = inputs("xchacha20_poly1305");
    let [subkey, inner_nonce] = inputs("chacha20_poly1305");

    let draft = Json::read(unchanged(&DRAFT));
    let published = |part| draft.get("hchacha20").get(part).bytes();
    assert_eq!(key, published("key"), "not the published key");
    assert_eq!(subkey, published("subkey"), "not the published subkey");
    assert_eq!(nonce[..16], published("nonce"), "not the published nonce");
    assert_eq!(inner_nonce[..4], [0; 4], "not the prefix of section 2.3");
    assert_eq!(inner_nonce[4..], nonce[16..], "not the same nonce end");

    let rfc = Json::read(RFC_8439.text);
    let example = &rfc.get("aead_chacha20_poly1305").list()[1];
    assert_eq!(example.get("section").text(), "A.5");
    let [associated_data, plaintext] =
        ["associated_data", "plaintext"].map(|name| example.get(name).bytes());
    let inner = |subkey: &[u8]| chacha_seal(subkey, &inner_nonce, &associated_data, &plaintext);

    let sealed = xchacha_seal(&key, &nonce, &associated_data, &plaintext)
        .expect("the inputs have the right sizes");
    assert_eq!(inner(&subkey).as_ref(), Some(&sealed), "another subkey");
    let other = inner(&changed(&subkey, 0)).expect("the inputs have the right sizes");
    assert_ne!(other.0, sealed.0, "the ciphertext of a changed subkey");
    assert_ne!(other.1, sealed.1, "the tag of a changed subkey");
}

/// The bytes with one bit changed in the byte at a place.
fn changed(bytes: &[u8], at: usize) -> Vec<u8> {
    let mut bytes = bytes.to_vec();
    bytes[at] ^= 1;
    bytes
}

/// Compares the examples of RFC 8439 for ChaCha20-Poly1305 and returns their number.
fn check_rfc_8439(text: &str) -> usize {
    let file = Json::read(text);
    let examples = file.get("aead_chacha20_poly1305").list();
    for example in examples {
        let [key, nonce, associated_data, plaintext, ciphertext, tag] = [
            "key",
            "nonce",
            "associated_data",
            "plaintext",
            "ciphertext",
            "tag",
        ]
        .map(|name| example.get(name).bytes());
        let section = example.get("section").text();
        assert_eq!(
            chacha_open(&key, &nonce, &associated_data, &ciphertext, &tag).as_ref(),
            Some(&plaintext),
            "section {section}"
        );
        assert_eq!(
            chacha_seal(&key, &nonce, &associated_data, &plaintext),
            Some((ciphertext, tag)),
            "section {section}"
        );
    }
    examples.len()
}

/// The plaintext of a seal input: in hexadecimal, or zero bytes given by their number and hash.
fn plaintext(shown: &Json) -> Vec<u8> {
    if let Json::Text(text) = shown {
        return unhex(text);
    }
    let bytes = vec![0; shown.get("size").number()];
    assert_eq!(
        sha256(&[&bytes])[..],
        shown.get("sha256").bytes(),
        "not zero bytes"
    );
    bytes
}

/// Opens a stored form: the format byte, the nonce, the ciphertext and the tag. A form that is too
/// short for a tag gives the package a short one, which its type of 16 bytes refuses.
fn open_stored(key: &[u8], associated_data: &[u8], stored: &[u8]) -> Option<Vec<u8>> {
    let (nonce, rest) = stored
        .strip_prefix(&[FORMAT_BYTE])?
        .split_at_checked(NONCE_SIZE)?;
    let (ciphertext, tag) = rest.split_at(rest.len().saturating_sub(TAG_SIZE));
    xchacha_open(key, nonce, associated_data, ciphertext, tag)
}

/// Shows that no changed input opens, and returns how many were tried: one bit in each byte of the
/// key, the associated data and the stored form after its format byte, a cut and a longer form. In
/// a long form, only the first and the last byte of the ciphertext are changed.
fn refused_changes(key: &[u8], associated_data: &[u8], stored: &[u8]) -> usize {
    // All of the ciphertext but its first and its last byte.
    let middle = 1 + NONCE_SIZE + 1..stored.len().checked_sub(TAG_SIZE + 1).unwrap();
    let places = (1..stored.len()).filter(|at| stored.len() <= LISTED_MAX || !middle.contains(at));
    let (_, cut) = stored.split_last().unwrap();
    let sizes = [cut.to_vec(), [stored, &[0]].concat()];
    let forms: Vec<Vec<u8>> = places.map(|at| changed(stored, at)).chain(sizes).collect();

    let refused = |key: &[u8], associated_data: &[u8], stored: &[u8]| {
        assert_eq!(
            open_stored(key, associated_data, stored),
            None,
            "a changed input opens"
        );
    };
    for at in 0..key.len() {
        refused(&changed(key, at), associated_data, stored);
    }
    for at in 0..associated_data.len() {
        refused(key, &changed(associated_data, at), stored);
    }
    for form in &forms {
        refused(key, associated_data, form);
    }
    [key.len(), associated_data.len(), forms.len()].iter().sum()
}

/// Seals every seal input of the layouts and compares it with the bytes that libsodium made.
fn check_seals(layouts: &[(&str, &str, usize)], seals: &str) {
    let seals = Json::read(seals);
    let Json::Object(files) = seals.get("files") else {
        panic!("no files")
    };
    let names: Vec<&str> = files.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        names,
        layouts.iter().map(|layout| layout.0).collect::<Vec<_>>(),
        "the layouts"
    );
    for ((name, committed), (_, text, least)) in files.iter().zip(layouts) {
        let file = Json::read(text);
        // Only a vector with a seal states the size of a stored form.
        let vectors: Vec<&Json> = file
            .get("vectors")
            .list()
            .iter()
            .filter(|vector| vector.find("stored_size").is_some())
            .collect();
        assert!(vectors.len() >= *least, "{name} has too few seal inputs");
        assert_eq!(
            vectors.len(),
            committed.list().len(),
            "{name}: seal inputs and sealed bytes"
        );
        for (vector, answer) in vectors.into_iter().zip(committed.list()) {
            let case = vector.get("name").text();
            assert_eq!(case, answer.get("name").text());
            let inputs = vector.get("inputs");
            let [key, nonce, associated_data] =
                ["key", "nonce", "associated_data"].map(|part| inputs.get(part).bytes());
            let plaintext = plaintext(inputs.get("plaintext"));
            let (ciphertext, tag) =
                xchacha_seal(&key, &nonce, &associated_data, &plaintext).unwrap();
            let stored = [&[FORMAT_BYTE], &nonce[..], &ciphertext, &tag].concat();
            assert_eq!(stored.len(), vector.get("stored_size").number(), "{case}");
            if stored.len() > LISTED_MAX {
                assert_eq!(stored.len(), answer.get("size").number(), "{case}");
                assert_eq!(
                    sha256(&[&stored])[..],
                    answer.get("sha256").bytes(),
                    "{case}"
                );
            } else {
                assert_eq!(stored, answer.get("stored").bytes(), "{case}");
            }
            assert_eq!(
                open_stored(&key, &associated_data, &stored),
                Some(plaintext),
                "{case}"
            );
            let refused = refused_changes(&key, &associated_data, &stored);
            assert_eq!(refused, answer.get("refused_changes").number(), "{case}");
        }
    }
}

/// The counts are those of `cavp/README.md`.
#[test]
fn sha256_gives_the_published_digests() {
    assert_eq!(check_sha256_short(unchanged(&SHA256_SHORT)), 65);
    assert_eq!(check_sha256_chain(unchanged(&SHA256_CHAIN)), 100);
}

/// The counts are those of `wycheproof/README.md`.
#[test]
fn hmac_gives_the_published_tags() {
    assert_eq!(
        check_hmac(unchanged(&HMAC)),
        Ran {
            valid: 66,
            invalid: 108
        }
    );
}

/// The 3 invalid tests ask for more than 8,160 bytes.
#[test]
fn hkdf_gives_the_published_keys() {
    assert_eq!(
        check_hkdf(unchanged(&HKDF)),
        Ran {
            valid: 83,
            invalid: 3
        }
    );
}

/// All 315 tests run. The 9 with a nonce of another size are refused by the type of the nonce.
#[test]
fn xchacha20_poly1305_gives_the_published_results() {
    assert_eq!(
        check_xchacha(unchanged(&XCHACHA)),
        Ran {
            valid: 246,
            invalid: 69
        }
    );
    assert_eq!(other_nonces(XCHACHA.text), 9);
}

/// Appendix A.1, where the draft gives the ciphertext and the tag apart.
#[test]
fn xchacha20_poly1305_gives_the_examples_of_the_draft() {
    check_draft(unchanged(&DRAFT));
}

/// Section 2.2.1 of the draft, checked through two seals that have to be equal.
#[test]
fn xchacha20_poly1305_works_with_the_published_subkey() {
    check_hchacha20(unchanged(&HCHACHA20));
}

/// Section 2.8.2 and appendix A.5, for the construction inside XChaCha20-Poly1305.
#[test]
fn chacha20_poly1305_gives_the_examples_of_rfc_8439() {
    assert_eq!(check_rfc_8439(unchanged(&RFC_8439)), 2);
}

/// RFC 9106, section 5.3, and one with the parameters of the key file, which OpenSSL computed.
#[test]
fn argon2id_gives_the_published_tags() {
    assert_eq!(check_argon2id(KEY_FILE), 2);
}

/// Two implementations have to agree on every seal input of `Vectors/0.1/`.
#[test]
fn the_seals_are_those_of_libsodium() {
    check_seals(&LAYOUTS, SEALS);
}

/// Asserts that a check goes red. Its message goes to the captured output of the test.
fn is_red(what: &str, check: impl FnOnce() + UnwindSafe) {
    assert!(catch_unwind(check).is_err(), "green in spite of {what}");
}

/// The text with its first occurrence of a part replaced.
fn planted(text: &str, part: &str, other: &str) -> String {
    assert!(text.contains(part), "nothing to replace: {part}");
    text.replacen(part, other, 1)
}

/// A check of one Wycheproof file.
type Check = fn(&str) -> Ran;

/// Shows that the checks of the published files can fail, so that a green run means something.
#[test]
fn a_planted_fault_in_a_published_file_is_red() {
    is_red("another file", || {
        unchanged(&Pinned {
            text: HMAC.text,
            sha256: HKDF.sha256,
        });
    });
    let digest = planted(SHA256_SHORT.text, "MD = e3", "MD = e4");
    is_red("a changed digest", || {
        check_sha256_short(&digest);
    });
    let lost = planted(SHA256_SHORT.text, "MD = e3", "XX = e3");
    is_red("a case without a digest", || {
        check_sha256_short(&lost);
    });
    let step = planted(SHA256_CHAIN.text, "MD = e9", "MD = e8");
    is_red("a changed step of the chain", || {
        check_sha256_chain(&step);
    });
    let checks: [(&Pinned, Check); 3] = [
        (&HMAC, check_hmac),
        (&HKDF, check_hkdf),
        (&XCHACHA, check_xchacha),
    ];
    for (file, check) in checks {
        for (what, part, other) in [
            (
                "a valid test marked invalid",
                "\"result\": \"valid\"",
                "\"result\": \"invalid\"",
            ),
            (
                "an invalid test marked valid",
                "\"result\": \"invalid\"",
                "\"result\": \"valid\"",
            ),
            (
                "an unknown result",
                "\"result\": \"valid\"",
                "\"result\": \"acceptable\"",
            ),
            (
                "another number of tests",
                "\"numberOfTests\": ",
                "\"numberOfTests\": 1",
            ),
        ] {
            let text = planted(file.text, part, other);
            is_red(what, || {
                check(&text);
            });
        }
    }
    let tag = planted(DRAFT.text, "\"tag\": \"c", "\"tag\": \"0");
    is_red("a changed tag of the draft", || check_draft(&tag));
    for (what, part, other) in [
        ("a changed tag of Argon2id", "\t0d640df5", "\t0d640df4"),
        ("a changed secret value", "\t03030303", "\t03030302"),
        ("changed associated data", "\t04040404", "\t04040405"),
        ("another number of passes", "\t3\t4\t0303", "\t4\t4\t0303"),
        ("another version", "\t19\t32\t", "\t16\t32\t"),
    ] {
        let text = planted(KEY_FILE, part, other);
        is_red(what, || {
            check_argon2id(&text);
        });
    }
    for (what, part, other) in [
        ("a changed key", "\"key\": \"0001", "\"key\": \"0000"),
        (
            "a changed nonce",
            "\"nonce\": \"00000009",
            "\"nonce\": \"00000008",
        ),
        ("a changed subkey", "\"key\": \"8", "\"key\": \"0"),
        ("a changed nonce end", "4647\"", "4648\""),
    ] {
        let text = planted(HCHACHA20.text, part, other);
        is_red(what, || check_hchacha20(&text));
    }
    for (part, other) in [
        ("\"ciphertext\": \"d", "\"ciphertext\": \"0"),
        ("\"tag\": \"e", "\"tag\": \"0"),
    ] {
        let text = planted(RFC_8439.text, part, other);
        is_red(part, || {
            check_rfc_8439(&text);
        });
    }
}

/// The same for the seals: wrong bytes, lost or added inputs, and a layout with none.
#[test]
fn a_planted_fault_in_the_seals_is_red() {
    for (what, part, other) in [
        ("a changed ciphertext or tag", "4c7\"", "4c6\""),
        (
            "a changed hash of a long form",
            "\"sha256\": \"c",
            "\"sha256\": \"d",
        ),
        (
            "another number of refused changes",
            "\"refused_changes\": 142",
            "\"refused_changes\": 141",
        ),
        (
            "a case with another name",
            "inputs of a wrap",
            "another wrap",
        ),
        (
            "a layout without sealed bytes",
            "canary-item.json",
            "other.json",
        ),
    ] {
        let seals = planted(SEALS, part, other);
        is_red(what, || check_seals(&LAYOUTS, &seals));
    }
    let nothing = "{\"vectors\": []}";
    for at in 0..LAYOUTS.len() {
        let mut layouts = LAYOUTS;
        layouts[at].1 = nothing;
        is_red("a layout with no seal input", move || {
            check_seals(&layouts, SEALS)
        });
        let mut layouts = LAYOUTS;
        let lost = planted(layouts[at].1, "\"plaintext\": ", "\"lost\": ");
        layouts[at].1 = &lost;
        is_red("a seal input that lost a part", || {
            check_seals(&layouts, SEALS)
        });
        let mut layouts = LAYOUTS;
        let more = planted(
            layouts[at].1,
            "\n ],\n \"refusals\"",
            ",\n{\"stored_size\": 41}\n ],\n \"refusals\"",
        );
        layouts[at].1 = &more;
        is_red("a seal input without sealed bytes", || {
            check_seals(&layouts, SEALS)
        });
        let mut layouts = LAYOUTS;
        layouts[at].2 += 1;
        is_red("fewer seal inputs than expected", move || {
            check_seals(&layouts, SEALS)
        });
    }
}
