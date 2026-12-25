//! Test host names that carry their own answer.
//!
//! The labels of a name before its last one, `test`, are read from left to right:
//!
//! - `a127-0-0-1` is an IPv4 address and `q` with 32 hex digits an IPv6 address.
//! - `stall` means that no answer ever comes.
//! - `then` ends the answer to the first lookup. What follows it answers the later ones.
//!
//! Other labels mean nothing. A name without an address does not exist.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// What a lookup of a name gives.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Answer {
    /// These addresses, in this order.
    Addresses(Vec<IpAddr>),
    /// The name does not exist.
    NoSuchName,
    /// Nothing, for ever.
    Stall,
}

/// The answer to lookup number `lookup` of `host`, counted from 0. An address answers itself.
pub fn answer(host: &str, lookup: usize) -> Answer {
    if let Ok(address) = host.parse() {
        return Answer::Addresses(vec![address]);
    }
    let host = host.to_ascii_lowercase();
    let Some(name) = host.strip_suffix(".test") else {
        return Answer::NoSuchName;
    };
    let labels: Vec<&str> = name.split('.').collect();
    let parts: Vec<&[&str]> = labels.split(|label| *label == "then").collect();
    let part = parts.get(lookup).or(parts.last()).copied().unwrap_or(&[]);
    if part.contains(&"stall") {
        return Answer::Stall;
    }
    let addresses: Vec<IpAddr> = part.iter().filter_map(|label| address(label)).collect();
    if addresses.is_empty() {
        return Answer::NoSuchName;
    }
    Answer::Addresses(addresses)
}

fn address(label: &str) -> Option<IpAddr> {
    if let Some(digits) = label.strip_prefix('q') {
        return (digits.len() == 32)
            .then(|| u128::from_str_radix(digits, 16).ok())?
            .map(|bits| Ipv6Addr::from_bits(bits).into());
    }
    let address: Ipv4Addr = label.strip_prefix('a')?.replace('-', ".").parse().ok()?;
    Some(address.into())
}

#[cfg(test)]
mod tests {
    use super::{Answer, answer};

    fn addresses(list: &[&str]) -> Answer {
        Answer::Addresses(list.iter().map(|text| text.parse().unwrap()).collect())
    }

    #[test]
    fn a_name_carries_its_addresses_in_order() {
        assert_eq!(
            answer("api.q00000000000000000000000000000001.A127-0-0-1.test", 0),
            addresses(&["::1", "127.0.0.1"])
        );
        assert_eq!(answer("::1", 3), addresses(&["::1"]));
    }

    #[test]
    fn later_lookups_can_differ() {
        let host = "a8-8-8-8.then.a10-0-0-1.test";
        assert_eq!(answer(host, 0), addresses(&["8.8.8.8"]));
        assert_eq!(answer(host, 1), addresses(&["10.0.0.1"]));
        assert_eq!(answer(host, 2), addresses(&["10.0.0.1"]));
        assert_eq!(answer("a8-8-8-8.then.stall.test", 1), Answer::Stall);
    }

    #[test]
    fn a_name_without_an_address_does_not_exist() {
        for host in [
            "none.test",
            "test",
            "a1-2-3.test",
            "q1.test",
            "a8-8-8-8.com",
            "",
        ] {
            assert_eq!(answer(host, 0), Answer::NoSuchName, "{host}");
        }
    }
}
