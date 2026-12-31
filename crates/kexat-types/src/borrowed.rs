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
/// like any other. The type wipes nothing: that is the duty of the owner of the bytes. The owner has to
/// be the secret buffer (AGENTS.md section 7.2). The type does not check this: it takes any slice.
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

    /// Lends the bytes. The caller must neither print them nor keep a copy, and must not compare them
    /// with `==` or by order (AGENTS.md section 7.2): nothing here prevents it.
    #[must_use]
    pub const fn expose(&self) -> &'a [u8] {
        self.0
    }
}
