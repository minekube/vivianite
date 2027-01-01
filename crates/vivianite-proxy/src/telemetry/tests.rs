//! What happens with a collector that is slow, gone or hostile, and how much may ever be stored. `tests/telemetry.rs` has whole
//! connections.

#[path = "../../tests/common/collector.rs"]
#[allow(dead_code)]
mod collector;

use self::collector::{ASLEEP, Collected, Collector, ENDLESS, NOTHING};
use super::exporter::Exporter;
use super::http::Client;
use super::session::SAMPLED;
use super::*;
use std::path::Path;
use std::time::Instant;
use tokio_rustls::TlsAcceptor;
use tokio_rustls::rustls::pki_types::{CertificateDer, PrivateKeyDer};
use tokio_rustls::rustls::{RootCertStore, ServerConfig};
use vivianite::{Connection, ProtocolVersion, Route};

fn settings(endpoint: &str, more: &[(&str, &str)]) -> Settings {
    let all = [&[("OTEL_EXPORTER_OTLP_ENDPOINT", endpoint), ("OTEL_EXPORTER_OTLP_TIMEOUT", "300")], more].concat();
    let find = |name: &str| all.iter().find(|(other, _)| *other == name).map(|(_, value)| (*value).to_owned());
    Settings::read(find, &mut |it| panic!("{it}")).expect("it is on")
}

fn exporter(endpoint: &str) -> Exporter {
    Exporter::new(settings(endpoint, &[])).unwrap()
}

/// A login that worked
fn queue_login(exporter: &Exporter, started_at: u64) {
    let way = Way { backend: "a".into(), client: "1.21", server: "1.8.x" };
    let length = Duration::from_secs(1);
    let login = Login { trace: [1; 16], started_at, length, steps: Steps::default(), way, failed: None };
    exporter.telemetry.queue_login(&mut exporter.telemetry.state(), login);
}

fn started(collected: &Collected) -> Vec<u64> {
    collected.spans.iter().map(|it| it.time.0).collect()
}

fn waiting_and_lost(exporter: &Exporter) -> (usize, u64) {
    let state = exporter.telemetry.state();
    (state.logins.len(), state.lost_logins)
}

/// Nobody listens there
fn gone() -> String {
    format!("http://{}", std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap())
}

fn session(exporter: &Exporter) -> Session {
    Session::new(Some(&(Arc::clone(&exporter.telemetry), Arc::from("lobby"))))
}

#[tokio::test]
async fn only_so_much_waits_for_a_collector_that_is_gone() {
    let exporter = exporter(&gone());
    for number in 0..MOST_WAITING as u64 + 88 {
        queue_login(&exporter, number);
        let session = session(&exporter);
        session.greeted(ProtocolVersion::V1_21, true);
        session.ends_because(EndReason::ServerUnreachable);
    }
    exporter.export().await;
    let state = exporter.telemetry.state();
    // Each session is a login, too
    assert_eq!((state.logins.len(), state.lost_logins), (MOST_WAITING, MOST_WAITING as u64 + 2 * 88));
    assert_eq!((state.ends.len(), state.lost_ends), (MOST_WAITING, 88));
    assert_eq!((state.sessions.len(), state.joining), (0, 0));
    // One request for each signal
    assert_eq!(state.failed_exports, [1, 1, 1]);
    // All of it, whatever happens
    let most = (size_of::<Login>() + size_of::<End>()) * MOST_WAITING;
    assert!(most <= 320 * 1024, "{most}");
    // And for each connection, with its place in the list
    let each = size_of::<Watched>() + size_of::<(u64, (Arc<Watched>, Counts))>() + 64;
    assert!(each <= 640, "{each}");
}

#[tokio::test]
async fn tries_again_only_what_can_work_later() {
    let collector = Collector::start().await;
    let exporter = exporter(&collector.endpoint());
    queue_login(&exporter, 1);
    for status in [503, 429, NOTHING, ASLEEP] {
        collector.answer_with(status);
        exporter.export().await;
        assert_eq!(waiting_and_lost(&exporter), (1, 0), "{status}");
    }
    collector.answer_with(200);
    queue_login(&exporter, 2);
    exporter.export().await;
    assert_eq!(started(&collector.collected()), [1, 2]);

    // It will never take this one
    collector.answer_with(400);
    queue_login(&exporter, 3);
    exporter.export().await;
    collector.answer_with(200);
    queue_login(&exporter, 4);
    exporter.export().await;
    assert_eq!((started(&collector.collected()), waiting_and_lost(&exporter)), (vec![1, 2, 4], (0, 1)));
    let lost = collector.collected().value("vivianite.telemetry.lost", &[("signal", "traces")]);
    assert_eq!(lost, Some(1.0));
}

/// Neither the time nor the memory is up to the collector
#[tokio::test]
async fn a_collector_that_never_stops_talking() {
    let collector = Collector::start().await;
    let exporter = exporter(&collector.endpoint());
    collector.answer_with(ENDLESS);
    queue_login(&exporter, 1);
    let started = Instant::now();
    exporter.export().await;
    assert!(started.elapsed() < Duration::from_secs(1));
    // It has said that it is well
    assert_eq!(waiting_and_lost(&exporter), (0, 0));
}

