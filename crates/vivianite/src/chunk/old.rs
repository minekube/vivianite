//! Chunks until 1.17.1: sections with nothing in them aren't sent, biomes are apart from them, and block entities are only tags

use super::{BLOCKS, Palette, PaletteType, Section, boxed, with_length};
use crate::nbt::Compound;
use crate::types::{Array, CompoundTag, INT, LongArray, Type, VarInt, VarIntArray};
use crate::{Error, Input};

boxed!(OldChunk, Vec<Option<Compound>>);

// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/chunks/BaseChunk.java
#[derive(Debug, Clone)]
pub struct OldChunk {
    pub(crate) x: i32,
    pub(crate) z: i32,
    /// One bit for each section that is there, in numbers of 64 bits. It can say something else than `sections`, which is what counts.
    pub(crate) mask: Vec<i64>,
    pub(crate) height_tag: Option<Compound>,
    pub(crate) biomes: Vec<i32>,
    pub(crate) sections: Vec<Option<Section>>,
    pub(crate) block_entities: Vec<Option<Compound>>,
}

/// A chunk of 1.17 in a world with this many sections, more than none
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/chunk/ChunkType1_17.java
#[derive(Debug, Clone, Copy)]
pub(crate) struct ChunkType1_17 {
    pub(crate) sections: usize,
}

const TAG: CompoundTag = CompoundTag { is_trusted: false, has_name: true };

/// Only blocks
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/chunk/ChunkSectionType1_16.java
const SECTION_1_16: PaletteType = PaletteType { kind: BLOCKS, global_bits: 15, has_lengths: true, can_be_single: false };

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

impl Type for ChunkType1_17 {
    type Value = OldChunk;

    fn read(&self, input: &mut Input<'_>) -> Result<OldChunk, Error> {
        let (x, z) = (INT.read(input)?, INT.read(input)?);
        let mask = trimmed(LongArray.read(input)?);
        let height_tag = TAG.read(input)?;
        let biomes = VarIntArray.read(input)?;
        let length = VarInt::get_length(input)?;
        let sections = input.part(length, |input| {
            let read = |it| if has_bit(&mask, it) { read_section(input).map(Some) } else { Ok(None) };
            (0..self.sections).map(read).collect::<Result<_, Error>>()
        })?;
        Ok(OldChunk { x, z, mask, height_tag, biomes, sections, block_entities: Array(TAG).read(input)? })
    }

    fn write(&self, output: &mut Vec<u8>, chunk: &OldChunk) -> Result<(), Error> {
        INT.write(output, &chunk.x)?;
        INT.write(output, &chunk.z)?;
        LongArray.write(output, &chunk.mask)?;
        TAG.write(output, &chunk.height_tag)?;
        VarIntArray.write(output, &chunk.biomes)?;
        with_length(output, |output| {
            chunk.sections.iter().flatten().try_for_each(|section| {
                output.extend_from_slice(&section.filled.to_be_bytes());
                SECTION_1_16.write(output, &section.blocks)
            })
        })?;
        Array(TAG).write(output, &chunk.block_entities)
    }
}

fn read_section(input: &mut Input<'_>) -> Result<Section, Error> {
    Ok(Section { filled: input.i16()?, fluids: 0, blocks: SECTION_1_16.read(input)?, biomes: Palette::empty() })
}
