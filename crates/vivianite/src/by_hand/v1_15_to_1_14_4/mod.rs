//! Biomes, which are for cubes of 4 blocks since 1.15 and were for columns before

use crate::chunk::old::{CHUNK_1_14, CHUNK_1_15};
use crate::generated::v1_15_to_1_14_4::RULES;
use crate::rewriter::block;
use crate::{Context, Error, Wrapper};

// Instead of: BlockItemPacketRewriter1_15.registerPackets/0 LEVEL_CHUNK #074cf461
pub(crate) fn chunk(wrapper: &mut Wrapper<'_>, _: &mut Context<'_>) -> Result<(), Error> {
    let mut chunk = wrapper.read(CHUNK_1_15)?;
    if let Some(biomes) = &mut chunk.biomes {
        let of_column = |it: usize| biomes.get(it / 64 * 4 + it % 16 / 4).copied().unwrap_or(0);
        *biomes = (0..256).map(of_column).collect();
    }
    block::handle_old_chunk(RULES, &mut chunk)?;
    wrapper.write(CHUNK_1_14, chunk);
    Ok(())
}
