//! What a collector gets to know about whole connections, read with the official messages

#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

mod common;

use common::collector::{ASLEEP, Collected, Collector};
use common::*;
use std::process::Stdio;
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpSocket;
use vivianite::ProtocolVersion as Version;
use vivianite::packets::{clientbound_configuration_1_21, clientbound_play_1_21_2, serverbound_configuration_1_20_5};
use vivianite_proxy::telemetry::Running;

fn running(collector: &Collector, more: &[(&str, &str)]) -> Running {
    let endpoint = collector.endpoint();
    let find = |name: &str| match name {
        "OTEL_EXPORTER_OTLP_ENDPOINT" => Some(endpoint.clone()),
        _ => more.iter().find(|(other, _)| *other == name).map(|(_, value)| (*value).to_owned()),
    };
    Running::start(find).unwrap()
}

fn sums(collected: &Collected, metric: &str) -> [f64; 2] {
    ["receive", "transmit"].map(|it| collected.value(metric, &[("network.io.direction", it)]).unwrap())
}

const FROM_1_21_TO_1_21_4: [(&str, &str); 3] =
    [("vivianite.backend", "lobby"), ("vivianite.client.version", "1.21-1.21.1"), ("vivianite.server.version", "1.21.4")];

/// Logs in with 1.21 and plays on 1.21.4, until the server ends it
async fn play(address: &str, server: &tokio::net::TcpListener) -> (Peer, Peer) {
    let mut client = client(address).await;
    client.send(&handshake(Version::V1_21, "gate", 1, 2)).await;
    let [hello, finished] = login();
    client.send(&hello).await;
    let mut server = accept(server).await;
    server.next().await.unwrap();
    server.next().await.unwrap();
    server.send(&[3, THRESHOLD]).await;
    (server.reads_compressed, server.writes_compressed) = (true, true);
    server.send(&finished).await;
    client.next().await.unwrap();
    client.send(&[3]).await;
    server.next().await.unwrap();
    server.send(&[clientbound_configuration_1_21::FINISH_CONFIGURATION.id]).await;
    client.next().await.unwrap();
    client.send(&[serverbound_configuration_1_20_5::FINISH_CONFIGURATION.id]).await;
    server.next().await.unwrap();
    server.send(&[&[clientbound_play_1_21_2::KEEP_ALIVE.id][..], &[0; 8]].concat()).await;
    client.next().await.unwrap();
    (client, server)
}

