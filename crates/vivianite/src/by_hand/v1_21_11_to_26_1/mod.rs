//! How many blocks of a section are or have a fluid, which chunks say since 26.1

use crate::chunk::BLOCKS_PER_SECTION;
use crate::data::tables::FLUIDS_26_1;
use crate::generated::v1_21_11_to_26_1::RULES;
use crate::item::{Data, Entries, Item};
use crate::rewriter::block;
use crate::{Context, Error, Wrapper};

// Instead of: BlockItemPacketRewriter26_1.registerPackets/0 LEVEL_CHUNK_WITH_LIGHT #3250e251
pub(crate) fn handle_chunk(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let chunk = block::handle_chunk_1_18(RULES, wrapper, context)?;
    for section in chunk.sections.iter_mut().filter(|it| it.filled != 0) {
        let is_fluid = section.blocks.ids().iter().map(|it| FLUIDS_26_1.contains(*it)).collect::<Vec<_>>();
        if is_fluid.contains(&true) {
            let count = (0..BLOCKS_PER_SECTION).filter(|it| is_fluid.get(section.blocks.index(*it)) == Some(&true)).count();
            section.fluids = count as i16;
        }
    }
    block::handle_block_entities(RULES, context, chunk)
}

fn container(entries: &mut Entries) -> impl Iterator<Item = &mut Option<Item>> {
    let items = entries.iter_mut().filter(|it| it.kind.name == "container").filter_map(|it| match &mut it.data {
        Data::Items(items) => Some(items),
        _ => None,
    });
    items.flatten()
}

/// 26.1 has no items that are empty
// Instead of: BlockItemPacketRewriter26_1.upgradeData/4 containerData #e920db31
pub(crate) fn without_empty_items(entries: &mut Entries) -> Result<(), Error> {
    container(entries).filter(|it| it.as_ref().is_some_and(Item::is_empty)).for_each(|it| *it = None);
    Ok(())
}

// Instead of: BlockItemPacketRewriter26_1.downgradeData/2 containerData #6b9aabbe
pub(crate) fn with_empty_items(entries: &mut Entries) -> Result<(), Error> {
    container(entries).filter(|it| it.is_none()).for_each(|it| *it = Some(Item::default()));
    Ok(())
}
