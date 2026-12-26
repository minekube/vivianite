//! The answers of the real ViaVersion, ViaBackwards and ViaRewind, see tools/java-oracle
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;
use vivianite::packets::SETS;
use vivianite::{Connection, Direction, ErrorKind, Input, MappedTo, Output, ProtocolVersion, Route, State, Verdict, find_path, types};

fn folder() -> PathBuf {
    let folder = std::env::var_os("VIVIANITE_ANSWERS").map(PathBuf::from);
    folder.unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tools/java-oracle/answers"))
}

fn answers(file: &str) -> Vec<Vec<String>> {
    let text = std::fs::read_to_string(folder().join(file)).unwrap();
    text.lines().map(|it| it.split(' ').map(str::to_owned).collect()).collect()
}

fn bytes(hex: &str) -> Vec<u8> {
    let digit = |it: u8| (it as char).to_digit(16).unwrap() as u8;
    if hex == "-" { Vec::new() } else { hex.as_bytes().chunks(2).map(|it| digit(it[0]) << 4 | digit(it[1])).collect() }
}

fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() { "-".into() } else { bytes.iter().map(|it| format!("{it:02x}")).collect() }
}

fn version(number: &str) -> ProtocolVersion {
    ProtocolVersion::from_number(number.parse().unwrap())
}

/// `String.hashCode()`
fn java_hash(text: &str) -> i32 {
    text.encode_utf16().fold(0_i32, |hash, unit| hash.wrapping_mul(31).wrapping_add(unit.into()))
}

/// All pairs with one step in between
fn neighbours() -> impl Iterator<Item = (ProtocolVersion, ProtocolVersion)> {
    let all = ProtocolVersion::ALL;
    let pairs = all.iter().flat_map(move |&client| all.iter().map(move |&server| (client, server)));
    pairs.filter(|&(client, server)| find_path(client, server).is_some_and(|it| it.len() == 1))
}

#[test]
fn paths() {
    let answers = answers("paths.txt");
    assert_eq!(answers.len(), ProtocolVersion::ALL.len().pow(2));
    for line in answers {
        let (client, server) = (version(&line[0]), version(&line[1]));
        // Java has no path for the same version, here it is one without steps
        let path = find_path(client, server).filter(|it| !it.is_empty());
        let names = path.map(|it| it.iter().map(|step| step.name).collect::<Vec<_>>());
        let expected = (line[2] != "-").then(|| (line[2].parse().unwrap(), line[3].parse().unwrap()));
        assert_eq!(names.as_ref().map(|it| (it.len(), java_hash(&it.join(" ")))), expected, "{client} on {server}: {names:?}");
    }
}

#[test]
fn packets() {
    let expected: BTreeSet<_> = answers("packets.txt").iter().map(|it| it.join(" ")).collect();
    let ours = SETS.iter().map(|set| {
        let direction = if set.direction == Direction::Clientbound { "to-client" } else { "to-server" };
        let names = set.types.iter().map(|it| it.name).collect::<Vec<_>>().join(" ");
        format!("{} {direction} {} {names}", set.name, format!("{:?}", set.state).to_uppercase())
    });
    assert_eq!(ours.collect::<BTreeSet<_>>(), expected);
}

#[test]
fn handlers() {
    let mut expected = BTreeMap::<String, BTreeSet<String>>::new();
    for line in answers("handlers.txt") {
        expected.entry(line[0].clone()).or_default().insert(line[1..].join(" "));
    }
    let mut ported = BTreeMap::<&str, BTreeSet<String>>::new();
    for (client, server) in neighbours() {
        let route = match Route::new(client, server) {
            Ok(route) => route,
            Err(error) if matches!(error.kind(), ErrorKind::NotPorted(_)) => continue,
            Err(error) => panic!("{client} on {server}: {error}"),
        };
        assert_eq!(route.problems().collect::<Vec<_>>(), []);
        for (step, direction, state, id, to, is_read) in route.mappings() {
            let direction = if direction == Direction::Clientbound { "to-client" } else { "to-server" };
            let state = format!("{state:?}").to_uppercase();
            let to = if let MappedTo::Packet(to) = to { to.id.to_string() } else { "-".into() };
            let action = if is_read { "read" } else { "renumber" };
            ported.entry(step).or_default().insert(format!("{direction} {state} {id} {to} {action}"));
        }
    }
    assert!(!ported.is_empty());
    println!("{} of {} steps have the same handlers as in Java", ported.len(), expected.len());
    for (step, mappings) in ported {
        assert_eq!(&mappings, &expected[step], "{step}");
    }
}

