//! The comparison of decrypted bytes.

use subtle::ConstantTimeEq;

/// Whether two byte strings are equal (AGENTS.md section 7.2).
///
/// It has two allowed uses (ADR 0045, amendments of 2027-01-01 and 2027-01-02). One is the search for a
/// login: the name and the username of a saved login against those of a new one (on the input of a
/// password, point 7) or those that `kexat get`, `kexat change` or `kexat delete` asks for (on
/// `kexat get`, point 2, and on the other two, point 3). The other is the comparison, in `kexatd`, of the
/// two entries of a new master password at setup ("Argon2id for the master password", points 4 and 5) and
/// of the new password of a login at `kexat change` (on that command, point 2). The types do not enforce
/// that. A key, a tag, a token or any other password does not belong here, and any other use needs a
/// change of that ADR first.
///
/// For two strings of the same length, `subtle` compares every byte, wherever the first different one
/// stands. The lengths are not hidden: with two different ones the comparison ends at once.
#[must_use]
pub fn equal_bytes(left: &[u8], right: &[u8]) -> bool {
    bool::from(left.ct_eq(right))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_same_bytes_are_equal() {
        for (left, right, expected) in [
            ("made-up text", "made-up text", true),
            ("made-up text", "Made-up text", false),
            ("made-up text", "made-up texT", false),
            ("made-up text", "made-up tex", false),
            ("made-up text", "", false),
            ("", "made-up text", false),
            ("", "", true),
        ] {
            let equal = equal_bytes(left.as_bytes(), right.as_bytes());
            assert_eq!(equal, expected, "{left:?} and {right:?}");
        }
    }
}
