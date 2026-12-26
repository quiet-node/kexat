# Audit record: `shlex` 2.0.1

`shlex` splits a line of text into words by the rules of a shell, and puts quotes around words. SHA-256 of the package: `f8fadd59c855ef2080decdef8ff161eb6661b86933c9d82e5ba29dc602a55aba`. [README.md](README.md) states the method and the limits of this record.

**Result.** The package works on text in memory and touches nothing else.

| Question | Answer |
|---|---|
| Source | `src/lib.rs` and `src/bytes.rs`, 840 lines. No build script, no dependency. One feature, `std`, on by default |
| Programs it runs | None |
| Environment variables it reads | None |
| Files it reads or writes | None |
| Network | None |
| Output for Cargo | None |
| Generated source text | None |
| `unsafe` | Six places, all in `src/lib.rs` (:68, :75, :85, :167, :175, :179). Each promises that bytes are valid UTF-8. No foreign function |

## In this build

`cc` 1.15.0 uses the splitter only, at one place (`src/lib.rs` :5900 of `cc`), and only when the variable `CC_SHELL_ESCAPED_FLAGS` is on. It is off by default, and `cc` then splits flags at spaces. Of the `unsafe` places, `cc` can reach only the one in line 85. By reading it is sound: the input is text, and the splitter cuts it only at ASCII characters.

With `CC_SHELL_ESCAPED_FLAGS` on, some text in a flag variable is lost without a message:

- A quote that is never closed, or a backslash at the end, ends the list of words (`src/bytes.rs` :63, :67, :73). The splitter records this in `had_error`, and `cc` never reads that field.
- A `#` at the start of a word turns the rest of the line into a comment (:139).

The functions that add quotes hold three internal checks that would stop the build script (`src/bytes.rs` :223, :408, and :410, which is active only when debug assertions are on). `cc` does not call these functions, and neither reader found such a stop, or an endless loop, in the splitter.
