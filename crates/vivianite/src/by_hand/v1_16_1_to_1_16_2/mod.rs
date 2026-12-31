//! Dimensions that say themselves how they are, and changes of blocks for each section, both since 1.16.2

use crate::data::tables;
use crate::generated::v1_16_1_to_1_16_2::RULES;
use crate::java::{self, NULL, Tags};
use crate::nbt::Compound;
use crate::packets::clientbound_play_1_16_2::SECTION_BLOCKS_UPDATE;
use crate::rewriter::nbt;
use crate::types::{BLOCK_CHANGE_ARRAY, BOOLEAN, BlockChange, INT, LONG, VAR_LONG_BLOCK_CHANGE_ARRAY};
use crate::{Context, Error, Wrapper};

// Instead of: MappingData1_16_2.getDimensionRegistry/0 #90d2b507
pub(crate) fn dimension_registry() -> Result<Compound, Error> {
    Ok(java::file(tables::DIMENSION_REGISTRY_1_16_2)?.ok_or(NULL)?)
}

// Instead of: EntityPacketRewriter1_16_2.getDimensionData/1 #7699c17e
pub(crate) fn dimension_data(name: &str) -> Result<Compound, Error> {
    let mut registry = dimension_registry()?;
    let all = nbt::entries(&mut registry, "dimension_type").ok_or(NULL)?;
    let dimension = java::compounds(all).filter(|it| it.text("name").as_deref() == Some(name)).last();
    Ok(dimension.and_then(|it| it.compound("element")).ok_or(NULL)?.clone())
}

// Instead of: WorldPacketRewriter1_16_2.register/1 CHUNK_BLOCKS_UPDATE #13bed7ce
pub(crate) fn change_blocks(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    const BITS: i64 = 0x3F_FFFF;
    wrapper.cancel();
    let (x, z) = (wrapper.read(INT)?, wrapper.read(INT)?);
    let position = (i64::from(x) & BITS) << 42 | (i64::from(z) & BITS) << 20;
    let mut sections = [const { Vec::new() }; 16];
    for change in wrapper.read(BLOCK_CHANGE_ARRAY)? {
        // Both have x and z in front of y
        let old = change.position;
        let new = BlockChange { position: old >> 4 & 0xFF0 | old & 0xF, block: RULES.new_block_state(change.block) };
        if let Some(section) = sections.get_mut(usize::from(old >> 4 & 0xF)) {
            section.push(new);
        }
    }
    for (y, changes) in sections.into_iter().enumerate().filter(|it| !it.1.is_empty()) {
        let mut packet = Wrapper::new(SECTION_BLOCKS_UPDATE);
        packet.write(LONG, position | y as i64);
        packet.write(BOOLEAN, false); // The light changes too
        packet.write(VAR_LONG_BLOCK_CHANGE_ARRAY, changes);
        context.send(packet)?;
    }
    Ok(())
}
