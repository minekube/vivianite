//! Chunks: their blocks and biomes stay packed as they came, as most steps change only the palettes

pub(crate) mod old;

use crate::nbt::Compound;
use crate::types::{CompoundTag, INT, Type, VarInt};
use crate::value::boxed;
use crate::{Error, ErrorKind, Input};
use std::collections::HashMap;

boxed!(Chunk, Vec<Palette>);

/// The width and height of a section in blocks, and its number of blocks
const EDGE: usize = 16;
pub(crate) const BLOCKS_PER_SECTION: usize = EDGE * EDGE * EDGE;
pub(crate) const QUARTS_PER_SECTION: usize = 64;
const NO_SUCH_INDEX: ErrorKind = ErrorKind::Malformed("an index of a palette");

/// `MathUtil.ceilLog2`: the bits that are needed for this many values
pub(crate) fn ceil_log2(count: i32) -> u32 {
    if count > 0 { 32 - (count - 1).leading_zeros() } else { 0 }
}

// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/chunks/Chunk1_21_5.java
#[derive(Debug, Clone)]
pub struct Chunk {
    pub(crate) x: i32,
    pub(crate) z: i32,
    pub(crate) heightmaps: Vec<Heightmap>,
    /// The same before 1.21.5
    pub(crate) height_tag: Option<Compound>,
    pub(crate) sections: Vec<Section>,
    pub(crate) block_entities: Vec<BlockEntity>,
}

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/chunks/Heightmap.java
#[derive(Debug, Clone)]
pub(crate) struct Heightmap {
    pub(crate) kind: i32,
    pub(crate) data: Vec<i64>,
}

// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/chunks/ChunkSectionImpl.java
#[derive(Debug, Clone)]
pub(crate) struct Section {
    /// How many blocks aren't air
    pub(crate) filled: i16,
    pub(crate) fluids: i16,
    pub(crate) blocks: Palette,
    pub(crate) biomes: Palette,
}

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/blockentity/BlockEntityImpl.java
#[derive(Debug, Clone)]
pub(crate) struct BlockEntity {
    /// In the chunk: x in the upper half, z in the lower one
    pub(crate) xz: i8,
    pub(crate) y: i16,
    pub(crate) of_type: i32,
    pub(crate) tag: Option<Compound>,
}

/// Which blocks or biomes there are in a section, and where
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/chunks/DataPaletteImpl.java
#[derive(Debug, Clone)]
pub struct Palette {
    ids: Vec<i32>,
    indexes: Indexes,
}

#[derive(Debug, Clone)]
enum Indexes {
    /// Everything is the first one
    Zero,
    /// As they are in the packet: numbers of 8 bytes, with as many whole indexes in each as there is space for
    Packed {
        cells: Vec<u8>,
        bits: u32,
    },
    Unpacked(Vec<u16>),
}

/// Collects different ids in the order in which they come. Nearly all palettes are short, and searching those is faster.
#[derive(Default)]
struct Distinct {
    ids: Vec<i32>,
    places: HashMap<i32, usize>,
}

impl Distinct {
    const MANY: usize = 32;

    fn place(&mut self, id: i32) -> usize {
        let next = self.ids.len();
        let known = if next < Self::MANY { self.ids.iter().position(|it| *it == id) } else { self.places.get(&id).copied() };
        known.unwrap_or_else(|| {
            self.ids.push(id);
            if next + 1 == Self::MANY {
                self.places.extend(self.ids.iter().enumerate().map(|(place, id)| (*id, place)));
            } else if next >= Self::MANY {
                self.places.insert(id, next);
            }
            next
        })
    }
}

/// How many numbers of 8 bytes hold `entries` with this many bits
fn cells(entries: usize, bits: u32) -> Result<usize, Error> {
    let per_cell = 64_u32.checked_div(bits).filter(|it| *it > 0).ok_or(ErrorKind::Malformed("the size of a palette"))?;
    Ok(entries.div_ceil(per_cell as usize))
}

// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/util/CompactArrayUtil.java
fn unpack(packed: &[u8], bits: u32, entries: usize) -> impl Iterator<Item = u64> {
    let (per_cell, mask) = (64_u32.checked_div(bits).unwrap_or(0), (1_u64 << bits) - 1);
    let cells = packed.as_chunks().0.iter().map(|it| u64::from_be_bytes(*it));
    cells.flat_map(move |cell| (0..per_cell).map(move |it| cell >> (it * bits) & mask)).take(entries)
}

