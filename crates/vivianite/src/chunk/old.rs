//! Chunks until 1.17.1: sections with nothing in them aren't sent, biomes are apart from them, and block entities are only tags

use std::sync::Arc;

use super::{
    BLOCKS, BLOCKS_PER_SECTION, Palette, PaletteType, QUARTS_PER_SECTION, Section, boxed, pack, pack_spanning, unpack, unpack_spanning,
    with_length,
};
use crate::nbt::Compound;
use crate::state::Environment;
use crate::types::old::deflated;
use crate::types::{Array, BOOLEAN, CompoundTag, INT, LongArray, Named, Type, VarInt, VarIntArray};
use crate::{Error, ErrorKind, Input};

boxed!(OldChunk, Vec<OldChunk>, Vec<Option<Compound>>);

// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/chunks/BaseChunk.java
#[derive(Debug, Clone)]
pub struct OldChunk {
    pub(crate) x: i32,
    pub(crate) z: i32,
    /// Only 1.16 and 1.16.1 say it
    pub(crate) ignores_old_light: bool,
    /// One bit for each section that is there, in numbers of 64 bits. It can say something else than `sections`, which is what counts.
    pub(crate) mask: Vec<i64>,
    pub(crate) height_tag: Option<Compound>,
    /// Nothing for a part of a chunk, which there is until 1.16.4
    pub(crate) biomes: Option<Vec<i32>>,
    pub(crate) sections: Vec<Option<Section>>,
    /// One for each section, and none at all since 1.14, when it got a packet of its own
    pub(crate) light: Vec<Option<SectionLight>>,
    pub(crate) block_entities: Vec<Option<Compound>>,
}

impl OldChunk {
    /// Tells a client before 1.9 to forget the chunk. It has no biomes, but it isn't a part of one either.
    pub(crate) fn forgotten(x: i32, z: i32) -> Self {
        let sections = vec![None; SECTIONS];
        Self {
            x,
            z,
            ignores_old_light: false,
            mask: Vec::new(),
            height_tag: None,
            biomes: Some(Vec::new()),
            sections,
            light: Vec::new(),
            block_entities: Vec::new(),
        }
    }

    /// `ChunkUtil.createEmptyChunk`
    fn empty(x: i32, z: i32) -> Self {
        let section = Section { filled: 0, fluids: 0, blocks: Palette::single(0), biomes: Palette::empty() };
        let light = SectionLight { block: Box::new([0; BLOCKS_PER_SECTION / 2]), sky: None };
        Self {
            x,
            z,
            ignores_old_light: false,
            mask: vec![0xFFFF],
            height_tag: None,
            biomes: Some(vec![0; COLUMNS]),
            sections: vec![Some(section); SECTIONS],
            light: vec![Some(light); SECTIONS],
            block_entities: Vec::new(),
        }
    }
}

/// How much light each block of a section has, two of them in each byte
pub(crate) type LightOfBlocks = [u8; BLOCKS_PER_SECTION / 2];

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/chunks/ChunkSectionLightImpl.java
#[derive(Debug, Clone)]
pub(crate) struct SectionLight {
    pub(crate) block: Box<LightOfBlocks>,
    /// Only in worlds with a sky
    pub(crate) sky: Option<Box<LightOfBlocks>>,
}

/// `NibbleArray.get`
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/chunks/NibbleArray.java
pub(crate) fn light_at(light: &LightOfBlocks, place: usize) -> u8 {
    light.get(place / 2).map_or(0, |it| it >> (place % 2 * 4) & 0xF)
}

/// `NibbleArray.set`
pub(crate) fn set_light(light: &mut LightOfBlocks, place: usize, value: u8) {
    if let Some(both) = light.get_mut(place / 2) {
        let shift = place % 2 * 4;
        *both = *both & (0xF0 >> shift) | (value & 0xF) << shift;
    }
}

