//! What stands behind the name of the program when it is started

use crate::config::Config;
use vivianite::ProtocolVersion;

pub const USAGE: &str = "\
Usage: vivianite --server <address> [--listen <address>] [--server-version <version>]
       vivianite --config <config.json>

  --server <address>          The Minecraft server, as 127.0.0.1:25565. It has to take players without asking Mojang about
                              them, as it does behind a proxy
  --listen <address>          Where clients of other versions come in, 127.0.0.1:25566 if nothing else is said
  --server-version <version>  Such as 1.21.4. Without it, the server is asked
  --config <file>             Several servers, and everything else: https://connect.minekube.com/vivianite/configuration
  --version                   Prints the version of this program
  --versions                  Prints it with the newest version of Minecraft that it knows, for programs
  --help                      Prints this";

#[derive(Debug, PartialEq, Eq)]
pub enum Arguments {
    Help,
    Version,
    Versions,
    /// The path of a file
    File(String),
    Config(Config),
}

impl Arguments {
    pub fn parse(given: impl IntoIterator<Item = String>) -> Result<Self, String> {
        // Gate limits the memory of vialite with options for its Java. There is nothing here that they could mean.
        let mut given = given.into_iter().filter(|it| !it.starts_with("-X") && !it.starts_with("-D"));
        let (mut file, mut server, mut listen, mut version) = (None, None, None, None);
        while let Some(option) = given.next() {
            let place = match &*option {
                "--help" | "-h" => return Ok(Self::Help),
                "--version" | "-V" => return Ok(Self::Version),
                "--versions" => return Ok(Self::Versions),
                "--config" => &mut file,
                "--server" => &mut server,
                "--listen" => &mut listen,
                "--server-version" => &mut version,
                _ => return Err(format!("nobody knows the option {option:?}")),
            };
            let value = given.next().ok_or_else(|| format!("{option} needs something behind it"))?;
            if place.replace(value).is_some() {
                return Err(format!("{option} is there twice"));
            }
        }
        match (file, server) {
            (Some(file), None) if listen.is_none() && version.is_none() => Ok(Self::File(file)),
            (Some(_), _) => Err("--config has everything in its file, so it stands alone".into()),
            (None, Some(server)) => Config::of_one(server, listen, version).map(Self::Config),
            (None, None) => Err("it needs --server or --config".into()),
        }
    }
}

/// For programs that choose between versions of this one, as a line of JSON
pub fn versions() -> String {
    let newest = ProtocolVersion::ALL.iter().max_by_key(|it| it.number());
    let (name, number) = newest.map_or((None, 0), |it| (it.names().last(), it.number()));
    format!(r#"{{"version":"{}","minecraft":"{}","protocol":{number}}}"#, env!("CARGO_PKG_VERSION"), name.unwrap_or_default())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod tests {
    use super::*;

    fn parse(line: &str) -> Result<Arguments, String> {
        Arguments::parse(line.split_whitespace().map(String::from))
    }

    #[test]
    fn one_server() {
        let Ok(Arguments::Config(config)) = parse("--server localhost --server-version 1.8.9") else { panic!() };
        let server = &config.backends[0];
        assert_eq!(
            (&*server.host, server.port, &*server.bind, server.version),
            ("localhost", 25565, "127.0.0.1:25566", Some(ProtocolVersion::V1_8))
        );
        let Ok(Arguments::Config(config)) = parse("--listen 0.0.0.0:1 --server [::1]:2") else { panic!() };
        let server = &config.backends[0];
        assert_eq!((&*server.host, server.port, &*server.bind, server.version), ("::1", 2, "0.0.0.0:1", None));
    }

    #[test]
    fn as_gate_starts_it() {
        assert_eq!(parse("-Xmx64m -Dio.netty=1 --config a.json"), Ok(Arguments::File("a.json".into())));
    }

    #[test]
    fn mistakes_have_a_reason() {
        for (line, reason) in [
            ("", "needs --server"),
            ("--listen a:1", "needs --server"),
            ("--server", "behind it"),
            ("--server a --server b", "twice"),
            ("--config a --server b", "stands alone"),
            ("--config a --listen b", "stands alone"),
            ("--what", "option"),
            ("--server a:0", "address"),
            ("--server a --server-version 1.99", "version"),
        ] {
            let error = parse(line).unwrap_err();
            assert!(error.contains(reason), "{line}: {error}");
        }
    }

    #[test]
    fn versions_for_programs() {
        let versions: serde_json::Value = serde_json::from_str(&versions()).unwrap();
        assert_eq!(versions["minecraft"], "26.4.1");
        assert_eq!(versions["protocol"], ProtocolVersion::from_name("26.4.1").unwrap().number());
    }
}
