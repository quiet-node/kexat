//! The types that the other Kexat crates share: the identifiers, the kind of a record, the key epoch,
//! the version number and the generation number. Each checks its value when it is made, so a value
//! that exists is valid.
//! [`MasterPassword`] does so too, and is a view of secret bytes without `Debug` and `Display`, like
//! [`BorrowedSecret`] and [`MasterKey`], which check nothing.

#![forbid(unsafe_code)]

// Without `sha3`, `cpufeatures` 0.3.1 asks macOS about the processor at the first SHA-512 or Keccak
// and panics when macOS refuses the question. The check stands here because every program of Kexat
// links this crate (ADR 0045, amendment of 2026-12-27, rule 1).
#[cfg(all(
    target_vendor = "apple",
    target_arch = "aarch64",
    not(target_feature = "sha3")
))]
compile_error!(
    "the compiler does not set `sha3` for Apple silicon: do not remove this check, raise it as a question (ADR 0045, rule 1)"
);

use std::num::NonZeroU64;

/// The rule that a refused value breaks. It holds nothing of the value itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InvalidValue {
    /// An identifier is never all zero bytes.
    ZeroId,
    /// The number belongs to no kind of record.
    UnknownRecordKind,
    /// A counter is never 0.
    ZeroCounter,
    /// The largest value of a counter has no next one.
    CounterExhausted,
    /// A master password has [`SHORTEST_MASTER_PASSWORD`] to [`LONGEST_MASTER_PASSWORD`] characters,
    /// each one byte from 0x20 to 0x7E.
    MasterPassword,
}

/// Defines an identifier: 16 raw bytes that are not all zero (ADR 0016, amendment of 2026-12-13,
/// rule 8; ADR 0013, amendment of 2026-12-22). Each is a type of its own, so that one cannot be
/// passed for another.
macro_rules! id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct $name([u8; 16]);

        impl $name {
            /// Takes the 16 raw bytes of the identifier.
            ///
            /// # Errors
            ///
            /// [`InvalidValue::ZeroId`] if all bytes are zero.
            pub fn from_bytes(bytes: [u8; 16]) -> Result<Self, InvalidValue> {
                if bytes == [0; 16] {
                    return Err(InvalidValue::ZeroId);
                }
                Ok(Self(bytes))
            }

            /// The 16 raw bytes.
            pub fn as_bytes(&self) -> &[u8; 16] {
                &self.0
            }
        }
    };
}

id! {
    /// Identifies a vault.
    VaultId
}

id! {
    /// Identifies a record of a vault.
    ///
    /// It is not interchangeable with the other identifiers:
    ///
    /// ```
    /// # use kexat_types::{InvalidValue, ItemId};
    /// fn open(_: ItemId) {}
    /// open(ItemId::from_bytes([1; 16])?);
    /// # Ok::<(), InvalidValue>(())
    /// ```
    ///
    /// ```compile_fail,E0308
    /// # use kexat_types::{InvalidValue, ItemId, VaultId};
    /// fn open(_: ItemId) {}
    /// open(VaultId::from_bytes([1; 16])?);
    /// # Ok::<(), InvalidValue>(())
    /// ```
    ItemId
}

id! {
    /// Identifies a version of a record.
    VersionId
}

/// The kind of a record in release 0.1 (PRD PD-178).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordKind {
    /// An API key.
    ApiKey,
    /// A website login.
    Login,
}

impl RecordKind {
    /// Takes the stored number of the kind.
    ///
    /// # Errors
    ///
    /// [`InvalidValue::UnknownRecordKind`] if no kind of release 0.1 has the number.
    pub fn from_number(number: u8) -> Result<Self, InvalidValue> {
        match number {
            1 => Ok(Self::ApiKey),
            3 => Ok(Self::Login),
            _ => Err(InvalidValue::UnknownRecordKind),
        }
    }

    /// The stored number (ADR 0016, amendment of 2026-12-22, Decision 4).
    pub fn number(self) -> u8 {
        match self {
            Self::ApiKey => 1,
            Self::Login => 3,
        }
    }
}

/// The length of the master key and of every key that is derived from it.
pub const KEY_LENGTH: usize = 32;

/// The master key of a vault (MK), from which the other keys are derived (ADR 0016). It borrows the
/// bytes from memory that the caller locks and wipes.
///
/// It has no `Debug`, no `Clone` and no `PartialEq`, so nothing prints, copies or compares it in
/// passing:
///
/// ```
/// # use kexat_types::MasterKey;
/// fn take(_: MasterKey) {}
/// ```
///
/// ```compile_fail,E0277
/// # use kexat_types::MasterKey;
/// fn take(key: MasterKey) {
///     format!("{key:?}");
/// }
/// ```
///
/// ```compile_fail,E0277
/// # use kexat_types::MasterKey;
/// fn copy<T: Clone>(_: T) {}
/// fn take(key: MasterKey) {
///     copy(key);
/// }
/// ```
///
/// ```compile_fail,E0369
/// # use kexat_types::MasterKey;
/// fn take(first: MasterKey, second: MasterKey) -> bool {
///     first == second
/// }
/// ```
///
/// ```compile_fail,E0616
/// # use kexat_types::MasterKey;
/// fn take(key: MasterKey) {
///     let bytes = key.0;
/// }
/// ```
pub struct MasterKey<'a>(&'a [u8; KEY_LENGTH]);

