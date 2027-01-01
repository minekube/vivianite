//! Sends a request to a collector: a `POST` with HTTP/1.1, and the answer, which is small
//!
//! Each request has a connection of its own. Between two reports a collector would close it anyway, and so nothing has to be known
//! about the last one.

use std::sync::Arc;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;
use tokio_rustls::rustls::client::Resumption;
use tokio_rustls::rustls::crypto::ring;
use tokio_rustls::rustls::pki_types::ServerName;
use tokio_rustls::rustls::{ClientConfig, RootCertStore};

/// The most that is read of the head and of the body of an answer. The body tells what the collector doesn't want.
const HEAD: usize = 1 << 14;
const BODY: usize = 1 << 12;

/// Where a collector is
pub struct Address {
    is_encrypted: bool,
    /// Without the brackets around one of IPv6
    host: String,
    pub port: u16,
    path: String,
}

impl std::fmt::Display for Address {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}://{}{}", if self.is_encrypted { "https" } else { "http" }, self.authority(), self.path)
    }
}

impl Address {
    /// `below` is added to its path. The reason goes on after the name of the setting.
    pub fn parse(text: &str, below: &str) -> Result<Self, &'static str> {
        const WRONG: &str = "is no address that starts with http:// or https://";
        let (scheme, rest) = text.split_once("://").ok_or(WRONG)?;
        let is_encrypted = match scheme.to_ascii_lowercase().as_str() {
            "http" => false,
            "https" => true,
            _ => return Err(WRONG),
        };
        // Everything else would have to be encoded, and could be something else than it seems
        if !rest.bytes().all(|it| it.is_ascii_graphic()) {
            return Err(WRONG);
        }
        let rest = rest.split('#').next().unwrap_or_default();
        let (place, path) = rest.split_at(rest.find(['/', '?']).unwrap_or(rest.len()));
        if place.contains('@') {
            return Err("has a password in it, which belongs into the headers");
        }
        let (host, port) = match place.strip_prefix('[') {
            Some(it) => it.split_once(']').ok_or(WRONG)?,
            None => place.split_at(place.find(':').unwrap_or(place.len())),
        };
        let port = match port.strip_prefix(':') {
            Some(it) => it.parse().ok().filter(|it| *it > 0).ok_or(WRONG)?,
            None if !port.is_empty() => return Err(WRONG),
            None if is_encrypted => 443,
            None => 80,
        };
        // Takes names and addresses, and nothing else
        if ServerName::try_from(host).is_err() {
            return Err(WRONG);
        }
        let (path, query) = path.split_at(path.find('?').unwrap_or(path.len()));
        let path = if below.is_empty() { path } else { path.trim_end_matches('/') };
        let path = format!("{path}{below}");
        Ok(Self { is_encrypted, host: host.to_owned(), port, path: format!("{}{query}", if path.is_empty() { "/" } else { &path }) })
    }

    fn authority(&self) -> String {
        let Self { host, port, .. } = self;
        if host.contains(':') { format!("[{host}]:{port}") } else { format!("{host}:{port}") }
    }
}

/// Has no `Debug`, as its value is a secret
pub struct Header {
    /// In small letters
    pub name: String,
    pub value: String,
}

impl Header {
    /// `None` if it can't be one, or if it would change what the request means
    pub fn new(name: &str, value: &[u8]) -> Option<Self> {
        const OWN: [&str; 7] =
            ["host", "connection", "content-type", "content-length", "content-encoding", "transfer-encoding", "user-agent"];
        let name = name.to_ascii_lowercase();
        let is_name = !name.is_empty() && name.bytes().all(|it| it.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&it));
        let is_value = value.iter().all(|it| it.is_ascii_graphic() || matches!(it, b' ' | b'\t'));
        (is_name && is_value && !OWN.contains(&name.as_str())).then(|| Self { name, value: String::from_utf8_lossy(value).into_owned() })
    }
}

/// Why there is no answer
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    Unreachable,
    /// Most likely its certificate is from an authority that nobody knows
    Encryption,
    /// It said something, but not with HTTP
    Nonsense,
}

pub struct Client {
    tls: Option<TlsConnector>,
}