/// The first version that writes chunks so
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Since {
    // Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/chunk/ChunkType1_8.java
    V1_8,
    // Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/chunk/ChunkType1_9_1.java
    V1_9_1,
    // Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/chunk/ChunkType1_9_3.java
    V1_9_3,
    // Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/chunk/ChunkType1_13.java
    V1_13,
    // Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/chunk/ChunkType1_14.java
    V1_14,
    // Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/chunk/ChunkType1_15.java
    V1_15,
    // Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/chunk/ChunkType1_16.java
    V1_16,
    // Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/chunk/ChunkType1_16_2.java
    V1_16_2,
    // Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/chunk/ChunkType1_17.java
    V1_17,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct OldChunkType {
    since: Since,
    /// How many there are in the world, more than none
    sections: usize,
    /// Whether the world has a sky, whose light is only until 1.13.2 in it
    has_sky: bool,
}

/// How many sections there are in each world until 1.16.4
pub(crate) const SECTIONS: usize = 16;

macro_rules! chunks {
    ($($name:ident: $since:ident;)*) => {
        $(
        pub(crate) const $name: &Named<OldChunkType> = {
            static TYPE: Named<OldChunkType> = Named::new("chunk", OldChunkType { since: Since::$since, sections: SECTIONS, has_sky: true });
            &TYPE
        };)*
    };
}

macro_rules! chunks_with_light {
    ($($name:ident: $since:ident;)*) => {
        $(
        /// `forEnvironment`
        pub(crate) fn $name(environment: Environment) -> &'static Named<OldChunkType> {
            const DARK: OldChunkType = OldChunkType { since: Since::$since, sections: SECTIONS, has_sky: false };
            static WITHOUT_SKY: Named<OldChunkType> = Named::new("chunk", DARK);
            static WITH_SKY: Named<OldChunkType> = Named::new("chunk", OldChunkType { has_sky: true, ..DARK });
            if environment == Environment::Normal { &WITH_SKY } else { &WITHOUT_SKY }
        })*
    };
}

chunks_with_light! {
    chunk_1_8: V1_8;
    chunk_1_9_1: V1_9_1;
    chunk_1_9_3: V1_9_3;
    chunk_1_13: V1_13;
}

chunks! {
    CHUNK_1_14: V1_14;
    CHUNK_1_15: V1_15;
    CHUNK_1_16: V1_16;
    CHUNK_1_16_2: V1_16_2;
}

/// Those of 1.17 are as high as the world
pub(crate) fn chunk_1_17(sections: usize) -> Arc<Named<OldChunkType>> {
    Arc::new(Named::new("chunk", OldChunkType { since: Since::V1_17, sections, has_sky: true }))
}

const TAG: CompoundTag = CompoundTag { is_trusted: false, has_name: true };

/// Only blocks
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/chunk/ChunkSectionType1_16.java
const SECTION_1_16: PaletteType =
    PaletteType { kind: BLOCKS, global_bits: 15, has_lengths: true, can_be_single: false, spans: false, always_has_ids: false };
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/chunk/ChunkSectionType1_13.java
const SECTION_1_13: PaletteType = PaletteType { global_bits: 14, spans: true, ..SECTION_1_16 };
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/chunk/ChunkSectionType1_9.java
const SECTION_1_9: PaletteType = PaletteType { global_bits: 13, always_has_ids: true, ..SECTION_1_13 };

pub(crate) const COLUMNS: usize = 256;

/// How many bits the height of a column has
const HEIGHT_BITS: u32 = 9;

fn bytes_of(cells: &[i64]) -> Vec<u8> {
    cells.iter().flat_map(|it| it.to_be_bytes()).collect()
}

fn cells_of(bytes: &[u8]) -> Box<[i64]> {
    bytes.as_chunks().0.iter().map(|it| i64::from_be_bytes(*it)).collect()
}

/// A height map until 1.15.2 as one since 1.16, whose numbers don't go over the end of a cell. `None` if it is too short.
pub(crate) fn with_padding(cells: &[i64]) -> Option<Box<[i64]>> {
    if cells.len() * 64 < COLUMNS * HEIGHT_BITS as usize {
        return None;
    }
    let mut output = Vec::new();
    pack(&mut output, HEIGHT_BITS, unpack_spanning(&bytes_of(cells), HEIGHT_BITS, COLUMNS));
    Some(cells_of(&output))
}

/// The highest block of each column as a height map until 1.15.2
pub(crate) fn height_map(heights: &[u16; COLUMNS]) -> Box<[i64]> {
    let mut output = Vec::new();
    pack_spanning(&mut output, HEIGHT_BITS, heights.iter().map(|it| (*it).into()));
    cells_of(&output)
}

/// The other way. What isn't there is 0.
pub(crate) fn without_padding(cells: &[i64]) -> Box<[i64]> {
    let mut output = Vec::new();
    let bytes = bytes_of(cells);
    let heights = unpack(&bytes, HEIGHT_BITS, COLUMNS).chain(std::iter::repeat(0)).take(COLUMNS);
    pack_spanning(&mut output, HEIGHT_BITS, heights);
    cells_of(&output)
}

