//! A reader for the JSON of the vector files, because no JSON package is on the allowlist.
//!
//! It reads what these files hold and panics on null, booleans, signs, fractions and every escape but
//! `\"`. It is no check of the JSON itself: it takes a number with a leading zero, for example.

/// A value of a vector file. An object keeps the order of its members.
#[derive(Debug, PartialEq)]
pub enum Json {
    Number(usize),
    Text(String),
    List(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    /// Reads one value and panics when text other than white space follows it.
    pub fn read(text: &str) -> Self {
        let mut rest = text;
        let value = value(&mut rest);
        assert_eq!(rest.trim_start(), "", "text after the JSON value");
        value
    }

    /// The member of an object, or `None` when the object does not have it.
    pub fn find(&self, name: &str) -> Option<&Self> {
        let Self::Object(members) = self else {
            panic!("no object with a member {name}")
        };
        members
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value)
    }

    /// The member of an object, which has to be there.
    pub fn get(&self, name: &str) -> &Self {
        self.find(name)
            .unwrap_or_else(|| panic!("no member {name}"))
    }

    /// The elements of a list.
    pub fn list(&self) -> &[Self] {
        let Self::List(elements) = self else {
            panic!("no list: {self:?}")
        };
        elements
    }

    /// The value of a number.
    pub fn number(&self) -> usize {
        let Self::Number(number) = self else {
            panic!("no number: {self:?}")
        };
        *number
    }

    /// The characters of a text.
    pub fn text(&self) -> &str {
        let Self::Text(text) = self else {
            panic!("no text: {self:?}")
        };
        text
    }

    /// The bytes that a text gives in hexadecimal.
    pub fn bytes(&self) -> Vec<u8> {
        unhex(self.text())
    }
}

/// The bytes of hexadecimal digits. Panics on an odd number of them or on another character.
pub fn unhex(text: &str) -> Vec<u8> {
    let (pairs, rest) = text.as_bytes().as_chunks::<2>();
    assert!(rest.is_empty(), "an odd number of digits");
    let digit = |byte: u8| char::from(byte).to_digit(16).unwrap();
    pairs
        .iter()
        .map(|[high, low]| u8::try_from(digit(*high) << 4 | digit(*low)).unwrap())
        .collect()
}

/// Takes the mark from the front of the text, after white space, when it is there.
fn take(rest: &mut &str, mark: char) -> bool {
    *rest = rest.trim_start();
    let after = rest.strip_prefix(mark);
    *rest = after.unwrap_or(rest);
    after.is_some()
}

/// Reads the value at the front. A member that an object names twice is an error.
fn value(rest: &mut &str) -> Json {
    if take(rest, '{') {
        let mut members: Vec<(String, Json)> = Vec::new();
        elements(rest, '}', |rest| {
            assert!(take(rest, '"'), "a member without a name");
            let name = string(rest);
            assert!(
                members.iter().all(|(other, _)| *other != name),
                "{name} twice"
            );
            assert!(take(rest, ':'), "a member without a value");
            members.push((name, value(rest)));
        });
        Json::Object(members)
    } else if take(rest, '[') {
        let mut list = Vec::new();
        elements(rest, ']', |rest| list.push(value(rest)));
        Json::List(list)
    } else if take(rest, '"') {
        Json::Text(string(rest))
    } else {
        let end = rest
            .find(|mark: char| !mark.is_ascii_digit())
            .unwrap_or(rest.len());
        let (number, after) = rest.split_at(end);
        *rest = after;
        Json::Number(number.parse().unwrap())
    }
}

/// Reads elements with commas between them, up to the closing mark.
fn elements(rest: &mut &str, close: char, mut element: impl FnMut(&mut &str)) {
    if take(rest, close) {
        return;
    }
    loop {
        element(rest);
        if take(rest, close) {
            return;
        }
        assert!(take(rest, ','), "no comma and no {close}");
    }
}

/// Reads a text whose opening quotation mark is taken.
fn string(rest: &mut &str) -> String {
    let mut text = String::new();
    loop {
        let (before, after) = rest.split_at(rest.find(['"', '\\']).unwrap());
        text.push_str(before);
        if let Some(after) = after.strip_prefix('"') {
            *rest = after;
            return text;
        }
        *rest = after
            .strip_prefix("\\\"")
            .expect("an escape other than a quotation mark");
        text.push('"');
    }
}

/// Each kind of value, white space and the one escape are read.
#[test]
fn reads_the_json_of_the_vector_files() {
    let read = Json::read(" {\"a\": [1, {\"b\": \"x \\\"y\\\"\"}], \"c\": [], \"d\": {}}\n");
    assert_eq!(read.get("a").list()[0].number(), 1);
    assert_eq!(read.get("a").list()[1].get("b").text(), "x \"y\"");
    assert_eq!(read.get("c").list(), []);
    assert_eq!(read.get("d").find("e"), None);
    assert_eq!(Json::Text("00fF".to_owned()).bytes(), [0, 255]);
}

/// Damaged or unknown input stops the test instead of being read as something else.
#[test]
fn stops_at_other_json() {
    for text in [
        "",
        "[1",
        "[1 2]",
        "[1,]",
        "[1] 2",
        "{\"a\" 1}",
        "{a: 1}",
        "{\"a\": 1, \"a\": 1}",
        "null",
        "-1",
        "1.5",
        "\"a",
        "\"\\n\"",
    ] {
        let read = std::panic::catch_unwind(|| Json::read(text));
        assert!(read.is_err(), "{text}");
    }
    for text in ["0", "0g", "+1"] {
        assert!(std::panic::catch_unwind(|| unhex(text)).is_err(), "{text}");
    }
}
