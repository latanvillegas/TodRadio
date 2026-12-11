//! Who a vote belongs to.

use crate::db::DbConnectionWrite;
use crate::db::models::DbStationItem;
use anyhow::Result;
use sha2::{Digest, Sha256};
use std::net::{IpAddr, Ipv6Addr};

/// A vote of the client with this address for the station. The answer is
/// the message for the client.
pub fn vote<C: DbConnectionWrite>(
    connection: &C,
    ip: IpAddr,
    station: Option<DbStationItem>,
    window_seconds: u64,
) -> Result<String> {
    let salt = connection.get_vote_salt()?;
    connection.vote_for_station(&voter_hash(&salt, ip), station, window_seconds)
}

/// What is stored for a voter instead of the address: SHA-256 of the salt
/// of this server and the address (for IPv6 its network). The same client
/// gives the same hash as long as the salt is the same, and the hash of
/// another server for the same client is a different one.
pub fn voter_hash(salt: &[u8], ip: IpAddr) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(salt);
    hasher.update(voter_network(ip).to_string().as_bytes());
    hasher.finalize().into()
}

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
    fn voter_hash_depends_on_salt_and_voter() {
        let salt = [7u8; 32];
        // SHA-256 of 32 bytes with the value 7 followed by the text "1.2.3.4"
        let hex: String = voter_hash(&salt, ip("1.2.3.4"))
            .iter()
            .map(|byte| format!("{:02x}", byte))
            .collect();
        assert_eq!(hex, "2740609db7e12b671fb7d07bdc018a024fbd7da4dcb6f46611d13da255b888d0");
        assert_eq!(voter_hash(&salt, ip("1.2.3.4")), voter_hash(&salt, ip("::ffff:1.2.3.4").to_canonical()));
        assert_ne!(voter_hash(&salt, ip("1.2.3.4")), voter_hash(&salt, ip("1.2.3.5")));
        assert_ne!(voter_hash(&salt, ip("1.2.3.4")), voter_hash(&[8u8; 32], ip("1.2.3.4")));
        // one IPv6 network is one voter
        assert_eq!(
            voter_hash(&salt, ip("2001:db8:1:2:aaaa:bbbb:cccc:dddd")),
            voter_hash(&salt, ip("2001:db8:1:2::1"))
        );
        assert_ne!(
            voter_hash(&salt, ip("2001:db8:1:3::1")),
            voter_hash(&salt, ip("2001:db8:1:2::1"))
        );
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