impl Client {
    /// Only for an address with https it needs the certificates of all authorities
    pub fn new<'a>(mut addresses: impl Iterator<Item = &'a Address>) -> Result<Self, String> {
        let tls = addresses.any(|it| it.is_encrypted).then(|| {
            let roots = RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
            connector(roots)
        });
        Ok(Self { tls: tls.transpose()? })
    }

    /// For a collector of the tests, whose certificate nobody else knows
    #[cfg(test)]
    pub fn trusting(roots: RootCertStore) -> Self {
        Self { tls: Some(connector(roots).unwrap()) }
    }

    /// The status and the beginning of the body. It takes as long as the collector wants.
    pub async fn post(&self, address: &Address, headers: &[Header], is_gzip: bool, body: &[u8]) -> Result<(u16, Vec<u8>), Problem> {
        let request = request(address, headers, is_gzip, body);
        let stream = TcpStream::connect((&*address.host, address.port)).await.map_err(|_| Problem::Unreachable)?;
        if !address.is_encrypted {
            return exchange(stream, &request).await;
        }
        let name = ServerName::try_from(address.host.clone()).map_err(|_| Problem::Encryption)?;
        let tls = self.tls.as_ref().ok_or(Problem::Encryption)?;
        exchange(tls.connect(name, stream).await.map_err(|_| Problem::Encryption)?, &request).await
    }
}

/// Without what protects from the quantum computers of the future, as rustls wants to say with `deprecated`. That would need a library which
/// makes the program larger by more than all of this.
#[allow(deprecated)]
fn connector(roots: RootCertStore) -> Result<TlsConnector, String> {
    let config = ClientConfig::builder_with_provider(Arc::new(ring::default_provider())).with_safe_default_protocol_versions();
    let mut config = config.map_err(|it| it.to_string())?.with_root_certificates(roots).with_no_client_auth();
    // Each connection is used once, and the next one comes in a minute
    config.resumption = Resumption::disabled();
    Ok(TlsConnector::from(Arc::new(config)))
}

fn request(address: &Address, headers: &[Header], is_gzip: bool, body: &[u8]) -> Vec<u8> {
    let mut head = format!(
        "POST {} HTTP/1.1\r\nhost: {}\r\nconnection: close\r\nuser-agent: OTel-OTLP-Exporter-Vivianite/{}\r\n\
         content-type: application/x-protobuf\r\ncontent-length: {}\r\n",
        address.path,
        address.authority(),
        env!("CARGO_PKG_VERSION"),
        body.len()
    );
    if is_gzip {
        head += "content-encoding: gzip\r\n";
    }
    for Header { name, value } in headers {
        head += &format!("{name}: {value}\r\n");
    }
    [head.as_bytes(), b"\r\n", body].concat()
}

async fn exchange(mut stream: impl AsyncRead + AsyncWrite + Unpin, request: &[u8]) -> Result<(u16, Vec<u8>), Problem> {
    // Who doesn't want all of it can answer and close the connection before the end, so the answer counts and not this
    let is_sent = async {
        stream.write_all(request).await?;
        stream.flush().await
    };
    let _ = is_sent.await;
    let mut answer = Vec::new();
    loop {
        if let Some(it) = Answer::read(&answer)? {
            if it.is_whole || it.body.len() >= BODY {
                return Ok((it.status, it.body));
            }
        } else if answer.len() >= HEAD {
            return Err(Problem::Nonsense);
        }
        let mut part = [0; 1024];
        match stream.read(&mut part).await {
            Ok(count) if count > 0 => answer.extend_from_slice(part.get(..count).unwrap_or_default()),
            // Without a length it ends here. Some also forget to say goodbye with TLS, which is an error then
            _ => {
                let it = Answer::read(&answer)?.ok_or(Problem::Unreachable)?;
                return Ok((it.status, it.body));
            }
        }
    }
}

struct Answer {
    status: u16,
    body: Vec<u8>,
    is_whole: bool,
}

