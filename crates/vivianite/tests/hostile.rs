//! Small packets that ask for a lot of memory or work. All of them are possible, as nobody knows which server a player joins.
#![allow(unsafe_code, clippy::unwrap_used, clippy::indexing_slicing)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::Arc;
use std::time::Instant;
use vivianite::packets::{
    clientbound_configuration_1_21_9 as configuration_1_21_9, clientbound_play_1_8 as play_1_8, clientbound_play_1_9_3 as play_1_9_3,
    clientbound_play_1_20_3 as play_1_20_3, clientbound_play_1_21_9 as play_1_21_9,
};
use vivianite::{Connection, Error, ErrorKind, Output, ProtocolVersion, Route};

/// Counts what the thread of a test has
struct Counting;

thread_local! {
    static NOW: Cell<usize> = const { Cell::new(0) };
    static MOST: Cell<usize> = const { Cell::new(0) };
    static TIMES: Cell<usize> = const { Cell::new(0) };
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        _ = NOW.try_with(|now| {
            now.set(now.get().wrapping_add(layout.size()));
            MOST.set(MOST.get().max(now.get()));
            TIMES.set(TIMES.get() + 1);
        });
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        _ = NOW.try_with(|now| now.set(now.get().wrapping_sub(layout.size())));
        unsafe { System.dealloc(pointer, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

struct Played {
    result: Result<(), Error>,
    /// Bytes for both sides
    output: usize,
    /// The most memory that it needed at once
    peak: usize,
    allocations: usize,
}

impl Played {
    fn is_limited(&self) -> bool {
        self.result.as_ref().is_err_and(|it| matches!(it.kind(), ErrorKind::Limit(_)))
    }
}

fn connect(client: ProtocolVersion, server: ProtocolVersion) -> Connection {
    let mut connection = Connection::new(Arc::new(Route::new(client, server).unwrap()), Box::new(|| 7), || 0);
    connection.play_at_once().unwrap();
    connection
}

fn play(what: &str, connection: &mut Connection, mut packet: Vec<u8>) -> Played {
    let (length, before, times, start) = (packet.len(), NOW.get(), TIMES.get(), Instant::now());
    MOST.set(before);
    let mut output = Vec::new();
    let result = connection.clientbound(&mut packet, &mut output).map(|_| ());
    let time = start.elapsed();
    let (peak, allocations) = (MOST.get() - before, TIMES.get() - times);
    let of = |it: &Output| if let Output::ToClient(it) | Output::ToServer(it) = it { it.len() } else { 0 };
    let output = packet.len() + output.iter().map(of).sum::<usize>();
    // `cargo test --release --test hostile -- --nocapture --test-threads 1` is how docs/performance.md has its numbers
    println!("{what}: {length} bytes, {output} out, {peak} at once, {allocations} allocations, {time:.1?}, {:?}", result.as_ref().err());
    Played { result, output, peak, allocations }
}

fn var_int(mut value: u32, to: &mut Vec<u8>) {
    while value >= 0x80 {
        to.push(value as u8 | 0x80);
        value >>= 7;
    }
    to.push(value as u8);
}

fn text(text: &str, to: &mut Vec<u8>) {
    var_int(text.len() as u32, to);
    to.extend_from_slice(text.as_bytes());
}

fn nbt_text(text: &str, to: &mut Vec<u8>) {
    to.extend_from_slice(&(text.len() as u16).to_be_bytes());
    to.extend_from_slice(text.as_bytes());
}

/// An item of 1.20.3 that can destroy the blocks of a tag, which the server names so many times
fn breaker(times: u32, to: &mut Vec<u8>) {
    to.extend([1, 1, 1, 10, 9]);
    nbt_text("CanDestroy", to);
    to.push(8);
    to.extend_from_slice(&times.to_be_bytes());
    (0..times).for_each(|_| nbt_text("#a", to));
    to.push(0);
}

fn with_tag(blocks: u32) -> Connection {
    let mut connection = connect(ProtocolVersion::V1_20_5, ProtocolVersion::V1_20_3);
    let mut tags = vec![play_1_20_3::UPDATE_TAGS.id, 1];
    text("minecraft:block", &mut tags);
    tags.push(1);
    text("minecraft:a", &mut tags);
    var_int(blocks, &mut tags);
    (0..blocks).for_each(|_| tags.push(1));
    play("a tag", &mut connection, tags).result.unwrap();
    connection
}

#[test]
fn a_tag_of_blocks_in_many_places() {
    let slot = |times| {
        let mut slot = vec![play_1_20_3::CONTAINER_SET_SLOT.id, 0, 0, 0, 0];
        breaker(times, &mut slot);
        slot
    };
    for times in [1000, 5000] {
        let played = play("the same tag in one item", &mut with_tag(100_000), slot(times));
        assert!(played.is_limited() && played.peak < 64 << 20);
    }

    // Many items with a few each
    let mut content = vec![play_1_20_3::CONTAINER_SET_CONTENT.id, 0, 0];
    var_int(1000, &mut content);
    (0..1000).for_each(|_| breaker(1, &mut content));
    content.push(0);
    let played = play("the same tag in many items", &mut with_tag(100_000), content);
    assert!(played.is_limited() && played.peak < 64 << 20);

    // More than any server has: all slots of a big chest and the player, each with five tags of 1,500 blocks. And the next packet starts anew.
    let mut content = vec![play_1_20_3::CONTAINER_SET_CONTENT.id, 0, 0];
    var_int(90, &mut content);
    (0..90).for_each(|_| breaker(5, &mut content));
    content.push(0);
    let mut connection = with_tag(1500);
    for _ in 0..20 {
        let played = play("an honest chest", &mut connection, content.clone());
        assert!(played.result.is_ok() && played.output > 90 * 5 * 1500);
    }
}

/// Joins as a player with this name
fn named(client: ProtocolVersion, server: ProtocolVersion, name: &str) -> Connection {
    let mut connection = Connection::new(Arc::new(Route::new(client, server).unwrap()), Box::new(|| 7), || 0);
    let mut handshake = vec![0];
    var_int(client.number() as u32, &mut handshake);
    text("localhost", &mut handshake);
    handshake.extend([0, 1, 2]);
    connection.serverbound(&mut handshake, &mut Vec::new()).unwrap();
    let mut success = vec![2];
    text("00000000-0000-0000-0000-000000000001", &mut success);
    text(name, &mut success);
    play("the login", &mut connection, success).result.unwrap();
    let mut login = vec![play_1_8::LOGIN.id, 0, 0, 0, 1, 0, 0, 0, 20];
    text("default", &mut login);
    login.push(0);
    play("the world", &mut connection, login).result.unwrap();
    connection
}

fn uuid(player: u32) -> [u8; 16] {
    u128::from(player).to_be_bytes()
}

/// A PLAYER_INFO of 1.8
fn players(action: u8, all: impl ExactSizeIterator<Item = u32>, what: impl Fn(u32, &mut Vec<u8>)) -> Vec<u8> {
    let mut packet = vec![play_1_8::PLAYER_INFO.id, action];
    var_int(all.len() as u32, &mut packet);
    for player in all {
        packet.extend(uuid(player));
        what(player, &mut packet);
    }
    packet
}

const SPECTATOR: u8 = 3;

#[test]
fn players_with_the_same_name() {
    const ALIKE: u32 = 4096;
    /// All of it fits, and nothing behind it
    const NAME: &str = "somebody12345678";
    let mut connection = named(ProtocolVersion::V1_7_6, ProtocolVersion::V1_8, "me");
    let add = players(0, 10..10 + ALIKE, |_, packet| {
        text(NAME, packet);
        packet.extend([0, 0, 0, 0]);
    });
    let added = play("players with the same name", &mut connection, add);
    assert!(added.result.is_ok());
    // Each one gets a name, and then the same again
    let rename = |round| {
        players(3, 10..2010, |_, packet| {
            packet.push(1);
            text(&format!("{{\"text\":\"{NAME}{round}\"}}"), packet);
        })
    };
    for round in 0..2 {
        let renamed = play("the same names again", &mut connection, rename(round));
        assert!(renamed.result.is_ok() && renamed.allocations < 2000 * 100);
    }
}

/// What ADD_PLAYER of 1.8 says about somebody at the beginning of the world
fn add_player(player: u32) -> Vec<u8> {
    let mut packet = vec![play_1_8::ADD_PLAYER.id];
    var_int(player, &mut packet);
    packet.extend(uuid(player));
    packet.extend([0; 16]);
    packet.push(0x7f);
    packet
}

#[test]
fn spectators_again_and_again() {
    let mut connection = named(ProtocolVersion::V1_7_6, ProtocolVersion::V1_8, "me");
    let add = players(0, 10..11, |_, packet| {
        text("somebody", packet);
        packet.push(1);
        text("textures", packet);
        text(&"a".repeat(30_000), packet);
        packet.extend([0, 0, 0, 0]);
    });
    play("somebody", &mut connection, add).result.unwrap();
    play("the body", &mut connection, add_player(10)).result.unwrap();
    let changes = |times| {
        let mut packet = vec![play_1_8::PLAYER_INFO.id, 1];
        var_int(times, &mut packet);
        for time in 0..times {
            packet.extend(uuid(10));
            packet.push(if time % 2 == 0 { SPECTATOR } else { 0 });
        }
        packet
    };
    let played = play("a spectator and back", &mut connection, changes(4000));
    assert!(played.is_limited() && played.peak < 64 << 20);
}

#[test]
fn own_team_again_and_again() {
    let mut connection = named(ProtocolVersion::V1_7_6, ProtocolVersion::V1_8, "a");
    let add = players(0, 10..1010, |player, packet| {
        text(&format!("p{player}"), packet);
        packet.extend([0, 0, 0, 0]);
    });
    play("a thousand players", &mut connection, add).result.unwrap();
    for player in 10..1010 {
        connection.clientbound(&mut add_player(player), &mut Vec::new()).unwrap();
    }
    let team = |name: &str, members: &[&str]| {
        let mut packet = vec![play_1_8::SET_PLAYER_TEAM.id];
        text(name, &mut packet);
        packet.push(0);
        (0..3).for_each(|_| text("", &mut packet));
        packet.push(0);
        text("hideForOtherTeams", &mut packet);
        packet.push(0);
        var_int(members.len() as u32, &mut packet);
        members.iter().for_each(|it| text(it, &mut packet));
        packet
    };
    for player in 10..1010 {
        connection.clientbound(&mut team(&format!("t{player}"), &[&format!("p{player}")]), &mut Vec::new()).unwrap();
    }
    assert!(play("the own team once", &mut connection, team("once", &["a"])).result.is_ok());
    let played = play("the own team again and again", &mut connection, team("again", &["a"; 2000]));
    assert!(played.is_limited());
}

const MANNEQUIN: u8 = 82;
/// The kind of data that says who a mannequin is
const PROFILE: u8 = 36;

fn with_mannequin() -> Connection {
    let mut connection = connect(ProtocolVersion::V1_21_7, ProtocolVersion::V1_21_9);
    let mut add = vec![play_1_21_9::ADD_ENTITY.id, 5];
    add.extend(uuid(9));
    add.push(MANNEQUIN);
    add.extend([0; 24 + 1 + 3 + 1]);
    play("a mannequin", &mut connection, add).result.unwrap();
    connection
}

fn long_text(length: usize, to: &mut Vec<u8>) {
    to.push(8);
    nbt_text(&"a".repeat(length), to);
}

#[test]
fn the_team_of_a_mannequin_again_and_again() {
    let team = |prefix, members| {
        let mut packet = vec![play_1_21_9::SET_PLAYER_TEAM.id];
        text("team", &mut packet);
        packet.extend([0, 8, 0, 0, 0, 0, 0, 0]);
        long_text(prefix, &mut packet);
        packet.extend([8, 0, 0]);
        var_int(members, &mut packet);
        (0..members).for_each(|_| text("00000000-0000-0000-0000-000000000009", &mut packet));
        packet
    };
    let mut connection = with_mannequin();
    assert!(play("its team", &mut connection, team(100, 1)).result.is_ok());
    // A new team only asks who is in it, so that one it is in has to get it again
    let mut again = team(60_000, 1);
    play("a long prefix", &mut connection, again.clone()).result.unwrap();
    again.clear();
    again.push(play_1_21_9::SET_PLAYER_TEAM.id);
    text("team", &mut again);
    again.push(3);
    var_int(5000, &mut again);
    (0..5000).for_each(|_| text("00000000-0000-0000-0000-000000000009", &mut again));
    let played = play("the same mannequin in it again and again", &mut connection, again);
    assert!(played.is_limited() && played.peak < 64 << 20);
}

#[test]
fn the_skin_of_a_mannequin_again_and_again() {
    let mut connection = with_mannequin();
    // A name that is long, and then only skins
    let mut name = vec![play_1_21_9::SET_ENTITY_DATA.id, 5, 2, 6, 1];
    long_text(60_000, &mut name);
    name.push(0xff);
    play("a long name", &mut connection, name).result.unwrap();
    let mut skins = vec![play_1_21_9::SET_ENTITY_DATA.id, 5];
    for _ in 0..5000 {
        skins.extend([17, PROFILE]);
        skins.extend([0; 8]);
    }
    skins.push(0xff);
    let played = play("skins", &mut connection, skins);
    assert!(played.is_limited() && played.peak < 64 << 20);
}

/// A chunk of 1.12.2 with 16 sections, and what its blocks are: their id and data in one number
fn chunk(block: impl Fn(usize, usize) -> u16, entities: u32) -> Vec<u8> {
    const BITS: usize = 13;
    let mut sections = Vec::new();
    for section in 0..16 {
        sections.extend([BITS as u8, 0]);
        var_int((4096 * BITS / 64) as u32, &mut sections);
        let (mut kept, mut has) = (0_u128, 0);
        for place in 0..4096 {
            kept |= u128::from(block(section, place)) << has;
            has += BITS;
            if has >= 64 {
                sections.extend((kept as u64).to_be_bytes());
                kept >>= 64;
                has -= 64;
            }
        }
        sections.extend([0; 4096]);
    }
    sections.extend([1; 256]);
    let mut packet = vec![play_1_9_3::LEVEL_CHUNK.id, 0, 0, 0, 0, 0, 0, 0, 0, 1];
    var_int(0xffff, &mut packet);
    var_int(sections.len() as u32, &mut packet);
    packet.extend(sections);
    var_int(entities, &mut packet);
    for _ in 0..entities {
        packet.extend([10, 0, 0, 8]);
        nbt_text("id", &mut packet);
        nbt_text("minecraft:flower_pot", &mut packet);
        for name in ["x", "y", "z"] {
            packet.push(3);
            nbt_text(name, &mut packet);
            packet.extend([0; 4]);
        }
        packet.push(0);
    }
    packet
}

/// Nearly all blocks that there can be in each section, in which no two are the same
fn all(place: usize) -> u16 {
    (place % 4096) as u16
}

#[test]
fn chunks_of_all_blocks() {
    let fresh = || connect(ProtocolVersion::V1_13, ProtocolVersion::V1_12_2);
    let mut random = 1_u32;
    let mut next = || {
        random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        random >> 8
    };
    let connecting = [55_u16, 85, 101, 102, 54, 53, 106, 64, 51, 132, 2, 175, 139, 160, 113, 146];
    let some: Vec<u16> = (0..65536).map(|_| (connecting[next() as usize % 16] << 4) | (next() as u16 % 16)).collect();
    for filled in [0, 2048] {
        let packet = chunk(|section, place| if place < filled { all(place) } else { some[section << 12 | place] }, 0);
        assert!(play("a chunk with blocks that connect", &mut fresh(), packet).result.is_ok());
    }
    let packet = chunk(|_, place| all(place ^ 140 << 4), 50_000);
    assert!(play("a chunk with many flower pots", &mut fresh(), packet).result.is_ok());
}

/// The name of a tag in a compound, behind the number of its kind
fn nbt_named(kind: u8, name: &str, to: &mut Vec<u8>) {
    to.push(kind);
    nbt_text(name, to);
}

/// An enchantment that asks for what `requirements` writes, which ends the compound too, and the connection to which the server sends it
fn enchantment(requirements: impl Fn(&mut Vec<u8>)) -> (Connection, Vec<u8>) {
    let (client, server) = (ProtocolVersion::V1_21_11, ProtocolVersion::V26_1);
    let mut connection = Connection::new(Arc::new(Route::new(client, server).unwrap()), Box::new(|| 7), || 0);
    let mut handshake = vec![0];
    var_int(client.number() as u32, &mut handshake);
    text("localhost", &mut handshake);
    handshake.extend([0, 1, 2]);
    connection.serverbound(&mut handshake, &mut Vec::new()).unwrap();
    let mut success = vec![2];
    success.extend(uuid(1));
    text("a", &mut success);
    success.push(0);
    play("the login", &mut connection, success).result.unwrap();
    connection.serverbound(&mut vec![3], &mut Vec::new()).unwrap();

    let mut packet = vec![configuration_1_21_9::REGISTRY_DATA.id];
    text("minecraft:enchantment", &mut packet);
    packet.push(1);
    text("test:a", &mut packet);
    packet.extend([1, 10]);
    for name in ["effects", "a", "requirements"] {
        nbt_named(10, name, &mut packet);
    }
    requirements(&mut packet);
    packet.extend([0; 3]);
    (connection, packet)
}

fn value_check(to: &mut Vec<u8>) {
    nbt_named(8, "condition", to);
    nbt_text("value_check", to);
}

/// A number which is this deep in others
fn number(depth: usize) -> (Connection, Vec<u8>) {
    enchantment(|to| {
        value_check(to);
        (0..depth).for_each(|_| nbt_named(10, "value", to));
        nbt_named(8, "type", to);
        nbt_text("sum", to);
        to.extend(vec![0; depth + 1]);
    })
}

#[test]
fn numbers_in_numbers() {
    let run = |depth| {
        let (mut connection, packet) = number(depth);
        play("an enchantment that asks for a number", &mut connection, packet)
    };
    // The number is found as deep as a tag can be, and then the client gets none of it
    let deepest = (1..600).rfind(|&it| run(it).result.is_ok()).unwrap();
    assert!((500..512).contains(&deepest));
    assert!(run(deepest + 1).result.is_err() && run(200_000).result.is_err());
    let (mut connection, mut packet) = number(deepest);
    connection.clientbound(&mut packet, &mut Vec::new()).unwrap();
    assert!(packet.len() < 200 && packet.windows(6).any(|it| it == b"all_of"));
}

#[test]
fn terms_in_terms() {
    const TERMS: usize = 240;
    const TAGS: usize = 10_000;
    let (mut connection, packet) = enchantment(|to| {
        for _ in 0..TERMS {
            value_check(to);
            nbt_named(9, "terms", to);
            to.extend([10, 0, 0, 0, 1]);
        }
        for tag in 0..TAGS {
            nbt_named(1, &tag.to_string(), to);
            to.push(1);
        }
        to.extend([0; TERMS + 1]);
    });
    let played = play("terms in each other", &mut connection, packet);
    // What is in the last one isn't copied for each that is around it
    assert!(played.result.is_ok() && played.allocations < 20 * TAGS);
}
