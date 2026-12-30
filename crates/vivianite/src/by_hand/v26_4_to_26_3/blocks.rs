//! Biomes for clients that have one for four blocks in each direction, where 26.4 has one for each block

use crate::chunk::{Chunk, ChunkBiomesType, Palette, ceil_log2};
use crate::types::{CHUNK_POSITION, Named, VAR_INT};
use crate::version_types::{TYPES_26_3, TYPES_26_4};
use crate::{Context, Error, Wrapper};
use std::sync::Arc;

// Instead of: BlockPacketRewriter26_4.registerChunksBiomes/1 packetType #e9f11c1d
pub(crate) fn handle_chunks_biomes(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let (sections, bits) = (context.world().sections, ceil_log2(context.world().biomes));
    let before = Arc::new(Named::new("biomes", ChunkBiomesType::new(TYPES_26_4.chunk, sections, bits)));
    let after = Arc::new(Named::new("biomes", ChunkBiomesType::new(TYPES_26_3.chunk, sections, bits)));
    for _ in 0..*wrapper.passthrough(VAR_INT)? {
        wrapper.passthrough(CHUNK_POSITION)?;
        for biomes in wrapper.passthrough_and_map(&before, &after)? {
            *biomes = shrink(biomes)?;
        }
    }
    Ok(())
}

// Instead of: BlockPacketRewriter26_4.handleChunk1_18/1 #c85a5e26
pub(crate) fn handle_chunk(_: &mut Context<'_>, chunk: &mut Chunk) -> Result<(), Error> {
    chunk.sections.iter_mut().try_for_each(|it| {
        it.biomes = shrink(&it.biomes)?;
        Ok(())
    })
}

/// Takes the biome near the middle of each group of blocks
fn shrink(biomes: &Palette) -> Result<Palette, Error> {
    if let [id] = biomes.ids() {
        return Ok(Palette::single(*id));
    }
    let mut ids = [0; 64];
    for (quart, id) in ids.iter_mut().enumerate() {
        let (x, y, z) = (quart & 3, quart >> 4, quart >> 2 & 3);
        *id = biomes.id((y << 2 | 2) << 8 | (z << 2 | 2) << 4 | x << 2 | 2)?;
    }
    Ok(Palette::of(ids.into_iter()))
}
