//! Not for merge. Measures the time and the stack of Argon2id with the parameters of ADR 0008 (#744).
//! Every password, salt and key here is made up.

use std::hint::black_box;
use std::sync::LazyLock;
use std::time::Instant;

use kexat_crypto::{KeyFileHeader, SEAL_OVERHEAD, ValueKey, ValuePlace, WrappingKey};
use kexat_types::{ItemId, MasterKey, MasterPassword, VaultId, VersionId};
use zeroize::Zeroize;

/// Runs the computation on a painted stack and returns how many bytes below its own frame have changed.
#[inline(never)]
fn depth_of(computation: fn()) -> usize {
    const AREA: usize = 512 * 1024;
    const GAP: usize = 256;
    const PAINT: u64 = 0xA5C3_96E1_5AB4_7D2F;
    let sp: usize;
    #[cfg(target_arch = "x86_64")]
    unsafe { core::arch::asm!("mov {}, rsp", out(reg) sp, options(nomem, nostack, preserves_flags)) };
    #[cfg(target_arch = "aarch64")]
    unsafe { core::arch::asm!("mov {}, sp", out(reg) sp, options(nomem, nostack, preserves_flags)) };
    let low = sp - AREA;
    for at in (low..sp - GAP).step_by(8) {
        unsafe { (at as *mut u64).write_volatile(PAINT) };
    }
    black_box(computation)();
    let mut at = low;
    while at < sp && unsafe { (at as *const u64).read_volatile() } == PAINT {
        at += 8;
    }
    sp - at
}

fn vault_id() -> VaultId {
    VaultId::from_bytes(black_box(*b"made-up vault id")).unwrap()
}

fn with_value_key(work: impl FnOnce(&ValueKey)) {
    let bytes = black_box([7; 32]);
    let mut output = [0; 32];
    work(&kexat_crypto::derive_value_key(&MasterKey::new(&bytes), vault_id(), &mut output).unwrap());
}

#[unsafe(no_mangle)]
#[inline(never)]
pub fn probe_hkdf() {
    let bytes = black_box([7; 32]);
    let mut output = [0; 32];
    kexat_crypto::derive_database_key(&MasterKey::new(&bytes), vault_id(), &mut output).unwrap();
    black_box(&output);
}

#[unsafe(no_mangle)]
#[inline(never)]
pub fn probe_seal_and_open() {
    with_value_key(|key| {
        let place = ValuePlace {
            item_id: ItemId::from_bytes([1; 16]).unwrap(),
            version_id: VersionId::from_bytes([2; 16]).unwrap(),
        };
        let mut buffer = vec![3; black_box(3000) + SEAL_OVERHEAD];
        kexat_crypto::plaintext_part(&mut buffer).unwrap().fill(5);
        kexat_crypto::seal_value(key, &place, &mut buffer).unwrap();
        black_box(kexat_crypto::open_value(key, &place, &mut buffer).unwrap().expose());
    });
}

fn password_key() -> [u8; 32] {
    let mut memory = [0; 32];
    let password = black_box(b"a made-up password".as_slice());
    let salt = black_box(b"a made-up salt C");
    kexat_crypto::derive_password_key(&MasterPassword::new(password).unwrap(), salt, &mut memory)
        .map(|_| ())
        .unwrap();
    memory
}

#[unsafe(no_mangle)]
#[inline(never)]
pub fn probe_argon2id() {
    black_box(&password_key());
}

/// Made before the stack is measured, because only Argon2id leads to this type.
static WRAPPING_KEY: LazyLock<WrappingKey<'static>> = LazyLock::new(|| {
    let mut memory = [0; 32];
    let password = MasterPassword::new(b"a made-up password").unwrap();
    let key = kexat_crypto::derive_password_key(&password, &[9; 16], &mut memory).unwrap();
    kexat_crypto::derive_wrapping_key(&key, vault_id(), Box::leak(Box::new([0; 32]))).unwrap()
});

#[unsafe(no_mangle)]
#[inline(never)]
pub fn probe_master_key() {
    let (nonce, header) = (black_box([4; 24]), black_box([6; 65]));
    let header = KeyFileHeader(&header);
    let mut buffer = black_box([8; 48]);
    kexat_crypto::seal_master_key(&WRAPPING_KEY, &nonce, &header, &mut buffer).unwrap();
    let opened = kexat_crypto::open_master_key(&WRAPPING_KEY, &nonce, &header, &mut buffer).unwrap();
    assert_eq!(opened.expose(), &[8; 32]);
}

#[unsafe(no_mangle)]
#[inline(never)]
pub fn probe_memory_of_argon2id() {
    let mut blocks = vec![argon2::Block::new(); 65_536];
    for block in black_box(&mut blocks) {
        block.zeroize();
    }
}

#[unsafe(no_mangle)]
#[inline(never)]
pub fn probe_system_zero() {
    let mut memory = black_box(vec![1_u8; 100_000]);
    memory.fill(0);
    black_box(&memory);
}

#[unsafe(no_mangle)]
#[inline(never)]
pub fn probe_system_copy() {
    let from = black_box(vec![1_u8; 100_000]);
    let mut to = black_box(vec![2_u8; 100_000]);
    to.copy_from_slice(&from);
    black_box(&to);
}

fn time(name: &str, runs: usize, computation: fn()) {
    let mut taken: Vec<f64> = (0..runs)
        .map(|_| {
            let start = Instant::now();
            computation();
            start.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    let listed: Vec<String> = taken.iter().map(|t| format!("{t:.1}")).collect();
    println!("{name}, in order, ms: {}", listed.join(" "));
    taken.sort_by(f64::total_cmp);
    let median = (taken[(runs - 1) / 2] + taken[runs / 2]) / 2.0;
    println!("{name}: {runs} runs, best {:.1} ms, median {median:.1} ms, worst {:.1} ms", taken[0], taken[runs - 1]);
}

fn main() {
    // The value that OpenSSL 3.5.5 gives for the same made-up password, salt and parameters.
    let hex: String = password_key().iter().map(|byte| format!("{byte:02x}")).collect();
    assert_eq!(hex, "fbea2e0c9fbe300259218d9afc45d836fba2f43c4f1f94729dd3a9a76306e7b2");
    println!("the output equals that of OpenSSL");
    time("derive_password_key", 30, probe_argon2id);
    time("getting and wiping its memory alone", 10, probe_memory_of_argon2id);
    if std::env::args().nth(1).as_deref() == Some("stack") {
        // A thread of its own, with a stack of a known size that nothing has used before.
        LazyLock::force(&WRAPPING_KEY);
        std::thread::Builder::new()
            .stack_size(4 * 1024 * 1024)
            .spawn(|| {
                let probes: [(&str, fn()); 7] = [
                    ("probe_hkdf", probe_hkdf),
                    ("probe_seal_and_open", probe_seal_and_open),
                    ("probe_argon2id", probe_argon2id),
                    ("probe_master_key", probe_master_key),
                    ("probe_memory_of_argon2id", probe_memory_of_argon2id),
                    ("probe_system_zero", probe_system_zero),
                    ("probe_system_copy", probe_system_copy),
                ];
                for (name, probe) in probes {
                    println!("touched by {name}: {} {} {} bytes", depth_of(probe), depth_of(probe), depth_of(probe));
                }
            })
            .unwrap()
            .join()
            .unwrap();
    }
}
