//! How blocks connect for a server before 1.13, compared with tools/java-oracle/BlockConnections.java, which makes the same worlds from the same
//! numbers. Whatever changes here has to change there.

use super::answers;
use std::collections::{BTreeMap, BTreeSet};
use vivianite::ProtocolVersion;
use vivianite::data::connections::{Block, BlockKind};
use vivianite::data::tables::CONNECTIONS_1_13 as BLOCKS;
use vivianite::inside::{BlockConnectionStorage, connect_chunk, connects, is_welcome};
use vivianite::types::{BlockChange, BlockFace, BlockPosition, BlockPosition1_8, OldBlockChange, Type, VarInt};

const STATES: i32 = 8582;

/// SplitMix64
struct Numbers(u64);

impl Numbers {
    fn below(&mut self, count: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mixed = (self.0 ^ self.0 >> 30).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let mixed = (mixed ^ mixed >> 27).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((((mixed ^ mixed >> 31) >> 32) * count as u64) >> 32) as usize
    }

    fn of<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.below(all.len())]
    }

    fn offset(&mut self, count: usize) -> i32 {
        self.below(count) as i32
    }
}

struct Hash(u64);

impl Hash {
    fn new() -> Self {
        Self(0xCBF2_9CE4_8422_2325)
    }

    fn add(&mut self, number: i32) {
        self.0 = (self.0 ^ i64::from(number).cast_unsigned()).wrapping_mul(0x100_0000_01B3);
        self.0 ^= self.0 >> 32;
    }

    fn bytes(&mut self, bytes: &[u8]) {
        self.add(bytes.len() as i32);
        bytes.iter().for_each(|it| self.add((*it).into()));
    }
}

impl std::fmt::Display for Hash {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:x}", self.0)
    }
}

struct Families {
    names: Vec<String>,
    all: Vec<Vec<i32>>,
    attaching: Vec<i32>,
}

impl Families {
    fn pick(&self, numbers: &mut Numbers, family: &[i32], near: i32) -> i32 {
        match numbers.below(16) {
            0..7 => numbers.of(family),
            7..9 => 0,
            9..11 => {
                let other = numbers.below(self.all.len());
                numbers.of(&self.all[other])
            }
            11..13 => numbers.of(&self.attaching),
            13 => numbers.offset(STATES as usize),
            _ => (near - 8 + numbers.offset(16)).clamp(0, STATES - 1),
        }
    }
}

/// A player on such a server, who hashes the packets
struct User<'a> {
    server: ProtocolVersion,
    storage: BlockConnectionStorage,
    families: &'a Families,
    hash: Hash,
    updates: usize,
}

type Place = [i32; 3];

fn place(numbers: &mut Numbers, [x, y, z]: Place) -> BlockPosition {
    let (x, y) = (x.wrapping_add(numbers.offset(10)), y + numbers.offset(10));
    BlockPosition { x, y, z: z.wrapping_add(numbers.offset(10)) }
}

impl<'a> User<'a> {
    fn new(families: &'a Families, server: ProtocolVersion) -> Self {
        Self { server, storage: BlockConnectionStorage::default(), families, hash: Hash::new(), updates: 0 }
    }

    fn store(&mut self, position: BlockPosition, state: i32) {
        self.storage.update_block_storage(position, state).unwrap();
    }

    /// Each as the BLOCK_UPDATE that it becomes
    fn update(&mut self, position: BlockPosition) {
        for (position, state) in self.storage.update(self.server, position).unwrap().into_iter().flatten() {
            let mut packet = Vec::new();
            BlockPosition1_8.write(&mut packet, &position).unwrap();
            VarInt::put(&mut packet, state);
            self.hash.bytes(&packet);
            self.updates += 1;
        }
    }

    /// Each as the CHUNK_BLOCKS_UPDATE that it becomes
    fn update_chunk(&mut self, chunk_x: i32, chunk_z: i32, records: &[BlockChange]) {
        let mut packet = [chunk_x.to_be_bytes(), chunk_z.to_be_bytes()].concat();
        VarInt::put(&mut packet, records.len() as i32);
        records.iter().for_each(|it| OldBlockChange.write(&mut packet, it).unwrap());
        self.hash.bytes(&packet);
        self.updates += records.len();
    }