/// What doesn't fit into the bits is cut off
fn pack(output: &mut Vec<u8>, bits: u32, mut values: impl Iterator<Item = u64>) {
    let (per_cell, mask) = (64_u32.checked_div(bits).unwrap_or(0), (1_u64 << bits) - 1);
    loop {
        let mut cell = 0_u64;
        for place in 0..per_cell {
            let Some(value) = values.next() else {
                if place > 0 {
                    output.extend_from_slice(&cell.to_be_bytes());
                }
                return;
            };
            cell |= (value & mask) << (place * bits);
        }
        output.extend_from_slice(&cell.to_be_bytes());
    }
}

/// `CompactArrayUtil.iterateCompactArray`
fn unpack_spanning(packed: &[u8], bits: u32, entries: usize) -> impl Iterator<Item = u64> {
    let (mut kept, mut has) = (0_u128, 0);
    let mut cells = packed.as_chunks().0.iter().map(|it| u64::from_be_bytes(*it));
    (0..entries).map_while(move |_| {
        if has < bits {
            kept |= u128::from(cells.next()?) << has;
            has += 64;
        }
        let value = kept as u64 & ((1 << bits) - 1);
        kept >>= bits;
        has -= bits;
        Some(value)
    })
}

/// `CompactArrayUtil.createCompactArray`
fn pack_spanning(output: &mut Vec<u8>, bits: u32, values: impl Iterator<Item = u64>) {
    let (mut kept, mut has) = (0_u128, 0);
    for value in values {
        kept |= u128::from(value & ((1 << bits) - 1)) << has;
        has += bits;
        if has >= 64 {
            output.extend_from_slice(&(kept as u64).to_be_bytes());
            kept >>= 64;
            has -= 64;
        }
    }
    if has > 0 {
        output.extend_from_slice(&(kept as u64).to_be_bytes());
    }
}

impl Palette {
    /// The same everywhere
    pub(crate) fn single(id: i32) -> Self {
        Self { ids: vec![id], indexes: Indexes::Zero }
    }

    /// What a palette with nothing in it becomes, which only makes sense where there is no biome
    pub(crate) fn empty() -> Self {
        Self { ids: Vec::new(), indexes: Indexes::Zero }
    }

    /// Of the id at each place
    pub(crate) fn of(all: impl Iterator<Item = i32>) -> Self {
        let mut distinct = Distinct::default();
        let mut indexes = Vec::new();
        for id in all {
            indexes.push(distinct.place(id) as u16);
        }
        let indexes = if distinct.ids.len() > 1 { Indexes::Unpacked(indexes) } else { Indexes::Zero };
        Self { ids: distinct.ids, indexes }
    }

    /// The same with one that is the first of the palette, also if it is nowhere
    pub(crate) fn beginning_with(first: i32, all: impl Iterator<Item = i32>) -> Self {
        let mut palette = Self::of(std::iter::once(first).chain(all));
        if let Indexes::Unpacked(all) = &mut palette.indexes {
            all.remove(0);
        }
        palette
    }

    /// Of an index into `ids` for each place, with as few bits as possible
    pub(crate) fn packed(ids: Vec<i32>, indexes: impl Iterator<Item = u8>) -> Result<Self, Error> {
        let bits = ceil_log2(i32::try_from(ids.len()).unwrap_or(i32::MAX));
        if bits > 8 {
            return Err(ErrorKind::Limit("the size of a palette").into());
        }
        let mut cells = Vec::new();
        pack(&mut cells, bits, indexes.map(u64::from));
        Ok(Self { ids, indexes: Indexes::Packed { cells, bits } })
    }

    pub(crate) fn ids(&self) -> &[i32] {
        &self.ids
    }

    /// The index into [Self::ids] at a place
    pub(crate) fn index(&self, place: usize) -> usize {
        match &self.indexes {
            Indexes::Zero => 0,
            Indexes::Unpacked(all) => all.get(place).copied().unwrap_or(0).into(),
            Indexes::Packed { cells, bits } => {
                let per_cell = 64_u32.checked_div(*bits).unwrap_or(1) as usize;
                let cell = cells.as_chunks().0.get(place / per_cell).map_or(0, |it| u64::from_be_bytes(*it));
                (cell >> ((place % per_cell) as u32 * bits) & ((1 << bits) - 1)) as usize
            }
        }
    }

