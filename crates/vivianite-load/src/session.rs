//! A recorded session, cut into what happens once and what is played again and again

use crate::frames::{length, next, pack, small, unpack, var_int, with_length};
use bytes::{Bytes, BytesMut};
use std::collections::BTreeMap;
use std::path::Path;
use vivianite::{PacketType, ProtocolVersion as Version, State, packets};

/// What the server says in the chat, where the part begins and ends that is played again and again
pub const BEGIN: &[u8] = b"bench-loop-begin";
const END: &[u8] = b"bench-loop-end";
/// The name of the player who was recorded. Each player gets another one, which is as long.
const RECORDED: &[u8] = b"Offline";
const SET_COMPRESSION: u8 = 3;
const LOGIN_FINISHED: u8 = 2;

/// The packets that somebody has to understand who plays a session again. Their numbers differ between versions.
pub struct Ids {
    pub to_client: PacketType,
    pub to_server: PacketType,
    /// The same number on both ways in all versions since 1.20.5. `None` for those without a configuration.
    pub finish: Option<u8>,
    /// The server asks which data the client has, and says nothing more before the answer
    pub known_packs: [u8; 2],
    /// A number with 8 bytes, and not a shorter one
    pub is_long: bool,
}

pub fn ids(version: Version) -> Ids {
    use packets as p;
    let (to_client, to_server) = match version {
        Version::V1_8 => (p::clientbound_play_1_8::KEEP_ALIVE, p::serverbound_play_1_8::KEEP_ALIVE),
        Version::V1_21_4 => (p::clientbound_play_1_21_2::KEEP_ALIVE, p::serverbound_play_1_21_4::KEEP_ALIVE),
        Version::V26_3 => (p::clientbound_play_26_3::KEEP_ALIVE, p::serverbound_play_26_3::KEEP_ALIVE),
        Version::V26_4_1 => (p::clientbound_play_26_4::KEEP_ALIVE, p::serverbound_play_26_3::KEEP_ALIVE),
        other => panic!("nobody has looked up the packets of {other} yet"),
    };
    let has_configuration = version >= Version::V1_20_5;
    assert_eq!(p::clientbound_configuration_1_20_5::FINISH_CONFIGURATION.id, p::serverbound_configuration_1_20_5::FINISH_CONFIGURATION.id);
    let finish = has_configuration.then_some(p::serverbound_configuration_1_20_5::FINISH_CONFIGURATION.id);
    let asks = if version >= Version::V26_3 {
        p::clientbound_configuration_26_3::SELECT_KNOWN_PACKS
    } else {
        p::clientbound_configuration_1_20_5::SELECT_KNOWN_PACKS
    };
    let known_packs = [asks.id, p::serverbound_configuration_1_20_5::SELECT_KNOWN_PACKS.id];
    Ids { to_client, to_server, finish, known_packs, is_long: has_configuration }
}

/// Bytes for a socket, due so long after the loop has begun (in microseconds)
pub struct Due {
    pub at: u64,
    pub bytes: Bytes,
    pub packets: u64,
}

/// From the server, as it was: compressed packets stay compressed
pub struct Server {
    /// Until the login is done, until the configuration is done, and until the player stands in the world
    pub login: Vec<Bytes>,
    pub configuration: Vec<Bytes>,
    pub join: Vec<Bytes>,
    pub join_packets: u64,
    pub round: Vec<Due>,
}

/// From the client. Whether it has to compress anything depends on the proxy.
pub struct Client {
    pub login: Vec<Vec<u8>>,
    pub configuration: Vec<Vec<u8>>,
    pub join: Vec<Vec<u8>>,
    pub round: Vec<(u64, Vec<u8>)>,
}

pub struct Session {
    pub server: Server,
    pub client: Client,
    /// How long the loop takes, in microseconds
    pub length: u64,
}

type Frames = Vec<(u64, Bytes)>;

fn read(path: &Path) -> Frames {
    let bytes = Bytes::from(std::fs::read(path).unwrap_or_else(|it| panic!("{}: {it}", path.display())));
    let (mut frames, mut at) = (Vec::new(), 0);
    while at < bytes.len() {
        let time = u64::from_le_bytes(bytes[at..at + 8].try_into().unwrap());
        let length = u32::from_le_bytes(bytes[at + 8..at + 12].try_into().unwrap()) as usize;
        frames.push((time, bytes.slice(at + 12..at + 12 + length)));
        at += 12 + length;
    }
    frames
}