#[tokio::test]
async fn the_end_waits_only_so_long() {
    let collector = Collector::start().await;
    collector.answer_with(ASLEEP);
    let mut settings = settings(&collector.endpoint(), &[]);
    settings.targets.iter_mut().flatten().for_each(|it| it.timeout = Duration::from_secs(60));
    let slow = Exporter::new(settings).unwrap();
    queue_login(&slow, 1);
    let started = Instant::now();
    slow.stop().await;
    let length = started.elapsed();
    assert!(length >= Duration::from_secs(2) && length < Duration::from_secs(3), "{length:?}");
}

#[tokio::test]
async fn what_a_collector_rejects_is_lost() {
    let collector = Collector::start().await;
    let exporter = exporter(&collector.endpoint());
    collector.reject(3);
    // One span each
    (1..=5).for_each(|it| queue_login(&exporter, it));
    exporter.export().await;
    assert_eq!(waiting_and_lost(&exporter), (0, 3));
    assert_eq!(exporter.telemetry.state().failed_exports, [1, 1, 0]);
    // More than there were
    collector.reject(u64::MAX / 2);
    queue_login(&exporter, 6);
    exporter.export().await;
    assert_eq!(waiting_and_lost(&exporter), (0, 4));
}

#[tokio::test]
async fn sends_much_in_several_requests() {
    let collector = Collector::start().await;
    let exporter = exporter(&collector.endpoint());
    (1..=200).for_each(|it| queue_login(&exporter, it));
    exporter.export().await;
    let collected = collector.collected();
    assert_eq!(started(&collected), (1..=200).collect::<Vec<_>>());
    // Four of them, and the metrics
    assert_eq!(collected.bodies.len(), 5);
}

/// What came meanwhile isn't thrown away, also if it pushed out what is sent right now
#[tokio::test]
async fn what_comes_during_a_request_stays() {
    let collector = Collector::start().await;
    let exporter = exporter(&collector.endpoint());
    queue_login(&exporter, 0);
    let fill = async {
        tokio::task::yield_now().await;
        (1..=MOST_WAITING as u64).for_each(|it| queue_login(&exporter, it));
    };
    tokio::join!(exporter.export(), fill);
    let collected = started(&collector.collected());
    assert!((1..=MOST_WAITING as u64).all(|it| collected.iter().filter(|other| **other == it).count() == 1), "{collected:?}");
    assert_eq!(waiting_and_lost(&exporter).0, 0);
}

/// With the certificate of the tests, which no authority has signed
#[tokio::test]
async fn https() {
    let certificate = CertificateDer::from_slice(include_bytes!("../../tests/common/certificate.der"));
    let key = PrivateKeyDer::try_from(&include_bytes!("../../tests/common/key.der")[..]).unwrap();
    #[allow(deprecated)]
    let provider = Arc::new(tokio_rustls::rustls::crypto::ring::default_provider());
    let server = ServerConfig::builder_with_provider(provider).with_safe_default_protocol_versions().unwrap();
    let server = server.with_no_client_auth().with_single_cert(vec![certificate.clone()], key).unwrap();
    let collector = Collector::start_with(Some(TlsAcceptor::from(Arc::new(server)))).await;
    let port = collector.address.port();

    let mut roots = RootCertStore::empty();
    roots.add(certificate).unwrap();
    for (host, is_trusted, outcome) in [("localhost", true, (0, 0)), ("127.0.0.1", true, (0, 0)), ("localhost", false, (1, 0))] {
        let settings = settings(&format!("https://{host}:{port}"), &[]);
        let exporter =
            if is_trusted { Exporter::with(settings, Client::trusting(roots.clone())) } else { Exporter::new(settings).unwrap() };
        queue_login(&exporter, 7);
        exporter.export().await;
        assert_eq!(waiting_and_lost(&exporter), outcome, "{host}");
    }
    assert_eq!(started(&collector.collected()), [7, 7]);
    // Without encryption it isn't tried
    let exporter = exporter(&format!("http://localhost:{port}"));
    queue_login(&exporter, 8);
    exporter.export().await;
    assert_eq!(waiting_and_lost(&exporter), (1, 0));
}

/// Whatever clients claim to be
#[tokio::test]
async fn labels_have_few_values() {
    let collector = Collector::start().await;
    let exporter = exporter(&collector.endpoint());
    for number in 0..3000 {
        let session = session(&exporter);
        session.greeted(ProtocolVersion::from_number(number), true);
        session.ends_because(EndReason::UnsupportedVersion);
    }
    exporter.export().await;
    let collected = collector.collected();
    let labels = [("vivianite.backend", "lobby"), ("error.type", "unsupported_version"), ("vivianite.login.step", "server_version")];
    assert_eq!(collected.value("vivianite.joins.failed", &labels), Some(3000.0));
    let mut series = BTreeMap::<&str, usize>::new();
    collected.points.keys().for_each(|(metric, _)| *series.entry(metric).or_default() += 1);
    assert!(series.values().all(|it| *it <= LoginStep::ALL.len()), "{series:?}");
    // The logins say it, with a name that is known
    let versions: std::collections::BTreeSet<_> =
        collected.records.iter().map(|it| it.attributes["vivianite.client.version"].to_string()).collect();
    assert!(versions.contains("\"unknown\"") && versions.len() <= ProtocolVersion::ALL.len() + 1);
}

