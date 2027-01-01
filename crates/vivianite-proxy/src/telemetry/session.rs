//! What the telemetry knows about one connection of a client
//!
//! Without telemetry this is an empty pointer.

use super::counts::{Count, Counting};
use super::settings::{Players, uuid};
use super::{Login, Telemetry, Way, name, place, random_bytes, unix_now};
use crate::frame::var_int;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, ready};
use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::TcpStream;
use vivianite::{Connection, Direction, Error, ErrorKind, ProtocolVersion, State};

/// Of so many packets of a connection, one is measured. Asking for the time twice and telling all others takes as long as the translation
/// of a small packet.
pub const SAMPLED: u32 = 16;
/// The most characters of a player's name in a record. The game allows 16.
const LONGEST_NAME: usize = 32;

macro_rules! names {
    ($(#[$about:meta])* $type:ident { $($(#[$what:meta])* $variant:ident = $name:literal,)* }) => {
        $(#[$about])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
        pub enum $type {
            $($(#[$what])* $variant),*
        }

        impl $type {
            #[allow(dead_code, reason = "not each of them needs it")]
            pub const ALL: [Self; [$($name),*].len()] = [$(Self::$variant),*];

            pub fn name(self) -> &'static str {
                match self {
                    $(Self::$variant => $name),*
                }
            }
        }
    };
}

names! {
    /// Why a connection ended. The texts that players see can have anything in them, so they are never sent.
    EndReason {
        /// The client, or the proxy in front of this program, has closed the connection or lost it
        ClientLeft = "client_left",
        /// It has sent what it must not send
        ClientError = "client_error",
        HandshakeTimedOut = "handshake_timed_out",
        UnsupportedVersion = "unsupported_version",
        /// Both versions are known, but there is no way between them
        NoRoute = "no_route",
        ServerUnreachable = "server_unreachable",
        /// It took longer to reach it than the config allows
        ServerTimedOut = "server_timed_out",
        /// It doesn't say its version, or one that isn't supported
        ServerVersionUnknown = "server_version_unknown",
        /// It wants to check the account of the player itself
        ServerOnlineMode = "server_online_mode",
        /// It has told the client why it has to go
        KickedByServer = "kicked_by_server",
        /// It has closed the connection without a word
        ServerClosed = "server_closed",
        /// It has sent what can't be read
        ServerError = "server_error",
        /// It sends the player to another server, which the client can't do
        Transferred = "transferred",
        /// A packet can't be translated
        TranslationFailed = "translation_failed",
        /// A step between the versions ends the connection, as ViaVersion does
        TranslationRefused = "translation_refused",
        Shutdown = "shutdown",
        InternalError = "internal_error",
    }
}

names! {
    /// The steps of a login, one after the other
    LoginStep {
        /// Until the first packet of the client is there
        Handshake = "handshake",
        /// Until the version of the server is known
        ServerVersion = "server_version",
        /// Until there is a connection to it
        ServerDial = "server_dial",
        Login = "login",
        /// Only between versions since 1.20.2
        Configuration = "configuration",
        /// Until the first packet of the game is there
        Play = "play",
    }
}

/// When each step of a login was over, after its begin
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Steps {
    ends: [Option<Duration>; LoginStep::ALL.len()],
    /// The server is in the game, also if there was no configuration
    plays: bool,
}

impl Steps {
    /// When each step that is over began and ended
    pub fn done(&self) -> impl Iterator<Item = (LoginStep, Duration, Duration)> + '_ {
        let mut start = Duration::ZERO;
        LoginStep::ALL.into_iter().zip(self.ends).filter_map(move |(step, end)| {
            let end = end?.max(start);
            Some((step, std::mem::replace(&mut start, end), end))
        })
    }

    /// The step after the last one that is over
    pub fn current(&self) -> LoginStep {
        if self.plays {
            return LoginStep::Play;
        }
        let last = self.ends.iter().rposition(Option::is_some).map_or(0, |it| it + 1);
        LoginStep::ALL.get(last).copied().unwrap_or(LoginStep::Play)
    }
}

/// What a client has come for
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Purpose {
    /// It hasn't said it
    #[default]
    Unknown,
    /// It only looked whether somebody is there, or how many players are
    Look,
    Login,
}

/// A packet that couldn't be translated. All of it are constants or numbers of the protocol.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fault {
    pub direction: &'static str,
    pub step: &'static str,
    pub kind: &'static str,
    pub packet: Option<(State, i32)>,
}

impl Fault {
    fn of(direction: Direction, error: &Error) -> Self {
        let kind = match error.kind() {
            ErrorKind::Nbt(_) | ErrorKind::Malformed(_) => "malformed",
            ErrorKind::Limit(_) => "limit",
            ErrorKind::WrongType { .. } => "wrong_type",
            ErrorKind::NoSuchValue { .. } => "no_such_value",
            ErrorKind::NotPorted(_) => "not_ported",
            ErrorKind::NoPath => "no_path",
            _ => "other",
        };
        Self { direction: name(direction), step: error.step().unwrap_or("none"), kind, packet: error.packet() }
    }
}

/// What changes only a few times
#[derive(Default)]
pub struct Facts {
    pub purpose: Purpose,
    pub client: Option<&'static str>,
    pub server: Option<&'static str>,
    pub steps: Steps,
    pub has_joined: bool,
    pub reason: Option<EndReason>,
    pub fault: Option<Fault>,
    pub player: Option<(&'static str, String)>,
}

/// A connection, if there is telemetry
pub struct Watched {
    telemetry: Arc<Telemetry>,
    pub id: u64,
    pub backend: Arc<str>,
    started: Instant,
    /// In nanoseconds since 1970
    started_at: u64,
    /// Connects the login and the end of the session
    trace: [u8; 16],
    pub counts: Counting,
    facts: Mutex<Facts>,
}

const UNKNOWN: &str = "unknown";

impl Watched {
    pub fn new(telemetry: Arc<Telemetry>, id: u64, backend: Arc<str>) -> Self {
        let (started, started_at, trace) = (Instant::now(), unix_now(), random_bytes());
        Self { telemetry, id, backend, started, started_at, trace, counts: Counting::default(), facts: Mutex::default() }
    }

    pub fn facts(&self) -> MutexGuard<'_, Facts> {
        self.facts.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn login(&self, facts: &Facts, failed: Option<EndReason>) -> Login {
        let (client, server) = (facts.client.unwrap_or(UNKNOWN), facts.server.unwrap_or(UNKNOWN));
        let way = Way { backend: Arc::clone(&self.backend), client, server };
        Login { trace: self.trace, started_at: self.started_at, length: self.started.elapsed(), steps: facts.steps, way, failed }
    }

    fn reached(&self, facts: &mut Facts, step: LoginStep) {
        if let Some(it) = facts.steps.ends.get_mut(step as usize) {
            it.get_or_insert(self.started.elapsed());
        }
    }

    fn ends_because(&self, reason: EndReason) {
        self.facts().reason.get_or_insert(reason);
    }

    /// The program ends, so whoever is still there has to go
    pub fn shut_down(&self) {
        self.ends_because(EndReason::Shutdown);
        self.telemetry.finish(self);
    }

    fn joined(&self, last: LoginStep) {
        let mut facts = self.facts();
        self.reached(&mut facts, last);
        if facts.purpose == Purpose::Login && !std::mem::replace(&mut facts.has_joined, true) {
            self.telemetry.joined(self, &facts);
        }
    }
}

/// What the program tells about a connection. It counts as ended when this is dropped.
pub(crate) struct Session(Option<Arc<Watched>>);

impl Drop for Session {
    fn drop(&mut self) {
        if let Some(it) = &self.0 {
            it.telemetry.finish(it);
        }
    }
}

impl Session {
    pub fn new(telemetry: Option<&(Arc<Telemetry>, Arc<str>)>) -> Self {
        Self(telemetry.map(|(it, backend)| it.watch(backend)))
    }

    /// The client has said what it wants
    pub fn greeted(&self, version: ProtocolVersion, is_login: bool) {
        let Some(watched) = &self.0 else { return };
        let mut facts = watched.facts();
        watched.reached(&mut facts, LoginStep::Handshake);
        facts.client = version.name();
        facts.purpose = if is_login { Purpose::Login } else { Purpose::Look };
        drop(facts);
        if is_login {
            watched.telemetry.state().joining += 1;
        }
    }

    /// The client has gone without a word
    pub fn only_looked(&self) {
        if let Some(it) = &self.0 {
            it.facts().purpose = Purpose::Look;
        }
    }

    pub fn has_version(&self, server: ProtocolVersion) {
        if let Some(it) = &self.0 {
            it.facts().server = server.name();
        }
        self.reached(LoginStep::ServerVersion);
    }

    pub fn reached(&self, step: LoginStep) {
        if let Some(it) = &self.0 {
            it.reached(&mut it.facts(), step);
        }
    }

    /// Both have the same version, so nobody reads what they say. That there is a server is all that can be known.
    pub fn is_unread(&self) {
        if let Some(it) = &self.0 {
            it.joined(LoginStep::ServerDial);
        }
    }

    /// Only the first reason counts, as it causes the others
    pub fn ends_because(&self, reason: EndReason) {
        if let Some(it) = &self.0 {
            it.ends_because(reason);
        }
    }

    pub fn client_received(&self, bytes: usize) {
        self.count(Count::ClientReceived, bytes);
    }

    pub fn client_sent(&self, bytes: usize) {
        self.count(Count::ClientSent, bytes);
    }

    pub fn unread_sent(&self, bytes: usize) {
        self.count(Count::UnreadSent, bytes);
    }

    fn count(&self, count: Count, more: usize) {
        if let Some(it) = &self.0 {
            it.counts.add(count, more);
        }
    }

    pub fn meter(&self) -> Meter {
        let watched = self.0.clone();
        Meter(watched.map(|watched| Box::new(Measuring { watched, packets: 0, state: None, kick: None, has_joined: false })))
    }

    /// Both sides of a connection that nobody reads
    pub fn counted<'a>(&'a self, client: &'a mut TcpStream, server: &'a mut TcpStream) -> [Counted<'a>; 2] {
        let of = |stream, end, counts| Counted { stream, session: self, end, counts };
        [of(client, EndReason::ClientLeft, None), of(server, EndReason::ServerClosed, Some([Count::UnreadReceived, Count::UnreadSent]))]
    }
}

/// Counts for a connection whose packets are translated
pub(crate) struct Meter(Option<Box<Measuring>>);

struct Measuring {
    watched: Arc<Watched>,
    packets: u32,
    /// Of the packets from the server
    state: Option<State>,
    /// The number of the packet that ends the connection, as the client knows it in this state
    kick: Option<u8>,
    has_joined: bool,
}

/// So long a packet is with its length in front
fn framed(length: usize) -> usize {
    length + 1 + usize::from(length > 0x7F) + usize::from(length > 0x3FFF)
}

impl Meter {
    fn count(&self, count: Count, more: usize) {
        if let Some(it) = &self.0 {
            it.watched.counts.add(count, more);
        }
    }

    pub fn read(&self, direction: Direction, bytes: usize) {
        self.count(if direction == Direction::Clientbound { Count::ServerReceived } else { Count::ClientReceived }, bytes);
    }

    pub fn written(&self, direction: Direction, bytes: usize) {
        self.count(if direction == Direction::Clientbound { Count::ClientSent } else { Count::ServerSent }, bytes);
    }

    pub fn client_packet(&self) {
        self.count(Count::ClientReceivedPackets, 1);
    }

    /// A packet of the server, before it is translated
    pub fn server_packet(&mut self, packet: &[u8], connection: &Connection) {
        let Some(it) = &mut self.0 else { return };
        it.watched.counts.add(Count::ServerReceivedPackets, 1);
        it.watched.counts.add(Count::ServerReceivedUncompressed, framed(packet.len()));
        let state = connection.state(Direction::Clientbound);
        if it.state != Some(state) {
            it.state = Some(state);
            it.kick = connection.disconnect("").and_then(|it| it.first().copied());
            match state {
                State::Configuration => it.watched.reached(&mut it.watched.facts(), LoginStep::Login),
                State::Play => {
                    let mut facts = it.watched.facts();
                    facts.steps.plays = true;
                    let is_configured = facts.steps.ends.get(LoginStep::Login as usize).is_some_and(Option::is_some);
                    it.watched.reached(&mut facts, if is_configured { LoginStep::Configuration } else { LoginStep::Login });
                }
                _ => {}
            }
        }
        if state == State::Login
            && it.watched.telemetry.settings.players != Players::Unnamed
            && let Some(player) = player(packet, connection.route().server(), it.watched.telemetry.settings.players)
        {
            it.watched.facts().player = Some(player);
        }
    }

    /// The server has sent a packet of the game, and it could be translated
    pub fn plays(&mut self) {
        if let Some(it) = &mut self.0
            && !it.has_joined
            && it.state == Some(State::Play)
        {
            it.has_joined = true;
            it.watched.joined(LoginStep::Play);
        }
    }

    pub fn to_client(&self, packet: &[u8]) {
        let Some(it) = &self.0 else { return };
        it.watched.counts.add(Count::ClientSentPackets, 1);
        if it.kick.is_some() && packet.first().copied() == it.kick {
            it.watched.ends_because(EndReason::KickedByServer);
        }
    }

    pub fn to_server(&self, packet: &[u8]) {
        let Some(it) = &self.0 else { return };
        it.watched.counts.add(Count::ServerSentPackets, 1);
        it.watched.counts.add(Count::ServerSentUncompressed, framed(packet.len()));
    }

    /// When the translation of a packet begins, if it is one of those that are measured
    pub fn start(&mut self) -> Option<Instant> {
        let it = self.0.as_mut()?;
        it.packets = it.packets.wrapping_add(1);
        (it.packets % SAMPLED == 1).then(Instant::now)
    }

    pub fn stop(&self, direction: Direction, started: Option<Instant>) {
        if let (Some(it), Some(started)) = (&self.0, started)
            && let Some(histogram) = it.watched.telemetry.translations.get(place(direction))
        {
            histogram.add(started.elapsed());
        }
    }

    pub fn fails(&self, direction: Direction, error: &Error) {
        let Some(it) = &self.0 else { return };
        let fault = Fault::of(direction, error);
        *it.watched.telemetry.state().faults.entry((fault.direction, fault.step, fault.kind)).or_default() += 1;
        it.watched.facts().fault.get_or_insert(fault);
    }

    pub fn ends_because(&self, reason: EndReason) {
        if let Some(it) = &self.0 {
            it.watched.ends_because(reason);
        }
    }
}

/// Who the server says that the player is, in the packet that ends the login. Behind a proxy the client only says what the proxy told it.
fn player(packet: &[u8], server: ProtocolVersion, wanted: Players) -> Option<(&'static str, String)> {
    const FINISHED: u8 = 2;
    let text = |bytes: &mut &[u8]| {
        let (length, head) = var_int(bytes, 5).ok()??;
        let (text, rest) = bytes.get(head..)?.split_at_checked(usize::try_from(length).ok()?)?;
        *bytes = rest;
        str::from_utf8(text).ok().map(str::to_owned)
    };
    let mut rest = packet.strip_prefix(&[FINISHED])?;
    let id = if server >= ProtocolVersion::V1_16 {
        let (number, after) = rest.split_first_chunk()?;
        rest = after;
        u128::from_be_bytes(*number)
    } else {
        // Written with lines between its parts
        u128::from_str_radix(&text(&mut rest)?.replace('-', ""), 16).ok()?
    };
    match wanted {
        Players::Unnamed => None,
        Players::Uuid => Some(("vivianite.player.uuid", uuid(id))),
        Players::Name => Some(("vivianite.player.name", text(&mut rest)?.chars().take(LONGEST_NAME).collect())),
    }
}

/// One side of a connection that nobody reads. It counts what goes through, and sees who ends it.
pub(crate) struct Counted<'a> {
    stream: &'a mut TcpStream,
    session: &'a Session,
    end: EndReason,
    /// What is read and written
    counts: Option<[Count; 2]>,
}