pub fn contains(all: &[u8], part: &[u8]) -> bool {
    all.windows(part.len()).any(|it| it == part)
}

/// Each frame with the state that it belongs to. `finish` ends the configuration.
fn states(frames: &Frames, last_of_login: usize, finish: Option<u8>, is_compressed: impl Fn(usize) -> bool) -> Vec<State> {
    let mut state = State::Login;
    let states = frames.iter().enumerate().map(|(index, (_, frame))| {
        let now = state;
        if index == last_of_login {
            state = if finish.is_some() { State::Configuration } else { State::Play };
        } else if state == State::Configuration && small(frame, is_compressed(index)).map(|it| it.first().copied()) == Some(finish) {
            state = State::Play;
        }
        now
    });
    states.collect()
}

impl Session {
    pub fn read(folder: &Path, versions: [Version; 2]) -> Self {
        let [of_client, of_server] = versions.map(ids);
        let server = read(&folder.join("server.rec"));
        // All of them say with their first packet whether the others are compressed
        let compression = server.iter().position(|(_, it)| it.first() == Some(&SET_COMPRESSION)).expect("the server compresses");
        let login = finished(&server, compression);
        let is_compressed = |index| index > compression && (versions[1] < Version::V26_4 || index > login);
        let server_states = states(&server, login, of_server.finish, is_compressed);
        let find = |text: &[u8]| server.iter().position(|(_, it)| contains(it, text)).expect("the loop is marked");
        let (begin, end) = (find(BEGIN), find(END));
        let (from, to) = (server[begin].0, server[end].0);
        let is_kept = |index: usize| {
            let (_, frame) = &server[index];
            server_states[index] != State::Play || small(frame, true).is_none_or(|it| it.first() != Some(&of_server.to_client.id))
        };
        let pick = |state| (0..begin).filter(|it| server_states[*it] == state && is_kept(*it)).collect::<Vec<_>>();
        let join: Vec<Bytes> = pick(State::Play).into_iter().map(|it| with_length(&server[it].1)).collect();
        let mut round: Vec<Due> = Vec::new();
        for index in (begin..end).filter(|it| is_kept(*it)) {
            let (time, bytes) = (server[index].0 - from, with_length(&server[index].1));
            match round.last_mut().filter(|it| time - it.at < 1000) {
                // What came together goes together
                Some(last) => {
                    last.bytes = [&last.bytes[..], &bytes].concat().into();
                    last.packets += 1;
                }
                None => round.push(Due { at: time, bytes, packets: 1 }),
            }
        }
        let server = Server {
            login: pick(State::Login).into_iter().map(|it| with_length(&server[it].1)).collect(),
            configuration: pick(State::Configuration).into_iter().map(|it| with_length(&server[it].1)).collect(),
            join_packets: join.len() as u64,
            join,
            round,
        };

        let client = read(&folder.join("client.rec"));
        // Before a configuration comes the answer to the end of the login. Without one it ends with the name of the player.
        let client_states = states(&client, if of_client.finish.is_some() { 2 } else { 1 }, of_client.finish, |_| false);
        let of = |state, from, to| {
            let frames = client.iter().zip(&client_states).filter(move |((time, frame), it)| {
                **it == state && (from..to).contains(time) && !(state == State::Play && frame.first() == Some(&of_client.to_server.id))
            });
            frames.map(|((time, frame), _)| (*time, frame.to_vec()))
        };
        let client = Client {
            login: of(State::Login, 0, from).map(|it| it.1).collect(),
            configuration: of(State::Configuration, 0, from).map(|it| it.1).collect(),
            join: of(State::Play, 0, from).map(|it| it.1).collect(),
            round: of(State::Play, from, to).map(|(time, it)| (time - from, it)).collect(),
        };
        Self { server, client, length: to - from }
    }
}

fn finished(server: &Frames, compression: usize) -> usize {
    let is_end = |frame: &[u8]| frame.first() == Some(&LOGIN_FINISHED) || frame.starts_with(&[0, LOGIN_FINISHED]);
    compression + 1 + server[compression + 1..].iter().position(|(_, it)| is_end(it)).expect("the login ends")
}