impl<'a> MasterKey<'a> {
    /// Marks the bytes as the master key.
    #[must_use]
    pub const fn new(bytes: &'a [u8; KEY_LENGTH]) -> Self {
        Self(bytes)
    }

    /// Lends the bytes, to derive a key from them or to encrypt them for the key file. The caller must
    /// neither print them nor keep a copy: nothing here prevents it.
    #[must_use]
    pub const fn expose(&self) -> &'a [u8; KEY_LENGTH] {
        self.0
    }
}

/// The fewest characters of a master password, and so the fewest bytes.
pub const SHORTEST_MASTER_PASSWORD: usize = 15;
/// The most characters of a master password, and so the most bytes.
pub const LONGEST_MASTER_PASSWORD: usize = 128;

/// The master password of a vault, from which the key of its key file is made (ADR 0008, amendment of
/// 2027-01-01). It borrows the bytes from memory that the caller locks and wipes.
///
/// Its rules stand in ADR 0060 ("the master password in the messages of 0.0.1", point 1), and in the
/// code only here. Every character is one byte, because a letter with several byte forms in Unicode,
/// typed in another form, would not open the vault again.
///
/// Like [`MasterKey`], it has no `Debug`, no `Clone` and no `PartialEq`:
///
/// ```
/// # use kexat_types::MasterPassword;
/// fn take(_: MasterPassword) {}
/// ```
///
/// ```compile_fail,E0277
/// # use kexat_types::MasterPassword;
/// fn take(password: MasterPassword) {
///     format!("{password:?}");
/// }
/// ```
///
/// ```compile_fail,E0277
/// # use kexat_types::MasterPassword;
/// fn copy<T: Clone>(_: T) {}
/// fn take(password: MasterPassword) {
///     copy(password);
/// }
/// ```
///
/// ```compile_fail,E0369
/// # use kexat_types::MasterPassword;
/// fn take(first: MasterPassword, second: MasterPassword) -> bool {
///     first == second
/// }
/// ```
///
/// ```compile_fail,E0616
/// # use kexat_types::MasterPassword;
/// fn take(password: MasterPassword) {
///     let bytes = password.0;
/// }
/// ```
pub struct MasterPassword<'a>(&'a [u8]);

impl<'a> MasterPassword<'a> {
    /// Takes the typed bytes as they are, spaces at either end included.
    ///
    /// # Errors
    ///
    /// [`InvalidValue::MasterPassword`] if there are too few or too many, or one is no allowed
    /// character. It does not say which.
    pub fn new(bytes: &'a [u8]) -> Result<Self, InvalidValue> {
        let length = SHORTEST_MASTER_PASSWORD..=LONGEST_MASTER_PASSWORD;
        if !length.contains(&bytes.len()) || !bytes.iter().all(|byte| matches!(byte, b' '..=b'~')) {
            return Err(InvalidValue::MasterPassword);
        }
        Ok(Self(bytes))
    }

    /// Lends the bytes, to make a key from them, to compare the two entries at setup or to send them
    /// to `kexatd`. The caller must neither print them nor keep a copy: nothing here prevents it.
    #[must_use]
    pub const fn expose(&self) -> &'a [u8] {
        self.0
    }
}

/// Defines a counter that starts at 1 and never wraps.
macro_rules! counter {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct $name(NonZeroU64);

        impl $name {
            /// The first value, 1.
            pub const FIRST: Self = Self(NonZeroU64::MIN);

            /// Takes a stored value.
            ///
            /// # Errors
            ///
            /// [`InvalidValue::ZeroCounter`] if it is 0.
            pub fn new(value: u64) -> Result<Self, InvalidValue> {
                NonZeroU64::new(value)
                    .map(Self)
                    .ok_or(InvalidValue::ZeroCounter)
            }

            /// The value as a number.
            pub fn get(self) -> u64 {
                self.0.get()
            }

            /// The value that follows this one.
            ///
            /// # Errors
            ///
            /// [`InvalidValue::CounterExhausted`] if this is the largest value.
            pub fn next(self) -> Result<Self, InvalidValue> {
                self.0
                    .checked_add(1)
                    .map(Self)
                    .ok_or(InvalidValue::CounterExhausted)
            }
        }
    };
}

