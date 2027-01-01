//! The file that says which servers there are. It is the one of vialite, so that Gate can start this program in its place.

use serde::Deserialize;
use std::collections::HashSet;
use std::path::PathBuf;
use std::time::Duration;
use vivianite::ProtocolVersion;

/// Where a server is, and where this program listens for those who want to go there
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Backend {
    pub name: String,
    pub host: String,
    pub port: u16,
    pub bind: String,
    /// `None`: ask the server
    pub version: Option<ProtocolVersion>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub backends: Vec<Backend>,
    /// Where each connection writes down what came in, to be played again. Everything that players say and do is in it.
    pub record: Option<PathBuf>,
    pub deadlines: Deadlines,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Deadlines {
    /// Until the first packet of a client is there
    pub handshake: Option<Duration>,
    /// Until there is a connection to the server, with asking for its version
    pub dial: Option<Duration>,
}

impl Default for Deadlines {
    fn default() -> Self {
        Self { handshake: Some(Duration::from_secs(10)), dial: Some(Duration::from_secs(25)) }
    }
}

#[derive(Deserialize)]
struct Written {
    #[serde(default)]
    bind: Option<String>,
    #[serde(default)]
    backends: Option<Vec<WrittenBackend>>,
    handshake_deadline_ms: Option<u64>,
    dial_deadline_ms: Option<u64>,
    record: Option<String>,
}

#[derive(Deserialize)]
struct WrittenBackend {
    #[serde(default)]
    name: String,
    #[serde(default)]
    address: String,
    bind: Option<String>,
    version: Option<String>,
    #[serde(default)]
    detect: bool,
    forwarding: Option<String>,
}

const DEFAULT_PORT: u16 = 25565;

impl Config {
    pub fn parse(text: &str) -> Result<Self, String> {
        let written: Written = serde_json::from_str(text).map_err(|it| it.to_string())?;
        let usual = Deadlines::default();
        let deadline = |given: Option<u64>, usual| given.map_or(usual, |it| Some(Duration::from_millis(it)).filter(|it| !it.is_zero()));
        let bind = given(written.bind).unwrap_or_else(|| "127.0.0.1:0".into());
        let backends = written.backends.unwrap_or_default().into_iter().map(|it| Backend::parse(it, &bind));
        let backends = backends.collect::<Result<Vec<_>, _>>()?;
        let mut names = HashSet::new();
        if let Some(twice) = backends.iter().find(|it| !names.insert(it.name.to_lowercase())) {
            return Err(format!("two backends have the name {:?}", twice.name));
        }
        let handshake = deadline(written.handshake_deadline_ms, usual.handshake);
        let deadlines = Deadlines { handshake, dial: deadline(written.dial_deadline_ms, usual.dial) };
        Ok(Self { backends, record: given(written.record).map(PathBuf::from), deadlines })
    }

    /// For a single server, as the options of the program say it
    pub(crate) fn of_one(address: String, bind: Option<String>, version: Option<String>) -> Result<Self, String> {
        let bind = given(bind).unwrap_or_else(|| "127.0.0.1:25566".into());
        let written = WrittenBackend { name: "server".into(), address, bind: None, version, detect: false, forwarding: None };
        Ok(Self { backends: vec![Backend::parse(written, &bind)?], record: None, deadlines: Deadlines::default() })
    }
}

impl Backend {
    fn parse(written: WrittenBackend, bind: &str) -> Result<Self, String> {
        let name = given(Some(written.name)).ok_or("a backend without a name")?;
        let of = |what: &str| format!("backend {name:?}: {what}");
        let (host, port) = split_address(&written.address).ok_or_else(|| of("its address isn't one"))?;
        let version = match given(written.version).filter(|it| !it.eq_ignore_ascii_case("auto") && !written.detect) {
            Some(it) => Some(ProtocolVersion::from_name(&it).ok_or_else(|| of(&format!("nobody knows the version {it:?}")))?),
            None => None,
        };
        // What Gate sends for it goes on as it is, so all of them work and none has to be switched on. A word that nobody knows is a mistake.
        let forwarding = given(written.forwarding).unwrap_or_default().to_ascii_lowercase();
        if !["", "none", "legacy", "velocity"].contains(&&*forwarding) {
            return Err(of(&format!("nobody knows the forwarding {forwarding:?}")));
        }
        let bind = given(written.bind).unwrap_or_else(|| bind.to_owned());
        Ok(Self { host, port, bind, version, name })
    }
}

fn given(text: Option<String>) -> Option<String> {
    text.map(|it| it.trim().to_owned()).filter(|it| !it.is_empty())
}

/// `host`, `host:port`, `[::1]:port`
fn split_address(address: &str) -> Option<(String, u16)> {
    let address = address.trim();
    let (host, port) = match address.strip_prefix('[') {
        Some(rest) => {
            let (host, port) = rest.split_once(']')?;
            (host, port.strip_prefix(':').or(port.is_empty().then_some(""))?)
        }
        None => address.split_once(':').unwrap_or((address, "")),
    };
    let port = if port.is_empty() { DEFAULT_PORT } else { port.parse().ok().filter(|it| *it > 0)? };
    let is_host = !host.is_empty() && host.len() <= 255 && !host.contains(|it: char| it.is_whitespace() || it.is_control());
    is_host.then(|| (host.to_owned(), port))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn as_gate_writes_it() {
        let config = Config::parse(
            r#"{"bind":"127.0.0.1:0","gate_protocol":"auto","backends":[
                {"name":"lobby","address":"localhost:25566","bind":"127.0.0.1:4001","version":"auto","detect":true,"forwarding":"none"},
                {"name":"old","address":"[::1]:25567","version":"1.8.9","detect":false,"forwarding":"velocity"}]}"#,
        )
        .unwrap();
        let [lobby, old] = &config.backends[..] else { panic!("{config:?}") };
        assert_eq!((&*lobby.host, lobby.port, &*lobby.bind, lobby.version), ("localhost", 25566, "127.0.0.1:4001", None));
        assert_eq!((&*old.host, old.port, &*old.bind, old.version), ("::1", 25567, "127.0.0.1:0", Some(ProtocolVersion::V1_8)));
        assert_eq!(config.deadlines.dial, Some(Duration::from_secs(25)));
        assert_eq!(Config::parse(r#"{"dial_deadline_ms":0}"#).unwrap().deadlines.dial, None);
    }

    #[test]
    fn mistakes_have_a_reason() {
        for (backend, reason) in [
            (r#"{"address":"a:1"}"#, "without a name"),
            (r#"{"name":"a","address":""}"#, "address"),
            (r#"{"name":"a","address":"b:0"}"#, "address"),
            (r#"{"name":"a","address":"b:99999"}"#, "address"),
            (r#"{"name":"a","address":"b c:1"}"#, "address"),
            (r#"{"name":"a","address":"b","version":"1.99"}"#, "version"),
            (r#"{"name":"a","address":"b","forwarding":"c"}"#, "forwarding"),
            (r#"{"name":"a","address":"b"},{"name":"A","address":"b"}"#, "two backends"),
        ] {
            let error = Config::parse(&format!(r#"{{"backends":[{backend}]}}"#)).unwrap_err();
            assert!(error.contains(reason), "{error}");
        }
    }
}