    fn fill(&mut self, numbers: &mut Numbers, own: &[&[i32]; 3], corner: Place, count: usize) {
        for _ in 0..count {
            let position = place(numbers, corner);
            let own = own[numbers.below(own.len())];
            let state = self.families.pick(numbers, own, self.storage.get(position));
            self.store(position, state);
        }
    }

    fn world(&mut self, seed: usize) {
        const SIDES: [i32; 9] = [-20, -5, 10, 100, -30_000_000, 29_999_990, 33_554_427, i32::MAX - 5, i32::MIN + 2];
        const HEIGHTS: [i32; 8] = [-20, -4, 0, 60, 60, 60, 250, 2044];
        let numbers = &mut Numbers(seed as u64);
        let corner = [numbers.of(&SIDES), numbers.of(&HEIGHTS), numbers.of(&SIDES)];
        let all = &self.families.all;
        let own = [numbers.below(all.len()), numbers.below(all.len()), seed % all.len()].map(|it| all[it].as_slice());
        self.fill(numbers, &own, corner, 1000);
        for _ in 0..150 {
            let kind = numbers.below(20);
            let position = place(numbers, corner);
            let BlockPosition { x, y, z } = position;
            match kind {
                0..9 => {
                    let own = own[numbers.below(own.len())];
                    let state = self.families.pick(numbers, own, self.storage.get(position));
                    let connected = self.storage.connect(self.server, position, state);
                    self.hash.add(connected);
                    self.store(position, connected);
                    self.update(position);
                }
                9..12 => {
                    self.store(position, 0);
                    self.update(position);
                }
                12..14 => self.storage.mark_modified(position),
                14 => self.update(position),
                15 => self.storage.unload_section(x >> 4, y >> 4, z >> 4),
                16 => {
                    self.storage.unload_chunk(x >> 4, z >> 4);
                    self.fill(numbers, &own, corner, 100);
                }
                17 => {
                    let (chunk_x, chunk_z) = ((x >> 4) + numbers.offset(3) - 1, (z >> 4) + numbers.offset(3) - 1);
                    for it in self.storage.update_neighbours(self.server, chunk_x, chunk_z, y >> 4).unwrap() {
                        self.update_chunk(it.chunk_x, it.chunk_z, &it.records);
                    }
                }
                18 => self.fill(numbers, &own, corner, 30),
                _ => {
                    if numbers.below(8) == 0 {
                        self.storage.clear();
                    }
                }
            }
        }
        let [x, y, z] = corner;
        for i in 0..1000 {
            let position = BlockPosition { x: x.wrapping_add(i % 10), y: y + i / 100, z: z.wrapping_add(i / 10 % 10) };
            self.hash.add(self.storage.get(position));
        }
    }

    fn chunks(&mut self, seed: usize) {
        let numbers = &mut Numbers(seed as u64);
        let (x, z) = (numbers.of(&[-1, 0, 3, -1_875_000]), numbers.of(&[-1, 0, 3, 1_874_999]));
        let own = &self.families.all[seed % self.families.all.len()];
        for _ in 0..8 {
            let (x, z) = (x + numbers.offset(2), z + numbers.offset(2));
            let packet = self.packet(numbers, own, x, z);
            let (chunk, updates) = connect_chunk(&mut self.storage, self.server, &packet).unwrap();
            self.hash.bytes(&chunk);
            updates.iter().for_each(|it| self.update_chunk(it.chunk_x, it.chunk_z, &it.records));
        }
    }