    pub(crate) fn id(&self, place: usize) -> Result<i32, Error> {
        Ok(*self.ids.get(self.index(place)).ok_or(NO_SUCH_INDEX)?)
    }

    /// `forEachMatchingCoordinate`. An index beyond the ids matches nothing, see decision 41.
    pub(crate) fn places_of(&self, entries: usize, matches: impl Fn(i32) -> bool) -> impl Iterator<Item = usize> {
        let matching: Vec<_> = self.ids.iter().map(|it| matches(*it)).collect();
        // There is mostly nothing
        let entries = if matching.contains(&true) { entries } else { 0 };
        (0..entries).filter(move |it| matching.get(self.index(*it)) == Some(&true))
    }

    fn unpacked(&self, entries: usize) -> Vec<u16> {
        match &self.indexes {
            Indexes::Zero => vec![0; entries],
            Indexes::Unpacked(all) => all.clone(),
            Indexes::Packed { cells, bits } => unpack(cells, *bits, entries).map(|it| it as u16).collect(),
        }
    }

    /// `setIdByIndex` for each of them: those that are the same then stay beside each other
    pub(crate) fn set_ids(&mut self, new: impl Fn(i32) -> i32) {
        self.ids.iter_mut().for_each(|id| *id = new(*id));
    }

    /// The same with ids that can be refused
    pub(crate) fn try_set_ids(&mut self, new: impl Fn(i32) -> Result<i32, Error>) -> Result<(), Error> {
        self.ids.iter_mut().try_for_each(|id| {
            *id = new(*id)?;
            Ok(())
        })
    }

    /// `setIdAt`. Of ids that are there several times Java takes the last one.
    pub(crate) fn set(&mut self, entries: usize, place: usize, id: i32) -> Result<(), Error> {
        self.id(place)?;
        let index = self.ids.iter().rposition(|it| *it == id).unwrap_or_else(|| {
            self.ids.push(id);
            self.ids.len() - 1
        });
        if index == self.index(place) {
            return Ok(());
        }
        if !matches!(self.indexes, Indexes::Unpacked(_)) {
            self.indexes = Indexes::Unpacked(self.unpacked(entries));
        }
        if let Indexes::Unpacked(all) = &mut self.indexes
            && let Some(it) = all.get_mut(place)
        {
            *it = index as u16;
        }
        Ok(())
    }

    /// `setIdAt` for each place whose id becomes another one. Of ids that are there several times Java takes the last one.
    pub(crate) fn change_each(&mut self, entries: usize, mut new: impl FnMut(usize, i32) -> Result<i32, Error>) -> Result<(), Error> {
        let mut places: Option<HashMap<i32, usize>> = None;
        for place in 0..entries {
            let old = self.id(place)?;
            let id = new(place, old)?;
            if id == old {
                continue;
            }
            let next = self.ids.len();
            // As in [Distinct], searching a short palette is faster
            let known = if next < Distinct::MANY {
                self.ids.iter().rposition(|it| *it == id)
            } else {
                let places = places.get_or_insert_with(|| self.ids.iter().enumerate().map(|(index, id)| (*id, index)).collect());
                places.get(&id).copied()
            };
            let index = known.unwrap_or_else(|| {
                self.ids.push(id);
                if let Some(places) = &mut places {
                    places.insert(id, next);
                }
                next
            });
            if !matches!(self.indexes, Indexes::Unpacked(_)) {
                self.indexes = Indexes::Unpacked(self.unpacked(entries));
            }
            if let Indexes::Unpacked(all) = &mut self.indexes
                && let Some(it) = all.get_mut(place)
            {
                *it = index as u16;
            }
        }
        Ok(())
    }

    /// Gives each id another one, and makes one of those that are the same then
    pub(crate) fn replace_ids(&mut self, entries: usize, new: impl Fn(i32) -> i32) -> Result<(), Error> {
        let mut distinct = Distinct::default();
        let places: Vec<_> = self.ids.iter().map(|&id| distinct.place(new(id))).collect();
        self.ids = distinct.ids;
        if self.ids.len() == places.len() {
            return Ok(());
        }
        let mut indexes = self.unpacked(entries);
        let mut has_changed = false;
        for index in &mut indexes {
            let new = *places.get(usize::from(*index)).ok_or(NO_SUCH_INDEX)?;
            has_changed |= new != usize::from(*index);
            *index = new as u16;
        }
        if has_changed {
            self.indexes = Indexes::Unpacked(indexes);
        }
        Ok(())
    }
}

