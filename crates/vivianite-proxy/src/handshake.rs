//! The first packet of a client. It says which version the client has and where it wants to go.

use crate::frame::{Broken, put_var_int, var_int};
use vivianite::ProtocolVersion;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Handshake {
    pub version: ProtocolVersion,
    /// The name of the server, and behind it what others have added: `\0` and the player of BungeeCord, or `\0FML\0` of Forge, and
    /// since 26.4 a `?` with more
    pub address: String,
    pub port: u16,
    pub intent: i32,
}

pub const STATUS: i32 = 1;
const LOGIN: i32 = 2;
const TRANSFER: i32 = 3;
/// What BungeeCord, Spigot and Paper accept, as the skin of a player stands in it
const MAX_ADDRESS: usize = i16::MAX as usize;

impl Handshake {
    pub fn read(packet: &[u8]) -> Result<Self, Broken> {
        const WRONG: Broken = Broken("a handshake that isn't one");
        let mut rest = packet;
        let mut number = || {
            let (number, length) = var_int(rest, 5)?.ok_or(WRONG)?;
            rest = rest.get(length..).ok_or(WRONG)?;
            Ok::<_, Broken>(number)
        };
        if number()? != 0 {
            return Err(WRONG);
        }
        let version = ProtocolVersion::from_number(number()?);
        let length = usize::try_from(number()?).ok().filter(|it| *it <= MAX_ADDRESS * 3).ok_or(WRONG)?;
        let (address, after) = rest.split_at_checked(length).ok_or(WRONG)?;
        let address = str::from_utf8(address).map_err(|_| WRONG)?;
        let (&port, after) = after.split_first_chunk().ok_or(WRONG)?;
        let intent = var_int(after, 5)?.ok_or(WRONG)?.0;
        if !(STATUS..=TRANSFER).contains(&intent) || address.encode_utf16().count() > MAX_ADDRESS {
            return Err(WRONG);
        }
        Ok(Self { version, address: address.to_owned(), port: u16::from_be_bytes(port), intent })
    }

    pub fn write(&self) -> Vec<u8> {
        let mut packet = vec![0];
        put_var_int(&mut packet, self.version.number());
        put_var_int(&mut packet, self.address.len() as i32);
        packet.extend(self.address.as_bytes());
        packet.extend(self.port.to_be_bytes());
        put_var_int(&mut packet, self.intent);
        packet
    }

    pub fn is_login(&self) -> bool {
        matches!(self.intent, LOGIN | TRANSFER)
    }

    /// The client has connected to us, and the server wants to read its own name. What others have added stays, only what stands
    /// behind a `?` means nothing before 26.4.
    // Partly from: ViaProxy/src/main/java/net/raphimc/viaproxy/proxy/client2proxy/Client2ProxyHandler.java
    pub fn to_server(&self, host: &str, port: u16, server: ProtocolVersion) -> Self {
        let end = self.address.find('\0').unwrap_or(self.address.len());
        let (own, added) = self.address.split_at_checked(end).unwrap_or((&self.address, ""));
        let has_query = self.version >= ProtocolVersion::V26_4 && server >= ProtocolVersion::V26_4;
        let query = own.find('?').filter(|_| has_query).and_then(|it| own.get(it..)).unwrap_or("");
        Self { address: format!("{host}{query}{added}"), port, ..self.clone() }
    }
}

/// Ends the login of a client, whose version can be one that nobody knows
pub fn login_disconnect(reason: &str) -> Vec<u8> {
    let text = serde_json::json!({ "text": reason }).to_string();
    let mut packet = vec![0];
    put_var_int(&mut packet, text.len() as i32);
    packet.extend(text.as_bytes());
    packet
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn only_the_name_changes() {
        let read = |address: &str, version| Handshake { version, address: address.into(), port: 4001, intent: LOGIN };
        for (address, client, server, new) in [
            ("127.0.0.1", ProtocolVersion::V1_21, ProtocolVersion::V1_8, "lobby"),
            ("a\0 1.2.3.4\0uuid\0[]", ProtocolVersion::V1_21, ProtocolVersion::V1_8, "lobby\0 1.2.3.4\0uuid\0[]"),
            ("a\0FML\0", ProtocolVersion::V1_12_2, ProtocolVersion::V1_8, "lobby\0FML\0"),
            ("a?b=c\0d?", ProtocolVersion::V26_4, ProtocolVersion::V26_4_1, "lobby?b=c\0d?"),
            ("a?b=c\0d?", ProtocolVersion::V26_4, ProtocolVersion::V26_3, "lobby\0d?"),
        ] {
            let handshake = read(address, client);
            assert_eq!(Handshake::read(&handshake.write()).unwrap(), handshake);
            let to_server = handshake.to_server("lobby", 25565, server);
            assert_eq!((&*to_server.address, to_server.port, to_server.version), (new, 25565, client));
        }
    }

    #[test]
    fn nonsense_is_refused() {
        let right = Handshake { version: ProtocolVersion::V1_8, address: "a".into(), port: 1, intent: 1 }.write();
        (0..right.len()).for_each(|it| assert!(Handshake::read(right.get(..it).unwrap()).is_err()));
        let wrong = Handshake { version: ProtocolVersion::V1_8, address: "a".into(), port: 1, intent: 4 }.write();
        assert!(Handshake::read(&wrong).is_err());
        assert!(Handshake::read(&[0xFE, 1]).is_err());
    }
}
