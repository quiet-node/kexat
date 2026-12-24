//! Throwaway spike code for F5/SP-6: the Rust `age` crate side of the cross-check.
//!
//! Keys arrive on standard input only. No key, seed or identity is ever printed.
//!
//! Exit codes: 0 success, 2 the check could not be made, 3 the input was refused or did not match, 4 the output could not be written.
#![forbid(unsafe_code)]

use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::process::ExitCode;

use age::secrecy::ExposeSecret;
use age::{Decryptor, Encryptor, pq};
use hkdf::Hkdf;
use sha2::Sha256;
use subtle::ConstantTimeEq;
use zeroize::Zeroizing;

const CROCKFORD: &[u8] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const RECOVERY_KEY_SYMBOLS: usize = 26;
/// Longest line read from standard input. An identity is under 100 bytes.
const LINE_CAP: u64 = 256;
const BLOCK: usize = 64 * 1024;

const SALT: &[u8] = b"recovery-salt/v1";
/// ADR 0016 amendment of 2026-12-24: the label and then one zero byte.
const INFO: &[u8] = b"backup-age-identity/v1\0";
/// The label without its zero byte. It gives the wrong seed of the negative control in run.sh.
const INFO_UNTERMINATED: &[u8] = b"backup-age-identity/v1";

enum Failure {
    /// The check could not be made: wrong usage, unreadable input, missing file.
    Setup(String),
    /// The input was read and refused, or two values differ.
    Refused(String),
    /// Standard output could not be written.
    Output(String),
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args.as_slice() {
        ["seed-check"] => seed_check(INFO),
        ["seed-check", "unterminated"] => seed_check(INFO_UNTERMINATED),
        ["recipient"] => recipient(),
        ["encrypt", recipient] => encrypt(recipient),
        ["decrypt", file] => decrypt(file),
        _ => Err(Failure::Setup(
            "usage: seed-check [unterminated], recipient, encrypt RECIPIENT, decrypt FILE".into(),
        )),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(Failure::Setup(message)) => {
            eprintln!("setup: {message}");
            ExitCode::from(2)
        }
        Err(Failure::Refused(message)) => {
            eprintln!("refused: {message}");
            ExitCode::from(3)
        }
        Err(Failure::Output(message)) => {
            eprintln!("output: {message}");
            ExitCode::from(4)
        }
    }
}

/// Reads one line, without its line feed.
fn read_line(input: &mut impl BufRead) -> Result<Zeroizing<String>, Failure> {
    let mut line = Zeroizing::new(String::with_capacity(LINE_CAP as usize));
    input
        .take(LINE_CAP)
        .read_line(&mut line)
        .map_err(|error| Failure::Setup(format!("standard input: {error}")))?;
    if line.pop() != Some('\n') {
        return Err(Failure::Setup("standard input: no complete line".into()));
    }
    Ok(line)
}

/// Decodes canonical recovery key text into 17 big-endian bytes, the top 6 bits zero (SEC 5.5).
///
/// The shell scripts pass this form only: 26 upper-case symbols, no hyphens. Reading what an owner types is the part of `derive-identity.py`.
fn recovery_key_bytes(text: &str) -> Result<Zeroizing<[u8; 17]>, Failure> {
    if text.len() != RECOVERY_KEY_SYMBOLS {
        return Err(Failure::Setup("recovery key: not 26 symbols".into()));
    }
    let mut key = Zeroizing::new([0u8; 17]);
    for symbol in text.bytes() {
        let mut carry = CROCKFORD
            .iter()
            .position(|candidate| *candidate == symbol)
            .and_then(|value| u16::try_from(value).ok())
            .ok_or_else(|| Failure::Setup("recovery key: symbol outside the alphabet".into()))?;
        // Multiply the 17-byte number by 32 and add the symbol, lowest byte first.
        for byte in key.iter_mut().rev() {
            let [high, low] = ((u16::from(*byte) << 5) | carry).to_be_bytes();
            *byte = low;
            carry = u16::from(high);
        }
    }
    Ok(key)
}