/// What a palette is for
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/chunks/PaletteType.java
#[derive(Debug, Clone, Copy)]
pub(crate) struct PaletteKind {
    /// How many places there are in a section
    pub(crate) entries: usize,
    /// With more bits than this there is no palette, but the ids themselves
    max_bits: u32,
    min_bits: u32,
}

pub(crate) const BLOCKS: PaletteKind = PaletteKind { entries: BLOCKS_PER_SECTION, max_bits: 8, min_bits: 4 };
pub(crate) const BIOMES: PaletteKind = PaletteKind { entries: QUARTS_PER_SECTION, max_bits: 3, min_bits: 1 };
/// One for each block
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/chunk/ChunkBiomesType26_4.java
pub(crate) const BIOMES_26_4: PaletteKind = PaletteKind { entries: BLOCKS_PER_SECTION, max_bits: 8, min_bits: 1 };

/// How a palette is written
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/chunk/PaletteType1_18.java
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/chunk/PaletteType1_21_5.java
#[derive(Debug, Clone, Copy)]
struct PaletteType {
    kind: PaletteKind,
    /// The bits of an id, if there is no palette
    global_bits: u32,
    /// Whether the number of cells is in front of them
    has_lengths: bool,
    /// Since 1.18 there is only the id if it is the same everywhere
    can_be_single: bool,
    /// Until 1.15.2 an index can begin in a number of 8 bytes and end in the next one
    spans: bool,
    /// Until 1.12.2 there is a number of ids also where nothing uses them
    always_has_ids: bool,
}

impl PaletteType {
    fn read(&self, input: &mut Input<'_>) -> Result<Palette, Error> {
        let bits: u32 = input.u8()?.into();
        if bits == 0 && self.can_be_single {
            let palette = Palette::single(VarInt::get(input)?);
            self.cells(input, 0)?;
            return Ok(palette);
        }
        if bits > self.kind.max_bits {
            // With a single biome there is nothing to say
            if self.global_bits == 0 {
                self.cells(input, 0)?;
                return Ok(Palette::empty());
            }
            if self.always_has_ids {
                for _ in 0..VarInt::get(input)? {
                    VarInt::get(input)?;
                }
            }
            let Some(packed) = self.cells(input, self.count(self.global_bits)?)? else { return Ok(Palette::empty()) };
            return Ok(Palette::of(self.unpack(packed, self.global_bits).map(|it| it as i32)));
        }
        let bits = if self.kind.min_bits > 1 { bits.max(self.kind.min_bits) } else { bits };
        let length = VarInt::get_length(input)?;
        if length > input.remaining() {
            return Err(ErrorKind::Limit("the size of a palette").into());
        }
        let ids = (0..length).map(|_| VarInt::get(input)).collect::<Result<_, _>>()?;
        let indexes = |it| {
            if self.spans {
                Indexes::Unpacked(self.unpack(it, bits).map(|it| it as u16).collect())
            } else {
                Indexes::Packed { cells: self.copied(it, bits), bits }
            }
        };
        Ok(Palette { ids, indexes: self.cells(input, self.count(bits)?)?.map_or(Indexes::Zero, indexes) })
    }

    /// How many numbers of 8 bytes there have to be
    fn count(&self, bits: u32) -> Result<usize, Error> {
        if self.spans { Ok((self.kind.entries * bits as usize).div_ceil(64)) } else { cells(self.kind.entries, bits) }
    }

