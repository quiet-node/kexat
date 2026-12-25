//! A DNS server over UDP that answers each name as [`crate::names`] reads it.
//!
//! The answer to a name can change or never come, which a system resolver cannot be made to do.

use std::collections::HashMap;
use std::convert::Infallible;
use std::io;
use std::net::{IpAddr, UdpSocket};

use crate::names::{Answer, answer};

const HEADER: usize = 12;
/// Longest reply over UDP without an extension (RFC 1035, 2.3.4).
const REPLY_CAP: usize = 512;
const NAME_CAP: usize = 253;
const ADDRESS_V4: u16 = 1;
const ADDRESS_V6: u16 = 28;
const INTERNET: [u8; 2] = [0, 1];

/// The one question of a query.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Question {
    /// The name with dots between its labels and none at its end.
    pub name: String,
    /// The number of the record type, 1 for IPv4 and 28 for IPv6 addresses.
    pub kind: u16,
    id: [u8; 2],
    recursion_desired: u8,
    /// The question as it stood in the query.
    spelled: Vec<u8>,
}

/// Reads a standard query with one question of the internet class. Records after the question are
/// not looked at. Returns `None` for anything else.
pub fn read(query: &[u8]) -> Option<Question> {
    let (header, records) = query.split_at_checked(HEADER)?;
    let &[id_high, id_low, flags, _, 0, 1, ..] = header else {
        return None;
    };
    // The bits of a reply and of any other operation are 0.
    if flags & 0b1111_1000 != 0 {
        return None;
    }
    let mut labels = Vec::new();
    let mut rest = records;
    loop {
        let (&len, after) = rest.split_first()?;
        if len == 0 {
            rest = after;
            break;
        }
        if len > 63 {
            return None;
        }
        let (label, after) = after.split_at_checked(usize::from(len))?;
        if !label.iter().all(u8::is_ascii_graphic) || label.contains(&b'.') {
            return None;
        }
        labels.push(str::from_utf8(label).ok()?);
        rest = after;
    }
    let name = labels.join(".");
    let (&[kind_high, kind_low, class_high, class_low], rest) = rest.split_first_chunk()?;
    if name.len() > NAME_CAP || [class_high, class_low] != INTERNET {
        return None;
    }
    Some(Question {
        name,
        kind: u16::from_be_bytes([kind_high, kind_low]),
        id: [id_high, id_low],
        recursion_desired: flags & 1,
        spelled: records.strip_suffix(rest)?.to_vec(),
    })
}

/// Spells the reply to `question`, or `None` when none is to be sent: for [`Answer::Stall`], and
/// for a reply over 512 bytes.
pub fn reply(question: &Question, answer: &Answer) -> Option<Vec<u8>> {
    let (code, addresses) = match answer {
        Answer::Addresses(addresses) => (0, addresses.as_slice()),
        Answer::NoSuchName => (3, &[][..]),
        Answer::Stall => return None,
    };
    let records: Vec<Vec<u8>> = addresses
        .iter()
        .filter_map(|address| match address {
            IpAddr::V4(address) if question.kind == ADDRESS_V4 => Some(address.octets().to_vec()),
            IpAddr::V6(address) if question.kind == ADDRESS_V6 => Some(address.octets().to_vec()),
            _ => None,
        })
        .collect();
    let mut bytes = question.id.to_vec();
    // An authoritative reply; the server says that it can look names up.
    bytes.extend([0b1000_0100 | question.recursion_desired, 0b1000_0000 | code]);
    bytes.extend([0, 1, 0, u8::try_from(records.len()).ok()?, 0, 0, 0, 0]);
    bytes.extend(&question.spelled);
    for record in records {
        // The name is the one at the start of the question. The answer may be kept for 0 seconds.
        bytes.extend([0xc0, 0x0c]);
        bytes.extend(question.kind.to_be_bytes());
        bytes.extend(INTERNET);
        bytes.extend([0, 0, 0, 0]);
        bytes.extend([0, u8::try_from(record.len()).ok()?]);
        bytes.extend(record);
    }
    (bytes.len() <= REPLY_CAP).then_some(bytes)
}

