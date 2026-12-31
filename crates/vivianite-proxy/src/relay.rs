//! One connection of a client to a server: reads packets on both sides, has them translated, and writes them on the other one

use crate::frame::{Broken, next, pack, unpack};
use crate::record::Record;
use bytes::BytesMut;
use std::time::Duration;
use tokio::net::TcpStream;
use tokio::time::{Instant, MissedTickBehavior, interval, sleep_until};
use vivianite::{Connection, Direction, Options, Output, ProtocolVersion, State, Verdict};

/// While so much waits to be written to one side, nothing more is read from the other one
const FULL: usize = 1 << 18;
const READ: usize = 1 << 14;
/// So long the last packets have to get to a client that is told to go
const FAREWELL: Duration = Duration::from_secs(5);
const TICK: Duration = Duration::from_millis(50);

/// The packets of the login that are about the connection itself. They have the same numbers in all versions.
mod login {
    pub const KEY: u8 = 1;
    pub const FINISHED: u8 = 2;
    pub const SETUP_COMPRESSION: u8 = 3;
    pub const APPLY_OPTIONS: u8 = 6;
    pub const ACKNOWLEDGED: u8 = 3;
    pub const OPTIONS_APPLIED: u8 = 5;
}

/// A socket with what has come from it and what still has to go
pub struct Side {
    stream: TcpStream,
    pub read: BytesMut,
    write: BytesMut,
}

impl Side {
    pub fn new(stream: TcpStream) -> Self {
        Self { stream, read: BytesMut::new(), write: BytesMut::new() }
    }

    pub fn into_stream(self) -> TcpStream {
        self.stream
    }

    /// `false` at the end
    pub async fn fill(&mut self) -> std::io::Result<bool> {
        fill(&self.stream, &mut self.read).await
    }
}

/// While it waits it has no memory if nothing of a packet is there
async fn fill(stream: &TcpStream, read: &mut BytesMut) -> std::io::Result<bool> {
    if read.is_empty() {
        *read = BytesMut::new();
    }
    loop {
        stream.readable().await?;
        read.reserve(READ);
        match stream.try_read_buf(read) {
            Ok(count) => return Ok(count > 0),
            Err(it) if it.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(it) => return Err(it),
        }
    }
}

async fn drain(stream: &TcpStream, write: &mut BytesMut) -> std::io::Result<()> {
    loop {
        stream.writable().await?;
        match stream.try_write(write) {
            Ok(count) => {
                bytes::Buf::advance(write, count);
                if write.is_empty() {
                    *write = BytesMut::new();
                }
                return Ok(());
            }
            Err(it) if it.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(it) => return Err(it),
        }
    }
}

/// Why a connection ended that hasn't just been closed
#[derive(Debug)]
pub enum End {
    Broken(&'static str, Broken),
    Translation(vivianite::Error),
    Refused(String),
}

impl std::fmt::Display for End {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Broken(who, it) => write!(f, "{who} has sent {it}"),
            Self::Translation(it) => write!(f, "a packet can't be translated: {it}"),
            Self::Refused(it) => f.write_str(it),
        }
    }
}

pub struct Relay {
    connection: Connection,
    client: Side,
    server: Side,
    /// Since when what comes from the server says whether it is compressed, and what goes to it. The way to the client isn't
    /// compressed: it is on this machine.
    is_compressed: bool,
    threshold: Option<usize>,
    /// Between versions since 26.4 the server says this first and switches it on later
    pending: Option<usize>,
    waits_for_client: bool,
    packet: Vec<u8>,
    output: Vec<Output>,
    record: Option<Record>,
}

impl Relay {
    pub fn new(connection: Connection, client: Side, server: Side, record: Option<Record>) -> Self {
        Self {
            connection,
            client,
            server,
            is_compressed: false,
            threshold: None,
            pending: None,
            waits_for_client: false,
            packet: Vec::new(),
            output: Vec::new(),
            record,
        }
    }

    /// Until one side closes the connection. `handshake` is the first packet.
    pub async fn run(mut self, handshake: Vec<u8>) -> Result<(), End> {
        let result = match self.client_sent(handshake) {
            Ok(()) => self.relay().await,
            result => result,
        };
        if let Err(end) = &result
            && let Some(packet) = self.connection.disconnect(&format!("Vivianite: {end}"))
        {
            // It can't be too large
            let _ = pack(&packet, None, &mut self.client.write);
        }
        self.say_farewell().await;
        result
    }