/// `BitSet.toLongArray`: zeros at the end aren't there
pub(crate) fn trimmed(mut mask: Vec<i64>) -> Vec<i64> {
    mask.truncate(mask.iter().rposition(|it| *it != 0).map_or(0, |it| it + 1));
    mask
}

pub(crate) fn has_bit(mask: &[i64], bit: usize) -> bool {
    mask.get(bit / 64).is_some_and(|it| it >> (bit % 64) & 1 != 0)
}

pub(crate) fn mask_of(bits: impl Iterator<Item = bool>) -> Vec<i64> {
    let mut mask = Vec::new();
    for (place, bit) in bits.enumerate() {
        if place % 64 == 0 {
            mask.push(0);
        }
        if let Some(last) = mask.last_mut() {
            *last |= i64::from(bit) << (place % 64);
        }
    }
    trimmed(mask)
}

/// `count` numbers of 4 bytes
fn ints(input: &mut Input<'_>, count: usize) -> Result<Vec<i32>, Error> {
    Ok(input.take(count * 4)?.as_chunks().0.iter().map(|it| i32::from_be_bytes(*it)).collect())
}

fn put_ints(output: &mut Vec<u8>, all: &[i32]) {
    all.iter().for_each(|it| output.extend_from_slice(&it.to_be_bytes()));
}

/// Java has no light there either
const NO_LIGHT: ErrorKind = ErrorKind::Malformed("a section without light");

impl OldChunkType {
    fn blocks(&self) -> PaletteType {
        match self.since {
            Since::V1_8 | Since::V1_9_1 | Since::V1_9_3 => SECTION_1_9,
            Since::V1_13 | Since::V1_14 | Since::V1_15 => SECTION_1_13,
            _ => SECTION_1_16,
        }
    }

    fn has_light(&self) -> bool {
        self.since < Since::V1_14
    }

    /// Before 1.9.3 they are packets of their own
    fn has_block_entities(&self) -> bool {
        self.since >= Since::V1_9_3
    }

    /// Until 1.14.4 each column has one biome, and they are behind the sections
    fn has_flat_biomes(&self) -> bool {
        self.since < Since::V1_15
    }
}

impl Type for OldChunkType {
    type Value = OldChunk;

