//! Stands between Gate and servers of other versions: a port on this machine for each server, whose clients can have any version.
//!
//! It is started like vialite and with the same file, so Gate can use it in place of that.

pub mod arguments;
pub mod config;
mod frame;
mod handshake;
mod record;
mod relay;
mod server;

use crate::config::{Config, Deadlines};
use crate::handshake::{Handshake, login_disconnect};
use crate::record::Record;
use crate::relay::{Relay, Side};
use crate::server::Server;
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
}

/// Opens all ports. They take connections from here on, which are served by `run`.
pub async fn listen(config: Config) -> Result<Vec<Listener>, String> {
    let mut listeners = Vec::new();
    let record = config.record.map(Arc::from);
    for backend in config.backends {
        let listener = TcpListener::bind(&backend.bind).await.map_err(|it| format!("can't listen on {}: {it}", backend.bind))?;
        listeners.push(Listener { listener, server: Arc::new(Server::new(backend)), deadlines: config.deadlines, record: record.clone() });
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
                    tokio::spawn(async move {
                        if let Err(reason) = serve(client, &server, deadlines, record.as_deref()).await {
                            eprintln!("WARN backend {:?}: {reason}", server.backend.name);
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

async fn within<T>(deadline: Option<Duration>, what: &str, task: impl Future<Output = Result<T, String>>) -> Result<T, String> {
    match deadline {
        Some(it) => timeout(it, task).await.unwrap_or_else(|_| Err(format!("{what} takes longer than {it:?}"))),
        None => task.await,
    }
}

async fn serve(client: TcpStream, server: &Server, deadlines: Deadlines, record: Option<&Path>) -> Result<(), String> {
    client.set_nodelay(true).map_err(|it| it.to_string())?;
    let mut client = Side::new(client);
    let Some(handshake) = within(deadlines.handshake, "the first packet", read_handshake(&mut client)).await? else {
        return Ok(());
    };
    match within(deadlines.dial, "the way to the server", connect(server, &handshake)).await {
        Ok((version, stream)) => {
            let handshake = handshake.to_server(&server.backend.host, server.backend.port, version);
            serve_connected(client, stream, &handshake, version, record).await
        }
        Err(reason) => {
            if handshake.is_login() {
                let mut frame = bytes::BytesMut::new();
                frame::pack(&login_disconnect(&format!("Vivianite: {reason}")), None, &mut frame).map_err(|it| it.to_string())?;
                // Whether the client gets it or not, there is nothing more to do
                let _ = timeout(Duration::from_secs(5), client.into_stream().write_all(&frame)).await;
            }
            Err(reason)
        }
    }
}

/// `None` if the client only looked whether somebody is there, as Gate does until this program is ready
async fn read_handshake(client: &mut Side) -> Result<Option<Handshake>, String> {
    loop {
        if let Some(frame) = frame::next(&mut client.read).map_err(|it| format!("a client has sent {it}"))? {
            return Handshake::read(&frame).map(Some).map_err(|it| format!("a client has sent {it}"));
        }
        if !client.fill().await.unwrap_or(false) {
            return Ok(None);
        }
    }
}

async fn connect(server: &Server, handshake: &Handshake) -> Result<(ProtocolVersion, TcpStream), String> {
    let client = handshake.version;
    // Who only looks at the status gets what the server says, if nobody has said its version
    let version = if server.backend.version == Some(client) || !handshake.is_login() && server.backend.version.is_none() {
        client
    } else if client.is_known() {
        server.version(client).await?
    } else {
        return Err(format!("your version is not supported: {}", client.number()));
    };
    if version != client && !has_route(client, version) {
        // Gate looks for these words, to say which engine can do it
        return Err(format!("there is no way from {client} to the server, which has {version}"));
    }
    Ok((version, server.dial().await?))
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
) -> Result<(), String> {
    if version == handshake.version {
        return pass_through(client, server, handshake).await;
    }
    let route = route(handshake.version, version).map_err(|it| it.to_string())?;
    let connection = Connection::new(route, random(), now);
    let record =
        record.and_then(|it| Record::new(it, connection.route()).inspect_err(|it| eprintln!("WARN nothing is recorded: {it}")).ok());
    let relay = Relay::new(connection, client, Side::new(server), record);
    let result = relay.run(handshake.write()).await;
    result.map_err(|it| format!("client {}, server {version}: {it}", handshake.version))
}

/// With the same version on both sides nothing has to be read, so encryption and compression are none of our business
async fn pass_through(client: Side, mut server: TcpStream, handshake: &Handshake) -> Result<(), String> {
    let mut first = bytes::BytesMut::new();
    frame::pack(&handshake.write(), None, &mut first).map_err(|it| it.to_string())?;
    first.extend_from_slice(&client.read);
    let mut client = client.into_stream();
    // One of them closes the connection at some point, in whatever way
    if server.write_all(&first).await.is_ok() {
        let _ = copy_bidirectional_with_sizes(&mut client, &mut server, 1 << 12, 1 << 14).await;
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