#[tokio::test]
async fn a_session_from_its_login_to_its_end() {
    let collector = Collector::start().await;
    let more = [
        ("OTEL_EXPORTER_OTLP_COMPRESSION", "gzip"),
        ("OTEL_EXPORTER_OTLP_HEADERS", "x-token=a%20b"),
        ("OTEL_METRIC_EXPORT_INTERVAL", "1000"),
    ];
    let running = running(&collector, &more);
    let (address, server) = start_with("1.21.4", Some(&running)).await;
    let (mut client, mut server) = play(&address, &server).await;
    // While somebody plays
    collector.until("a player", |it| (it.value("vivianite.players", &FROM_1_21_TO_1_21_4) == Some(1.0)).then_some(())).await;
    assert_eq!(collector.collected().value("vivianite.connections", &[]), Some(1.0));
    // Nothing of a text: an end of the list of tags that is one
    server.send(&[clientbound_play_1_21_2::DISCONNECT.id, 8, 0, 3, b'B', b'y', b'e']).await;
    client.next().await.unwrap();
    let sizes = (client.received, client.sent, server.received, server.sent);
    drop(server);
    assert_eq!(client.next().await, None);
    drop(client);
    collector
        .until("the end of it", |it| (it.value("vivianite.connections", &[]) == Some(0.0) && !it.records.is_empty()).then_some(()))
        .await;
    running.stop().await;

    let collected = collector.collected();
    assert!(collected.heads.iter().all(|it| it.contains("x-token: a b") && it.contains("content-encoding: gzip")));
    assert_eq!(collected.resource["service.name"], "vivianite");
    assert_eq!(collected.value("vivianite.joins", &FROM_1_21_TO_1_21_4), Some(1.0));
    assert_eq!(collected.value("vivianite.players", &FROM_1_21_TO_1_21_4), Some(0.0));
    assert_eq!(collected.value("vivianite.players.joining", &[]), Some(0.0));
    let left = [("vivianite.backend", "lobby"), ("vivianite.disconnect.reason", "kicked_by_server")];
    assert_eq!(collected.value("vivianite.disconnects", &left), Some(1.0));
    assert!(collected.point("vivianite.disconnects", &left).unwrap().only_grows);
    assert!(!collected.point("vivianite.connections", &[]).unwrap().only_grows);
    assert!(!collected.points.keys().any(|(name, _)| name == "vivianite.joins.failed"));

    // Each byte of the sockets, as the other ends of them have counted it
    assert_eq!(sums(&collected, "vivianite.client.io"), [sizes.1, sizes.0].map(|it| it as f64));
    assert_eq!(sums(&collected, "vivianite.server.io"), [sizes.3, sizes.2].map(|it| it as f64));
    assert_eq!(sums(&collected, "vivianite.client.packets"), [4.0, 4.0]);
    // With the one about compression, that only we get
    assert_eq!(sums(&collected, "vivianite.server.packets"), [5.0, 4.0]);
    assert!(sums(&collected, "vivianite.server.uncompressed.io")[0] > 0.0);
    assert_eq!(collected.point("vivianite.session.duration", &[]).unwrap().count, Some(1));
    let to_client = [("vivianite.translation.direction", "to_client")];
    assert_eq!(
        collected.point("vivianite.translation.duration", &to_client).unwrap().count.unwrap_or(0)
            + collected
                .point("vivianite.translation.duration", &[("vivianite.translation.direction", "to_server")])
                .unwrap()
                .count
                .unwrap(),
        1
    );

    let names: Vec<_> = collected.spans.iter().map(|it| it.name.as_str()).collect();
    assert_eq!(names, ["login", "handshake", "server_version", "server_dial", "login", "configuration", "play"]);
    let (root, steps) = collected.spans.split_first().unwrap();
    assert!(root.parent.is_empty() && !root.failed && root.trace.len() == 16 && root.id.len() == 8);
    assert_eq!(root.attributes["vivianite.client.version"], "1.21-1.21.1");
    assert!(steps.iter().all(|it| it.parent == root.id && it.trace == root.trace && it.time.1 <= root.time.1));
    assert!(steps.windows(2).all(|it| it[0].time.1 == it[1].time.0 && it[0].id != it[1].id));

    let [end] = &collected.records[..] else { panic!("{:?}", collected.records) };
    assert_eq!((end.name.as_str(), &end.trace), ("vivianite.session.end", &root.trace));
    assert_eq!(end.attributes["vivianite.disconnect.reason"], "kicked_by_server");
    assert_eq!(end.attributes["vivianite.session.joined"], true);
    assert_eq!(end.attributes["vivianite.client.sent"], sizes.0);
    assert_eq!(end.attributes["vivianite.server.received"], sizes.3);

    // Nothing tells who it was, or where
    for text in ["somebody", "07070707", "127.0.0.1", "gate"] {
        assert_eq!(collected.paths_with(text), [""; 0], "{text}");
    }
    assert!(!collected.bodies.iter().any(|(_, body)| body.windows(16).any(|it| it == UUID)));
}

#[tokio::test]
async fn players_only_have_a_name_if_somebody_asks() {
    for (setting, attribute, value) in
        [("name", "vivianite.player.name", "somebody"), ("uuid", "vivianite.player.uuid", "07070707-0707-0707-0707-070707070707")]
    {
        let collector = Collector::start().await;
        let running = running(&collector, &[("VIVIANITE_TELEMETRY_PLAYERS", setting)]);
        let (address, server) = start_with("1.21.4", Some(&running)).await;
        let _both = play(&address, &server).await;
        running.stop().await;
        let collected = collector.collected();
        assert_eq!(collected.records[0].attributes[attribute], value);
        assert_eq!(collected.records[0].attributes["vivianite.disconnect.reason"], "shutdown");
        // Never in a metric or a trace
        assert_eq!(collected.paths_with(value), ["/v1/logs"]);
    }
}