    fn read(&self, input: &mut Input<'_>) -> Result<OldChunk, Error> {
        if self.since == Since::V1_8 {
            return self.read_1_8(input);
        }
        let (x, z) = (INT.read(input)?, INT.read(input)?);
        let is_whole = self.since >= Since::V1_17 || BOOLEAN.read(input)?;
        let ignores_old_light = self.since == Since::V1_16 && BOOLEAN.read(input)?;
        let mask = trimmed(if self.since < Since::V1_17 { vec![VarInt::get(input)?.into()] } else { LongArray.read(input)? });
        let height_tag = if self.since < Since::V1_14 { None } else { TAG.read(input)? };
        let biomes = match self.since {
            Since::V1_8 | Since::V1_9_1 | Since::V1_9_3 | Since::V1_13 | Since::V1_14 => None,
            _ if !is_whole => None,
            Since::V1_15 | Since::V1_16 => Some(ints(input, SECTIONS * QUARTS_PER_SECTION)?),
            Since::V1_16_2 | Since::V1_17 => Some(VarIntArray.read(input)?),
        };
        let length = VarInt::get_length(input)?;
        let whole = |input: &mut Input<'_>| {
            let mut light = Vec::new();
            let mut section = |input: &mut Input<'_>, place: usize| {
                let filled = if self.has_light() { 0 } else { input.i16()? };
                let section = Section { filled, fluids: 0, blocks: self.blocks().read(input)?, biomes: Palette::empty() };
                if self.has_light() {
                    light.resize(place, None);
                    light.push(Some(SectionLight {
                        block: Box::new(input.array()?),
                        sky: if self.has_sky { Some(Box::new(input.array()?)) } else { None },
                    }));
                }
                Ok(section)
            };
            let read = |it| if has_bit(&mask, it) { section(input, it).map(Some) } else { Ok(None) };
            let sections = (0..self.sections).map(read).collect::<Result<_, Error>>()?;
            let flat = if !is_whole || !self.has_flat_biomes() {
                None
            } else if self.since < Since::V1_13 {
                Some(input.take(COLUMNS)?.iter().map(|it| (*it).into()).collect())
            } else if self.since < Since::V1_14 && input.remaining() < COLUMNS * 4 {
                Some(vec![0; COLUMNS])
            } else {
                Some(ints(input, COLUMNS)?)
            };
            Ok((sections, light, flat))
        };
        // What is wrong in it gives an empty chunk until 1.12.2
        let read = input.part(length, |input| if self.since < Since::V1_13 { Ok(whole(input).ok()) } else { whole(input).map(Some) })?;
        // What comes behind it is left where it is then
        let Some((sections, light, flat)) = read else { return Ok(OldChunk::empty(x, z)) };
        let block_entities = if self.has_block_entities() { Array(TAG).read(input)? } else { Vec::new() };
        Ok(OldChunk { x, z, ignores_old_light, mask, height_tag, biomes: biomes.or(flat), sections, light, block_entities })
    }

    fn write(&self, output: &mut Vec<u8>, chunk: &OldChunk) -> Result<(), Error> {
        INT.write(output, &chunk.x)?;
        INT.write(output, &chunk.z)?;
        if self.since < Since::V1_17 {
            BOOLEAN.write(output, &chunk.biomes.is_some())?;
        }
        if self.since == Since::V1_8 {
            output.extend_from_slice(&(chunk.bits() as u16).to_be_bytes());
            return with_length(output, |output| chunk.write_1_8(output));
        }
        if self.since == Since::V1_16 {
            BOOLEAN.write(output, &chunk.ignores_old_light)?;
        }
        if self.since < Since::V1_17 {
            VarInt::put(output, chunk.mask.first().map_or(0, |it| *it as i32));
        } else {
            LongArray.write(output, &chunk.mask)?;
        }
        if self.since >= Since::V1_14 {
            TAG.write(output, &chunk.height_tag)?;
        }
        if let Some(biomes) = chunk.biomes.as_ref().filter(|_| !self.has_flat_biomes()) {
            if self.since < Since::V1_16_2 { put_ints(output, biomes) } else { VarIntArray.write(output, biomes)? }
        }
        with_length(output, |output| {
            for (place, section) in chunk.sections.iter().enumerate() {
                let Some(section) = section else { continue };
                if !self.has_light() {
                    output.extend_from_slice(&section.filled.to_be_bytes());
                }
                self.blocks().write(output, &section.blocks)?;
                if self.has_light() {
                    let light = chunk.light.get(place).and_then(Option::as_ref).ok_or(NO_LIGHT)?;
                    output.extend_from_slice(light.block.as_slice());
                    output.extend_from_slice(light.sky.as_ref().map_or(&[], |it| it.as_slice()));
                }
            }
            if let Some(biomes) = chunk.biomes.as_ref().filter(|_| self.has_flat_biomes()) {
                if self.since < Since::V1_13 {
                    output.extend(biomes.iter().map(|it| *it as u8));
                    return Ok(());
                }
                let mask = if self.since < Since::V1_14 { -1 } else { 0xFF };
                biomes.iter().for_each(|it| output.extend_from_slice(&(it & mask).to_be_bytes()));
            }
            Ok(())
        })?;
        if self.has_block_entities() { Array(TAG).write(output, &chunk.block_entities) } else { Ok(()) }
    }
}

/// Before 1.9 there were first the blocks of all sections, without palettes, then their light
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/chunk/ChunkSectionType1_8.java
impl OldChunkType {
    fn read_1_8(&self, input: &mut Input<'_>) -> Result<OldChunk, Error> {
        let (x, z) = (INT.read(input)?, INT.read(input)?);
        let is_whole = BOOLEAN.read(input)?;
        let bits = input.i16()? as u16;
        let length = VarInt::get_length(input)?;
        input.part(length, |input| {
            if is_whole && bits == 0 {
                return Ok(OldChunk::forgotten(x, z));
            }
            Ok(OldChunk::read_inside(input, (x, z), bits, is_whole, self.has_sky).unwrap_or_else(|_| OldChunk::empty(x, z)))
        })
    }
}

/// Many whole chunks at once, which a server before 1.9 can send: first what they are, then what is in them
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/chunk/BulkChunkType1_8.java
#[derive(Debug, Clone, Copy)]
pub(crate) struct ManyChunks;

pub(crate) const CHUNKS_1_8: &Named<ManyChunks> = {
    static TYPE: Named<ManyChunks> = Named::new("chunks", ManyChunks);
    &TYPE
};

impl Type for ManyChunks {
    type Value = Vec<OldChunk>;