    fn unpack<'a>(&self, packed: &'a [u8], bits: u32) -> Box<dyn Iterator<Item = u64> + 'a> {
        if self.spans {
            Box::new(unpack_spanning(packed, bits, self.kind.entries))
        } else {
            Box::new(unpack(packed, bits, self.kind.entries))
        }
    }

    fn pack(&self, output: &mut Vec<u8>, bits: u32, values: impl Iterator<Item = u64>) {
        if self.spans { pack_spanning(output, bits, values) } else { pack(output, bits, values) }
    }

    /// The numbers that all indexes are in. `None` if there are not as many as there have to be, which Java ignores.
    fn cells<'a>(&self, input: &mut Input<'a>, expected: usize) -> Result<Option<&'a [u8]>, Error> {
        let length = if self.has_lengths { VarInt::get_length(input)? } else { expected };
        let bytes = input.take(length.checked_mul(8).ok_or(ErrorKind::Limit("a palette"))?)?;
        Ok((length == expected).then_some(bytes))
    }

    /// What no index has in a cell stays there since 1.18, and is nothing before
    fn copied(&self, cells: &[u8], bits: u32) -> Vec<u8> {
        let per_cell = 64 / bits.max(1);
        if self.can_be_single || per_cell * bits == 64 {
            return cells.to_vec();
        }
        let mask = |indexes: u32| (1_u64 << (indexes * bits)) - 1;
        let in_last = (self.kind.entries as u32 - 1) % per_cell + 1;
        let cells = cells.as_chunks().0;
        let masks = std::iter::repeat_n(mask(per_cell), cells.len().saturating_sub(1)).chain([mask(in_last)]);
        cells.iter().zip(masks).flat_map(|(it, mask)| (u64::from_be_bytes(*it) & mask).to_be_bytes()).collect()
    }

    fn write_length(&self, output: &mut Vec<u8>, length: usize) -> Result<(), Error> {
        if self.has_lengths { VarInt::put_length(output, length) } else { Ok(()) }
    }

    fn write(&self, output: &mut Vec<u8>, palette: &Palette) -> Result<(), Error> {
        if let [id] = palette.ids.as_slice()
            && self.can_be_single
        {
            output.push(0);
            VarInt::put(output, *id);
            return self.write_length(output, 0);
        }
        let entries = self.kind.entries;
        if palette.ids.len() > 1 << self.kind.max_bits {
            output.push(self.global_bits as u8);
            if self.always_has_ids {
                VarInt::put(output, 0);
            }
            self.write_length(output, self.count(self.global_bits)?)?;
            let ids = palette.unpacked(entries).into_iter().map(|it| palette.ids.get(usize::from(it)).map(|it| i64::from(*it) as u64));
            let ids = ids.collect::<Option<Vec<_>>>().ok_or(NO_SUCH_INDEX)?;
            self.pack(output, self.global_bits, ids.into_iter());
            return Ok(());
        }
        let needed = ceil_log2(i32::try_from(palette.ids.len()).unwrap_or(i32::MAX)).max(self.kind.min_bits);
        output.push(needed as u8);
        VarInt::put_length(output, palette.ids.len())?;
        palette.ids.iter().for_each(|it| VarInt::put(output, *it));
        let count = self.count(needed)?;
        self.write_length(output, count)?;
        match &palette.indexes {
            Indexes::Zero => output.resize(output.len() + count * 8, 0),
            Indexes::Packed { cells, bits } if *bits == needed && self.can_be_single => output.extend_from_slice(cells),
            Indexes::Packed { cells, bits } if *bits == needed && !self.spans => output.extend(self.copied(cells, *bits)),
            Indexes::Packed { cells, bits } => self.pack(output, needed, unpack(cells, *bits, entries)),
            Indexes::Unpacked(all) => self.pack(output, needed, all.iter().map(|it| u64::from(*it))),
        }
        Ok(())
    }
}

/// How chunks of a version are written
#[derive(Debug, Clone, Copy)]
pub(crate) struct ChunkFormat {
    /// Since 26.1
    has_fluids: bool,
    biomes: PaletteKind,
    /// Until 1.21.5 the maps of heights are in a tag, and each palette says how long it is
    is_old: bool,
    /// Until 1.20.2 tags have a name, also those of a block on its own
    pub(crate) has_names: bool,
}

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/chunk/ChunkType1_18.java
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/block/BlockEntityType1_18.java
pub(crate) const CHUNK_1_18: ChunkFormat = ChunkFormat { has_names: true, ..CHUNK_1_20_2 };
/// Until 1.17.1, where a chunk is an [old::OldChunk]. This only says how the tag of a block on its own is.
pub(crate) const NO_CHUNK: ChunkFormat = CHUNK_1_18;
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/chunk/ChunkType1_20_2.java
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/chunk/ChunkSectionType1_18.java
pub(crate) const CHUNK_1_20_2: ChunkFormat = ChunkFormat { has_fluids: false, biomes: BIOMES, is_old: true, has_names: false };
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/chunk/ChunkSectionType1_21_5.java
pub(crate) const CHUNK_1_21_5: ChunkFormat = ChunkFormat { is_old: false, ..CHUNK_1_20_2 };

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/chunk/ChunkType26_1.java
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/chunk/ChunkSectionType26_1.java
pub(crate) const CHUNK_26_1: ChunkFormat = ChunkFormat { has_fluids: true, ..CHUNK_1_21_5 };
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/chunk/ChunkType26_4.java
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/chunk/ChunkSectionType26_4.java
pub(crate) const CHUNK_26_4: ChunkFormat = ChunkFormat { biomes: BIOMES_26_4, ..CHUNK_26_1 };

