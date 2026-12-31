//! Compares the writer and the reader with `Vectors/0.1/encoding-rules.txt`, which a second
//! implementation made from the text of ADR 0016.

use crate::{DecodeError, EncodeError, Reader, Writer};

const VECTORS: &str = include_str!("../../../Vectors/0.1/encoding-rules.txt");

/// The label that begins every input of the file.
const LABEL: &[u8; 11] = b"example/v1\0";

/// The layouts with a boolean, an enumeration or a field of constant shape. This crate has none.
const OTHER_LAYOUTS: [&str; 3] = [
    "enumeration 1 2, boolean",
    "padded text 0 to 8 in 12",
    "raw 16 or zeros, u64 or zeros, enumeration 1 2 or zero",
];

/// The refusals that belong to the crate that owns the label, the identifier or the set.
const OTHER_REFUSALS: [&str; 4] = ["wrong_label", "zero_identifier", "duplicate", "wrong_order"];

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

fn write_list(writer: &mut Writer, list: &str) -> Result<(), EncodeError> {
    let elements: Vec<&str> = match list {
        "[]" => vec![],
        _ => list.split(',').collect(),
    };
    writer.count(elements.len(), 4)?;
    elements
        .iter()
        .try_for_each(|element| writer.u64(element.parse().unwrap()))
}

/// Writes the values in their layout. `None` is a refusal: by the writer, or by the type of an
/// argument when the value does not fit it.
fn encode(layout: &str, values: &str) -> Option<Vec<u8>> {
    let mut buffer = [0; 64];
    let mut writer = Writer::new(&mut buffer);
    writer.array(LABEL).unwrap();
    let values: Vec<&str> = values.split(';').collect();
    match (layout, &values[..]) {
        ("u64", [a]) => writer.u64(a.parse().ok()?),
        ("u64, u64", [a, b]) => {
            writer.u64(a.parse().ok()?).unwrap();
            writer.u64(b.parse().ok()?)
        }
        ("identifier", [a]) => writer.array::<16>(&unhex(a).try_into().ok()?),
        ("raw 32", [a]) => writer.array::<32>(&unhex(a).try_into().ok()?),
        ("bytes 0 to 8", [a]) => writer.bytes(&unhex(a), 0..=8),
        ("text 0 to 16", [a]) => writer.text(&String::from_utf8(unhex(a)).ok()?, 0..=16),
        ("text 0 to 8, text 0 to 8", [a, b]) => {
            for text in [a, b] {
                let text = String::from_utf8(unhex(text)).ok()?;
                writer.text(&text, 0..=8).ok()?;
            }
            Ok(())
        }
        ("optional u64", [a]) => {
            writer.optional(present(a), |writer, a| writer.u64(a.parse().unwrap()))
        }
        ("ascending list 0 to 4 of u64", [a]) => write_list(&mut writer, a),
        ("optional ascending list 0 to 4 of u64", [a]) => writer.optional(present(a), write_list),
        _ => panic!("a layout that this test does not know: {layout}"),
    }
    .ok()?;
    writer.finish().ok().map(<[u8]>::to_vec)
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
fn the_vectors_of_the_encoding_rules_hold() {
    let (mut accepted, mut refused, mut left_out) = (0, 0, 0);
    for line in VECTORS.lines().filter(|line| !line.starts_with('#')) {
        let columns: Vec<&str> = line.split('\t').collect();
        let [result, bytes, layout, values, case] = columns[..] else {
            panic!("a line without five columns: {line}");
        };
        if case == "the label of this file" {
            accepted += 1;
            assert_eq!(unhex(bytes), LABEL);
            continue;
        }
        if OTHER_LAYOUTS.contains(&layout) || OTHER_REFUSALS.contains(&result) {
            left_out += 1;
            // Another crate compares these bytes, but a damaged cell fails here too.
            assert!(bytes == "-" || !unhex(bytes).is_empty(), "{case}");
            continue;
        }
        if result == "ok" {
            accepted += 1;
            assert_eq!(encode(layout, values), Some(unhex(bytes)), "{case}");
            if let Some(read) = decode(layout, &unhex(bytes)) {
                assert_eq!(read, Ok(values.to_owned()), "{case}");
            }
        } else {
            refused += 1;
            let read = match bytes {
                "-" => None,
                _ => decode(layout, &unhex(bytes)),
            };
            assert!(read.is_some() || values != "?", "nothing to check: {case}");
            assert!(read.is_none_or(|read| read.is_err()), "{case}");
            if values != "?" {
                assert_eq!(encode(layout, values), None, "{case}");
            }
        }
    }
    // A case that is lost or left out by mistake changes one of the numbers.
    assert_eq!((accepted, refused, left_out), (21, 16, 24));
}