counter! {
    /// Counts the generations of the vault's keys (ADR 0016, amendment of 2026-12-22, Decision 3).
    KeyEpoch
}

counter! {
    /// Counts the versions of one record (ADR 0013, amendment of 2026-12-22).
    VersionNumber
}

counter! {
    /// Counts the generations of the vault's files (ADR 0016, amendment of 2026-12-30). It is not the
    /// key epoch: a migration makes a new generation with the same keys.
    GenerationNumber
}

/// Secret bytes that belong to someone else, lent for reading.
///
/// A struct that holds a plain `&[u8]` prints it as soon as it derives `Debug`. With this type in its
/// place the derive does not compile, since the type has no `Debug` and no `Display` (AGENTS.md
/// section 7.2). It has no `Clone`, and no `PartialEq` either: the run time of `==` can show where two
/// secrets differ, also on the bytes that [`BorrowedSecret::expose`] lends. For tags, tokens and
/// digests, ADR 0045 puts the comparison in `kexat-crypto`: two arrays of one fixed size, in constant
/// time. A comparison of other secrets has no function yet.
///
/// `expose` is the one way to the bytes, so that a reader finds every use by its name.
///
/// The limit: the bytes that `expose` lends are a plain slice, which code can print, copy and compare
/// like any other. The type wipes nothing: that is the duty of the owner of the bytes.
///
/// Each example that must not compile stands after one that differs in one place and compiles.
///
/// ```
/// let secret = kexat_types::BorrowedSecret::new(b"made up");
/// format!("{:?}", secret.expose().len());
/// ```
/// ```compile_fail,E0277
/// let secret = kexat_types::BorrowedSecret::new(b"made up");
/// format!("{:?}", secret);
/// ```
/// ```
/// let secret = kexat_types::BorrowedSecret::new(b"made up");
/// format!("{}", secret.expose().len());
/// ```
/// ```compile_fail,E0277
/// let secret = kexat_types::BorrowedSecret::new(b"made up");
/// format!("{}", secret);
/// ```
/// ```
/// fn needs_eq<T: PartialEq>() {}
/// needs_eq::<kexat_types::KeyEpoch>();
/// ```
/// ```compile_fail,E0277
/// fn needs_eq<T: PartialEq>() {}
/// needs_eq::<kexat_types::BorrowedSecret<'static>>();
/// ```
/// ```
/// fn needs_clone<T: Clone>() {}
/// needs_clone::<kexat_types::KeyEpoch>();
/// ```
/// ```compile_fail,E0277
/// fn needs_clone<T: Clone>() {}
/// needs_clone::<kexat_types::BorrowedSecret<'static>>();
/// ```
/// ```
/// let secret = kexat_types::BorrowedSecret::new(b"made up");
/// let bytes = secret.expose();
/// ```
/// ```compile_fail,E0616
/// let secret = kexat_types::BorrowedSecret::new(b"made up");
/// let bytes = secret.0;
/// ```
pub struct BorrowedSecret<'a>(&'a [u8]);

impl<'a> BorrowedSecret<'a> {
    /// Marks the bytes as a secret.
    #[must_use]
    pub const fn new(bytes: &'a [u8]) -> Self {
        Self(bytes)
    }

    /// Lends the bytes. The caller must neither print them nor keep a copy: nothing here prevents it.
    #[must_use]
    pub const fn expose(&self) -> &'a [u8] {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use std::any::TypeId;
    use std::collections::HashSet;
    use std::fmt::Debug;

    use super::*;

    /// Checks the rules that every identifier type follows.
    fn check_id<T: Debug + PartialEq>(
        from_bytes: fn([u8; 16]) -> Result<T, InvalidValue>,
        as_bytes: fn(&T) -> &[u8; 16],
    ) {
        assert_eq!(from_bytes([0; 16]), Err(InvalidValue::ZeroId));
        for position in 0..16 {
            for byte in [0x01, 0x80] {
                let mut bytes = [0; 16];
                bytes[position] = byte;
                assert_eq!(as_bytes(&from_bytes(bytes).unwrap()), &bytes);
            }
        }
    }

