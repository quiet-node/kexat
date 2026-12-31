//! Damaged input for each decoder of the crate. What a decoder still accepts, the encoder writes back
//! byte for byte, so that no damaged form is taken for a value.

use kexat_types::{
    BorrowedSecret, GenerationNumber, KEY_LENGTH, MasterKey, RecordKind, TotpAlgorithm, VaultId,
};
use kexat_wire::Writer;

use crate::{
    ApiKeyPayload, KEY_FILE_LENGTH, KeyFile, LoginPayload, SeedRecord, generation_name,
    parse_generation_name,
};

#[path = "../../damaged_input.rs"]
mod damaged_input;

/// The cases of a normal test run.
const CASES: u64 = 5_000;

/// Runs the cases of one decoder. `decode` gets the damaged input.
fn run(decoder: &str, examples: &[Vec<u8>], decode: impl Fn(&[u8])) {
    let examples: Vec<&[u8]> = examples.iter().map(Vec::as_slice).collect();
    damaged_input::run(
        decoder,
        CASES,
        |damage| damage.bytes(&examples),
        |input: Vec<u8>| decode(&input),
    );
}

/// A made-up seed record.
fn seed(algorithm: TotpAlgorithm, digits: u8, period: u64, seed: &[u8]) -> SeedRecord<'_> {
    SeedRecord::new(algorithm, digits, period, BorrowedSecret::new(seed))
        .ok()
        .unwrap()
}

fn seed_record_bytes(record: &SeedRecord<'_>) -> Vec<u8> {
    let mut bytes = vec![0; record.encoded_length()];
    let mut writer = Writer::new(&mut bytes);
    record.encode(&mut writer).unwrap();
    writer.finish().unwrap();
    bytes
}

fn login_bytes(login: &LoginPayload<'_>) -> Vec<u8> {
    let mut bytes = vec![0; login.encoded_length().unwrap()];
    login.encode(RecordKind::Login, &mut bytes).unwrap();
    bytes
}

fn api_key_bytes(key: &ApiKeyPayload<'_>) -> Vec<u8> {
    let mut bytes = vec![0; key.encoded_length().unwrap()];
    key.encode(RecordKind::ApiKey, &mut bytes).unwrap();
    bytes
}

fn key_file_bytes(file: &KeyFile<'_>) -> [u8; KEY_FILE_LENGTH] {
    let mut bytes = [0; KEY_FILE_LENGTH];
    file.encode(&mut bytes).unwrap();
    bytes
}

#[test]
fn damaged_input_generation_name() {
    let examples = [1, 27, u64::MAX]
        .map(|number| generation_name(GenerationNumber::new(number).unwrap()).into_bytes());
    run("generation_name", &examples, |input| {
        if let Ok(generation) = parse_generation_name(input) {
            assert!(generation_name(generation).as_bytes() == input);
        }
    });
}

#[test]
fn damaged_input_key_file() {
    let examples = [1, 0xff].map(|byte| {
        let master_key = [byte; KEY_LENGTH];
        let file = KeyFile {
            vault_id: VaultId::from_bytes([byte; 16]).unwrap(),
            master_key: MasterKey::new(&master_key),
        };
        key_file_bytes(&file).to_vec()
    });
    run("key_file", &examples, |input| {
        if let Ok(file) = KeyFile::decode(&BorrowedSecret::new(input)) {
            assert!(key_file_bytes(&file) == input);
        }
    });
}

#[test]
fn damaged_input_login_payload() {
    let examples = [
        LoginPayload {
            name: "made-up name",
            password: Some(BorrowedSecret::new(b"made-up password")),
            username: Some("made-up user"),
            seed: Some(seed(TotpAlgorithm::Sha1, 6, 30, b"made-up seed")),
        },
        LoginPayload {
            name: "n\u{e4}me",
            password: None,
            username: None,
            seed: None,
        },
    ]
    .map(|login| login_bytes(&login));
    run("login_payload", &examples, |input| {
        if let Ok(login) = LoginPayload::decode(RecordKind::Login, &BorrowedSecret::new(input)) {
            assert!(login_bytes(&login) == input);
        }
    });
}

#[test]
fn damaged_input_api_key_payload() {
    let examples = [("made-up name", "made-up key"), ("n\u{e4}me", "k")].map(|(name, value)| {
        let value = BorrowedSecret::new(value.as_bytes());
        api_key_bytes(&ApiKeyPayload { name, value })
    });
    run("api_key_payload", &examples, |input| {
        if let Ok(key) = ApiKeyPayload::decode(RecordKind::ApiKey, &BorrowedSecret::new(input)) {
            assert!(api_key_bytes(&key) == input);
        }
    });
}

#[test]
fn damaged_input_seed_record() {
    let examples = [
        seed(TotpAlgorithm::Sha1, 6, 30, &[1; 10]),
        seed(TotpAlgorithm::Sha256, 7, 60, &[2; 32]),
        seed(TotpAlgorithm::Sha512, 8, 30, &[0xff; 64]),
    ]
    .map(|record| seed_record_bytes(&record));
    run("seed_record", &examples, |input| {
        if let Ok(record) = SeedRecord::decode(input) {
            assert!(seed_record_bytes(&record) == input);
        }
    });
}