impl ChunkFormat {
    /// How the maps of heights are written, and the tags of block entities
    fn tags(&self) -> (CompoundTag, CompoundTag) {
        let heights = CompoundTag { is_trusted: false, has_name: self.has_names };
        (heights, CompoundTag { is_trusted: !self.has_names, ..heights })
    }
}

/// A chunk in a world: neither its height nor the bits of ids are in the packet
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/chunk/ChunkType1_21_5.java
#[derive(Debug, Clone, Copy)]
pub(crate) struct ChunkType {
    pub(crate) format: ChunkFormat,
    /// How many sections there are, more than none
    pub(crate) sections: usize,
    pub(crate) block_bits: u32,
    pub(crate) biome_bits: u32,
}

impl ChunkType {
    fn palettes(&self) -> (PaletteType, PaletteType) {
        let blocks = PaletteType {
            kind: BLOCKS,
            global_bits: self.block_bits,
            has_lengths: self.format.is_old,
            can_be_single: true,
            spans: false,
            always_has_ids: false,
        };
        (blocks, PaletteType { kind: self.format.biomes, global_bits: self.biome_bits, ..blocks })
    }

    fn read_section(&self, input: &mut Input<'_>) -> Result<Section, Error> {
        let (blocks, biomes) = self.palettes();
        Ok(Section {
            filled: input.i16()?,
            fluids: if self.format.has_fluids { input.i16()? } else { 0 },
            blocks: blocks.read(input)?,
            biomes: biomes.read(input)?,
        })
    }
}

impl Type for ChunkType {
    type Value = Chunk;

    fn read(&self, input: &mut Input<'_>) -> Result<Chunk, Error> {
        let (x, z) = (INT.read(input)?, INT.read(input)?);
        let mut heightmaps = Vec::new();
        let (heights, entities) = self.format.tags();
        let height_tag = if self.format.is_old { heights.read(input)? } else { None };
        let maps = if self.format.is_old { 0 } else { VarInt::get_length(input)? };
        for _ in 0..maps {
            let kind = VarInt::get(input)?;
            let bytes = VarInt::get_length(input)?.checked_mul(8).ok_or(ErrorKind::Limit("a map of heights"))?;
            let data = input.take(bytes)?.as_chunks().0.iter().map(|it| i64::from_be_bytes(*it)).collect();
            heightmaps.push(Heightmap { kind, data });
        }
        let length = VarInt::get_length(input)?;
        let sections = input.part(length, |input| (0..self.sections).map(|_| self.read_section(input)).collect())?;
        let mut block_entities = Vec::new();
        for _ in 0..VarInt::get_length(input)? {
            block_entities.push(BlockEntity { xz: input.i8()?, y: input.i16()?, of_type: VarInt::get(input)?, tag: entities.read(input)? });
        }
        Ok(Chunk { x, z, heightmaps, height_tag, sections, block_entities })
    }

    fn write(&self, output: &mut Vec<u8>, chunk: &Chunk) -> Result<(), Error> {
        INT.write(output, &chunk.x)?;
        INT.write(output, &chunk.z)?;
        let (heights, entities) = self.format.tags();
        if self.format.is_old {
            heights.write(output, &chunk.height_tag)?;
        } else {
            VarInt::put_length(output, chunk.heightmaps.len())?;
            for map in &chunk.heightmaps {
                VarInt::put(output, map.kind);
                VarInt::put_length(output, map.data.len())?;
                map.data.iter().for_each(|it| output.extend_from_slice(&it.to_be_bytes()));
            }
        }
        let (blocks, biomes) = self.palettes();
        with_length(output, |output| {
            chunk.sections.iter().try_for_each(|section| {
                output.extend_from_slice(&section.filled.to_be_bytes());
                if self.format.has_fluids {
                    output.extend_from_slice(&section.fluids.to_be_bytes());
                }
                blocks.write(output, &section.blocks)?;
                biomes.write(output, &section.biomes)
            })
        })?;
        VarInt::put_length(output, chunk.block_entities.len())?;
        for entity in &chunk.block_entities {
            output.push(entity.xz as u8);
            output.extend_from_slice(&entity.y.to_be_bytes());
            VarInt::put(output, entity.of_type);
            entities.write(output, &entity.tag)?;
        }
        Ok(())
    }
}