    async fn relay(&mut self) -> Result<(), End> {
        let mut ticks = interval(TICK);
        ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            while self.server.write.len() < FULL
                && let Some(frame) = next(&mut self.client.read).map_err(|it| End::Broken("the client", it))?
            {
                self.client_sent(frame.to_vec())?;
            }
            while self.client.write.len() < FULL
                && let Some(frame) = next(&mut self.server.read).map_err(|it| End::Broken("the server", it))?
            {
                self.server_sent(&frame)?;
            }
            let (client, server) = (&mut self.client, &mut self.server);
            let is_open = tokio::select! {
                it = fill(&client.stream, &mut client.read), if server.write.len() < FULL => it,
                it = fill(&server.stream, &mut server.read), if client.write.len() < FULL => it,
                it = drain(&client.stream, &mut client.write), if !client.write.is_empty() => it.map(|()| true),
                it = drain(&server.stream, &mut server.write), if !server.write.is_empty() => it.map(|()| true),
                _ = ticks.tick(), if self.connection.has_ticks() => {
                    self.record("tick", &[0, 1]);
                    self.connection.tick(&mut self.output).map_err(End::Translation)?;
                    self.send_output()?;
                    Ok(true)
                }
            };
            if !is_open.unwrap_or(false) {
                return Ok(());
            }
        }
    }

    /// What is left goes out, in particular why the connection ends
    async fn say_farewell(&mut self) {
        let until = Instant::now() + FAREWELL;
        loop {
            let (client, server) = (&mut self.client, &mut self.server);
            let result = tokio::select! {
                it = drain(&client.stream, &mut client.write), if !client.write.is_empty() => it,
                it = drain(&server.stream, &mut server.write), if !server.write.is_empty() => it,
                () = sleep_until(until), if !client.write.is_empty() || !server.write.is_empty() => return,
                else => return,
            };
            if result.is_err() {
                // The other side can still be there
                if client.write.is_empty() || server.write.is_empty() {
                    return;
                }
                server.write.clear();
            }
        }
    }

    fn client_sent(&mut self, mut packet: Vec<u8>) -> Result<(), End> {
        let is_acknowledged = self.waits_for_client
            && self.connection.state(Direction::Serverbound) == State::Login
            && packet.first() == Some(&login::ACKNOWLEDGED);
        self.record("to-server", &packet);
        let verdict = self.connection.serverbound(&mut packet, &mut self.output).map_err(End::Translation)?;
        self.send_output()?;
        if verdict == Verdict::Pass {
            self.send_server(&packet)?;
        }
        if is_acknowledged {
            self.threshold = self.pending;
            self.waits_for_client = false;
        }
        Ok(())
    }

    fn server_sent(&mut self, frame: &[u8]) -> Result<(), End> {
        let mut packet = std::mem::take(&mut self.packet);
        unpack(frame, self.is_compressed, &mut packet).map_err(|it| End::Broken("the server", it))?;
        if self.connection.state(Direction::Clientbound) != State::Login || !self.is_about_connection(&mut packet)? {
            self.record("to-client", &packet);
            let verdict = self.connection.clientbound(&mut packet, &mut self.output).map_err(End::Translation)?;
            self.send_output()?;
            if verdict == Verdict::Pass {
                self.send_client(&packet)?;
            }
        }
        if packet.capacity() <= READ {
            self.packet = packet;
        }
        Ok(())
    }

    fn record(&mut self, what: &str, packet: &[u8]) {
        if let Some(record) = &mut self.record
            && let Err(it) = record.write(what, packet)
        {
            eprintln!("WARN the record ends here: {it}");
            self.record = None;
        }
    }

    /// Whether a packet of the login was only for us. Encryption and compression are between the server and this program.
    // Partly from: ViaProxy/src/main/java/net/raphimc/viaproxy/proxy/packethandler/CompressionPacketHandler.java
    // Partly from: ViaProxy/src/main/java/net/raphimc/viaproxy/proxy/packethandler/LoginPacketHandler.java
    fn is_about_connection(&mut self, packet: &mut [u8]) -> Result<bool, End> {
        const CUT: End = End::Broken("the server", Broken("a packet that is cut"));
        let Some((&id, body)) = packet.split_first() else { return Err(CUT) };
        let route = self.connection.route();
        let since_26_4 = [route.client(), route.server()].map(|it| it >= ProtocolVersion::V26_4);
        match (id, since_26_4) {
            (login::KEY, _) => Err(End::Refused(
                "the server wants to check the account of the player itself. Gate has already done that: switch online mode off there, \
                 and forward players to it"
                    .into(),
            )),
            // Before 26.4 it is switched on at once
            (login::SETUP_COMPRESSION, [_, false]) => {
                self.set_threshold(body)?;
                self.is_compressed = self.pending.is_some();
                self.threshold = self.pending;
                Ok(true)
            }
            // Of these the library takes care if the client is older
            (login::SETUP_COMPRESSION, [true, true]) => {
                self.set_threshold(body)?;
                Ok(true)
            }
            (login::APPLY_OPTIONS, [true, true]) => {
                let options = body.first().copied().ok_or(CUT)?.cast_signed();
                self.check(options)?;
                self.is_compressed = self.pending.is_some();
                self.send_server(&[login::OPTIONS_APPLIED])?;
                self.threshold = self.pending;
                Ok(true)
            }
            (login::FINISHED, [true, true]) => {
                // The last byte. The client gets none of them, as there is nothing to switch on for it.
                let options = packet.last_mut().map(std::mem::take).ok_or(CUT)?.cast_signed();
                self.check(options)?;
                self.waits_for_client = options & Options::COMPRESSION != 0;
                self.is_compressed |= self.waits_for_client;
                Ok(false)
            }
            _ => Ok(false),
        }
    }

    fn set_threshold(&mut self, body: &[u8]) -> Result<(), End> {
        let wrong = Broken("a threshold for compression that isn't one");
        let threshold = crate::frame::var_int(body, 5).ok().flatten().ok_or(End::Broken("the server", wrong))?.0;
        self.pending = usize::try_from(threshold).ok();
        Ok(())
    }

    /// Of the two options only compression can be there, as encryption begins with a key
    fn check(&self, options: i8) -> Result<(), End> {
        if options & Options::ENCRYPTION != 0 || options & Options::COMPRESSION != 0 && self.pending.is_none() {
            return Err(End::Broken("the server", Broken("options for the connection that don't belong there")));
        }
        Ok(())
    }

    /// What belongs in front of the packet that is translated right now
    fn send_output(&mut self) -> Result<(), End> {
        for output in std::mem::take(&mut self.output) {
            match output {
                Output::ToClient(packet) => self.send_client(&packet)?,
                Output::ToServer(packet) => self.send_server(&packet)?,
                Output::ReadFromServer(options) => {
                    self.pending = usize::try_from(options.compression_threshold).ok();
                    // A server of 1.8 can also switch it off again
                    let is_on = options.bits & Options::COMPRESSION != 0;
                    self.is_compressed = if is_on { self.pending.is_some() } else { self.is_compressed };
                    if options.bits & Options::ENCRYPTION != 0 {
                        self.check(options.bits)?;
                    }
                }
                Output::WriteToServer(options) if options.bits & Options::COMPRESSION != 0 => {
                    self.threshold = usize::try_from(options.compression_threshold).ok();
                }
                Output::WriteToServer(_) => {}
                Output::ExchangeKeys(_) => return Err(End::Refused("the server wants to encrypt the connection".into())),
                Output::Disconnect(reason) => return Err(End::Refused(reason)),
                Output::Transfer { host, port } => {
                    return Err(End::Refused(format!("the server sends you on to {host}:{port}. Your version can't go there by itself")));
                }
            }
        }
        Ok(())
    }

    fn send_client(&mut self, packet: &[u8]) -> Result<(), End> {
        pack(packet, None, &mut self.client.write).map_err(|it| End::Broken("the server", it))
    }

    fn send_server(&mut self, packet: &[u8]) -> Result<(), End> {
        pack(packet, self.threshold, &mut self.server.write).map_err(|it| End::Broken("the client", it))
    }
}