    fn read(&self, input: &mut Input<'_>) -> Result<Self::Value, Error> {
        let has_sky = BOOLEAN.read(input)?;
        let count = VarInt::get_length(input)?;
        let heads = (0..count).map(|_| Ok(((INT.read(input)?, INT.read(input)?), input.i16()? as u16)));
        let heads: Vec<_> = heads.collect::<Result<_, Error>>()?;
        heads.into_iter().map(|(place, bits)| OldChunk::read_inside(input, place, bits, true, has_sky)).collect()
    }

    fn write(&self, output: &mut Vec<u8>, all: &Self::Value) -> Result<(), Error> {
        let has_sky = all.iter().flat_map(|it| it.light.iter().flatten()).any(|it| it.sky.is_some());
        BOOLEAN.write(output, &has_sky)?;
        VarInt::put_length(output, all.len())?;
        for it in all {
            INT.write(output, &it.x)?;
            INT.write(output, &it.z)?;
            output.extend_from_slice(&(it.bits() as u16).to_be_bytes());
        }
        all.iter().try_for_each(|it| it.write_1_8(output))
    }
}

/// One chunk for a client before 1.8, which nobody has to read
// Ported from: ViaRewind/common/src/main/java/com/viaversion/viarewind/api/type/chunk/ChunkType1_7_6.java
#[derive(Debug, Clone, Copy)]
pub(crate) struct PackedChunk;

/// Many of them at once
// Ported from: ViaRewind/common/src/main/java/com/viaversion/viarewind/api/type/chunk/BulkChunkType1_7_6.java
#[derive(Debug, Clone, Copy)]
pub(crate) struct ManyPackedChunks;

pub(crate) static PACKED_CHUNK: Named<PackedChunk> = Named::new("chunk", PackedChunk);
pub(crate) static PACKED_CHUNKS: Named<ManyPackedChunks> = Named::new("chunks", ManyPackedChunks);

const NOT_READ: ErrorKind = ErrorKind::Malformed("a chunk that Java can't read");

impl Type for PackedChunk {
    type Value = OldChunk;

    fn read(&self, _: &mut Input<'_>) -> Result<OldChunk, Error> {
        Err(NOT_READ.into())
    }

    fn write(&self, output: &mut Vec<u8>, chunk: &OldChunk) -> Result<(), Error> {
        let mut content = Vec::new();
        let high_bits = chunk.write_1_7(&mut content, chunk.has_sky())?;
        INT.write(output, &chunk.x)?;
        INT.write(output, &chunk.z)?;
        BOOLEAN.write(output, &chunk.biomes.is_some())?;
        output.extend_from_slice(&(chunk.bits() as u16).to_be_bytes());
        output.extend_from_slice(&high_bits.to_be_bytes());
        let packed = deflated(&content);
        output.extend_from_slice(&(packed.len() as u32).to_be_bytes());
        output.extend(packed);
        Ok(())
    }
}

impl Type for ManyPackedChunks {
    type Value = Vec<OldChunk>;

    fn read(&self, _: &mut Input<'_>) -> Result<Self::Value, Error> {
        Err(NOT_READ.into())
    }

    fn write(&self, output: &mut Vec<u8>, all: &Self::Value) -> Result<(), Error> {
        let has_sky = all.iter().any(OldChunk::has_sky);
        let mut content = Vec::new();
        let high_bits = all.iter().map(|it| it.write_1_7(&mut content, has_sky)).collect::<Result<Vec<_>, _>>()?;
        let packed = deflated(&content);
        output.extend_from_slice(&(all.len() as u16).to_be_bytes());
        output.extend_from_slice(&(packed.len() as u32).to_be_bytes());
        BOOLEAN.write(output, &has_sky)?;
        output.extend(packed);
        for (it, high_bits) in all.iter().zip(high_bits) {
            INT.write(output, &it.x)?;
            INT.write(output, &it.z)?;
            output.extend_from_slice(&(it.bits() as u16).to_be_bytes());
            output.extend_from_slice(&high_bits.to_be_bytes());
        }
        Ok(())
    }
}

/// Two numbers in each byte, the first one below
fn halves(output: &mut Vec<u8>, blocks: &[i32], shift: u32) {
    output.extend(blocks.as_chunks().0.iter().map(|[one, other]| (one >> shift & 0xF | (other >> shift & 0xF) << 4) as u8));
}

impl OldChunk {
    fn has_sky(&self) -> bool {
        self.light.iter().flatten().any(|it| it.sky.is_some())
    }

