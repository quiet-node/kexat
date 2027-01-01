//! Each buffer is locked in full and has a lock of its own. This is a program of its own, because
//! it counts the locked memory of the whole process, and Linux is the system that shows it.
#![cfg(target_os = "linux")]

use kexat_sys::SecretBuf;

/// A made-up value.
const MADE_UP: u8 = 0xA5;

/// Two buffers on one page would fail here: the end of the first would unlock the second.
#[test]
fn a_buffer_is_locked_in_full_until_it_ends_and_leaves_the_others_locked() {
    // The locked memory of this process in KiB.
    let locked = || -> u64 {
        let text = std::fs::read_to_string("/proc/self/status").unwrap();
        let line = text.lines().find_map(|line| line.strip_prefix("VmLck:"));
        line.and_then(|rest| rest.trim().strip_suffix(" kB"))
            .unwrap()
            .parse()
            .unwrap()
    };
    assert_eq!(locked(), 0);
    let first = SecretBuf::new(1 << 20).unwrap();
    let one = locked();
    assert!(one >= 1024);
    // The lock belongs to the process, so it stays when the thread that made the buffer ends.
    let maker = std::thread::spawn(|| SecretBuf::new(1).unwrap());
    let mut second = maker.join().unwrap();
    second.expose_mut().fill(MADE_UP);
    let both = locked();
    assert!(both > one);

    // Readable, writable, not executable, and private: a child process shares none of it.
    let address = second.expose().as_ptr().addr();
    let maps = std::fs::read_to_string("/proc/self/maps").unwrap();
    let area = maps.lines().find(|line| {
        let (range, _) = line.split_once(' ').unwrap();
        let (start, end) = range.split_once('-').unwrap();
        let number = |text| usize::from_str_radix(text, 16).unwrap();
        (number(start)..number(end)).contains(&address)
    });
    assert!(area.unwrap().contains(" rw-p "));

    drop(first);
    assert_eq!(locked(), both - one);
    assert!(second.expose() == [MADE_UP]);
    drop(second);
    assert_eq!(locked(), 0);
}
