//! Who a vote belongs to.

use std::net::{IpAddr, Ipv6Addr};

/// Who a vote belongs to: the address, and for IPv6 the /64 network of it.
/// A provider gives a customer at least a /64, and a device changes the
/// other half of its address often and by itself (privacy addresses), so
/// the full address is not one voter.
pub fn voter_network(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V4(_) => ip,
        IpAddr::V6(v6) => {
            let network = u128::from(v6) & 0xffff_ffff_ffff_ffff_0000_0000_0000_0000;
            IpAddr::V6(Ipv6Addr::from(network))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap()
    }

    #[test]
    fn voter_network_is_the_address_or_its_ipv6_network() {
        assert_eq!(voter_network(ip("1.2.3.4")), ip("1.2.3.4"));
        assert_eq!(
            voter_network(ip("2001:db8:1:2:aaaa:bbbb:cccc:dddd")),
            ip("2001:db8:1:2::")
        );
        assert_eq!(
            voter_network(ip("2001:db8:1:2:1111:2222:3333:4444")),
            voter_network(ip("2001:db8:1:2::1"))
        );
        assert_ne!(
            voter_network(ip("2001:db8:1:3::1")),
            voter_network(ip("2001:db8:1:2::1"))
        );
    }
}
