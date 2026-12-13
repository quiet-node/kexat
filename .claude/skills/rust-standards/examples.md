# Rust standards examples

All snippets are illustrative, not compiled. Type names, constants and error variants are placeholders; the real ones are set by the code that follows M1. Test values are throwaway generated markers, never a real secret. Rules are in [SKILL.md](SKILL.md).

## One decoder with a cap, a typed error and no panics (7.1, 7.3)

Length prefix read with `get` and `try_from`, cap checked before any allocation, arithmetic checked, trailing bytes refused.

```rust
// illustrative, not compiled
const MAX_FRAME_BYTES: usize = 64 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub enum FrameError {
    Truncated,
    TooLarge,
    TrailingBytes,
}

/// Decodes one length-prefixed frame.
///
/// # Errors
/// Returns [`FrameError`] when the input is short, over the cap or has trailing bytes.
///
/// Time O(1); space O(1), the result borrows the input.
pub fn decode_frame(input: &[u8]) -> Result<&[u8], FrameError> {
    let prefix: [u8; 4] = input
        .get(..4)
        .and_then(|s| s.try_into().ok())
        .ok_or(FrameError::Truncated)?;
    let len = usize::try_from(u32::from_be_bytes(prefix)).map_err(|_| FrameError::TooLarge)?;
    if len > MAX_FRAME_BYTES {
        return Err(FrameError::TooLarge);
    }
    let end = 4usize.checked_add(len).ok_or(FrameError::TooLarge)?;
    let body = input.get(4..end).ok_or(FrameError::Truncated)?;
    if input.len() != end {
        return Err(FrameError::TrailingBytes);
    }
    Ok(body)
}
```

Wrong on every line the rule names: `input[4..4 + len]`, `u32 as usize`, `Vec::with_capacity(len)` before the cap, `.unwrap()` on the prefix, or silently dropping trailing bytes.

## Reject, do not repair (7.3)

A duplicate key is refused, not resolved by "last one wins".

```rust
// illustrative, not compiled
pub enum FieldError {
    DuplicateKey,
    TooManyFields,
    UnknownCriticalField,
}

const MAX_FIELDS: usize = 64;

// Time O(n) per insert, bounded by the cap: at most MAX_FIELDS comparisons.
fn insert_unique(seen: &mut Vec<Key>, key: Key) -> Result<(), FieldError> {
    if seen.len() >= MAX_FIELDS {
        return Err(FieldError::TooManyFields);
    }
    if seen.contains(&key) {
        return Err(FieldError::DuplicateKey);
    }
    seen.push(key);
    Ok(())
}
```

## Strong domain types and state enums (engineering standard)

```rust
// illustrative, not compiled
/// A count of agent writes in the current window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WriteCount(u32);

/// The lifecycle of one approval. No other state exists.
pub enum ApprovalState {
    Pending,
    Granted,
    Denied,
    TimedOut,
}
```

## Time goes through the clock interface (7.1)

```rust
// illustrative, not compiled
pub trait Clock {
    /// Monotonic ticks that keep counting while the machine sleeps.
    fn now(&self) -> MonotonicInstant;
}

fn is_expired(clock: &dyn Clock, deadline: MonotonicInstant) -> bool {
    clock.now() >= deadline
}
```

Tests pass a fake `Clock`; production passes the one built on `mach_continuous_time`.

## Errors from a closed set (7.4)

```rust
// illustrative, not compiled
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorCode {
    VaultUnavailable,
    Refused,
    BadRequest,
}

impl ErrorCode {
    /// Fixed text shown to agents. It never includes a path, a value or a name.
    pub const fn agent_text(self) -> &'static str {
        match self {
            Self::VaultUnavailable => "vault unavailable",
            Self::Refused => "nothing here is available to agents; ask the owner",
            Self::BadRequest => "bad request",
        }
    }
}
```

The `Refused` text above follows the PRD wording for the PD-10 refusal. Agent-facing text comes from a fixed table (7.4), never built from input.

## A hostile-input test carries a hostile case (7.3)

```rust
// illustrative, not compiled
#[test]
fn rejects_length_over_cap_without_allocating() {
    let mut input = Vec::new();
    input.extend_from_slice(&u32::MAX.to_be_bytes());
    assert_eq!(decode_frame(&input), Err(FrameError::TooLarge));
}

#[test]
fn rejects_trailing_bytes() {
    let input = [0, 0, 0, 1, 0xAA, 0xBB];
    assert_eq!(decode_frame(&input), Err(FrameError::TrailingBytes));
}
```

## A secret value in a test is a marked throwaway (AGENTS.md section 3 rule 4)

```rust
// illustrative, not compiled
const THROWAWAY_TEST_VALUE: &[u8] = b"THROWAWAY-GENERATED-0001";
```

Never a real credential, never a value that looks like one from a real service.