/// Answers queries on `socket` until it fails. `on_question` hears of every question, those that
/// get no reply included. The lookups of each name and type are counted apart.
///
/// # Errors
///
/// Returns the error of the socket. A query that cannot be read is dropped.
pub fn serve(socket: &UdpSocket, on_question: impl Fn(&Question)) -> io::Result<Infallible> {
    let mut lookups: HashMap<(String, u16), usize> = HashMap::new();
    let mut buffer = [0; 1024];
    loop {
        let (len, client) = socket.recv_from(&mut buffer)?;
        let Some(question) = buffer.get(..len).and_then(read) else {
            continue;
        };
        on_question(&question);
        let key = (question.name.to_ascii_lowercase(), question.kind);
        let lookup = lookups.entry(key).or_default();
        let reply = reply(&question, &answer(&question.name, *lookup));
        *lookup += 1;
        if let Some(reply) = reply {
            socket.send_to(&reply, client)?;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ADDRESS_V4, ADDRESS_V6, Question, read, reply};
    use crate::names::{Answer, answer};

    fn query(name: &str, kind: u16) -> Vec<u8> {
        let mut bytes = vec![0x12, 0x34, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0];
        for label in name.split('.') {
            bytes.push(label.len().try_into().unwrap());
            bytes.extend(label.bytes());
        }
        bytes.push(0);
        bytes.extend(kind.to_be_bytes());
        bytes.extend([0, 1]);
        bytes
    }

    fn question(name: &str, kind: u16) -> Question {
        read(&query(name, kind)).unwrap()
    }

    #[test]
    fn a_question_is_read() {
        let question = question("a127-0-0-1.test", ADDRESS_V6);
        assert_eq!(question.name, "a127-0-0-1.test");
        assert_eq!(question.kind, ADDRESS_V6);
    }

    #[test]
    fn records_after_the_question_are_left_alone() {
        let plain = query("a.test", ADDRESS_V4);
        let extended = [&plain[..], &[0, 0, 41, 4, 208, 0, 0, 0, 0, 0, 0]].concat();
        assert_eq!(read(&extended), read(&plain));
    }

    #[test]
    fn no_cut_query_is_read() {
        let query = query("a127-0-0-1.test", ADDRESS_V4);
        for len in 0..query.len() {
            assert_eq!(read(&query[..len]), None, "{len}");
        }
    }

    #[test]
    fn a_reply_a_pointer_and_another_class_are_refused() {
        let good = query("a.test", ADDRESS_V4);
        let class = good.len() - 1;
        for (place, byte) in [(2, 0x81), (2, 0x09), (5, 2), (12, 0xc0), (class, 3)] {
            let mut query = good.clone();
            query[place] = byte;
            assert_eq!(read(&query), None, "{place}");
        }
    }

    #[test]
    fn a_reply_holds_the_addresses_of_the_asked_kind() {
        let name = "a127-0-0-1.q00000000000000000000000000000001.test";
        let query = query(name, ADDRESS_V4);
        let bytes = reply(&question(name, ADDRESS_V4), &answer(name, 0)).unwrap();
        let expected = [
            &[0x12, 0x34, 0x85, 0x80, 0, 1, 0, 1, 0, 0, 0, 0],
            &query[12..],
            &[0xc0, 0x0c, 0, 1, 0, 1, 0, 0, 0, 0, 0, 4, 127, 0, 0, 1],
        ]
        .concat();
        assert_eq!(bytes, expected);
        let other = reply(&question(name, 65), &answer(name, 0)).unwrap();
        assert_eq!(other[3..8], [0x80, 0, 1, 0, 0]);
    }

    #[test]
    fn an_unknown_name_has_its_code_and_a_stall_no_reply() {
        let question = question("none.test", ADDRESS_V4);
        assert_eq!(reply(&question, &Answer::NoSuchName).unwrap()[3], 0x83);
        assert_eq!(reply(&question, &Answer::Stall), None);
    }
}
