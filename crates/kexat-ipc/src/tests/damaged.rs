//! Damaged input for the two decoders of the crate.

use super::*;

#[path = "../../../damaged_input.rs"]
mod damaged_input;

/// The cases of a normal test run.
const CASES: u64 = 20_000;

/// The length of the header of a frame.
const HEADER: usize = 16;

/// The number that a header gives at this place, or 0 in a header that is cut.
fn number_at<const N: usize>(input: &[u8], place: usize) -> [u8; N] {
    let bytes = input.get(place..).and_then(<[u8]>::first_chunk);
    bytes.copied().unwrap_or([0; N])
}

#[test]
fn damaged_input_call() {
    let examples = every_call();
    let examples: Vec<&[u8]> = examples.iter().map(|(_, bytes)| bytes.as_slice()).collect();
    damaged_input::run(
        "call",
        CASES,
        |damage| damage.bytes(&examples),
        |input: Vec<u8>| {
            // The number of the operation is the one that the decoder expects, so that a changed one
            // does not hide the rest.
            let op_id = u64::from_be_bytes(number_at(&input, 8));
            let payload = u32::from_be_bytes(number_at(&input, 0));
            let end = HEADER + usize::try_from(payload).unwrap();
            let mut rest = input.as_slice();
            let Ok(request) = read_request(&mut rest, op_id) else {
                return;
            };
            // What the decoder accepts is written back byte for byte. The value is still in `rest`, and
            // the end of it can be missing.
            let read = input.len() - rest.len();
            if let Some(value) = input.get(read..end) {
                let again = sent_again(op_id, &request, value);
                assert!(input.starts_with(&again));
            }
        },
    );
}

#[test]
fn damaged_input_answer() {
    let answers = every_answer();
    let examples: Vec<&[u8]> = answers
        .iter()
        .map(|(_, bytes, _)| bytes.as_slice())
        .collect();
    damaged_input::run(
        "answer",
        CASES,
        |damage| damage.bytes(&examples),
        |input: Vec<u8>| {
            let op_id = u64::from_be_bytes(number_at(&input, 8));
            for (kind, ..) in &answers {
                let mut rest = input.as_slice();
                if read_reply(&mut rest, op_id, *kind).is_ok() {
                    // It never takes bytes of the next frame.
                    let payload = u32::from_be_bytes(number_at(&input, 0));
                    let end = HEADER + usize::try_from(payload).unwrap();
                    assert!(input.len() - rest.len() <= end);
                }
            }
        },
    );
}