impl Answer {
    /// `None` while its head isn't there
    fn read(bytes: &[u8]) -> Result<Option<Self>, Problem> {
        let Some(end) = bytes.windows(4).position(|it| it == b"\r\n\r\n") else { return Ok(None) };
        let (head, body) = bytes.split_at(end);
        let body = body.get(4..).unwrap_or_default();
        let head = str::from_utf8(head).map_err(|_| Problem::Nonsense)?;
        let mut lines = head.split("\r\n");
        let first = lines.next().and_then(|it| it.strip_prefix("HTTP/1.")?.split(' ').nth(1)?.parse().ok());
        let status = first.ok_or(Problem::Nonsense)?;
        let header = |name: &str| {
            let mut all = lines.clone().filter_map(|it| it.split_once(':'));
            all.find(|(other, _)| other.eq_ignore_ascii_case(name)).map(|(_, value)| value.trim())
        };
        if header("transfer-encoding").is_some_and(|it| it.to_ascii_lowercase().ends_with("chunked")) {
            let (body, is_whole) = chunks(body);
            return Ok(Some(Self { status, body, is_whole }));
        }
        let length = header("content-length").and_then(|it| it.parse().ok());
        let length = if status == 204 { Some(0) } else { length };
        let most = length.unwrap_or(BODY).min(BODY).min(body.len());
        let is_whole = length.is_some_and(|it: usize| body.len() >= it);
        Ok(Some(Self { status, body: body.get(..most).unwrap_or_default().to_vec(), is_whole }))
    }
}

/// What is there of a body that comes in pieces, each with its length in front, and whether that is all
fn chunks(mut rest: &[u8]) -> (Vec<u8>, bool) {
    let mut body = Vec::new();
    while let Some(end) = rest.windows(2).position(|it| it == b"\r\n") {
        let (line, after) = rest.split_at(end);
        let length = str::from_utf8(line).ok().and_then(|it| usize::from_str_radix(it.split(';').next()?.trim(), 16).ok());
        let after = after.get(2..).unwrap_or_default();
        match length {
            // Nothing can be read of what has no length
            None | Some(0) => return (body, true),
            Some(length) => {
                body.extend_from_slice(after.get(..length.min(BODY).min(after.len())).unwrap_or_default());
                let Some(next) = length.checked_add(2).and_then(|it| after.get(it..)) else { break };
                rest = next;
            }
        }
    }
    (body, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses() {
        let parse = |text: &str, below: &str| Address::parse(text, below).map(|it| it.to_string());
        for (text, below, address) in [
            ("http://a", "/v1/logs", "http://a:80/v1/logs"),
            ("HTTPS://a.b.c/", "/v1/logs", "https://a.b.c:443/v1/logs"),
            ("http://[::1]:4318/x//", "/v1/logs", "http://[::1]:4318/x/v1/logs"),
            ("http://127.0.0.1:1?key=a/b#c", "/v1/logs", "http://127.0.0.1:1/v1/logs?key=a/b"),
            ("http://a:1/x/", "", "http://a:1/x/"),
            ("http://a:1", "", "http://a:1/"),
        ] {
            assert_eq!(parse(text, below).unwrap(), address);
        }
        for text in [
            "",
            "a",
            "http:/a",
            "http://",
            "http://a:0",
            "http://a:99999",
            "http://a b",
            "http://[::1",
            "http://[::1]1",
            "http://a\r\nb: c",
            "http://ä",
        ] {
            assert!(parse(text, "").is_err(), "{text}");
        }
    }

    #[test]
    fn answers() {
        let read =
            |text: &str| Answer::read(text.as_bytes()).map(|it| it.map(|it| (it.status, String::from_utf8(it.body).unwrap(), it.is_whole)));
        for (text, status, body, is_whole) in [
            ("HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\nabc", 200, "abc", true),
            ("HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\nab", 200, "ab", false),
            ("HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n", 200, "", true),
            ("HTTP/1.0 503\r\n\r\nabc", 503, "abc", false),
            ("HTTP/1.1 204 None\r\n\r\n", 204, "", true),
            ("HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\n2\r\nab\r\n1;x=y\r\nc\r\n0\r\n\r\n", 200, "abc", true),
            ("HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\n2\r\nab\r\n5\r\nc", 200, "abc", false),
            ("HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\nFFFFFFFFFFFFFFFF\r\nab", 200, "ab", false),
        ] {
            assert_eq!(read(text), Ok(Some((status, body.into(), is_whole))), "{text}");
        }
        assert_eq!(read("HTTP/1.1 200 OK\r\nContent-Le"), Ok(None));
        for nonsense in ["SSH-2.0\r\n\r\n", "HTTP/2 200\r\n\r\n", "HTTP/1.1 \r\n\r\n", "\r\n\r\n"] {
            assert_eq!(read(nonsense), Err(Problem::Nonsense));
        }
    }
}