#[test]
fn types_read_and_write_as_java() {
    let mut names = BTreeSet::new();
    let mut ported = BTreeMap::new();
    for line in answers("types.txt") {
        names.insert(line[0].clone());
        let Some((name, again)) = types::ALL.iter().find(|it| it.0 == line[0]) else { continue };
        let data = bytes(&line[1]);
        let mut input = Input::new(&data, 512);
        let mut output = Vec::new();
        let result = again(&mut input, &mut output);
        match line[2].as_str() {
            "error" => assert!(result.is_err(), "{name}: Java can't read {}", line[1]),
            expected => {
                assert_eq!(result, Ok(()), "{name}: {}", line[1]);
                assert_eq!((hex(&output).as_str(), input.remaining()), (expected, 0), "{name}: {}", line[1]);
            }
        }
        *ported.entry(*name).or_insert(0) += 1;
    }
    println!("{} of {} types equal, {} values", ported.len(), names.len(), ported.values().sum::<i32>());
    assert_eq!(ported.len(), types::ALL.len(), "a type has another name in Java");
}

/// Plays what Java has written down and expects the same packets at the same places
fn play(file: &str, connect: fn(Arc<Route>) -> Connection) -> usize {
    let lines = answers(file);
    let mut lines = lines.iter().enumerate().peekable();
    let mut session = None;
    let mut packets = 0;
    while let Some((number, line)) = lines.next() {
        if line[0] == "session" {
            session = Some(connect(Arc::new(Route::new(version(&line[1]), version(&line[2])).unwrap())));
            continue;
        }
        let place = format!("{file}:{}: {}", number + 1, line.join(" "));
        let connection = session.as_mut().unwrap();
        let mut packet = bytes(&line[1]);
        let mut output = Vec::new();
        let result = match line[0].as_str() {
            ">to-client" => connection.clientbound(&mut packet, &mut output),
            ">to-server" => connection.serverbound(&mut packet, &mut output),
            _ => panic!("{place}"),
        };
        let mut ours: Vec<_> = output
            .iter()
            .map(|it| match it {
                Output::ToClient(it) => format!("+to-client {}", hex(it)),
                Output::ToServer(it) => format!("+to-server {}", hex(it)),
            })
            .collect();
        ours.push(match &result {
            Ok(Verdict::Pass) => format!("=pass {}", hex(&packet)),
            Ok(Verdict::Cancel) => "=cancel".into(),
            Err(_) => "=error".into(),
        });
        let name = |state: State| format!("{state:?}").to_uppercase();
        if result.is_ok() {
            let states = [Direction::Clientbound, Direction::Serverbound].map(|it| name(connection.state(it)));
            ours.push(format!("state {}", states.join(" ")));
        }
        let mut expected = Vec::new();
        while let Some((_, event)) = lines.next_if(|(_, it)| !it[0].starts_with('>') && it[0] != "session") {
            expected.push(event.join(" "));
        }
        assert_eq!(ours, expected, "{place}\n{result:?}");
        packets += 1;
    }
    packets
}

#[test]
fn sessions() {
    let mut files: Vec<_> = std::fs::read_dir(folder()).unwrap().map(|it| it.unwrap().file_name().into_string().unwrap()).collect();
    files.retain(|it| it.starts_with("sessions-"));
    files.sort();
    assert!(!files.is_empty());
    for file in files {
        let folded = play(&file, Connection::new);
        assert_eq!(play(&file, Connection::plain), folded);
        println!("{file}: {folded} packets equal, folded and plain");
    }
}
