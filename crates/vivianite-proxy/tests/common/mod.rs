//! What the tests of whole connections share
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)]

pub mod collector;

use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use std::io::{Read, Write};
use std::net::SocketAddr;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use vivianite::ProtocolVersion as Version;
use vivianite_proxy::config::Config;
use vivianite_proxy::telemetry::Running;

/// One end of a connection, written without the code that is tested here
pub struct Peer {
    pub stream: TcpStream,
    /// What it reads, and what it writes
    pub reads_compressed: bool,
    pub writes_compressed: bool,
    /// How many bytes
    pub received: usize,
    pub sent: usize,
}

pub fn var_int(mut number: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    while number > 0x7F {
        bytes.push(number as u8 | 0x80);
        number >>= 7;
    }
    bytes.push(number as u8);
    bytes
}

pub fn string(text: &str) -> Vec<u8> {
    [var_int(text.len() as u32), text.into()].concat()
}

pub fn handshake(version: Version, address: &str, port: u16, intent: u8) -> Vec<u8> {
    [&[0][..], &var_int(version.number() as u32), &string(address), &port.to_be_bytes(), &[intent]].concat()
}

impl Peer {
    pub fn new(stream: TcpStream) -> Self {
        Self { stream, reads_compressed: false, writes_compressed: false, received: 0, sent: 0 }
    }

    pub async fn number(&mut self) -> std::io::Result<u32> {
        let mut number = 0;
        for shift in (0..).step_by(7) {
            let byte = self.stream.read_u8().await?;
            self.received += 1;
            number |= u32::from(byte & 0x7F) << shift;
            if byte & 0x80 == 0 {
                break;
            }
        }
        Ok(number)
    }

    /// `None` at the end
    pub async fn next(&mut self) -> Option<Vec<u8>> {
        let length = self.number().await.ok()?;
        let mut frame = vec![0; length as usize];
        self.stream.read_exact(&mut frame).await.unwrap();
        self.received += frame.len();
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

    pub async fn expect(&mut self, packet: &[u8]) {
        assert_eq!(self.next().await.unwrap(), packet);
    }

    pub async fn send(&mut self, packet: &[u8]) {
        let mut frame = Vec::new();
        if self.writes_compressed {
            frame.extend(var_int(packet.len() as u32));
            let mut encoder = ZlibEncoder::new(frame, flate2::Compression::fast());
            encoder.write_all(packet).unwrap();
            frame = encoder.finish().unwrap();
        } else {
            frame.extend(packet);
        }
        let bytes = [var_int(frame.len() as u32), frame].concat();
        self.stream.write_all(&bytes).await.unwrap();
        self.sent += bytes.len();
    }
}

/// The address of the program, which goes to a server that this gives too
pub async fn start(version: &str) -> (String, TcpListener) {
    start_with(version, None).await
}

pub async fn start_with(version: &str, telemetry: Option<&Running>) -> (String, TcpListener) {
    let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
    (start_before(server.local_addr().unwrap(), version, telemetry).await, server)
}

/// The address of the program, which goes to this server
pub async fn start_before(server: SocketAddr, version: &str, telemetry: Option<&Running>) -> String {
    let config = format!(r#"{{"backends":[{{"name":"lobby","address":"{server}","version":"{version}"}}]}}"#);
    let config = Config::parse(&config).unwrap();
    let mut listeners = vivianite_proxy::listen(config, telemetry.map(Running::telemetry)).await.unwrap();
    let listener = listeners.pop().unwrap();
    let address = listener.address().unwrap().to_string();
    tokio::spawn(listener.run());
    address
}

pub async fn client(address: &str) -> Peer {
    Peer::new(TcpStream::connect(address).await.unwrap())
}

pub async fn accept(server: &TcpListener) -> Peer {
    Peer::new(server.accept().await.unwrap().0)
}

pub const UUID: [u8; 16] = [7; 16];
pub const THRESHOLD: u8 = 64;

/// The login of 1.21: name and UUID. The answer has no properties.
pub fn login() -> [Vec<u8>; 2] {
    [[&[0][..], &string("somebody"), &UUID].concat(), [&[2][..], &UUID, &string("somebody"), &[0]].concat()]
}
