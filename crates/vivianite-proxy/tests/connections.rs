//! Whole connections over sockets of this machine: a client, the program, and a server that says what the test tells it to

#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use std::io::{Read, Write};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use vivianite::ProtocolVersion as Version;
use vivianite_proxy::config::Config;

/// One end of a connection, written without the code that is tested here
struct Peer {
    stream: TcpStream,
    /// What it reads, and what it writes
    reads_compressed: bool,
    writes_compressed: bool,
}

fn var_int(mut number: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    while number > 0x7F {
        bytes.push(number as u8 | 0x80);
        number >>= 7;
    }
    bytes.push(number as u8);
    bytes
}

fn string(text: &str) -> Vec<u8> {
    [var_int(text.len() as u32), text.into()].concat()
}

fn handshake(version: Version, address: &str, port: u16, intent: u8) -> Vec<u8> {
    [&[0][..], &var_int(version.number() as u32), &string(address), &port.to_be_bytes(), &[intent]].concat()
}

impl Peer {
    fn new(stream: TcpStream) -> Self {
        Self { stream, reads_compressed: false, writes_compressed: false }
    }

    async fn number(&mut self) -> std::io::Result<u32> {
        let mut number = 0;
        for shift in (0..).step_by(7) {
            let byte = self.stream.read_u8().await?;
            number |= u32::from(byte & 0x7F) << shift;
            if byte & 0x80 == 0 {
                break;
            }
        }
        Ok(number)
    }

    /// `None` at the end
    async fn next(&mut self) -> Option<Vec<u8>> {
        let length = self.number().await.ok()?;
        let mut frame = vec![0; length as usize];
        self.stream.read_exact(&mut frame).await.unwrap();
        if !self.reads_compressed {
            return Some(frame);
        }
        let head = frame.iter().position(|it| it & 0x80 == 0).unwrap() + 1;
        let packed = frame.split_off(head);
        if frame == [0] {
            return Some(packed);
        }
        let mut packet = Vec::new();
        ZlibDecoder::new(&packed[..]).read_to_end(&mut packet).unwrap();
        assert_eq!(var_int(packet.len() as u32), frame);
        Some(packet)
    }

    async fn expect(&mut self, packet: &[u8]) {
        assert_eq!(self.next().await.unwrap(), packet);
    }

    async fn send(&mut self, packet: &[u8]) {
        let mut frame = Vec::new();
        if self.writes_compressed {
            frame.extend(var_int(packet.len() as u32));
            let mut encoder = ZlibEncoder::new(frame, flate2::Compression::fast());
            encoder.write_all(packet).unwrap();
            frame = encoder.finish().unwrap();
        } else {
            frame.extend(packet);
        }
        self.stream.write_all(&[var_int(frame.len() as u32), frame].concat()).await.unwrap();
    }
}

