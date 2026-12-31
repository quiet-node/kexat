//! Compares the writer and the reader with `Vectors/0.1/encoding-rules.txt`, which a second
//! implementation made from the text of ADR 0016.

use crate::{DecodeError, EncodeError, Reader, Writer};

const VECTORS: &str = include_str!("../../../Vectors/0.1/encoding-rules.txt");

/// The label that begins every input of the file.
const LABEL: &[u8; 11] = b"example/v1\0";

/// The layouts with a boolean, an enumeration or a field of constant shape. This crate has none, so
/// the crate named beside each has to compare its lines.
const OTHER_LAYOUTS: [&str; 3] = [
    // `kexat-crypto`
    "enumeration 1 2, boolean",
    // `kexat-log`, both
    "padded text 0 to 8 in 12",
    "raw 16 or zeros, u64 or zeros, enumeration 1 2 or zero",
];

/// The refusals that belong to the crate that owns the label, the identifier or the set. The crate
/// named beside each has to compare its lines.
const OTHER_REFUSALS: [&str; 4] = [
    // `kexat-types`
    "zero_identifier",
    // `kexat-crypto`, all three
    "wrong_label",
    "duplicate",
    "wrong_order",
];

fn unhex(text: &str) -> Vec<u8> {
    let hexadecimal = |digit| matches!(digit, b'0'..=b'9' | b'a'..=b'f');
    assert!(
        text.len().is_multiple_of(2) && text.bytes().all(hexadecimal),
        "not whole bytes in hexadecimal: {text}"
    );
    let digits = text.as_bytes().chunks(2);
    digits
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The value of an optional field, which the file writes as `-` when it is absent.
fn present(value: &str) -> Option<&str> {
    (value != "-").then_some(value)
}

/// The number that a cell holds in decimal. `None` when it has a minus sign or is over the largest
/// `u64`.
fn decimal(text: &str) -> Option<u64> {
    let digits = text.strip_prefix('-').unwrap_or(text);
    assert!(
        !digits.is_empty() && digits.bytes().all(|digit| digit.is_ascii_digit()),
        "not a number in decimal: {text}"
    );
    text.parse().ok()
}

fn write_list(writer: &mut Writer, list: &str) -> Result<(), EncodeError> {
    let elements: Vec<u64> = match list {
        "[]" => vec![],
        _ => list.split(',').map(|it| decimal(it).unwrap()).collect(),
    };
    writer.count(elements.len(), 4)?;
    elements.iter().try_for_each(|it| writer.u64(*it))
}

/// Writes the values in their layout. `None` when a value does not fit the type of its argument, so
/// that the writer never sees it.
fn encode(layout: &str, values: &str) -> Option<Result<Vec<u8>, EncodeError>> {
    let mut buffer = [0; 64];
    let mut writer = Writer::new(&mut buffer);
    writer.array(LABEL).unwrap();
    let values: Vec<&str> = values.split(';').collect();
    let written = match (layout, &values[..]) {
        ("u64", [a]) => writer.u64(decimal(a)?),
        ("u64, u64", [a, b]) => {
            writer.u64(decimal(a)?).unwrap();
            writer.u64(decimal(b)?)
        }
        ("identifier", [a]) => writer.array::<16>(&unhex(a).try_into().ok()?),
        ("raw 32", [a]) => writer.array::<32>(&unhex(a).try_into().ok()?),
        ("bytes 0 to 8", [a]) => writer.bytes(&unhex(a), 0..=8),
        ("text 0 to 16", [a]) => writer.text(&String::from_utf8(unhex(a)).ok()?, 0..=16),
        ("text 0 to 8, text 0 to 8", [a, b]) => {
            writer
                .text(&String::from_utf8(unhex(a)).ok()?, 0..=8)
                .unwrap();
            writer.text(&String::from_utf8(unhex(b)).ok()?, 0..=8)
        }
        ("optional u64", [a]) => {
            writer.optional(present(a), |writer, a| writer.u64(decimal(a).unwrap()))
        }
        ("ascending list 0 to 4 of u64", [a]) => write_list(&mut writer, a),
        ("optional ascending list 0 to 4 of u64", [a]) => writer.optional(present(a), write_list),
        _ => panic!("a layout that this test does not know: {layout}"),
    };
    Some(written.and_then(|()| writer.finish().map(<[u8]>::to_vec)))
}

/// Reads the values back into the form of the file, or `None` for a list, which the reader does not
/// have.
fn decode(layout: &str, bytes: &[u8]) -> Option<Result<String, DecodeError>> {
    let mut reader = Reader::new(bytes);
    assert_eq!(reader.array(), Ok(LABEL));
    let number = |field: &[u8; 8]| u64::from_be_bytes(*field).to_string();
    let values = match layout {
        "u64" => reader.array().map(number),
        "u64, u64" => reader.array().and_then(|a| {
            let b = reader.array()?;
            Ok(format!("{};{}", number(a), number(b)))
        }),
        "optional u64" => reader
            .optional(|reader| reader.array().map(number))
            .map(|value| value.unwrap_or("-".to_owned())),
        "identifier" => reader.array::<16>().map(|field| hex(field)),
        "raw 32" => reader.array::<32>().map(|field| hex(field)),
        "bytes 0 to 8" => reader.bytes(0..=8).map(hex),
        "text 0 to 16" => reader.text(0..=16).map(|text| hex(text.as_bytes())),
        "text 0 to 8, text 0 to 8" => reader.text(0..=8).and_then(|a| {
            let b = reader.text(0..=8)?;
            Ok(format!("{};{}", hex(a.as_bytes()), hex(b.as_bytes())))
        }),
        "ascending list 0 to 4 of u64" | "optional ascending list 0 to 4 of u64" => return None,
        _ => panic!("a layout that this test does not know: {layout}"),
    };
    Some(values.and_then(|values| reader.finish().map(|()| values)))
}

#[test]
fn a_damaged_hexadecimal_cell_is_refused() {
    for cell in ["6", "673", "+7", "6A", "6g"] {
        let read = std::panic::catch_unwind(|| unhex(cell));
        assert!(read.is_err(), "{cell}");
    }
}

#[test]
fn a_damaged_number_cell_is_refused() {
    for cell in ["", "-", "?", "+7", "1844674407370955161x"] {
        let read = std::panic::catch_unwind(|| decimal(cell));
        assert!(read.is_err(), "{cell}");
    }
}

/// What a line of the file is about.
#[derive(PartialEq)]
enum Kind {
    Accepted,
    Refused,
    LeftOut,
}

/// Checks one line. Of a line that is left out, only the bytes are read.
fn check(line: &str) -> Kind {
    let columns: Vec<&str> = line.split('\t').collect();
    let [result, bytes, layout, values, case] = columns[..] else {
        panic!("a line without five columns: {line}");
    };
    if case == "the label of this file" {
        assert_eq!((result, layout, values), ("ok", "?", "?"));
        assert_eq!(unhex(bytes), LABEL);
        return Kind::Accepted;
    }
    if OTHER_LAYOUTS.contains(&layout) || OTHER_REFUSALS.contains(&result) {
        // Here the cell only has to hold whole bytes.
        assert!(bytes == "-" || !unhex(bytes).is_empty(), "{case}");
        return Kind::LeftOut;
    }
    if result == "ok" {
        assert_eq!(encode(layout, values), Some(Ok(unhex(bytes))), "{case}");
        if let Some(read) = decode(layout, &unhex(bytes)) {
            assert_eq!(read, Ok(values.to_owned()), "{case}");
        }
        return Kind::Accepted;
    }
    // The errors of the reader and of the writer. `None` when that side has nothing to refuse, or
    // when the type of an argument refuses the value before the writer sees it.
    let (read_error, write_error) = match result {
        "truncated" => (Some(DecodeError::UnexpectedEnd), None),
        "trailing_bytes" => (Some(DecodeError::TrailingBytes), None),
        "bad_presence_byte" => (Some(DecodeError::InvalidPresence), None),
        "not_utf8" => (Some(DecodeError::InvalidText), None),
        "over_length_cap" => (
            Some(DecodeError::LengthOutOfBounds),
            Some(EncodeError::LengthOutOfBounds),
        ),
        "over_count_cap" => (None, Some(EncodeError::TooManyElements)),
        "over_width" | "not_unsigned_integer" => (None, None),
        _ => panic!("a result that this test does not know: {line}"),
    };
    let read = match bytes {
        "-" => None,
        _ => decode(layout, &unhex(bytes)),
    };
    assert!(read.is_some() || values != "?", "nothing to check: {case}");
    assert_eq!(read, read_error.map(Err), "{case}");
    if values != "?" {
        assert_eq!(encode(layout, values), write_error.map(Err), "{case}");
    }
    Kind::Refused
}

fn lines() -> impl Iterator<Item = &'static str> {
    VECTORS.lines().filter(|line| !line.starts_with('#'))
}

#[test]
fn the_vectors_of_the_encoding_rules_hold() {
    let kinds: Vec<Kind> = lines().map(check).collect();
    let count = |kind| kinds.iter().filter(|it| **it == kind).count();
    // A case that is lost or left out by mistake changes one of the numbers.
    assert_eq!(count(Kind::Accepted), 21);
    assert_eq!(count(Kind::Refused), 16);
    assert_eq!(count(Kind::LeftOut), 24);
}

/// Damages every cell but the name of the case. Of a line that is left out, it damages only the
/// bytes.
#[test]
fn a_damaged_cell_fails_in_every_line() {
    for line in lines() {
        let cells = match check(line) {
            Kind::LeftOut => 1..2,
            _ => 0..4,
        };
        for cell in cells {
            let mut columns: Vec<String> = line.split('\t').map(str::to_owned).collect();
            columns[cell].push('x');
            let damaged = columns.join("\t");
            assert!(
                std::panic::catch_unwind(|| check(&damaged)).is_err(),
                "{damaged}"
            );
        }
    }
}