/// As another player: the name is as long as the recorded one
pub fn named(bytes: &[u8], player: usize) -> Vec<u8> {
    let name = name(player);
    let mut bytes = bytes.to_vec();
    while let Some(at) = bytes.windows(RECORDED.len()).position(|it| it == RECORDED) {
        bytes[at..at + RECORDED.len()].copy_from_slice(name.as_bytes());
    }
    bytes
}

pub fn name(player: usize) -> String {
    format!("P{player:06}")
}

/// The number of the player in a packet with the name of one
pub fn player_in(packet: &[u8]) -> Option<usize> {
    let at = packet.windows(RECORDED.len()).position(|it| it[0] == b'P' && it[1..].iter().all(u8::is_ascii_digit))?;
    str::from_utf8(&packet[at + 1..at + RECORDED.len()]).ok()?.parse().ok()
}

impl Client {
    pub fn packed(packets: &[Vec<u8>], player: usize, threshold: Option<usize>) -> Vec<u8> {
        packets.iter().flat_map(|it| pack(&named(it, player), threshold)).collect()
    }
}

/// `<client>-on-<server>`, as the folder is called
pub fn versions(folder: &str) -> [Version; 2] {
    let (client, server) =
        Path::new(folder).file_name().and_then(|it| it.to_str()).and_then(|it| it.split_once("-on-")).expect("<client>-on-<server>");
    [client, server].map(|it| Version::from_name(it).unwrap_or_else(|| panic!("nobody knows the version {it}")))
}

/// Says what is in a session, to see whether it is like a real one
pub fn look(folder: &str, is_json: bool) {
    let versions = versions(folder);
    let session = Session::read(Path::new(folder), versions);
    let seconds = session.length as f64 / 1e6;
    let bytes = |it: &[Bytes]| it.iter().map(Bytes::len).sum::<usize>();
    let (server, client) = (&session.server, &session.client);
    let mut kinds = BTreeMap::<u8, (u32, usize)>::new();
    let mut sum = (0, 0, 0);
    for due in &server.round {
        let mut read = BytesMut::from(&due.bytes[..]);
        while let Some(frame) = next(&mut read) {
            let id = var_int(&unpack(&frame, true)).map_or(0, |it| it.0 as u8);
            let kind = kinds.entry(id).or_default();
            *kind = (kind.0 + 1, kind.1 + length(&frame, true));
            sum = (sum.0 + 1, sum.1 + length(&frame, true), sum.2 + frame.len());
        }
    }
    if is_json {
        let tenth = |it: f64| (it * 10.0).round() / 10.0;
        let value = serde_json::json!({
            "join_packets": server.configuration.len() as u64 + server.join_packets,
            "join_kb": (bytes(&server.configuration) + bytes(&server.join)) / 1000,
            "round_seconds": tenth(seconds),
            "packets_per_second": tenth(f64::from(sum.0) / seconds),
            "kb_per_second": tenth(sum.2 as f64 / seconds / 1e3),
            "client_packets_per_second": tenth(client.round.len() as f64 / seconds),
        });
        println!("{value}");
        return;
    }
    println!(
        "join: {} packets with {} KB in the configuration, {} with {} KB in the world. The client: {}",
        server.configuration.len(),
        bytes(&server.configuration) / 1000,
        server.join_packets,
        bytes(&server.join) / 1000,
        client.configuration.len() + client.join.len()
    );
    println!(
        "a round of {seconds:.1} s: {:.0} packets/s, {:.1} KB/s, {:.1} KB/s compressed. The client: {:.0} packets/s",
        f64::from(sum.0) / seconds,
        sum.1 as f64 / seconds / 1e3,
        sum.2 as f64 / seconds / 1e3,
        client.round.len() as f64 / seconds
    );
    let mut kinds: Vec<_> = kinds.into_iter().collect();
    kinds.sort_by_key(|it| std::cmp::Reverse(it.1.0));
    for (id, (count, bytes)) in kinds {
        println!("  {id:#04x} {:>8.2}/s {:>9} bytes each", f64::from(count) / seconds, bytes / count as usize);
    }
}