    /// `ChunkType1_7_6.serialize`. What it gives back is which sections have blocks with a number of more than twelve bits.
    fn write_1_7(&self, output: &mut Vec<u8>, has_sky: bool) -> Result<u16, Error> {
        let bits = self.bits();
        let mut sections = Vec::new();
        for (place, section) in self.sections.iter().enumerate().filter(|it| bits >> it.0 & 1 != 0) {
            let blocks = &section.as_ref().ok_or(crate::java::NULL)?.blocks;
            let blocks = (0..BLOCKS_PER_SECTION).map(|it| blocks.id(it)).collect::<Result<Vec<_>, _>>()?;
            sections.push((place, blocks, self.light.get(place).and_then(Option::as_ref).ok_or(NO_LIGHT)?));
        }
        for (_, blocks, _) in &sections {
            output.extend(blocks.iter().map(|it| (it >> 4) as u8));
        }
        sections.iter().for_each(|it| halves(output, &it.1, 0));
        sections.iter().for_each(|it| output.extend_from_slice(it.2.block.as_slice()));
        if has_sky {
            for (_, _, light) in &sections {
                output.extend_from_slice(light.sky.as_deref().unwrap_or(&[0; BLOCKS_PER_SECTION / 2]));
            }
        }
        let mut high_bits = 0;
        for (place, blocks, _) in sections.iter().filter(|it| it.1.iter().any(|it| it >> 12 != 0)) {
            high_bits |= 1 << place;
            halves(output, blocks, 12);
        }
        output.extend(self.biomes.iter().flatten().map(|it| *it as u8));
        Ok(high_bits)
    }

    /// Whether it says that the client should forget it, before 1.9
    pub(crate) fn is_forgotten(&self) -> bool {
        self.biomes.is_some() && self.bits() == 0
    }

    fn bits(&self) -> i32 {
        self.mask.first().map_or(0, |it| *it as i32)
    }

    /// `ChunkType1_8.deserialize`
    fn read_inside(input: &mut Input<'_>, (x, z): (i32, i32), bits: u16, is_whole: bool, has_sky: bool) -> Result<Self, Error> {
        let is_there = |it: usize| bits >> it & 1 != 0;
        let mut chunk = Self::forgotten(x, z);
        chunk.mask = trimmed(vec![bits.into()]);
        chunk.light = vec![None; SECTIONS];
        for (place, section) in chunk.sections.iter_mut().enumerate().filter(|it| is_there(it.0)) {
            let ids = input.take(BLOCKS_PER_SECTION * 2)?.as_chunks().0.iter().map(|it| u16::from_le_bytes(*it).into());
            // Nothing has to be the first one in 1.9
            *section = Some(Section { filled: 0, fluids: 0, blocks: Palette::beginning_with(0, ids), biomes: Palette::empty() });
            if let Some(light) = chunk.light.get_mut(place) {
                *light = Some(SectionLight { block: Box::new([0; BLOCKS_PER_SECTION / 2]), sky: None });
            }
        }
        for light in chunk.light.iter_mut().flatten() {
            *light.block = input.array()?;
        }
        if has_sky {
            for light in chunk.light.iter_mut().flatten() {
                light.sky = Some(Box::new(input.array()?));
            }
        }
        chunk.biomes = if is_whole { Some(input.take(COLUMNS)?.iter().map(|it| (*it).into()).collect()) } else { None };
        Ok(chunk)
    }

    /// `ChunkType1_8.serialize`
    fn write_1_8(&self, output: &mut Vec<u8>) -> Result<(), Error> {
        let bits = self.bits();
        let is_there = |it: usize| bits >> it & 1 != 0;
        let mut lights = Vec::new();
        for (place, section) in self.sections.iter().enumerate().filter(|it| is_there(it.0)) {
            let section = section.as_ref().ok_or(crate::java::NULL)?;
            for block in 0..BLOCKS_PER_SECTION {
                output.extend_from_slice(&(section.blocks.id(block)? as u16).to_le_bytes());
            }
            lights.push(self.light.get(place).and_then(Option::as_ref).ok_or(NO_LIGHT)?);
        }
        lights.iter().for_each(|it| output.extend_from_slice(it.block.as_slice()));
        lights.iter().filter_map(|it| it.sky.as_ref()).for_each(|it| output.extend_from_slice(it.as_slice()));
        output.extend(self.biomes.iter().flatten().map(|it| *it as u8));
        Ok(())
    }
}
