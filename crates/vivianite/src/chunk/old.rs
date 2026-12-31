//! Chunks until 1.17.1: sections with nothing in them aren't sent, biomes are apart from them, and block entities are only tags

use std::sync::Arc;

use super::{BLOCKS, Palette, PaletteType, QUARTS_PER_SECTION, Section, boxed, pack, pack_spanning, unpack, unpack_spanning, with_length};
use crate::nbt::Compound;
use crate::types::{Array, BOOLEAN, CompoundTag, INT, LongArray, Named, Type, VarInt, VarIntArray};
use crate::{Error, Input};

boxed!(OldChunk, Vec<Option<Compound>>);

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
    pub(crate) block_entities: Vec<Option<Compound>>,
}

/// The first version that writes chunks so
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Since {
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
}

/// How many sections there are in each world until 1.16.4
pub(crate) const SECTIONS: usize = 16;

macro_rules! chunks {
    ($($name:ident: $since:ident;)*) => {
        $(
        pub(crate) const $name: &Named<OldChunkType> = {
            static TYPE: Named<OldChunkType> = Named::new("chunk", OldChunkType { since: Since::$since, sections: SECTIONS });
            &TYPE
        };)*
    };
}

chunks! {
    CHUNK_1_14: V1_14;
    CHUNK_1_15: V1_15;
    CHUNK_1_16: V1_16;
    CHUNK_1_16_2: V1_16_2;
}

/// Those of 1.17 are as high as the world
pub(crate) fn chunk_1_17(sections: usize) -> Arc<Named<OldChunkType>> {
    Arc::new(Named::new("chunk", OldChunkType { since: Since::V1_17, sections }))
}

const TAG: CompoundTag = CompoundTag { is_trusted: false, has_name: true };

/// Only blocks
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/chunk/ChunkSectionType1_16.java
const SECTION_1_16: PaletteType = PaletteType { kind: BLOCKS, global_bits: 15, has_lengths: true, can_be_single: false, spans: false };
// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/chunk/ChunkSectionType1_13.java
const SECTION_1_13: PaletteType = PaletteType { global_bits: 14, spans: true, ..SECTION_1_16 };

const COLUMNS: usize = 256;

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

impl OldChunkType {
    fn blocks(&self) -> PaletteType {
        if self.since < Since::V1_16 { SECTION_1_13 } else { SECTION_1_16 }
    }

    /// Until 1.14.4 each column has one biome, and they are behind the sections
    fn has_flat_biomes(&self) -> bool {
        self.since < Since::V1_15
    }
}

impl Type for OldChunkType {
    type Value = OldChunk;

    fn read(&self, input: &mut Input<'_>) -> Result<OldChunk, Error> {
        let (x, z) = (INT.read(input)?, INT.read(input)?);
        let is_whole = self.since >= Since::V1_17 || BOOLEAN.read(input)?;
        let ignores_old_light = self.since == Since::V1_16 && BOOLEAN.read(input)?;
        let mask = trimmed(if self.since < Since::V1_17 { vec![VarInt::get(input)?.into()] } else { LongArray.read(input)? });
        let height_tag = TAG.read(input)?;
        let biomes = match self.since {
            Since::V1_14 => None,
            _ if !is_whole => None,
            Since::V1_15 | Since::V1_16 => Some(ints(input, SECTIONS * QUARTS_PER_SECTION)?),
            Since::V1_16_2 | Since::V1_17 => Some(VarIntArray.read(input)?),
        };
        let length = VarInt::get_length(input)?;
        let (sections, flat) = input.part(length, |input| {
            let section = |input: &mut Input<'_>| {
                Ok(Section { filled: input.i16()?, fluids: 0, blocks: self.blocks().read(input)?, biomes: Palette::empty() })
            };
            let read = |it| if has_bit(&mask, it) { section(input).map(Some) } else { Ok(None) };
            let sections = (0..self.sections).map(read).collect::<Result<_, Error>>()?;
            Ok((sections, if is_whole && self.has_flat_biomes() { Some(ints(input, COLUMNS)?) } else { None }))
        })?;
        let block_entities = Array(TAG).read(input)?;
        Ok(OldChunk { x, z, ignores_old_light, mask, height_tag, biomes: biomes.or(flat), sections, block_entities })
    }

    fn write(&self, output: &mut Vec<u8>, chunk: &OldChunk) -> Result<(), Error> {
        INT.write(output, &chunk.x)?;
        INT.write(output, &chunk.z)?;
        if self.since < Since::V1_17 {
            BOOLEAN.write(output, &chunk.biomes.is_some())?;
        }
        if self.since == Since::V1_16 {
            BOOLEAN.write(output, &chunk.ignores_old_light)?;
        }
        if self.since < Since::V1_17 {
            VarInt::put(output, chunk.mask.first().map_or(0, |it| *it as i32));
        } else {
            LongArray.write(output, &chunk.mask)?;
        }
        TAG.write(output, &chunk.height_tag)?;
        if let Some(biomes) = chunk.biomes.as_ref().filter(|_| !self.has_flat_biomes()) {
            if self.since < Since::V1_16_2 { put_ints(output, biomes) } else { VarIntArray.write(output, biomes)? }
        }
        with_length(output, |output| {
            chunk.sections.iter().flatten().try_for_each(|section| {
                output.extend_from_slice(&section.filled.to_be_bytes());
                self.blocks().write(output, &section.blocks)
            })?;
            if let Some(biomes) = chunk.biomes.as_ref().filter(|_| self.has_flat_biomes()) {
                biomes.iter().for_each(|it| output.extend_from_slice(&(it & 0xFF).to_be_bytes()));
            }
            Ok(())
        })?;
        Array(TAG).write(output, &chunk.block_entities)
    }
}
