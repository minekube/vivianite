//! Stands between Gate and servers of other versions: a port on this machine for each server, whose clients can have any version.
//!
//! It is started like vialite and with the same file, so Gate can use it in place of that.

pub mod arguments;
pub mod config;
mod dial;
mod frame;
mod handshake;
mod record;
mod relay;
mod server;
pub mod telemetry;

use crate::config::{Config, Deadlines};
use crate::handshake::{Handshake, login_disconnect};
use crate::record::Record;
use crate::relay::{Relay, Side};
use crate::server::Server;
use crate::telemetry::{EndReason, LoginStep, Session, Telemetry};
use std::collections::HashMap;
use std::hash::{BuildHasher, RandomState};
use std::net::SocketAddr;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncWriteExt, copy_bidirectional_with_sizes};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::timeout;
use vivianite::{Connection, ProtocolVersion, Route, Settings};

/// A server with the port that leads to it
pub struct Listener {
    listener: TcpListener,
    server: Arc<Server>,
    deadlines: Deadlines,
    record: Option<Arc<Path>>,
    /// The name of the server for it
    telemetry: Option<(Arc<Telemetry>, Arc<str>)>,
}

/// Why a connection ends, for whoever reads the log, and for the telemetry
#[derive(Debug)]
pub(crate) struct Failure {
    reason: EndReason,
    text: String,
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text)
    }
}

pub(crate) fn failure<E: std::fmt::Display>(reason: EndReason) -> impl Fn(E) -> Failure {
    move |it| Failure { reason, text: it.to_string() }
}

/// Opens all ports. They take connections from here on, which are served by `run`.
pub async fn listen(config: Config, telemetry: Option<Arc<Telemetry>>) -> Result<Vec<Listener>, String> {
    let mut listeners = Vec::new();
    let record = config.record.map(Arc::from);
    for backend in config.backends {
        let listener = TcpListener::bind(&backend.bind).await.map_err(|it| format!("can't listen on {}: {it}", backend.bind))?;
        let telemetry = telemetry.clone().map(|it| (it, Arc::from(&*backend.name)));
        let (server, deadlines, record) = (Arc::new(Server::new(backend)), config.deadlines, record.clone());
        listeners.push(Listener { listener, server, deadlines, record, telemetry });
    }
    Ok(listeners)
}

impl Listener {
    pub fn address(&self) -> std::io::Result<SocketAddr> {
        self.listener.local_addr()
    }

    pub fn name(&self) -> &str {
        &self.server.backend.name
    }

