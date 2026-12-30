//! Chunks with their maps of heights in a tag, and clients that send whole items where the server wants hashes

use crate::chunk::{Chunk, ChunkBiomesType, ceil_log2};
use crate::generated::v1_21_5_to_1_21_4::RULES;
use crate::item::hashed::{HASHED_ITEM, HashedItem};
use crate::nbt::{Compound, Tag};
use crate::rewriter::recipe::Format;
use crate::rewriter::{block, item};
use crate::types::{CHUNK_POSITION, Named, VAR_INT};
use crate::version_types::{TYPES_1_21_4, TYPES_1_21_5};
use crate::{Context, Error, Wrapper};
use std::sync::Arc;

/// What the maps are called, by their numbers since 1.21.5
const HEIGHTMAPS: [&str; 6] =
    ["WORLD_SURFACE_WG", "WORLD_SURFACE", "OCEAN_FLOOR_WG", "OCEAN_FLOOR", "MOTION_BLOCKING", "MOTION_BLOCKING_NO_LEAVES"];

fn name_heightmaps(chunk: &mut Chunk) {
    let mut tag = Compound::new();
    for map in chunk.heightmaps.drain(..) {
        if let Some(name) = usize::try_from(map.kind).ok().and_then(|it| HEIGHTMAPS.get(it)) {
            tag.put(*name, Tag::LongArray(map.data.into()));
        }
    }
    chunk.height_tag = Some(tag);
}

// Instead of: BlockItemPacketRewriter1_21_5.registerPackets/0 LEVEL_CHUNK_WITH_LIGHT #016f90c1
pub(crate) fn handle_chunk(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let chunk = block::handle_chunk_1_18(RULES, wrapper, context)?;
    name_heightmaps(chunk);
    block::handle_block_entities(RULES, context, chunk)
}

// Instead of: BlockItemPacketRewriter1_21_5.registerPackets/0 CHUNKS_BIOMES #a8aeb112
pub(crate) fn handle_chunks_biomes(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let (sections, bits) = (context.world().sections, ceil_log2(context.world().biomes));
    let before = Arc::new(Named::new("biomes", ChunkBiomesType::new(TYPES_1_21_5.chunk, sections, bits)));
    let after = Arc::new(Named::new("biomes", ChunkBiomesType::new(TYPES_1_21_4.chunk, sections, bits)));
    for _ in 0..*wrapper.passthrough(VAR_INT)? {
        wrapper.passthrough(CHUNK_POSITION)?;
        wrapper.passthrough_and_map(&before, &after)?;
    }
    Ok(())
}

/// The client says what it has, and the server only wants to know if that is what it has sent
// Instead of: BlockItemPacketRewriter1_21_5.itemToHashedItem/1 #24d61a59
pub(crate) fn write_hashed_item(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let mut it = wrapper.read(&TYPES_1_21_4.item)?;
    if it.is_empty() {
        wrapper.write(HASHED_ITEM, HashedItem::default());
        return Ok(());
    }
    let hashed = match item::original_of(RULES, context, &mut it)? {
        Some(original) => original,
        None => {
            it.components.clear();
            item::to_server(RULES, context, &mut it)?;
            HashedItem::new(it.id, it.amount)
        }
    };
    wrapper.write(HASHED_ITEM, hashed);
    Ok(())
}

/// Clients until 1.21.4 send so much of an item that all that isn't known here has to be found again
// Instead of: BlockItemPacketRewriter1_21_5.storeOriginalHashedItemIfNeeded/4 #f4a1e9bb
pub(crate) fn stores_all_hashes() -> bool {
    true
}

// Instead of: BlockItemPacketRewriter1_21_5.isFirstServerbound/1 #73694931
pub(crate) fn is_first_serverbound() -> bool {
    true
}

// Instead of: Protocol1_21_5To1_21_4.At83.handleSmithingTrimSlotDisplay/1 #3f872d8d
pub(crate) fn recipes() -> Format {
    Format::V1_21_5To1_21_4
}
