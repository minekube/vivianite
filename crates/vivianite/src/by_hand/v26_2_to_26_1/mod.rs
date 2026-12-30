//! Beds, which are entities of their block for the client

use crate::chunk::{BLOCKS_PER_SECTION, BlockEntity};
use crate::generated::v26_2_to_26_1::RULES;
use crate::nbt::Compound;
use crate::rewriter::block;
use crate::{Context, Error, Wrapper};

const BED: i32 = 25;
/// The states of all beds
const BEDS: std::ops::RangeInclusive<i32> = 1931..=2186;

// Instead of: BlockItemPacketRewriter26_2.registerPackets/0 LEVEL_CHUNK_WITH_LIGHT #01eba164
pub(crate) fn handle_chunk(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let chunk = block::handle_chunk_1_18(RULES, wrapper, context)?;
    block::handle_block_entities(RULES, context, chunk)?;
    let min_y = context.world().min_y;
    for (section, base) in chunk.sections.iter().zip((min_y..).step_by(16)) {
        if section.filled == 0 || !section.blocks.ids().iter().any(|it| BEDS.contains(it)) {
            continue;
        }
        for place in 0..BLOCKS_PER_SECTION {
            if BEDS.contains(&section.blocks.id(place)?) {
                let (x, y, z) = (place & 15, place >> 8, place >> 4 & 15);
                let (xz, y) = ((x << 4 | z) as i8, (y as i32).wrapping_add(base) as i16);
                chunk.block_entities.push(BlockEntity { xz, y, of_type: BED, tag: Some(Compound::new()) });
            }
        }
    }
    Ok(())
}
