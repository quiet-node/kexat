//! Builds raw frames by hand, without the encoder under test.

/// One field: tag, length, value.
pub fn field(tag: u16, value: &[u8]) -> Vec<u8> {
    let mut bytes = tag.to_be_bytes().to_vec();
    bytes.extend(u32::try_from(value.len()).unwrap().to_be_bytes());
    bytes.extend(value);
    bytes
}

/// One frame with any header values. `length` is taken from the payload.
pub fn frame(proto: u16, kind: u16, op_id: u64, payload: &[u8]) -> Vec<u8> {
    let mut bytes = u32::try_from(payload.len()).unwrap().to_be_bytes().to_vec();
    bytes.extend(proto.to_be_bytes());
    bytes.extend(kind.to_be_bytes());
    bytes.extend(op_id.to_be_bytes());
    bytes.extend(payload);
    bytes
}

/// The fields of a valid frame, in order, open to change by a test.
#[derive(Clone)]
pub struct Fields(pub Vec<(u16, Vec<u8>)>);

impl Fields {
    pub fn payload(&self) -> Vec<u8> {
        self.0
            .iter()
            .flat_map(|(tag, value)| field(*tag, value))
            .collect()
    }

    pub fn set(&self, tag: u16, value: &[u8]) -> Self {
        let mut fields = self.without(tag);
        let place = fields
            .0
            .iter()
            .take_while(|(other, _)| *other < tag)
            .count();
        fields.0.insert(place, (tag, value.to_vec()));
        fields
    }

    pub fn without(&self, tag: u16) -> Self {
        Self(
            self.0
                .iter()
                .filter(|(other, _)| *other != tag)
                .cloned()
                .collect(),
        )
    }
}
