//! Chunks with their maps of heights in a list, recipes, predicates of blocks, and items of which the client only sends hashes

pub(crate) mod items;
pub(crate) mod texts;

use crate::chunk::{Chunk, ChunkBiomesType, Heightmap, ceil_log2};
use crate::generated::v1_21_4_to_1_21_5::RULES;
use crate::item::adventure::AdventureModePredicate;
use crate::nbt::Tag;
use crate::rewriter::block;
use crate::rewriter::recipe::Format;
use crate::types::{CHUNK_POSITION, Named, VAR_INT};
use crate::version_types::{TYPES_1_21_4, TYPES_1_21_5};
use crate::{Context, Error, Wrapper};
use std::sync::Arc;

/// What the maps are called, by their numbers since 1.21.5
pub(crate) const HEIGHTMAPS: [&str; 6] =
    ["WORLD_SURFACE_WG", "WORLD_SURFACE", "OCEAN_FLOOR_WG", "OCEAN_FLOOR", "MOTION_BLOCKING", "MOTION_BLOCKING_NO_LEAVES"];

fn number_heightmaps(chunk: &mut Chunk) {
    let Some(tag) = chunk.height_tag.take() else { return };
    for (name, map) in tag.iter() {
        let kind = HEIGHTMAPS.iter().position(|it| *name == **it);
        if let (Some(kind), Tag::LongArray(map)) = (kind, map) {
            chunk.heightmaps.push(Heightmap { kind: kind as i32, data: map.to_vec() });
        }
    }
}

// Instead of: BlockItemPacketRewriter1_21_5.registerPackets/0 LEVEL_CHUNK_WITH_LIGHT #66a1adac
pub(crate) fn handle_chunk(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let chunk = block::handle_chunk_1_18(RULES, wrapper, context)?;
    number_heightmaps(chunk);
    block::handle_block_entities(RULES, context, chunk)
}

// Instead of: BlockItemPacketRewriter1_21_5.registerPackets/0 CHUNKS_BIOMES #8e8b0035
pub(crate) fn handle_chunks_biomes(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let (sections, bits) = (context.world().sections, ceil_log2(context.world().biomes));
    let before = Arc::new(Named::new("biomes", ChunkBiomesType::new(TYPES_1_21_4.chunk, sections, bits)));
    let after = Arc::new(Named::new("biomes", ChunkBiomesType::new(TYPES_1_21_5.chunk, sections, bits)));
    for _ in 0..*wrapper.passthrough(VAR_INT)? {
        wrapper.passthrough(CHUNK_POSITION)?;
        wrapper.passthrough_and_map(&before, &after)?;
    }
    Ok(())
}

// Instead of: BlockItemPacketRewriter1_21_5.updateAdventureModePredicate/1 #77fd4d93
pub(crate) fn update_predicate(of: &AdventureModePredicate) -> Result<AdventureModePredicate, Error> {
    Ok(AdventureModePredicate { predicates: of.predicates.iter().map(|it| it.without_components()).collect(), show_in_tooltip: true })
}

// Instead of: Protocol1_21_4To1_21_5.At76.handleSmithingTrimSlotDisplay/1 #5b993a64
pub(crate) fn recipes() -> Format {
    Format::V1_21_4To1_21_5
}