    /// A trait or a function more could be a second way to the bytes. A trait for a type of this crate
    /// can only be written in this crate, and this file is all of it, so the test compares the code.
    #[test]
    fn a_borrowed_secret_has_no_code_but_new_and_expose() {
        const CODE: &str = "
pub struct BorrowedSecret<'a>(&'a [u8]);

impl<'a> BorrowedSecret<'a> {
#[must_use]
pub const fn new(bytes: &'a [u8]) -> Self {
Self(bytes)
}

#[must_use]
pub const fn expose(&self) -> &'a [u8] {
self.0
}
}
";
        let (file, _) = include_str!("lib.rs").split_once("#[cfg(test)]").unwrap();
        let mut code = String::new();
        for line in file.lines().map(str::trim) {
            if !line.starts_with("//") {
                code.push_str(line);
                code.push('\n');
            }
        }
        let (before, after) = code.split_once(CODE).unwrap();
        // An attribute on the type would stand on the line above it.
        assert!(before.ends_with("}\n"));
        for rest in [before, after] {
            assert!(!rest.contains("BorrowedSecret"));
            assert!(
                !rest
                    .lines()
                    .any(|line| line.starts_with("mod ") || line.contains(" mod "))
            );
        }
    }

    #[test]
    fn every_id_and_counter_is_a_type_of_its_own() {
        let types = HashSet::from([
            TypeId::of::<VaultId>(),
            TypeId::of::<ItemId>(),
            TypeId::of::<VersionId>(),
            TypeId::of::<KeyEpoch>(),
            TypeId::of::<VersionNumber>(),
            TypeId::of::<GenerationNumber>(),
        ]);
        assert_eq!(types.len(), 6);
    }

    #[test]
    fn an_id_refuses_zero_and_returns_its_bytes_unchanged() {
        check_id(VaultId::from_bytes, VaultId::as_bytes);
        check_id(ItemId::from_bytes, ItemId::as_bytes);
        check_id(VersionId::from_bytes, VersionId::as_bytes);
    }

    #[test]
    fn a_record_kind_is_1_or_3_and_nothing_else() {
        for number in 0..=u8::MAX {
            let expected = match number {
                1 => Ok(RecordKind::ApiKey),
                3 => Ok(RecordKind::Login),
                _ => Err(InvalidValue::UnknownRecordKind),
            };
            assert_eq!(RecordKind::from_number(number), expected);
            if let Ok(kind) = expected {
                assert_eq!(kind.number(), number);
            }
        }
    }

    /// Checks the rules that every counter type follows.
    fn check_counter<T: Copy + Debug + PartialEq>(
        first: T,
        new: fn(u64) -> Result<T, InvalidValue>,
        get: fn(T) -> u64,
        next: fn(T) -> Result<T, InvalidValue>,
    ) {
        assert_eq!(new(0), Err(InvalidValue::ZeroCounter));
        assert_eq!(new(1), Ok(first));
        assert_eq!(get(first), 1);
        assert_eq!(next(first), new(2));

        let largest = new(u64::MAX).unwrap();
        assert_eq!(get(largest), u64::MAX);
        assert_eq!(next(new(u64::MAX - 1).unwrap()), Ok(largest));
        assert_eq!(next(largest), Err(InvalidValue::CounterExhausted));
    }

    #[test]
    fn a_counter_starts_at_1_and_ends_at_the_largest_number() {
        check_counter(
            KeyEpoch::FIRST,
            KeyEpoch::new,
            KeyEpoch::get,
            KeyEpoch::next,
        );
        check_counter(
            VersionNumber::FIRST,
            VersionNumber::new,
            VersionNumber::get,
            VersionNumber::next,
        );
        check_counter(
            GenerationNumber::FIRST,
            GenerationNumber::new,
            GenerationNumber::get,
            GenerationNumber::next,
        );
    }

    /// The length is checked at both ends and the characters in every place, with made-up passwords.
    #[test]
    fn a_master_password_has_15_to_128_characters_from_0x20_to_0x7e() {
        let refused =
            |bytes: &[u8]| MasterPassword::new(bytes).err() == Some(InvalidValue::MasterPassword);
        for length in 0..=300 {
            let bytes = vec![b'x'; length];
            assert_eq!(
                refused(&bytes),
                !(15..=128).contains(&length),
                "{length} bytes"
            );
        }
        for byte in 0..=u8::MAX {
            for place in 0..15 {
                let mut bytes = [b'x'; 15];
                bytes[place] = byte;
                let allowed = (0x20..=0x7E).contains(&byte);
                assert_eq!(
                    refused(&bytes),
                    !allowed,
                    "byte {byte:#04x} in place {place}"
                );
            }
        }
    }

    /// Nothing is cut off or changed, a space at either end included.
    #[test]
    fn a_master_password_lends_the_same_bytes() {
        let made_up = b"  a made-up password ";
        let password = MasterPassword::new(made_up).ok().unwrap();
        assert!(std::ptr::eq(password.expose(), &raw const made_up[..]));
    }

    /// Bytes that are no text show that nothing is converted on the way.
    #[test]
    fn a_borrowed_secret_lends_the_same_bytes() {
        let made_up = [0x00, 0xFF, 0x80, 0x0A];
        assert!(std::ptr::eq(
            BorrowedSecret::new(&made_up).expose(),
            &raw const made_up[..]
        ));
        assert!(BorrowedSecret::new(&[]).expose().is_empty());
    }
}