    /// Never ends
    pub async fn run(self) {
        loop {
            match self.listener.accept().await {
                Ok((client, _)) => {
                    let (server, deadlines, record) = (Arc::clone(&self.server), self.deadlines, self.record.clone());
                    let session = Session::new(self.telemetry.as_ref());
                    tokio::spawn(async move {
                        if let Err(failure) = serve(client, &server, deadlines, record.as_deref(), &session).await {
                            session.ends_because(failure.reason);
                            eprintln!("WARN backend {:?}: {failure}", server.backend.name);
                        }
                    });
                }
                Err(it) => {
                    // Too many open files: others have to end first
                    eprintln!("ERROR backend {:?}: can't take a connection: {it}", self.server.backend.name);
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            }
        }
    }
}

async fn within<T>(
    deadline: Option<Duration>,
    (what, reason): (&str, EndReason),
    task: impl Future<Output = Result<T, Failure>>,
) -> Result<T, Failure> {
    match deadline {
        Some(it) => {
            let late = |_| Err(Failure { reason, text: format!("{what} takes longer than {it:?}") });
            timeout(it, task).await.unwrap_or_else(late)
        }
        None => task.await,
    }
}

async fn serve(client: TcpStream, server: &Server, deadlines: Deadlines, record: Option<&Path>, session: &Session) -> Result<(), Failure> {
    client.set_nodelay(true).map_err(failure(EndReason::InternalError))?;
    let (mut client, mut received) = (Side::new(client), 0);
    let handshake = ("the first packet", EndReason::HandshakeTimedOut);
    let result = within(deadlines.handshake, handshake, read_handshake(&mut client, &mut received)).await;
    if !matches!(result, Ok(Some(_))) {
        session.client_received(received);
    }
    let Some(handshake) = result? else {
        session.only_looked();
        return Ok(());
    };
    session.greeted(handshake.version, handshake.is_login());
    let way = ("the way to the server", EndReason::ServerTimedOut);
    match within(deadlines.dial, way, connect(server, &handshake, session)).await {
        Ok((version, stream)) => {
            let handshake = handshake.to_server(&server.backend.host, server.backend.port, version);
            if version == handshake.version {
                return pass_through(client, stream, &handshake, session).await;
            }
            session.client_received(received);
            serve_connected(client, stream, &handshake, version, record, session).await
        }
        Err(reason) => {
            session.client_received(received);
            if handshake.is_login() {
                let mut frame = bytes::BytesMut::new();
                let packet = login_disconnect(&format!("Vivianite: {reason}"));
                frame::pack(&packet, None, &mut frame).map_err(failure(EndReason::InternalError))?;
                // Whether the client gets it or not, there is nothing more to do
                if let Ok(Ok(())) = timeout(Duration::from_secs(5), client.into_stream().write_all(&frame)).await {
                    session.client_sent(frame.len());
                }
            }
            Err(reason)
        }
    }
}

/// `None` if the client only looked whether somebody is there, as Gate does until this program is ready
async fn read_handshake(client: &mut Side, received: &mut usize) -> Result<Option<Handshake>, Failure> {
    let wrong = |it| Failure { reason: EndReason::ClientError, text: format!("a client has sent {it}") };
    loop {
        if let Some(frame) = frame::next(&mut client.read).map_err(wrong)? {
            return Handshake::read(&frame).map(Some).map_err(wrong);
        }
        match client.fill().await {
            Ok(count) if count > 0 => *received += count,
            _ => return Ok(None),
        }
    }
}

async fn connect(server: &Server, handshake: &Handshake, session: &Session) -> Result<(ProtocolVersion, TcpStream), Failure> {
    let client = handshake.version;
    // Who only looks at the status gets what the server says, if nobody has said its version
    let version = if server.backend.version == Some(client) || !handshake.is_login() && server.backend.version.is_none() {
        client
    } else if client.is_known() {
        server.version(client).await?
    } else {
        return Err(Failure { reason: EndReason::UnsupportedVersion, text: format!("your version is not supported: {}", client.number()) });
    };
    session.has_version(version);
    if version != client && !has_route(client, version) {
        // Gate looks for these words, to say which engine can do it
        let text = format!("there is no way from {client} to the server, which has {version}");
        return Err(Failure { reason: EndReason::NoRoute, text });
    }
    let stream = server.dial().await?;
    session.reached(LoginStep::ServerDial);
    Ok((version, stream))
}

fn has_route(client: ProtocolVersion, server: ProtocolVersion) -> bool {
    route(client, server).is_ok()
}

async fn serve_connected(
    client: Side,
    server: TcpStream,
    handshake: &Handshake,
    version: ProtocolVersion,
    record: Option<&Path>,
    session: &Session,
) -> Result<(), Failure> {
    let route = route(handshake.version, version).map_err(failure(EndReason::NoRoute))?;
    let connection = Connection::new(route, random(), now);
    let record =
        record.and_then(|it| Record::new(it, connection.route()).inspect_err(|it| eprintln!("WARN nothing is recorded: {it}")).ok());
    let relay = Relay::new(connection, client, Side::new(server), record, session.meter());
    let result = relay.run(handshake.write()).await;
    result.map_err(|it| Failure { reason: it.reason(), text: format!("client {}, server {version}: {it}", handshake.version) })
}

/// With the same version on both sides nothing has to be read, so encryption and compression are none of our business
async fn pass_through(client: Side, mut server: TcpStream, handshake: &Handshake, session: &Session) -> Result<(), Failure> {
    session.is_unread();
    let mut first = bytes::BytesMut::new();
    frame::pack(&handshake.write(), None, &mut first).map_err(failure(EndReason::ClientError))?;
    first.extend_from_slice(&client.read);
    let mut client = client.into_stream();
    // One of them closes the connection at some point, in whatever way
    if server.write_all(&first).await.is_ok() {
        session.unread_sent(first.len());
        let [mut client, mut server] = session.counted(&mut client, &mut server);
        let _ = copy_bidirectional_with_sizes(&mut client, &mut server, 1 << 12, 1 << 14).await;
    } else {
        session.ends_because(EndReason::ServerClosed);
    }
    Ok(())
}

/// Connections of the same versions share what doesn't belong to one of them
fn route(client: ProtocolVersion, server: ProtocolVersion) -> Result<Arc<Route>, vivianite::Error> {
    type Routes = HashMap<(ProtocolVersion, ProtocolVersion), Weak<Route>>;
    static ROUTES: Mutex<Option<Routes>> = Mutex::new(None);
    let mut routes = ROUTES.lock().unwrap_or_else(PoisonError::into_inner);
    let routes = routes.get_or_insert_default();
    if let Some(route) = routes.get(&(client, server)).and_then(Weak::upgrade) {
        return Ok(route);
    }
    let route = Arc::new(Route::with_settings(client, server, Settings::VIA_PROXY)?);
    routes.insert((client, server), Arc::downgrade(&route));
    Ok(route)
}

/// For sounds and the like, nothing that has to be a secret. SplitMix64.
fn random() -> vivianite::Random {
    let mut state = RandomState::new().hash_one(now());
    Box::new(move || {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mixed = (state ^ (state >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (mixed ^ (mixed >> 31)).cast_signed()
    })
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |it| it.as_millis() as i64)
}