    fn packet(&self, numbers: &mut Numbers, own: &[i32], x: i32, z: i32) -> Vec<u8> {
        let (mut packet, mut data) = (Vec::new(), Vec::new());
        let is_full = numbers.below(4) > 0;
        let mut mask = 0;
        for y in [0, 1, 15] {
            if numbers.below(3) == 0 {
                continue;
            }
            mask |= 1 << y;
            let count: usize = numbers.of(&[1, 2, 5, 16, 17, 40, 200, 900]);
            let mut ids = Vec::new();
            for _ in 0..count {
                ids.push(self.families.pick(numbers, own, ids.last().copied().unwrap_or(0)));
            }
            let bits = if count > 256 { 14 } else { (usize::BITS - (count - 1).leading_zeros()).max(4) };
            data.push(bits as u8);
            if bits < 14 {
                VarInt::put(&mut data, count as i32);
                ids.iter().for_each(|it| VarInt::put(&mut data, *it));
            }
            let mut cells = vec![0_u64; 64 * bits as usize];
            let mut index = 0;
            for i in 0..4096 {
                if numbers.below(3) > 0 {
                    index = numbers.below(count);
                }
                let value = if bits < 14 { index as u128 } else { ids[index] as u128 } << (i * bits % 64);
                let cell = (i * bits / 64) as usize;
                cells[cell] |= value as u64;
                if value >> 64 != 0 {
                    cells[cell + 1] |= (value >> 64) as u64;
                }
            }
            if numbers.below(8) == 0 {
                cells.clear();
            }
            VarInt::put(&mut data, cells.len() as i32);
            data.extend(cells.iter().flat_map(|it| it.to_be_bytes()));
            data.extend([0; 4096]);
        }
        if is_full {
            data.extend([0, 0, 0, 1].repeat(256));
        }
        packet.extend([x.to_be_bytes(), z.to_be_bytes()].concat());
        packet.push(is_full.into());
        VarInt::put(&mut packet, mask);
        VarInt::put(&mut packet, data.len() as i32);
        packet.extend(data);
        packet.push(0);
        packet
    }
}

/// The class in Java
fn handler(block: Block) -> String {
    let kind = match block.kind {
        _ if !block.has_handler() => return "-".into(),
        // Both fruits and both stems, which differ only in their names
        BlockKind::Stem | BlockKind::Fruit => return "stem".into(),
        BlockKind::Fence => "BasicFence".into(),
        BlockKind::Pane => "Glass".into(),
        BlockKind::Grass | BlockKind::Snow => "SnowyGrass".into(),
        it => format!("{it:?}"),
    };
    format!("{kind}ConnectionHandler")
}

fn number<T: std::str::FromStr<Err: std::fmt::Debug>>(text: &str) -> T {
    text.parse().unwrap()
}

/// Everything that Java knows about the states
struct Known {
    families: Families,
    /// The states with a handler, and its class
    handlers: Vec<(i32, String)>,
    answers: Vec<Vec<String>>,
}

impl Known {
    fn read() -> Self {
        let answers = answers("connections.txt");
        let mut families = Families { names: Vec::new(), all: Vec::new(), attaching: Vec::new() };
        let mut handlers = Vec::new();
        for line in &answers {
            match line[0].as_str() {
                "state" => {
                    for state in number(&line[1])..=number(&line[2]) {
                        if line[3] != "-" {
                            handlers.push((state, line[3].clone()));
                        }
                        if line[6] != "-" {
                            families.attaching.push(state);
                        }
                    }
                }
                "family" => {
                    let ranges = line[2].split(',').map(|it| it.split_once('-').unwrap());
                    families.names.push(line[1].clone());
                    families.all.push(ranges.flat_map(|(first, last)| number::<i32>(first)..=number(last)).collect());
                }
                _ => {}
            }
        }
        Self { families, handlers, answers }
    }