/// What can go wrong before somebody plays
#[tokio::test]
async fn why_a_login_has_failed() {
    let collector = Collector::start().await;
    let running = running(&collector, &[]);
    let (address, server) = start_with("1.21.4", Some(&running)).await;
    let start = async |version| {
        let mut client = client(&address).await;
        client.send(&handshake(version, "gate", 1, 2)).await;
        client
    };
    // Somebody who looks for open ports, and somebody who only looks whether there is one
    let mut nonsense = client(&address).await;
    nonsense.stream.write_all(&[1, 9]).await.unwrap();
    assert_eq!(nonsense.next().await, None);
    drop(client(&address).await);
    // A version that nobody knows
    let mut unknown = start(Version::from_number(1)).await;
    while unknown.next().await.is_some() {}
    // The server doesn't want the player, and then it wants to check the account, and then it sends nonsense
    for packet in
        [[&[0][..], &string("\"You are not on the list\"")].concat(), [&[1][..], &string(""), &[1, 1, 1, 1, 1]].concat(), vec![2, 1]]
    {
        let mut client = start(Version::V1_21).await;
        let mut server = accept(&server).await;
        server.send(&packet).await;
        client.next().await.unwrap();
        drop(server);
        assert_eq!(client.next().await, None);
    }
    // Who only wants to see how many are there
    let mut status = client(&address).await;
    status.send(&handshake(Version::V1_21, "gate", 1, 1)).await;
    status.send(&[0]).await;
    let mut asked = accept(&server).await;
    asked.next().await.unwrap();
    drop((status, asked));
    // Nobody listens there. The port is taken all the same, or the server of another test could get it.
    let closed = TcpSocket::new_v4().unwrap();
    closed.bind("127.0.0.1:0".parse().unwrap()).unwrap();
    let mut late = client(&start_before(closed.local_addr().unwrap(), "1.21.4", Some(&running)).await).await;
    late.send(&handshake(Version::V1_21, "gate", 1, 2)).await;
    while late.next().await.is_some() {}
    running.stop().await;

    let collected = collector.collected();
    let failed = |reason, step| {
        let labels = [("vivianite.backend", "lobby"), ("error.type", reason), ("vivianite.login.step", step)];
        collected.value("vivianite.joins.failed", &labels)
    };
    for (reason, step) in [
        ("client_error", "handshake"),
        ("unsupported_version", "server_version"),
        ("kicked_by_server", "login"),
        ("server_online_mode", "login"),
        ("translation_failed", "login"),
        ("server_unreachable", "server_dial"),
    ] {
        assert_eq!(failed(reason, step), Some(1.0), "{reason}: {:#?}", collected.points);
    }
    let count = |name: &str| collected.points.iter().filter(|((other, _), _)| other == name).map(|(_, it)| it.value).sum::<f64>();
    assert_eq!((count("vivianite.joins.failed"), count("vivianite.joins"), count("vivianite.translation.errors")), (6.0, 0.0, 1.0));
    // Nobody has a trace who hasn't said what they want
    let (logins, steps): (Vec<_>, Vec<_>) = collected.spans.iter().partition(|it| it.parent.is_empty());
    assert_eq!((logins.len(), collected.records.len()), (5, 5));
    assert!(logins.iter().all(|it| it.failed));
    let failed: Vec<_> = steps.iter().filter(|it| it.failed).map(|it| (&*it.name, it.attributes["error.type"].as_str().unwrap())).collect();
    assert_eq!(failed.len(), 5, "{failed:?}");
    assert!(failed.contains(&("login", "kicked_by_server")) && failed.contains(&("server_dial", "server_unreachable")));
    let fault = collected.records.iter().find(|it| it.attributes["vivianite.disconnect.reason"] == "translation_failed").unwrap();
    assert_eq!(fault.attributes["vivianite.translation.packet"], "login 0x02");
    assert_eq!(fault.attributes["vivianite.translation.direction"], "to_client");
    assert!(fault.attributes["vivianite.translation.step"].as_str().is_some_and(|it| it.contains("rotocol")), "{fault:?}");
    assert_eq!(collected.paths_with("not on the list"), [""; 0]);
}