/// Derives the seed from line 1 (recovery key) and compares it with line 2 (seed in hexadecimal, from the derivation script).
fn seed_check(info: &[u8]) -> Result<(), Failure> {
    let mut input = io::stdin().lock();
    let recovery_key = recovery_key_bytes(&read_line(&mut input)?)?;
    let other = read_line(&mut input)?;
    if other.len() != 64 {
        return Err(Failure::Setup("the second line is not a 32-byte seed".into()));
    }

    let mut seed = Zeroizing::new([0u8; 32]);
    Hkdf::<Sha256>::new(Some(SALT), &recovery_key[..])
        .expand(info, &mut seed[..])
        .map_err(|_| Failure::Setup("HKDF refused the output length".into()))?;
    let mut hex = Zeroizing::new(String::with_capacity(64));
    for byte in seed.iter() {
        for digit in [byte >> 4, byte & 15] {
            hex.push(char::from_digit(u32::from(digit), 16).unwrap_or('?'));
        }
    }
    if bool::from(hex.as_bytes().ct_eq(other.as_bytes())) {
        Ok(())
    } else {
        Err(Failure::Refused("the two seeds differ".into()))
    }
}

fn read_identity() -> Result<pq::Identity, Failure> {
    let text = read_line(&mut io::stdin().lock())?;
    let identity: pq::Identity = text
        .parse()
        .map_err(|error| Failure::Refused(format!("identity: {error}")))?;
    if bool::from(
        identity
            .to_string()
            .expose_secret()
            .as_bytes()
            .ct_eq(text.as_bytes()),
    ) {
        Ok(identity)
    } else {
        Err(Failure::Refused(
            "identity: the crate writes it differently".into(),
        ))
    }
}

/// Prints the public recipient of the identity on standard input.
fn recipient() -> Result<(), Failure> {
    let recipient = read_identity()?.to_public();
    writeln!(io::stdout(), "{recipient}").map_err(|error| Failure::Output(error.to_string()))
}

/// Encrypts standard input to one recipient, as a stream.
fn encrypt(recipient: &str) -> Result<(), Failure> {
    let recipient: pq::Recipient = recipient
        .parse()
        .map_err(|error| Failure::Refused(format!("recipient: {error}")))?;
    let encryptor = Encryptor::with_recipients(std::iter::once(&recipient as &dyn age::Recipient))
        .map_err(|error| Failure::Setup(format!("encryptor: {error}")))?;
    let output_error = |error: io::Error| Failure::Output(error.to_string());
    let mut writer = encryptor
        .wrap_output(io::stdout().lock())
        .map_err(output_error)?;
    copy(&mut io::stdin().lock(), &mut writer, Failure::Setup)?;
    writer
        .finish()
        .and_then(|mut output| output.flush())
        .map_err(output_error)
}

/// Decrypts a file to standard output with the identity on standard input.
fn decrypt(file: &str) -> Result<(), Failure> {
    let identity = read_identity()?;
    let input = File::open(file).map_err(|error| Failure::Setup(format!("{file}: {error}")))?;
    let refused = |error: age::DecryptError| Failure::Refused(error.to_string());
    let mut reader = Decryptor::new_buffered(BufReader::new(input))
        .map_err(refused)?
        .decrypt(std::iter::once(&identity as &dyn age::Identity))
        .map_err(refused)?;
    let mut output = io::stdout().lock();
    copy(&mut reader, &mut output, Failure::Refused)?;
    output
        .flush()
        .map_err(|error| Failure::Output(error.to_string()))
}

/// Copies in fixed-size blocks and keeps read errors apart from write errors.
fn copy(
    input: &mut impl Read,
    output: &mut impl Write,
    read_failure: fn(String) -> Failure,
) -> Result<(), Failure> {
    let mut block = vec![0u8; BLOCK];
    loop {
        let count = input
            .read(&mut block)
            .map_err(|error| read_failure(error.to_string()))?;
        if count == 0 {
            return Ok(());
        }
        output
            .write_all(&block[..count])
            .map_err(|error| Failure::Output(error.to_string()))?;
    }
}