    /// Asks for the hash of each line of a kind, on some threads
    fn compare(&self, kind: &str, hash: impl Fn(&[String]) -> (String, usize) + Sync) {
        const THREADS: usize = 2;
        let lines: Vec<_> = self.answers.iter().filter(|it| it[0] == kind).collect();
        let (hash, lines) = (&hash, &lines);
        let run = |thread: usize| {
            let (mut wrong, mut count) = (Vec::new(), 0);
            for line in lines.iter().skip(thread).step_by(THREADS) {
                let (made, counted) = hash(line);
                count += counted;
                if Some(&made) != line.last() {
                    wrong.push(line.join(" "));
                }
            }
            (wrong, count)
        };
        let results: Vec<_> = std::thread::scope(|scope| {
            let threads: Vec<_> = (0..THREADS).map(|it| scope.spawn(move || run(it))).collect();
            threads.into_iter().map(|it| it.join().unwrap()).collect()
        });
        println!("{kind}: {} lines, {} results", lines.len(), results.iter().map(|it| it.1).sum::<usize>());
        let wrong: Vec<_> = results.into_iter().flat_map(|it| it.0).collect();
        assert!(!lines.is_empty() && wrong.is_empty(), "{} are wrong\n{}", wrong.len(), wrong[..wrong.len().min(20)].join("\n"));
    }
}

#[test]
fn states() {
    const SIDES: [BlockFace; 4] = [BlockFace::NORTH, BlockFace::SOUTH, BlockFace::EAST, BlockFace::WEST];
    assert!(SIDES.iter().enumerate().all(|(place, side)| *side as usize == place));
    assert!(!connects(-1) && !connects(STATES) && !is_welcome(i32::MAX));
    let mut next = 0;
    for line in Known::read().answers.iter().filter(|it| it[0] == "state") {
        for state in number(&line[1])..=number(&line[2]) {
            assert_eq!(state, next);
            next += 1;
            let block = BLOCKS.block(state).unwrap();
            let is_stem = matches!(line[3].as_str(), "PumpkinConnectionHandler" | "MelonConnectionHandler");
            let expected = if is_stem { "stem" } else { &line[3] };
            let faces = BLOCKS.attached(block).map_or("-".into(), |it| {
                let bits: String = it.faces.iter().map(|it| format!("{it:x}")).collect();
                bits + if it.is_stair { "s" } else { "" }
            });
            assert_eq!(handler(block), expected, "{state}");
            assert_eq!((connects(state), is_welcome(state)), (expected != "-", line[4] == "true"), "{state}");
            assert_eq!((block.occludes(), &faces), (line[5] == "true", &line[6]), "{state}");
        }
    }
    assert_eq!(next, STATES);
}

#[test]
fn around() {
    let known = Known::read();
    let families = &known.families;
    // As many rounds as Java had
    let rounds = known.answers.iter().filter(|it| it[0] == "chunks" && it[1] == "340").count() / 4;
    let became = std::sync::Mutex::new(BTreeMap::<&str, [BTreeSet<i32>; 2]>::new());
    let near = -2_i32..=2;
    let all = near.clone().flat_map(|x| near.clone().flat_map(move |y| (-2_i32..=2).map(move |z| [x, y, z])));
    let near: Vec<_> = all.filter(|it| it.iter().map(|it| it.abs()).sum::<i32>() <= 2).collect();
    known.compare("around", |line| {
        let server = ProtocolVersion::from_number(number(&line[1]));
        let (first, last): (i32, i32) = (number(&line[2]), number(&line[3]));
        let mut user = User::new(families, server);
        let numbers = &mut Numbers(first as u64);
        let (x, y, z) = (numbers.of(&[-1, 0, 15, 16, 100]), numbers.of(&[0, 15, 64, 255]), numbers.of(&[-16, 0, 15, 16, 100]));
        let mut count = 0;
        for (state, handler) in known.handlers.iter().filter(|it| (first..=last).contains(&it.0)) {
            let family = &families.all[families.names.iter().position(|it| it == handler).unwrap()];
            let mut results = BTreeSet::new();
            for _ in 0..rounds {
                for [dx, dy, dz] in &near {
                    let state = if [dx, dy, dz] == [&0; 3] { *state } else { families.pick(numbers, family, *state) };
                    user.store(BlockPosition { x: x + dx, y: y + dy, z: z + dz }, state);
                }
                let connected = user.storage.connect(server, BlockPosition { x, y, z }, *state);
                results.insert(connected);
                user.hash.add(connected);
                count += 1;
            }
            let mut became = became.lock().unwrap();
            let entry = became.entry(handler).or_default();
            entry[0].insert(*state);
            entry[1].extend(results);
        }
        (user.hash.to_string(), count)
    });
    for (handler, [states, became]) in became.into_inner().unwrap() {
        println!("{handler}: {} states became {}", states.len(), became.len());
    }
}

