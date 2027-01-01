//! The way to a server, and which version it has

use crate::config::Backend;
use crate::dial::dial;
use crate::frame::{next, pack, unpack, var_int};
use crate::handshake::{Handshake, STATUS};
use crate::telemetry::EndReason;
use crate::{Failure, failure};
use bytes::BytesMut;
use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::{Instant, timeout};
use vivianite::ProtocolVersion;

const PING: Duration = Duration::from_secs(3);
/// So long an answer counts. A server that starts again with another version needs longer than that, and a mistake ends by itself.
const REMEMBERED: Duration = Duration::from_secs(30);

pub struct Server {
    pub backend: Backend,
    /// What the server has answered to clients of each version, as one that has Via itself can say another one to each
    detected: Mutex<HashMap<ProtocolVersion, (Instant, ProtocolVersion)>>,
}

impl Server {
    pub fn new(backend: Backend) -> Self {
        Self { backend, detected: Mutex::default() }
    }

    pub async fn dial(&self) -> Result<TcpStream, Failure> {
        let Backend { host, port, .. } = &self.backend;
        let result = dial(host, *port).await;
        let stream = result.map_err(|it| {
            self.detected().clear();
            Failure { reason: EndReason::ServerUnreachable, text: format!("can't connect to {host}:{port}: {it}") }
        })?;
        stream.set_nodelay(true).map_err(failure(EndReason::ServerUnreachable))?;
        Ok(stream)
    }

    /// The version that the server should be talked to in, for a client of a version that is known
    pub async fn version(&self, client: ProtocolVersion) -> Result<ProtocolVersion, Failure> {
        if let Some(version) = self.backend.version {
            return Ok(version);
        }
        if let Some((at, version)) = self.detected().get(&client)
            && at.elapsed() < REMEMBERED
        {
            return Ok(*version);
        }
        let version = timeout(PING, self.ask(client)).await.map_err(|_| unknown("it doesn't say its version"))??;
        self.detected().insert(client, (Instant::now(), version));
        Ok(version)
    }

    fn detected(&self) -> std::sync::MutexGuard<'_, HashMap<ProtocolVersion, (Instant, ProtocolVersion)>> {
        self.detected.lock().unwrap_or_else(PoisonError::into_inner)
    }

    // Partly from: ViaProxy/src/main/java/net/raphimc/viaproxy/util/StatusPingUtil.java
    async fn ask(&self, client: ProtocolVersion) -> Result<ProtocolVersion, Failure> {
        let mut stream = self.dial().await?;
        let Backend { host, port, .. } = &self.backend;
        let handshake = Handshake { version: client, address: host.clone(), port: *port, intent: STATUS };
        let mut buffer = BytesMut::new();
        for packet in [&*handshake.write(), &[0]] {
            pack(packet, None, &mut buffer).map_err(unknown)?;
        }
        stream.write_all(&buffer).await.map_err(unknown)?;
        buffer.clear();
        let frame = loop {
            if let Some(frame) = next(&mut buffer).map_err(unknown)? {
                break frame;
            }
            if stream.read_buf(&mut buffer).await.map_err(unknown)? == 0 {
                return Err(unknown("it doesn't say its version"));
            }
        };
        let mut packet = Vec::new();
        unpack(&frame, false, &mut packet).map_err(unknown)?;
        version_in(&packet, client).map_err(unknown)
    }
}

/// Nobody knows which version the server has
fn unknown(reason: impl std::fmt::Display) -> Failure {
    Failure { reason: EndReason::ServerVersionUnknown, text: reason.to_string() }
}

/// The version in the answer to a ping
fn version_in(packet: &[u8], client: ProtocolVersion) -> Result<ProtocolVersion, String> {
    let wrong = || "its status isn't one".to_owned();
    let body = packet.strip_prefix(&[0]).ok_or_else(wrong)?;
    let (length, head) = var_int(body, 5).ok().flatten().ok_or_else(wrong)?;
    let text = body.get(head..).filter(|it| it.len() == length.max(0) as usize).ok_or_else(wrong)?;
    let status: serde_json::Value = serde_json::from_slice(text).map_err(|_| wrong())?;
    let number = status.pointer("/version/protocol").and_then(serde_json::Value::as_i64).ok_or_else(wrong)?;
    let version = ProtocolVersion::from_number(i32::try_from(number).map_err(|_| wrong())?);
    if version == client || version.is_known() {
        return Ok(version);
    }
    // Some proxies in front of a server say nothing useful as the number, but name the versions
    let name = status.pointer("/version/name").and_then(serde_json::Value::as_str).unwrap_or_default();
    let named = ProtocolVersion::ALL.iter().rev().find(|it| it.names().any(|it| name.contains(&it)));
    named.copied().ok_or_else(|| format!("it has a version that is not supported: {number} ({name})"))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn versions_in_a_status() {
        let answer = |name: &str, protocol: i32| {
            let text = serde_json::json!({ "version": { "name": name, "protocol": protocol } }).to_string();
            let mut packet = vec![0];
            crate::frame::put_var_int(&mut packet, text.len() as i32);
            packet.extend(text.as_bytes());
            version_in(&packet, ProtocolVersion::V1_21)
        };
        assert_eq!(answer("Paper 1.20.4", 765), Ok(ProtocolVersion::V1_20_3));
        assert_eq!(answer("Proxy 1.8.x, 1.20.4", -1), Ok(ProtocolVersion::V1_20_3));
        assert!(answer("something", -1).unwrap_err().contains("not supported"));
        assert!(version_in(&[0, 3, 1], ProtocolVersion::V1_8).is_err());
        assert!(version_in(&[1], ProtocolVersion::V1_8).is_err());
    }
}