/// With the same version only the bytes are known
#[tokio::test]
async fn who_has_the_version_of_the_server() {
    let collector = Collector::start().await;
    let running = running(&collector, &[("OTEL_METRIC_EXPORT_INTERVAL", "1000")]);
    let (address, server) = start_with("1.21.4", Some(&running)).await;
    let mut client = client(&address).await;
    client.send(&handshake(Version::V1_21_4, "gate", 1, 2)).await;
    client.stream.write_all(&[0xFF; 5000]).await.unwrap();
    let mut server = accept(&server).await;
    server.next().await.unwrap();
    server.stream.read_exact(&mut [0; 5000]).await.unwrap();
    server.stream.write_all(&[0xFE; 3]).await.unwrap();
    client.stream.read_exact(&mut [0; 3]).await.unwrap();
    // Also before it ends
    collector
        .until("bytes", |it| (it.value("vivianite.unread.io", &[("network.io.direction", "receive")]) == Some(3.0)).then_some(()))
        .await;
    drop(client);
    assert_eq!(server.stream.read(&mut [0]).await.unwrap(), 0);
    let received = server.received;
    drop(server);
    collector.until("the end", |it| (it.value("vivianite.connections", &[]) == Some(0.0)).then_some(())).await;
    running.stop().await;
    let collected = collector.collected();
    assert_eq!(sums(&collected, "vivianite.unread.io"), [3.0, (received + 5000) as f64]);
    assert_eq!(sums(&collected, "vivianite.server.io"), [0.0, 0.0]);
    let way = [("vivianite.backend", "lobby"), ("vivianite.client.version", "1.21.4"), ("vivianite.server.version", "1.21.4")];
    assert_eq!(collected.value("vivianite.joins", &way), Some(1.0));
    let left = [("vivianite.backend", "lobby"), ("vivianite.disconnect.reason", "client_left")];
    assert_eq!(collected.value("vivianite.disconnects", &left), Some(1.0));
    assert!(collected.spans.iter().any(|it| it.name == "server_dial"));
}

#[test]
fn is_off_if_nobody_names_a_collector() {
    // It would need a runtime otherwise
    assert!(Running::start(|_| None).is_none());
    assert!(Running::start(|it| (it == "OTEL_SERVICE_NAME").then(|| "gate".into())).is_none());
}

/// The program itself, with its variables and its end
#[cfg(unix)]
#[tokio::test]
async fn the_program_tells_the_rest_when_it_is_asked_to_stop() {
    for is_asleep in [false, true] {
        let collector = Collector::start().await;
        if is_asleep {
            collector.answer_with(ASLEEP);
        }
        let server = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mut program = tokio::process::Command::new(env!("CARGO_BIN_EXE_vivianite"))
            .args(["--server", &server.local_addr().unwrap().to_string(), "--listen", "127.0.0.1:0", "--server-version", "1.21.4"])
            .env("OTEL_EXPORTER_OTLP_ENDPOINT", collector.endpoint())
            .env("OTEL_RESOURCE_ATTRIBUTES", "deployment.environment.name=test")
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .unwrap();
        let mut log = BufReader::new(program.stderr.take().unwrap()).lines();
        let address = loop {
            let line = log.next_line().await.unwrap().unwrap();
            if let Some(it) = line.strip_prefix("INFO backend \"server\": ") {
                break it.to_owned();
            }
        };
        let (mut client, _server) = play(&address, &server).await;
        assert_eq!(collector.requests(), 0);
        let started = Instant::now();
        let pid = program.id().unwrap().to_string();
        assert!(tokio::process::Command::new("kill").arg(pid).status().await.unwrap().success());
        assert!(program.wait().await.unwrap().success());
        let length = started.elapsed();
        assert!(length < Duration::from_secs(if is_asleep { 4 } else { 2 }), "{length:?}");
        assert_eq!(client.next().await, None);
        if !is_asleep {
            let collected = collector.collected();
            assert_eq!(collected.records[0].attributes["vivianite.disconnect.reason"], "shutdown");
            assert_eq!(collected.resource["deployment.environment.name"], "test");
            assert_eq!(collected.spans.len(), 7);
            let left = [("vivianite.backend", "server"), ("vivianite.disconnect.reason", "shutdown")];
            assert_eq!(collected.value("vivianite.disconnects", &left), Some(1.0));
            assert_eq!(collected.points.keys().any(|(name, _)| name == "process.memory.usage"), cfg!(target_os = "linux"));
        }
    }
}