/// Writes the length of something in front of it, which is only known afterwards
fn with_length(output: &mut Vec<u8>, write: impl FnOnce(&mut Vec<u8>) -> Result<(), Error>) -> Result<(), Error> {
    let start = output.len();
    write(output)?;
    let mut length = Vec::with_capacity(5);
    VarInt::put_length(&mut length, output.len() - start)?;
    output.splice(start..start, length);
    Ok(())
}

/// The biomes of a chunk without its blocks
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/chunk/ChunkBiomesType1_19_4.java
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/chunk/ChunkBiomesType1_21_5.java
#[derive(Debug, Clone, Copy)]
pub(crate) struct ChunkBiomesType {
    kind: PaletteType,
    sections: i32,
}

impl ChunkBiomesType {
    pub(crate) fn new(format: ChunkFormat, sections: i32, biome_bits: u32) -> Self {
        Self {
            kind: PaletteType {
                kind: format.biomes,
                global_bits: biome_bits,
                has_lengths: format.is_old,
                can_be_single: true,
                spans: false,
                always_has_ids: false,
            },
            sections,
        }
    }
}

impl Type for ChunkBiomesType {
    type Value = Vec<Palette>;

    fn read(&self, input: &mut Input<'_>) -> Result<Vec<Palette>, Error> {
        if self.sections < 0 {
            return Err(ErrorKind::Malformed("biomes before a world").into());
        }
        let length = VarInt::get_length(input)?;
        input.part(length, |input| (0..self.sections).map(|_| self.kind.read(input)).collect())
    }

    fn write(&self, output: &mut Vec<u8>, value: &Vec<Palette>) -> Result<(), Error> {
        with_length(output, |output| value.iter().try_for_each(|it| self.kind.write(output, it)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KIND: PaletteType =
        PaletteType { kind: BIOMES, global_bits: 5, has_lengths: false, can_be_single: true, spans: false, always_has_ids: false };

    fn again(palette: &Palette) -> (Vec<u8>, Vec<i32>) {
        let mut bytes = Vec::new();
        KIND.write(&mut bytes, palette).unwrap();
        let read = KIND.read(&mut Input::new(&bytes, 1)).unwrap();
        (bytes, (0..QUARTS_PER_SECTION).map(|it| read.id(it).unwrap()).collect())
    }

    #[test]
    fn palettes_keep_their_places() {
        for kinds in [1, 2, 3, 8, 9, 31] {
            let ids: Vec<_> = (0..QUARTS_PER_SECTION as i32).map(|it| it * 7 % kinds).collect();
            assert_eq!(again(&Palette::of(ids.iter().copied())).1, ids);
        }
    }

    #[test]
    fn ids_that_become_the_same_share_a_place() {
        let mut palette = Palette::of((0..QUARTS_PER_SECTION as i32).map(|it| it % 6));
        palette.replace_ids(QUARTS_PER_SECTION, |it| it / 3).unwrap();
        let (bytes, ids) = again(&palette);
        assert_eq!(bytes.first_chunk(), Some(&[1, 2, 0, 1]));
        assert!(ids.iter().enumerate().all(|(place, id)| *id == place as i32 % 6 / 3));
    }

    #[test]
    fn many_ids_are_found_again() {
        let mut distinct = Distinct::default();
        assert!((0..200).all(|it| distinct.place(it * 3) == it as usize));
        assert!((0..200).all(|it| distinct.place(it * 3) == it as usize));
    }

    #[test]
    fn hostile_palettes() {
        // An index that isn't there, a length without its values, and a palette that has nothing
        let mut bytes = vec![2, 1, 5];
        bytes.extend([0xFF; 16]);
        assert!(KIND.read(&mut Input::new(&bytes, 1)).unwrap().id(0).is_err());
        assert!(KIND.read(&mut Input::new(&[3, 0xFF, 0xFF, 0xFF, 0xFF, 7], 1)).is_err());
        assert!(PaletteType { global_bits: 0, ..KIND }.read(&mut Input::new(&[9], 1)).unwrap().id(0).is_err());
    }
}