impl Counted<'_> {
    fn count(&self, count: impl Fn([Count; 2]) -> Count, bytes: usize) {
        if let Some(counts) = self.counts {
            self.session.count(count(counts), bytes);
        }
    }
}

impl AsyncRead for Counted<'_> {
    fn poll_read(mut self: Pin<&mut Self>, context: &mut Context<'_>, buffer: &mut ReadBuf<'_>) -> Poll<std::io::Result<()>> {
        let before = buffer.filled().len();
        let result = ready!(Pin::new(&mut *self.stream).poll_read(context, buffer));
        let count = buffer.filled().len() - before;
        self.count(|[it, _]| it, count);
        if result.is_err() || count == 0 && buffer.remaining() > 0 {
            self.session.ends_because(self.end);
        }
        Poll::Ready(result)
    }
}

impl AsyncWrite for Counted<'_> {
    fn poll_write(mut self: Pin<&mut Self>, context: &mut Context<'_>, bytes: &[u8]) -> Poll<std::io::Result<usize>> {
        let result = ready!(Pin::new(&mut *self.stream).poll_write(context, bytes));
        match result {
            Ok(count) => self.count(|[_, it]| it, count),
            Err(_) => self.session.ends_because(self.end),
        }
        Poll::Ready(result)
    }

    fn poll_flush(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut *self.stream).poll_flush(context)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut *self.stream).poll_shutdown(context)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_reason_has_a_name_of_its_own() {
        let mut names: Vec<_> = EndReason::ALL.map(EndReason::name).into();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), EndReason::ALL.len());
    }

    #[test]
    fn a_login_without_configuration_has_five_steps() {
        let seconds = Duration::from_secs;
        let mut steps = Steps::default();
        assert_eq!(steps.current(), LoginStep::Handshake);
        for (step, at) in [(LoginStep::Handshake, 1), (LoginStep::ServerVersion, 1), (LoginStep::ServerDial, 3), (LoginStep::Login, 4)] {
            steps.ends[step as usize] = Some(seconds(at));
        }
        assert_eq!(steps.current(), LoginStep::Configuration);
        steps.plays = true;
        assert_eq!(steps.current(), LoginStep::Play);
        steps.ends[LoginStep::Play as usize] = Some(seconds(9));
        let lengths: Vec<_> = steps.done().map(|(step, start, end)| (step.name(), (end - start).as_secs())).collect();
        assert_eq!(lengths, [("handshake", 1), ("server_version", 0), ("server_dial", 2), ("login", 1), ("play", 5)]);
        assert_eq!(steps.current(), LoginStep::Play);
    }

    #[test]
    fn a_length_has_up_to_three_bytes() {
        assert_eq!([0, 127, 128, 16383, 16384].map(framed), [1, 128, 130, 16385, 16387]);
    }

    #[test]
    fn who_the_server_says_it_is() {
        let new = [&[2][..], &[0xAB; 16], &[3], b"Bob", &[0]].concat();
        let old = [&[2, 36][..], b"abababab-abab-abab-abab-abababababab", &[3], b"Bob"].concat();
        for (packet, server) in [(&new, ProtocolVersion::V1_21), (&new, ProtocolVersion::V1_16), (&old, ProtocolVersion::V1_8)] {
            let read = |wanted| player(packet, server, wanted);
            assert_eq!(read(Players::Uuid), Some(("vivianite.player.uuid", "abababab-abab-abab-abab-abababababab".into())));
            assert_eq!(read(Players::Name), Some(("vivianite.player.name", "Bob".into())));
            assert_eq!(read(Players::Unnamed), None);
            for end in 0..packet.len() - 1 {
                let _ = player(&packet[..end], server, Players::Name);
            }
        }
        assert_eq!(player(&[3, 1], ProtocolVersion::V1_21, Players::Name), None);
        let long = [&[2][..], &[0; 16], &[100], &[b'a'; 100]].concat();
        assert_eq!(player(&long, ProtocolVersion::V1_21, Players::Name).unwrap().1.len(), LONGEST_NAME);
    }
}
