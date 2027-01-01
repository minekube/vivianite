//! Connections that the program opens itself

use std::io::{Error, ErrorKind, Result};
use std::net::SocketAddr;
use tokio::net::{TcpStream, lookup_host};

/// Tries the addresses of IPv4 first, as Java does. Most servers that are only reached on the same machine listen there, and Windows needs two
/// seconds to find out that nobody listens at the address of `localhost` that it has for IPv6.
pub async fn dial(host: &str, port: u16) -> Result<TcpStream> {
    let addresses = four_first(lookup_host((host, port)).await?);
    if addresses.is_empty() {
        return Err(Error::new(ErrorKind::NotFound, "the name has no address"));
    }
    TcpStream::connect(&*addresses).await
}

/// Each kind stays in the order of the system
fn four_first(addresses: impl Iterator<Item = SocketAddr>) -> Vec<SocketAddr> {
    let mut addresses: Vec<_> = addresses.collect();
    addresses.sort_by_key(SocketAddr::is_ipv6);
    addresses
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_order() {
        let [a, b, c, d] = ["[::1]:1", "127.0.0.1:1", "[fe80::2]:1", "10.0.0.1:1"].map(|it| it.parse().unwrap());
        assert_eq!(four_first([a, b, c, d].into_iter()), [b, d, a, c]);
    }

    #[tokio::test]
    async fn both_kinds_are_reached() {
        for address in ["127.0.0.1", "::1"] {
            // Not every machine has IPv6
            let Ok(server) = std::net::TcpListener::bind((address, 0)) else { continue };
            let port = server.local_addr().unwrap().port();
            assert_eq!(dial(address, port).await.unwrap().peer_addr().unwrap().port(), port);
        }
    }
}
