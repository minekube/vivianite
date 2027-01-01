//! The answers of the real ViaVersion, ViaBackwards and ViaRewind, see tools/java-oracle
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

#[path = "java/connections.rs"]
mod connections;

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;
use vivianite::inside::{Json, SerializerVersion};
use vivianite::nbt::{Limiter, List, Reader, Tag, Text};
use vivianite::packets::SETS;
use vivianite::{
    Clock, Connection, Direction, Error, ErrorKind, Input, KeyRequest, MappedTo, Output, ProtocolVersion, Random, Route, Settings, State,
    Verdict, data, find_path, inside, types,
};

fn folder() -> PathBuf {
    let folder = std::env::var_os("VIVIANITE_ANSWERS").map(PathBuf::from);
    folder.unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tools/java-oracle/answers"))
}

fn answers(file: &str) -> Vec<Vec<String>> {
    let text = std::fs::read_to_string(folder().join(file)).unwrap();
    let lines: Vec<_> = text.lines().collect();
    // A long line that was there before has only its number
    let whole = |line: &&'_ str| line.strip_prefix('@').map_or(*line, |it| lines[it.parse::<usize>().unwrap() - 1]).to_owned();
    lines.iter().map(|it| whole(it).split(' ').map(str::to_owned).collect()).collect()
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

fn named(name: &str) -> ProtocolVersion {
    // The first name of `26.1-26.1.2` stands for all of them
    let is_it = |it: &str| it == name || it.strip_prefix(name).is_some_and(|rest| rest.starts_with('-'));
    ProtocolVersion::ALL.iter().copied().find(|it| it.name().is_some_and(is_it)).unwrap()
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
            let to = match to {
                MappedTo::Packet(to) => to.id.to_string(),
                MappedTo::Same => id.to_string(),
                MappedTo::Nothing => "-".into(),
            };
            let action = if is_read { "read" } else { "renumber" };
            ported.entry(step).or_default().insert(format!("{direction} {state} {id} {to} {action}"));
        }
    }
    assert!(!ported.is_empty());
    println!("{} of {} steps have the same handlers as in Java", ported.len(), expected.len());
    for (step, mappings) in ported {
        let different: Vec<_> = mappings.symmetric_difference(&expected[step]).collect();
        assert!(different.is_empty(), "{step}: {different:?}");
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

/// What the made up server has sent, `instrument_0` to `instrument_7` and so on
#[derive(Default)]
struct Sent(std::cell::OnceCell<Vec<(String, Vec<String>)>>);

impl inside::SyncedNames for Sent {
    fn name(&self, registry: &str, id: i32) -> Option<Option<&str>> {
        let names = |registry: &String| (registry.clone(), (0..8).map(|it| format!("{registry}_{it}")).collect());
        let all = self.0.get_or_init(|| answers("components.txt")[0][1..].iter().map(names).collect());
        let (_, names) = all.iter().find(|it| it.0 == registry)?;
        Some(usize::try_from(id).ok().and_then(|it| names.get(it)).map(String::as_str))
    }
}

/// Every component of the ported versions: its bytes, its hash, and what a step makes of it
#[test]
fn components() {
    let sent = Sent::default();
    let mut counts = BTreeMap::<String, usize>::new();
    let mut different = BTreeMap::<String, (usize, String)>::new();
    let mut names = BTreeMap::new();
    for line in answers("components.txt").into_iter().skip(1) {
        let is_tag = line[0].ends_with("tag");
        let is_after = is_tag || matches!(line[3].as_str(), "to" | "to-server");
        let tester = inside::ComponentTester::new(named(&line[1]), named(&line[2]), is_after).unwrap();
        let id = line[if is_tag { 3 } else { 4 }].parse().unwrap();
        let mut check = |what: &str, ours: String, expected: &str| {
            *counts.entry(what.into()).or_default() += 1;
            if ours != expected {
                let key = format!("{what} {} {} {} {}", line[1], line[2], line[3], tester.names().nth(id as usize).unwrap().unwrap_or("?"));
                let entry = different.entry(key).or_insert_with(|| (0, format!("{}\n  Java {expected}\n  ours {ours}", line.join(" "))));
                entry.0 += 1;
            }
        };
        let show = |result: Result<Vec<u8>, vivianite::Error>| result.map_or_else(|_| "error".into(), |it| hex(&it));
        if line[0] == "totag" {
            let input = (line[4] != "removed").then(|| bytes(&line[4]));
            let tag = tester.to_tag(id, input.as_deref()).and_then(|it| {
                let mut bytes = Vec::new();
                it.write(&mut bytes)?;
                Ok(bytes)
            });
            check("to tags", show(tag), &line[5]);
        } else if line[0] == "fromtag" {
            check("from tags", show(tester.from_tag(&tag_of(&line[4]))), &line[5]);
        } else if line[0] == "value" {
            names.insert((line[1].clone(), line[2].clone(), is_after, id), line[5].clone());
            let data = bytes(&line[6]);
            check("values", show(tester.again(id, &mut Input::new(&data, 512))), &line[7]);
            if line[7] != "error" && line[8] != "?" {
                // Air with an amount has a hash of its own, also in a list of items, but is written as nothing
                let is_as_read = line[7] == "00" || tester.has_items(id).unwrap();
                let hash = tester.hash(id, &if is_as_read { data } else { bytes(&line[7]) }, &sent);
                check("hashes", hash.map_or("error".into(), |it| it.map_or("-".into(), |it| (it as i32).to_string())), &line[8]);
            }
        } else {
            let result = tester.change(id, &mut Input::new(&bytes(&line[5]), 512));
            if result.as_ref().is_err_and(|it| matches!(it.kind(), ErrorKind::NotPorted(_))) {
                *counts.entry("changes not ported".into()).or_default() += 1;
            } else {
                check("changes", show(result), &line[6]);
            }
        }
    }
    println!("components: {counts:?}");
    for (what, (count, example)) in &different {
        println!("{count} different: {what}\n  {example}");
    }
    assert!(different.is_empty());
    for ((client, server, is_after, id), name) in names {
        let tester = inside::ComponentTester::new(named(&client), named(&server), is_after).unwrap();
        assert_eq!(tester.names().nth(id as usize).unwrap(), Some(name.as_str()));
    }
}

/// What the oracle has as every random number
const RANDOM: i64 = 0x0123_4567_89AB_CDEF;

thread_local! {
    /// How many ticks of the game the session has had
    static TICKS: Cell<i64> = const { Cell::new(0) };
}

/// When the oracle believes to be, in milliseconds. It only goes on with the ticks.
fn time() -> i64 {
    1_700_000_000_123 + TICKS.get() * 50
}

fn authenticates(request: &KeyRequest) -> bool {
    match request {
        KeyRequest::Rsa { should_authenticate, .. } | KeyRequest::X25519 { should_authenticate, .. } => *should_authenticate,
    }
}

/// What clients before 1.8 get is packed, and two libraries pack the same in different ways. So everything is compared as it was before, and
/// lengths of what is packed are left out.
fn unpacked(event: &str) -> String {
    let Some((name, packet)) = event.split_once(' ').filter(|it| matches!(it.0, "+to-client" | "=pass")) else { return event.to_owned() };
    let mut packet = bytes(packet);
    let unpack = |from: &[u8]| miniz_oxide::inflate::decompress_to_vec_zlib(from).unwrap();
    let number = |from: &[u8]| from.iter().fold(0, |all, it| all << 8 | usize::from(*it));
    match packet.as_slice() {
        // x, z, whether it is whole, two masks, the length
        [0x21, rest @ ..] => {
            let (head, content) = rest.split_at(17);
            let (content, more) = content.split_at(number(&head[13..]));
            packet = [&[0x21], &head[..13], &unpack(content), more].concat();
        }
        // How many, the length, whether there is light of the sky. Behind it x, z and two masks of each.
        [0x26, rest @ ..] => {
            let (head, content) = rest.split_at(7);
            let (content, places) = content.split_at(number(&head[2..6]));
            packet = [&[0x26], &head[..2], &head[6..], &unpack(content), places].concat();
        }
        // The length of a payload, behind its name
        [0x3F, length, rest @ ..] => {
            let (channel, content) = rest.split_at((*length).into());
            // Now and then the server says more than there should be
            if number(&content[..2]) == content.len() - 2 {
                packet = [&[0x3F], channel, &content[2..]].concat();
            }
        }
        _ => {}
    }
    // Tags of items, which are the only ones that are packed for themselves
    let mut plain = Vec::new();
    let mut rest = packet.as_slice();
    while let [first, others @ ..] = rest {
        if let [_, _, 0x1F, 0x8B, 8, ..] = rest
            && let Some(tag) = rest.get(12..number(&rest[..2]) + 2 - 8)
            && let Ok(tag) = miniz_oxide::inflate::decompress_to_vec(tag)
        {
            plain.extend(tag);
            rest = &rest[number(&rest[..2]) + 2..];
        } else {
            plain.push(*first);
            rest = others;
        }
    }
    format!("{name} {}", hex(&plain))
}

/// Plays what Java has written down and expects the same packets at the same places.
///
/// Gives how many packets are equal, and how often each thing that has no port yet has ended a session
fn play(file: &str, connect: fn(Arc<Route>, Random, Clock) -> Connection) -> (usize, BTreeMap<String, usize>) {
    let lines = answers(file);
    let mut lines = lines.iter().enumerate().peekable();
    let mut session = None;
    let mut chain = None;
    let mut is_packed = false;
    let mut packets = 0;
    let mut not_ported = BTreeMap::new();
    while let Some((number, line)) = lines.next() {
        if line[0] == "session" {
            let route = {
                let is_set = |name| line.iter().any(|it| it == name);
                let settings = if is_set("via-proxy") {
                    Settings::VIA_PROXY
                } else {
                    Settings {
                        emulate_26_3_biome_zoom: is_set("zooms-biomes"),
                        reads_1_20_5_click_items: is_set("reads-clicks"),
                        ..Settings::default()
                    }
                };
                Route::with_settings(version(&line[1]), version(&line[2]), settings).unwrap()
            };
            is_packed = line[1].parse::<i32>().unwrap() < 47 && line[0] == "session";
            TICKS.set(0);
            session = Some(connect(Arc::new(route), Box::new(|| RANDOM), time));
            continue;
        }
        if line[0] == "chain" {
            let route = chain.get_or_insert_with(|| {
                let handlers = std::fs::read_to_string(folder().join("handlers.txt")).unwrap();
                let route = Route::outline(version(&line[1]), version(&line[2]), &handlers).unwrap();
                assert_eq!(route.problems().collect::<Vec<_>>(), []);
                Arc::new(route)
            });
            let connection = session.insert(connect(Arc::clone(route), Box::new(|| RANDOM), time));
            connection.play_at_once().unwrap();
            continue;
        }
        let place = format!("{file}:{}: {}", number + 1, line.join(" "));
        let Some(connection) = session.as_mut() else { continue };
        if line[0] == "entity" {
            connection.track(&line[1], line[2].parse().unwrap(), &line[3]).unwrap();
            continue;
        }
        let mut packet = bytes(&line[1]);
        let mut output = Vec::new();
        let result = match line[0].as_str() {
            ">to-client" => connection.clientbound(&mut packet, &mut output),
            ">to-server" => connection.serverbound(&mut packet, &mut output),
            ">tick" => (0..u16::from_be_bytes([packet[0], packet[1]]))
                .try_for_each(|_| {
                    TICKS.set(TICKS.get() + 1);
                    connection.tick(&mut output)
                })
                .map(|()| Verdict::Cancel),
            _ => panic!("{place}"),
        };
        let mut expected = Vec::new();
        while let Some((_, event)) = lines.next_if(|(_, it)| !it[0].starts_with('>') && !["session", "chain"].contains(&it[0].as_str())) {
            expected.push(event.join(" "));
        }
        // Java sends some packets later, and we say so by sending the one before them ourselves
        if let Some(at) = expected.iter().position(|it| it.starts_with('=')).filter(|at| expected.len() > at + 2) {
            let own = std::mem::replace(&mut expected[at], "=cancel".into());
            let state = expected.len() - 1;
            expected[at..state].rotate_left(1);
            if let Some(packet) = own.strip_prefix("=pass ") {
                expected.insert(at, format!("+{} {packet}", &line[0][1..]));
            }
        }
        // We are who owns the connection: the answer of Java, or none if it doesn't like the key of the server
        let asked = output.iter().find_map(|it| if let Output::ExchangeKeys(it) = it { Some(authenticates(it)) } else { None });
        let mut answer = String::new();
        if asked.is_some() {
            match expected.iter().find(|it| it.starts_with("+exchange-keys")) {
                Some(line) => {
                    let parts: Vec<_> = line.split(' ').collect();
                    answer = parts[2..].join(" ");
                    connection.answer_keys(bytes(parts[2]), bytes(parts[3]), &mut output).unwrap();
                }
                None => {
                    assert_eq!(expected, ["=error"], "{place}");
                    session = None;
                    continue;
                }
            }
        }
        let mut ours: Vec<_> = output
            .iter()
            .map(|it| match it {
                Output::ExchangeKeys(it) => format!("+exchange-keys {} {answer}", authenticates(it)),
                Output::Disconnect(it) => format!("+disconnect {}", hex(it.as_bytes())),
                Output::Transfer { host, port } => format!("+transfer {} {port}", hex(host.as_bytes())),
                Output::ToClient(it) => format!("+to-client {}", hex(it)),
                Output::ToServer(it) => format!("+to-server {}", hex(it)),
                Output::ReadFromServer(it) => format!("+read-from-server {} {}", it.bits, it.compression_threshold),
                Output::WriteToServer(it) => format!("+write-to-server {} {}", it.bits, it.compression_threshold),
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
        if let Err(ErrorKind::NotPorted(what)) = result.as_ref().map_err(|it| it.kind()) {
            *not_ported.entry((*what).to_owned()).or_default() += 1;
            session = None;
            continue;
        }
        // Java only notices a text that isn't there when it writes it, and by then another step can have thrown the packet away
        let is_missing = matches!(result.as_ref().map_err(|it| it.kind()), Err(ErrorKind::Malformed("something that isn't there")));
        if is_missing && expected.first().is_some_and(|it| it == "=cancel") {
            session = None;
            continue;
        }
        if is_packed && ours != expected {
            [&mut ours, &mut expected].into_iter().flatten().for_each(|it| *it = unpacked(it));
        }
        assert_eq!(ours, expected, "{place}\n{result:?}");
        packets += 1;
    }
    (packets, not_ported)
}

#[test]
fn sessions() {
    let mut files: Vec<_> = std::fs::read_dir(folder()).unwrap().map(|it| it.unwrap().file_name().into_string().unwrap()).collect();
    files.retain(|it| it.starts_with("sessions-") || it.starts_with("chain-"));
    files.sort();
    assert!(!files.is_empty());
    for file in files {
        let folded = play(&file, Connection::new);
        assert_eq!(play(&file, Connection::plain), folded);
        println!("{file}: {} packets equal, folded and plain. Sessions that ended at something not ported: {:?}", folded.0, folded.1);
    }
}

/// FNV-1a with 64 bits
struct Hash(u64);

impl Hash {
    fn bytes(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 = (self.0 ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
        }
    }

    fn id(&mut self, id: Option<i32>) {
        self.bytes(&id.unwrap_or(-1).to_le_bytes());
    }

    fn text(&mut self, text: Option<&str>) {
        self.bytes(text.map_or(&[0], str::as_bytes));
        self.id(None);
    }
}

fn hash(fill: impl FnOnce(&mut Hash)) -> String {
    let mut hash = Hash(0xcbf2_9ce4_8422_2325);
    fill(&mut hash);
    format!("{:x}", hash.0)
}

fn hash_mapped(name: &str, registry: &data::Mapped) -> String {
    hash(|hash| {
        // Java has classes for what goes both ways and for particles that never call themselves an identity
        let is_plain = registry.back.is_none() || matches!(name, "mob_effects" | "potions");
        let can_be_identity = name != "particles" && (registry.names.is_some() || is_plain);
        let is_identity = can_be_identity && registry.is_full_identity();
        hash.id(Some(is_identity.into()));
        (-1..=(registry.ids.size as i32).min(1 << 17)).for_each(|id| hash.id(registry.ids.get(id)));
        if let Some(back) = &registry.back {
            (-1..=(back.size as i32).min(1 << 17)).for_each(|id| hash.id(back.get(id)));
        }
        if let Some((names, mapped_names)) = registry.names {
            for id in 0..=(registry.ids.size as i32).min(1 << 17) {
                let name = names.get(id);
                hash.text(name);
                if let Some(name) = name {
                    hash.id(registry.id(name));
                    hash.text(registry.new_name(name));
                }
            }
            for id in 0..=(registry.ids.mapped_size as i32).min(1 << 17) {
                let name = mapped_names.get(id);
                hash.text(name);
                if let Some(name) = name {
                    hash.id(registry.mapped_id(name));
                    hash.text(registry.old_name(name));
                }
            }
        }
    })
}

/// A line for each registry of a step, as Java writes it
fn hash_step(&(owner, from, to, step): &(&str, &str, &str, &data::StepData)) -> Vec<(String, String)> {
    let mut lines = Vec::new();
    let mut add = |what: &str, hash| lines.push((format!("{owner} {from} {to} {what}"), hash));
    macro_rules! registries {
        ($($name:ident)*) => { $(if let Some(it) = &step.$name { add(stringify!($name), hash_mapped(stringify!($name), it)); })* };
    }
    registries!(block_states blocks items sounds entities particles argument_types slot_displays recipe_serializers data_components
        attributes block_entities statistics menus enchantments paintings fluids mob_effects potions);
    let tags = &step.tags;
    for (name, table) in [("block", &tags.blocks), ("item", &tags.items), ("entity_type", &tags.entities), ("fluid", &tags.fluids)] {
        let Some(table) = table else { continue };
        let hash = hash(|hash| {
            for (name, ids) in table.iter() {
                let ids = ids.collect::<Vec<_>>();
                hash.text(Some(name.strip_prefix("minecraft:").unwrap_or(name)));
                hash.id(Some(ids.len() as i32));
                ids.iter().for_each(|&it| hash.id(Some(it)));
            }
        });
        add(&format!("tags/{name}"), hash);
    }
    if let Some(blocks) = &step.changed_blocks {
        add("changed_blocks", hash(|hash| blocks.iter().for_each(|it| hash.id(Some(it)))));
    }
    if let Some(attributes) = &step.changed_environment_attributes {
        add("changed_environment_attributes", hash(|hash| attributes.iter().for_each(|it| hash.text(Some(it)))));
    }
    if let Some(models) = &step.custom_models {
        add(
            "custom_models",
            hash(|hash| models.ids.iter().for_each(|id| [Some(id), models.get(id)].into_iter().for_each(|it| hash.id(it)))),
        );
    }
    lines
}

/// Every id and every name of every mapping
#[test]
fn mappings() {
    let ours: BTreeMap<_, _> = std::thread::scope(|scope| {
        let steps = data::tables::ALL.chunks(8).map(|steps| scope.spawn(|| steps.iter().flat_map(hash_step).collect::<Vec<_>>()));
        steps.collect::<Vec<_>>().into_iter().flat_map(|it| it.join().unwrap()).collect()
    });
    let expected: BTreeMap<_, _> = answers("mappings.txt").iter().map(|it| (it[..4].join(" "), it[4].clone())).collect();
    let different = |it: &&String| ours.get(*it) != expected.get(*it);
    let keys: BTreeSet<_> = ours.keys().chain(expected.keys()).collect();
    let different: Vec<_> = keys.iter().copied().filter(different).collect();
    println!("{} registries, {} of them not equal", keys.len(), different.len());
    assert_eq!(different, CHANGED_BY_STEPS);
}

/// Java changes these when it starts, in the code of a step. That belongs to the port of the step, which has to remove its line here.
const CHANGED_BY_STEPS: &[&str] = &["ViaBackwards 1.13 1.12 items", "ViaVersion 1.12 1.13 blocks", "ViaVersion 1.12 1.13 items"];

/// A text that begins with `=`, with `%` and two digits for what isn't plain
fn text_of(column: &str) -> Text {
    let mut parts = column.strip_prefix('=').unwrap().split('%');
    let mut text = parts.next().unwrap().as_bytes().to_vec();
    for part in parts {
        text.extend(bytes(&part[..2]));
        text.extend_from_slice(&part.as_bytes()[2..]);
    }
    Text::from_bytes(text)
}

fn tag_of(column: &str) -> Tag {
    Tag::read(&mut Reader::new(&bytes(column)), &mut Limiter::default()).unwrap().unwrap()
}

enum Made {
    Nothing,
    Text(Text),
    Tag(Tag),
}

fn is_same(made: &Result<Made, Error>, expected: &str) -> bool {
    match made {
        Err(_) => expected == "error",
        Ok(Made::Nothing) => expected == "null",
        Ok(Made::Text(it)) => expected.starts_with('=') && *it == text_of(expected),
        Ok(Made::Tag(it)) => {
            let mut output = Vec::new();
            match it.write(&mut output) {
                Ok(()) => hex(&output) == expected,
                Err(_) => expected == "error",
            }
        }
    }
}

fn shown(made: &Result<Made, Error>) -> String {
    match made {
        Err(error) => format!("error: {error}"),
        Ok(Made::Nothing) => "null".into(),
        Ok(Made::Text(it)) => it.to_string(),
        Ok(Made::Tag(it)) => format!("{it:?}"),
    }
}

/// `None` if there is no text
fn read_text(operation: &str, version: SerializerVersion, input: &str) -> Result<Option<inside::Text>, Error> {
    match operation {
        "text" => version.read_text(&text_of(input)),
        "json" => version.read_json(&Json::parse_text(&text_of(input))?),
        "tag" => version.read_tag(&tag_of(input)).map(Some),
        _ => panic!("{operation}"),
    }
}

/// In Texts.java too
fn translation(key: &Text) -> Option<Text> {
    let text = match key.as_str()? {
        "a" => "%s and %2$s",
        "text" => "%1$s%1$s",
        "b c" => "§c%s",
        "%s" => "",
        "%s %s" => "%s%%%s",
        "true" => "%d",
        _ => return None,
    };
    Some(text.into())
}

/// What is done with texts besides reading and writing them
fn convert_text(line: &[String]) -> Result<Made, Error> {
    use vivianite::inside::convert::*;
    if line[0] == "long" {
        return long_text(&line[1], &line[3]);
    }
    let (from, to): (SerializerVersion, SerializerVersion) = (line[1].parse().unwrap(), line[2].parse().unwrap());
    let text = || text_of(&line[3]);
    let tag = || tag_of(&line[3]);
    let json = || Json::parse_text(&text());
    let shown = |json: Json| Made::Text(json.to_text());
    Ok(match line[0].as_str() {
        "snbt" => Made::Tag(from.read_snbt(&text())?),
        "tosnbt" => Made::Text(from.to_snbt(&tag())?),
        "convert" => shown(convert_json(&json()?, from, to)?),
        "converttext" => shown(convert_json_text(&text(), from, to)?),
        "convertorempty" => shown(convert_json_or_empty(&text(), from, to)?),
        "stringtotag" => Made::Tag(json_text_to_tag(&text(), from, to)?),
        "tagtojson" => shown(tag_to_json(&tag())?),
        "jsontotag" => json_to_tag(&json()?)?.map_or(Made::Nothing, Made::Tag),
        "tagtostring" => Made::Text(tag_to_json_text(&tag())?),
        "legacytojson" => shown(legacy_to_json(&text())?),
        "legacytostring" => Made::Text(legacy_to_json_text(&text(), false)?),
        "legacytoitem" => Made::Text(legacy_to_json_text(&text(), true)?),
        "stringtolegacy" => Made::Text(json_text_to_legacy(&text())?),
        "jsontolegacy" => Made::Text(json_to_legacy(&json()?)?),
        "translated" => Made::Text(from.read_json(&json()?)?.ok_or_else(broken)?.to_legacy(&translation)?),
        "olditem" => Made::Tag(Tag::Compound(read_old_item(&json()?, from)?)),
        "showitem" => Made::Tag(Tag::Compound(read_shown_item(&tag(), from)?)),
        "plain" => Made::Text(from.read_json(&json()?)?.ok_or_else(broken)?.to_plain()?),
        "split" if from < SerializerVersion::V1_20_3 => {
            let lines = from.read_json(&json()?)?.ok_or_else(broken)?.split("a")?;
            Made::Tag(Tag::List(List::from_tags(lines.iter().map(|it| from.to_text(it).map(Tag::String)).collect::<Result<_, _>>()?)))
        }
        "split" => {
            let lines = from.read_tag(&tag())?.split("a")?;
            let lines = lines.iter().map(|it| Ok(Tag::Compound([(Text::from(""), from.to_tag(it)?)].into_iter().collect())));
            Made::Tag(Tag::List(List::from_tags(lines.collect::<Result<_, Error>>()?)))
        }
        other => panic!("{other}"),
    })
}

/// How long it is afterwards
fn long_text(operation: &str, input: &str) -> Result<Made, Error> {
    let (unit, count) = input.rsplit_once('*').unwrap();
    let text = Text::from_bytes(text_of(unit).as_bytes().repeat(count.parse().unwrap()));
    let list = |text: Text| Tag::Compound([(Text::from("a"), Tag::List(List::from_tags(vec![Tag::String(text)])))].into_iter().collect());
    let json = || {
        let json = [br#"{"color":"red","text":""#, text.as_bytes(), br#""}"#].concat();
        Json::parse_text(&Text::from_bytes(json)).unwrap()
    };
    let made = match operation {
        "trim" => {
            let trimmed = vivianite::inside::convert::trim_strings(list(text));
            trimmed.as_compound().unwrap().get("a").unwrap().as_list().unwrap().tags()[0].as_text().unwrap().clone()
        }
        "plain" => SerializerVersion::V1_12.read_json(&json())?.ok_or_else(broken)?.to_plain()?,
        _ => vivianite::inside::convert::json_to_legacy(&json())?,
    };
    Ok(Made::Text(made.utf16_len().to_string().into()))
}

fn broken() -> Error {
    ErrorKind::Malformed("nothing").into()
}

#[test]
fn texts() {
    let (mut counts, mut wrong, mut others) = (BTreeMap::<String, [usize; 2]>::new(), Vec::new(), Vec::new());
    for line in answers("texts.txt") {
        if line.len() == 5 {
            others.push(line);
            continue;
        }
        let version: SerializerVersion = line[1].parse().unwrap();
        let mut compare = |what: String, made: &Result<Made, Error>, expected: &str| {
            counts.entry(what.clone()).or_default()[usize::from(expected == "error")] += 1;
            if !is_same(made, expected) {
                let input = if line[2].starts_with('=') { text_of(&line[2]).to_string() } else { format!("{:?}", tag_of(&line[2])) };
                let expected = if expected.starts_with('=') { text_of(expected).to_string() } else { expected.into() };
                let expected = if expected.starts_with("0a") { format!("{:?}", tag_of(&expected)) } else { expected };
                wrong.push(format!("{what} of {version:?}\n  {input}\n  is {}\n  not {expected}", shown(made)));
            }
        };
        let read = read_text(&line[0], version, &line[2]);
        if line.len() == 4 {
            compare(line[0].clone(), &read.map(|it| it.map_or(Made::Nothing, |_| Made::Text("a text".into()))), &line[3]);
            continue;
        }
        let to: SerializerVersion = line[3].parse().unwrap();
        let component = read.map(Option::unwrap);
        let written = |write: &dyn Fn(&inside::Text) -> Result<Made, Error>| component.as_ref().map_err(Clone::clone).and_then(write);
        compare(format!("{} to {to:?} as JSON", line[0]), &written(&|it| to.to_text(it).map(Made::Text)), &line[4]);
        compare(format!("{} to {to:?} as NBT", line[0]), &written(&|it| to.to_tag(it).map(Made::Tag)), &line[5]);
    }
    for line in others {
        let made = convert_text(&line);
        let expected = &line[4];
        counts.entry(line[0].clone()).or_default()[usize::from(expected == "error")] += 1;
        if !is_same(&made, expected) {
            let show = |it: &str| {
                if it.starts_with('=') {
                    text_of(it).to_string()
                } else if it.starts_with(['0', '1']) {
                    format!("{:?}", tag_of(it))
                } else {
                    it.into()
                }
            };
            let input = if line[0] == "long" { line[3].clone() } else { show(&line[3]) };
            wrong.push(format!("{} {} {}\n  {input}\n  is {}\n  not {}", line[0], line[1], line[2], shown(&made), show(expected)));
        }
    }
    for (what, [right, errors]) in counts {
        println!("{what}: {right} and {errors} errors");
    }
    assert!(wrong.is_empty(), "{} are wrong\n{}", wrong.len(), wrong.iter().take(12).cloned().collect::<Vec<_>>().join("\n"));
}
