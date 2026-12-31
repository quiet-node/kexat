//! Damaged input for the tests of the decoders. Each crate that decodes something includes this
//! file in its tests. A case changes a valid example at random. The decoder then has a second to
//! read it or to refuse it with one of its errors, and a panic is a failure.
//!
//! A normal test run takes the same few cases each time. The long run of the workflow
//! `damaged-input.yml` sets `KEXAT_DAMAGE_START`, from which the cases follow, and
//! `KEXAT_DAMAGE_SECONDS`. It says only which decoder failed, because a public log must not hold an
//! input that breaks one (ADR 0054, "Failing inputs, every hosted run and every public place").

use std::{
    env,
    panic::{self, AssertUnwindSafe},
    time::{Duration, Instant},
};

/// The longest time for one case.
const CASE_TIME: Duration = Duration::from_secs(1);

/// The numbers that one case is made of: SplitMix64, which is quick and not for cryptography.
pub(crate) struct Damage(u64);

impl Damage {
    fn draw(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }

    /// A number from 0 up to and without `end`, or 0 when `end` is 0.
    pub(crate) fn below(&mut self, end: usize) -> usize {
        let end = u64::try_from(end).unwrap().max(1);
        usize::try_from(self.draw().checked_rem(end).unwrap()).unwrap()
    }

    /// One of the examples.
    pub(crate) fn one_of<'a, T: ?Sized>(&mut self, examples: &[&'a T]) -> &'a T {
        examples[self.below(examples.len())]
    }

    /// One of the examples with one to four changes.
    pub(crate) fn bytes(&mut self, examples: &[&[u8]]) -> Vec<u8> {
        let mut bytes = self.one_of(examples).to_vec();
        for _ in 0..=self.below(4) {
            self.change(&mut bytes, examples);
        }
        bytes
    }

    fn change(&mut self, bytes: &mut Vec<u8>, examples: &[&[u8]]) {
        let at = self.below(bytes.len());
        let to = self.below(bytes.len().saturating_add(1)).max(at);
        match self.below(7) {
            // One bit, one byte, and four bytes that may be a length in either order of its bytes.
            0 if at < bytes.len() => bytes[at] ^= 1 << self.below(8),
            1 if at < bytes.len() => bytes[at] = self.draw().to_le_bytes()[0],
            2 => {
                let length: [u8; 4] = *self.one_of(&[
                    &[0; 4],
                    &[0xff; 4],
                    &[0, 0, 0, 0x80],
                    &[1, 0, 0, 0],
                    &[0, 0, 0, 1],
                    &[0, 1, 0, 0],
                ]);
                for (byte, new) in bytes.iter_mut().skip(at).zip(length) {
                    *byte = new;
                }
            }
            3 => bytes.truncate(at),
            4 => drop(bytes.drain(at..to)),
            5 => bytes.extend_from_within(at..to),
            _ => {
                let other = self.one_of(examples);
                let from = self.below(other.len());
                bytes.truncate(at);
                bytes.extend_from_slice(&other[from..]);
            }
        }
    }
}

/// Run the cases of one decoder: `cases` of them in a normal test run. `prepare` makes the damaged
/// input, and only `decode` is timed.
#[expect(
    clippy::print_stdout,
    reason = "the workflow checks the number of cases"
)]
pub(crate) fn run<T>(
    decoder: &str,
    cases: u64,
    prepare: impl Fn(&mut Damage) -> T,
    decode: impl Fn(T),
) {
    let long = env::var_os("KEXAT_DAMAGE_START").map(|start| start.into_string().unwrap());
    let time = long.as_ref().map(|_| {
        let seconds = env::var("KEXAT_DAMAGE_SECONDS").unwrap();
        Duration::from_secs(seconds.parse().unwrap())
    });
    if long.is_some() {
        panic::set_hook(Box::new(|_| {}));
    }
    let start = number(long.as_deref().unwrap_or_default(), decoder);
    let began = Instant::now();
    let mut count = 0;
    while time.map_or(count < cases, |time| began.elapsed() < time) {
        let mut damage = Damage(start.wrapping_add(count));
        let took = panic::catch_unwind(AssertUnwindSafe(|| {
            let input = prepare(&mut damage);
            let case_began = Instant::now();
            decode(input);
            case_began.elapsed()
        }));
        if took.is_err() || took.is_ok_and(|took| took > CASE_TIME) {
            if long.is_none() {
                panic!("damaged input, {decoder}: case {count} failed");
            }
            println!("damaged input, {decoder}: failed");
            panic!();
        }
        count = count.checked_add(1).unwrap();
    }
    if long.is_some() {
        // What the test checks after the cases holds no input, so its message may be read.
        drop(panic::take_hook());
    }
    println!("damaged input, {decoder}: {count} cases");
}

/// The number that the cases of a decoder start from (FNV-1a of the two texts).
fn number(start: &str, decoder: &str) -> u64 {
    let bytes = start.bytes().chain([0]).chain(decoder.bytes());
    bytes.fold(0xcbf2_9ce4_8422_2325, |number, byte| {
        (number ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}
