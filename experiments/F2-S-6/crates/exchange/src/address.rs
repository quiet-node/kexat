//! The private-address check of ADR 0050 and SA 4.9.3 step 1.
//!
//! The records name the refused kinds (loopback, private, link-local, metadata) but no ranges. The
//! ranges here are this experiment's own list: every block that the IANA special-purpose registries
//! for IPv4 and IPv6 do not mark as globally reachable (read 2026-12-25), and multicast. The cloud
//! metadata addresses lie inside the link-local, shared and unique-local blocks.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// First address and prefix length of each refused IPv4 block.
const REFUSED_V4: [([u8; 4], u32); 15] = [
    ([0, 0, 0, 0], 8),
    ([10, 0, 0, 0], 8),
    ([100, 64, 0, 0], 10),
    ([127, 0, 0, 0], 8),
    ([169, 254, 0, 0], 16),
    ([172, 16, 0, 0], 12),
    ([192, 0, 0, 0], 24),
    ([192, 0, 2, 0], 24),
    ([192, 88, 99, 0], 24),
    ([192, 168, 0, 0], 16),
    ([198, 18, 0, 0], 15),
    ([198, 51, 100, 0], 24),
    ([203, 0, 113, 0], 24),
    ([224, 0, 0, 0], 4),
    ([240, 0, 0, 0], 4),
];

/// The block that holds every allocated global unicast IPv6 address.
const GLOBAL_V6: ([u16; 2], u32) = ([0x2000, 0], 3);

/// Refused blocks inside [`GLOBAL_V6`]: protocol assignments with Teredo, documentation, 6to4 and
/// documentation again. 6to4 and Teredo addresses can stand for a private IPv4 address.
const REFUSED_V6: [([u16; 2], u32); 4] = [
    ([0x2001, 0], 23),
    ([0x2001, 0x0db8], 32),
    ([0x2002, 0], 16),
    ([0x3fff, 0], 20),
];

/// The prefix 64:ff9b::/96. A network without IPv4 maps an IPv4 server to an address in it.
const NAT64: [u16; 6] = [0x64, 0xff9b, 0, 0, 0, 0];

/// Says whether the courier may connect to `address` for a host that is not recorded as private.
pub fn is_public(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(address) => is_public_v4(address),
        IpAddr::V6(address) => is_public_v6(address),
    }
}

fn is_public_v4(address: Ipv4Addr) -> bool {
    let bits = address.to_bits();
    !REFUSED_V4
        .iter()
        .any(|&(first, len)| same_prefix(bits, Ipv4Addr::from(first).to_bits(), len))
}

fn is_public_v6(address: Ipv6Addr) -> bool {
    let [a, b, c, d, e, f, g, h] = address.segments();
    if [a, b, c, d, e, f] == NAT64 {
        return is_public_v4(Ipv4Addr::from_bits(join(g, h)));
    }
    let inside = |&([first, second], len): &([u16; 2], u32)| {
        same_prefix(join(a, b), join(first, second), len)
    };
    inside(&GLOBAL_V6) && !REFUSED_V6.iter().any(inside)
}

fn join(high: u16, low: u16) -> u32 {
    (u32::from(high) << 16) | u32::from(low)
}

/// Compares the first `len` bits, 1 to 32.
fn same_prefix(left: u32, right: u32, len: u32) -> bool {
    (left ^ right).leading_zeros() >= len
}