#[test]
fn worlds() {
    let known = Known::read();
    known.compare("world", |line| {
        let mut user = User::new(&known.families, ProtocolVersion::from_number(number(&line[1])));
        user.world(number(&line[2]));
        (user.hash.to_string(), user.updates)
    });
}

#[test]
fn chunks() {
    let known = Known::read();
    known.compare("chunks", |line| {
        let mut user = User::new(&known.families, ProtocolVersion::from_number(number(&line[1])));
        user.chunks(number(&line[2]));
        (user.hash.to_string(), user.updates)
    });
}

/// A section that goes with blocks in it, as Java counts them wrongly
#[test]
fn recounted() {
    let known = Known::read();
    let line = known.answers.iter().find(|it| it[0] == "recounted").unwrap();
    let mut user = User::new(&known.families, ProtocolVersion::V1_12_2);
    let [first, second] = [1, 2].map(|x| BlockPosition { x, y: 1, z: 1 });
    let attaching = &known.families.attaching;
    user.store(second, attaching[0]);
    (0..1 << 16).for_each(|it| user.store(first, attaching[it % 2]));
    let before = user.storage.get(first);
    user.store(second, 0);
    assert_eq!([before, user.storage.get(first)], [number::<i32>(&line[1]), number(&line[2])]);
}

/// A section that Java can't find right after another one has gone
#[test]
fn hidden() {
    let known = Known::read();
    let line = known.answers.iter().find(|it| it[0] == "hidden").unwrap();
    let mut user = User::new(&known.families, ProtocolVersion::V1_12_2);
    let [hidden, beside, other] = [(-1, -1, -1), (-2, -1, -1), (100, 0, 0)].map(|(x, y, z)| BlockPosition { x, y, z });
    let attaching = &known.families.attaching;
    user.store(hidden, attaching[0]);
    user.store(other, attaching[0]);
    user.store(other, 0);
    let without = user.storage.get(hidden);
    user.storage.get(other);
    let with = user.storage.get(hidden);
    user.store(other, attaching[0]);
    user.store(other, 0);
    user.store(beside, attaching[1]);
    let made = [without, with, user.storage.get(hidden)].map(|it| it.to_string());
    assert_eq!(made.as_slice(), &line[1..]);
    assert_ne!(without, with);
}

/// The largest distance to a place that the client has changed
#[test]
fn far() {
    let known = Known::read();
    let line = known.answers.iter().find(|it| it[0] == "far").unwrap();
    let mut user = User::new(&known.families, ProtocolVersion::V1_12_2);
    let grass = BlockPosition { x: 0, y: 5, z: 4 };
    user.store(grass, 8);
    let made = [100, i32::MIN, i32::MAX].map(|x| {
        user.storage.mark_modified(BlockPosition { x, y: 0, z: 0 });
        user.store(grass, 9);
        user.update(BlockPosition { z: 5, ..grass });
        user.hash.to_string()
    });
    assert_eq!(made.as_slice(), &line[1..]);
    assert!(made[0] != made[1] && made[1] != made[2]);
}

/// What no server sends, and what a client must not be able to use up
#[test]
fn limits() {
    let mut storage = BlockConnectionStorage::default();
    let stone =
        |storage: &mut BlockConnectionStorage, x: i32, state| storage.update_block_storage(BlockPosition { x: x << 4, y: 0, z: 0 }, state);
    let stored = (0..1 << 20).take_while(|x| stone(&mut storage, *x, 1).is_ok()).count();
    assert_eq!(stored, 1 << 17);
    assert_eq!(storage.size().0, stored);
    // Nothing is left of what goes
    (0..1 << 14).for_each(|x| stone(&mut storage, x, 0).unwrap());
    assert_eq!(storage.size().0, stored - (1 << 14));
    storage.clear();
    assert_eq!(storage.size(), (0, 0));
}