/// Who leaves as the program ends, and who did before that
#[tokio::test]
async fn who_is_there_at_the_stop_leaves_because_of_it() {
    let collector = Collector::start().await;
    let exporter = exporter(&collector.endpoint());
    let [silent, joining, kicked, unread] = [(); 4].map(|()| session(&exporter));
    for it in [&joining, &kicked, &unread] {
        it.greeted(ProtocolVersion::V1_21, true);
    }
    kicked.ends_because(EndReason::KickedByServer);
    unread.has_version(ProtocolVersion::V1_21);
    unread.is_unread();
    exporter.stop().await;
    // Nothing happens twice
    drop((silent, joining, kicked, unread));
    let collected = collector.collected();
    let failed = |reason, step| {
        let labels = [("vivianite.backend", "lobby"), ("error.type", reason), ("vivianite.login.step", step)];
        collected.value("vivianite.joins.failed", &labels)
    };
    assert_eq!(failed("shutdown", "server_version"), Some(1.0));
    assert_eq!(failed("kicked_by_server", "server_version"), Some(1.0));
    // The one that never said anything is nobody
    assert_eq!(failed("shutdown", "handshake"), None);
    let left = [("vivianite.backend", "lobby"), ("vivianite.disconnect.reason", "shutdown")];
    assert_eq!(collected.value("vivianite.disconnects", &left), Some(1.0));
    assert_eq!((collected.records.len(), collected.value("vivianite.connections", &[])), (3, Some(0.0)));
    assert_eq!(exporter.telemetry.state().ends.len(), 0);
}

#[tokio::test]
async fn measures_one_of_so_many_packets() {
    let exporter = exporter(&gone());
    let session = session(&exporter);
    let mut meter = session.meter();
    let measured = (0..SAMPLED * 10).filter(|_| {
        let started = meter.start();
        meter.stop(Direction::Clientbound, started);
        started.is_some()
    });
    assert_eq!(measured.count(), 10);
    let [client, server] = exporter.telemetry.translations.each_ref().map(|it| it.durations().counts.iter().sum::<u64>());
    assert_eq!((client, server), (10, 0));
}

#[test]
fn nothing_happens_without_telemetry() {
    let session = Session::new(None);
    session.greeted(ProtocolVersion::V1_21, true);
    let mut meter = session.meter();
    assert!(meter.start().is_none());
    let route = Route::new(ProtocolVersion::V1_21, ProtocolVersion::V1_8).unwrap();
    meter.server_packet(&[2], &Connection::new(Arc::new(route), Box::new(|| 0), || 0));
    meter.plays();
    // Two pointers for each player
    assert_eq!(size_of::<Session>() + size_of::<Meter>(), 16);
}

/// The numbers in `docs/telemetry.md`: `cargo test --release -p vivianite-proxy -- --ignored --nocapture what_it_costs`
#[tokio::test]
#[ignore = "measures"]
async fn what_it_costs() {
    const PACKETS: u32 = 20_000_000;
    let exporter = exporter(&gone());
    let on = session(&exporter);
    on.greeted(ProtocolVersion::V1_21, true);
    let route = Arc::new(Route::new(ProtocolVersion::V1_21, ProtocolVersion::V1_8).unwrap());
    let connection = Connection::new(route, Box::new(|| 0), || 0);
    for (name, session) in [("off", Session::new(None)), ("on", on)] {
        let mut meter = session.meter();
        let started = Instant::now();
        for _ in 0..PACKETS {
            let packet = std::hint::black_box(&[9_u8; 30][..]);
            meter.server_packet(packet, &connection);
            let started = meter.start();
            meter.stop(Direction::Clientbound, started);
            meter.to_client(packet);
            meter.plays();
        }
        println!("{name}: {:.2} ns for each packet", started.elapsed().as_nanos() as f64 / f64::from(PACKETS));
    }
    let started = Instant::now();
    (0..PACKETS).for_each(|_| _ = std::hint::black_box(Instant::now()));
    println!("asking for the time: {:.2} ns", started.elapsed().as_nanos() as f64 / f64::from(PACKETS));
    let sessions: Vec<_> = (0..1000).map(|_| self::session(&exporter)).collect();
    sessions.iter().for_each(|it| it.greeted(ProtocolVersion::V1_21, true));
    let started = Instant::now();
    let size = exporter.telemetry.metrics(Path::new("/")).len();
    println!("a report with 1000 connections: {size} bytes in {:?}", started.elapsed());
    println!("each connection: {} bytes", size_of::<Watched>() + size_of::<(u64, (Arc<Watched>, Counts))>());
}
