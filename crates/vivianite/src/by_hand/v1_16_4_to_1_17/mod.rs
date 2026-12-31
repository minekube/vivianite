//! Worlds until 1.16.4: 16 sections and masks of 32 bits

use crate::chunk::old::{CHUNK_1_16_2, OldChunk, SECTIONS, chunk_1_17};
use crate::chunk::{BLOCKS_PER_SECTION, Section};
use crate::generated::v1_16_4_to_1_17::RULES;
use crate::generated::v1_16_4_to_1_17::entity_tracker1_17::EntityTracker1_17;
use crate::packets::clientbound_play_1_17::SECTION_BLOCKS_UPDATE;
use crate::rewriter::block;
use crate::rewriter::tag::{self, RegistryType};
use crate::types::{BOOLEAN, BYTE_ARRAY_PRIMITIVE, BlockChange, LONG, LONG_ARRAY_PRIMITIVE, STRING, VAR_INT, VAR_LONG_BLOCK_CHANGE_ARRAY};
use crate::{Context, Error, Wrapper};

// Instead of: EntityTracker1_17.clearEntities/0 #bcfed126
// Instead of: EntityTracker1_17.clear/0 #60c49410
pub(crate) fn after_clear(context: &mut Context<'_>) -> Result<(), Error> {
    context.storage::<EntityTracker1_17>()?.dying_entities.clear();
    Ok(())
}

/// Tags say of what they are now, and there are some for events
// Instead of: Protocol1_16_4To1_17.registerPackets/0 UPDATE_TAGS #31508198
pub(crate) fn update_tags(wrapper: &mut Wrapper<'_>, _: &mut Context<'_>) -> Result<(), Error> {
    use RegistryType::{Block, Entity, Fluid, GameEvent, Item};
    wrapper.write(VAR_INT, 5);
    for (of, name) in [(Block, "block"), (Item, "item"), (Fluid, "fluid"), (Entity, "entity_type")] {
        wrapper.write(STRING, name.into());
        tag::handle(RULES, wrapper, Some(of))?;
    }
    wrapper.write(STRING, "game_event".into());
    tag::append_new(RULES, wrapper, GameEvent);
    Ok(())
}

// Instead of: WorldPacketRewriter1_17.register/1 LIGHT_UPDATE #4ef652ff
pub(crate) fn light_update(wrapper: &mut Wrapper<'_>, _: &mut Context<'_>) -> Result<(), Error> {
    wrapper.passthrough(VAR_INT)?;
    wrapper.passthrough(VAR_INT)?;
    wrapper.passthrough(BOOLEAN)?;
    // Where the sky has light and where blocks have some, then where there is none
    let mut masks = [0; 4];
    for mask in &mut masks {
        *mask = wrapper.read(VAR_INT)?;
        wrapper.write(LONG_ARRAY_PRIMITIVE, vec![i64::from(*mask)]);
    }
    for mask in &masks[..2] {
        // One section above the world and one below it have light too
        let count = (mask & ((1 << (SECTIONS + 2)) - 1)).count_ones();
        wrapper.write(VAR_INT, count as i32);
        for _ in 0..count {
            wrapper.passthrough(BYTE_ARRAY_PRIMITIVE)?;
        }
    }
    Ok(())
}

// Instead of: WorldPacketRewriter1_17.register/1 LEVEL_CHUNK #02d44935
pub(crate) fn chunk(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let mut chunk = wrapper.read(CHUNK_1_16_2)?;
    if chunk.biomes.is_none() {
        wrapper.cancel();
        return change_blocks(context, &chunk);
    }
    block::handle_old_chunk(RULES, &mut chunk)?;
    wrapper.write(&chunk_1_17(SECTIONS), chunk);
    Ok(())
}

/// Since 1.17 there are only whole chunks. A part of one becomes all blocks of its sections.
fn change_blocks(context: &mut Context<'_>, chunk: &OldChunk) -> Result<(), Error> {
    const BITS: i64 = 0x3F_FFFF;
    let position = (i64::from(chunk.x) & BITS) << 42 | (i64::from(chunk.z) & BITS) << 20;
    for (y, section) in chunk.sections.iter().enumerate() {
        let Some(section) = section else { continue };
        let mut packet = Wrapper::new(SECTION_BLOCKS_UPDATE);
        packet.write(LONG, position | y as i64);
        packet.write(BOOLEAN, true); // The light stays as it is
        packet.write(VAR_LONG_BLOCK_CHANGE_ARRAY, all_blocks(section)?);
        context.send(packet)?;
    }
    Ok(())
}

fn all_blocks(section: &Section) -> Result<Vec<BlockChange>, Error> {
    let block = |it: usize| {
        let (x, y, z) = (it >> 8, it >> 4 & 15, it & 15);
        let block = RULES.new_block_state(section.blocks.id(y << 8 | z << 4 | x)?);
        Ok(BlockChange { position: (x << 8 | z << 4 | y) as u16, block })
    };
    (0..BLOCKS_PER_SECTION).map(block).collect()
}