/// The address of the program, which goes to a server that this gives too
async fn start(version: &str) -> (String, TcpListener) {
    let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let config = format!(r#"{{"backends":[{{"name":"a","address":"{}","version":"{version}"}}]}}"#, server.local_addr().unwrap());
    let mut listeners = vivianite_proxy::listen(Config::parse(&config).unwrap()).await.unwrap();
    let listener = listeners.pop().unwrap();
    let address = listener.address().unwrap().to_string();
    tokio::spawn(listener.run());
    (address, server)
}

async fn client(address: &str) -> Peer {
    Peer::new(TcpStream::connect(address).await.unwrap())
}

async fn accept(server: &TcpListener) -> Peer {
    Peer::new(server.accept().await.unwrap().0)
}

const UUID: [u8; 16] = [7; 16];
const THRESHOLD: u8 = 64;

/// The login of 1.21: name and UUID. The answer has no properties.
fn login() -> [Vec<u8>; 2] {
    [[&[0][..], &string("somebody"), &UUID].concat(), [&[2][..], &UUID, &string("somebody"), &[0]].concat()]
}

/// To the client nothing is compressed, whatever the server wants
#[tokio::test]
async fn compression_ends_here() {
    let (address, server) = start("1.21.4").await;
    let mut client = client(&address).await;
    client.send(&handshake(Version::V1_21, "gate\0more", 1, 2)).await;
    let [hello, finished] = login();
    client.send(&hello).await;

    let port = server.local_addr().unwrap().port();
    let mut server = accept(&server).await;
    server.expect(&handshake(Version::V1_21_4, "127.0.0.1\0more", port, 2)).await;
    server.expect(&hello).await;
    server.send(&[3, THRESHOLD]).await;
    (server.reads_compressed, server.writes_compressed) = (true, true);
    server.send(&finished).await;

    // 1.21 has one byte more, which 1.21.2 has taken away
    client.expect(&[&finished[..], &[1]].concat()).await;
    client.send(&[3]).await;
    server.expect(&[3]).await;
    // Configuration: a message of a plugin, long enough to be compressed on one side
    let message = [&[1][..], &string("a:b"), &[9; 500]].concat();
    server.send(&message).await;
    client.expect(&message).await;
    let answer = [&[2][..], &string("a:b"), &[8; 500]].concat();
    client.send(&answer).await;
    server.expect(&answer).await;
    drop(client);
    assert_eq!(server.next().await, None);
}

/// Since 26.4 it begins later, and in each direction on its own
#[tokio::test]
async fn options_of_26_4() {
    for version in [Version::V26_4, Version::V1_21_11] {
        let (address, server) = start("26.4.1").await;
        let mut client = client(&address).await;
        client.send(&handshake(version, "gate", 1, 2)).await;
        let [hello, finished] = login();
        client.send(&hello).await;

        let mut server = accept(&server).await;
        server.next().await.unwrap();
        server.expect(&hello).await;
        server.send(&[3, THRESHOLD]).await;
        server.send(&[&finished[..], &[1; 16], &[2]].concat()).await;
        server.writes_compressed = true;

        let finished = client.next().await.unwrap();
        // The client isn't told of it
        assert_eq!(finished.last(), Some(&if version == Version::V26_4 { 0 } else { *login()[1].last().unwrap() }), "{version}");
        client.send(&[3]).await;
        server.expect(&[3]).await;
        server.reads_compressed = true;
        let message = [&[1][..], &string("a:b"), &[9; 500]].concat();
        server.send(&message).await;
        client.expect(&message).await;
        let answer = [&[2][..], &string("a:b"), &[8; 500]].concat();
        client.send(&answer).await;
        assert_eq!(server.next().await.unwrap(), answer, "{version}");
    }
}

#[tokio::test]
async fn the_server_says_its_version() {
    let (address, server) = start("auto").await;
    for is_known in [false, true] {
        let mut client = client(&address).await;
        client.send(&handshake(Version::V1_20, "gate", 1, 2)).await;
        if !is_known {
            let mut asked = accept(&server).await;
            let own = server.local_addr().unwrap();
            asked.expect(&handshake(Version::V1_20, "127.0.0.1", own.port(), 1)).await;
            asked.expect(&[0]).await;
            asked.send(&[&[0][..], &string(r#"{"version":{"name":"Paper 1.8.8","protocol":47}}"#)].concat()).await;
        }
        let mut server = accept(&server).await;
        let packet = server.next().await.unwrap();
        assert_eq!(packet[..2], [0, 47]);
    }
}

/// Bytes go through as they are, also those that no packet begins with
#[tokio::test]
async fn the_same_version_is_left_alone() {
    let (address, server) = start("1.21.4").await;
    let mut client = client(&address).await;
    client.send(&handshake(Version::V1_21_4, "gate", 1, 2)).await;
    client.stream.write_all(&[0xFF; 5000]).await.unwrap();
    let mut server = accept(&server).await;
    server.next().await.unwrap();
    let mut bytes = [0; 5000];
    server.stream.read_exact(&mut bytes).await.unwrap();
    server.stream.write_all(&[0xFE; 3]).await.unwrap();
    assert_eq!(bytes, [0xFF; 5000]);
    let mut bytes = [0; 3];
    client.stream.read_exact(&mut bytes).await.unwrap();
    assert_eq!(bytes, [0xFE; 3]);
}

/// The client gets to know why it can't join
#[tokio::test]
async fn reasons() {
    let reason = async |client: &mut Peer| {
        let packet = client.next().await.unwrap();
        assert_eq!(packet[0], 0);
        assert_eq!(client.next().await, None);
        String::from_utf8_lossy(&packet[1..]).into_owned()
    };
    // Online mode
    let (address, server) = start("1.21.4").await;
    let mut asks = client(&address).await;
    asks.send(&handshake(Version::V1_21, "gate", 1, 2)).await;
    asks.send(&login()[0]).await;
    let mut server_side = accept(&server).await;
    server_side.send(&[&[1][..], &string(""), &[1, 1, 1, 1, 1]].concat()).await;
    assert!(reason(&mut asks).await.contains("online mode"));
    // Nobody knows this version
    let mut unknown = client(&address).await;
    unknown.send(&handshake(Version::from_number(1), "gate", 1, 2)).await;
    assert!(reason(&mut unknown).await.contains("not supported"));
    // Nonsense
    server_side = {
        let mut client = client(&address).await;
        client.send(&handshake(Version::V1_21, "gate", 1, 2)).await;
        let mut server = accept(&server).await;
        server.send(&[2, 1]).await;
        assert!(reason(&mut client).await.contains("can't be translated"));
        server
    };
    // The server is gone
    drop((server, server_side));
    let mut late = client(&address).await;
    late.send(&handshake(Version::V1_21, "gate", 1, 2)).await;
    assert!(reason(&mut late).await.contains("can't connect"));
}
