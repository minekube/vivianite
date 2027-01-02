use crate::generated::v1_20_3_to_1_20_5::RULES;
use crate::generated::v1_20_3_to_1_20_5::block_item_packet_rewriter1_20_5 as rewriter;
use crate::generated::v1_20_3_to_1_20_5::protocol_storables1_20_5::ProtocolStorables1_20_5;
use crate::generated::v1_20_3_to_1_20_5::structured_data_converter::StructuredDataConverter;
use crate::item::adventure::BlockPredicate;
use crate::java::Either;
use crate::key::strip_minecraft_namespace;
use crate::rewriter::{block, tag};
use crate::text::tag_text;
use crate::types::{HolderSet, STRING, VAR_INT, VAR_INT_ARRAY_PRIMITIVE, VarInt};
use crate::{Context, Error, State, Wrapper};
use std::collections::HashMap;

/// The client no longer ignores block entities that it doesn't know
// Instead of: BlockItemPacketRewriter1_20_5.registerPackets/0 LEVEL_CHUNK_WITH_LIGHT #cf8429d7
// Needs: BlockItemPacketRewriter1_20_5.isUnknownBlockEntity/1
// Needs: BlockItemPacketRewriter1_20_5.updateBlockEntityTag/3
pub(crate) fn level_chunk(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let chunk = block::handle_chunk_1_18(RULES, wrapper, context)?;
    let mut result = Ok(());
    chunk.block_entities.retain_mut(|it| {
        match rewriter::is_unknown_block_entity(it.of_type) {
            Ok(true) => return false,
            Ok(false) if result.is_ok() => result = rewriter::update_block_entity_tag(context, None, it.tag.as_mut()),
            Ok(false) => {}
            Err(error) => result = Err(error),
        }
        true
    });
    result
}

/// The tags of blocks, as a block that an item can break may be a tag
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_20_3to1_20_5/storage/BlockTags.java
// Instead of: BlockTags #04455eb7
#[derive(Debug, Clone, Default)]
pub(crate) struct BlockTags {
    /// With nothing in them if the client knows the tags itself
    tags: HashMap<String, Vec<i32>>,
    /// Tags that don't come with the configuration aren't there yet when the client reads the items
    inlines_ids: bool,
}

// Instead of: BlockTags.holderSetFromTag/1 #7b874696
pub(crate) fn blocks_of_tag(context: &mut Context<'_>, tag: &str) -> Result<Option<HolderSet>, Error> {
    let name = strip_minecraft_namespace(tag);
    let Some(known) = &context.storage::<ProtocolStorables1_20_5>()?.block_tags else { return Ok(None) };
    let Some(ids) = known.tags.get(name) else { return Ok(None) };
    if !known.inlines_ids {
        return Ok(Some(HolderSet::Tag(tag.to_owned())));
    }
    // Java shares the ids, but the client gets them each time too
    let size = ids.iter().map(|it| VarInt::size(*it)).sum();
    context.spend(size)?;
    let known = &context.storage::<ProtocolStorables1_20_5>()?.block_tags;
    Ok(known.as_ref().and_then(|it| it.tags.get(name)).map(|it| HolderSet::Ids(it.clone())))
}

// Instead of: Protocol1_20_3To1_20_5.At82.handleGeneric/1 #dba4db62
pub(crate) fn handle_tags(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    tag::handle_generic(RULES, wrapper, context)?;
    wrapper.reset_reader();
    let mut known = BlockTags { inlines_ids: wrapper.state() == Some(State::Play), ..BlockTags::default() };
    for _ in 0..*wrapper.passthrough(VAR_INT)? {
        let has_blocks = strip_minecraft_namespace(wrapper.passthrough(STRING)?) == "block";
        for _ in 0..*wrapper.passthrough(VAR_INT)? {
            let name = strip_minecraft_namespace(wrapper.passthrough(STRING)?).to_owned();
            let ids = wrapper.passthrough(VAR_INT_ARRAY_PRIMITIVE)?;
            if has_blocks {
                known.tags.insert(name, if known.inlines_ids { ids.clone() } else { Vec::new() });
            }
        }
    }
    context.storage::<ProtocolStorables1_20_5>()?.block_tags = Some(known);
    Ok(())
}

/// What a block has to be like, behind its name. Ranges are new in 1.20.5.
// Instead of: StructuredDataConverter.serializeBlockConditions/1 #2582994f
pub(crate) fn block_conditions(_: &StructuredDataConverter, predicate: &BlockPredicate) -> Result<String, Error> {
    let matchers = predicate.matchers()?.unwrap_or_default();
    let values = matchers.iter().filter_map(|it| match &it.matcher {
        Either::Left(value) => Some(format!("{}={value}", it.name)),
        Either::Right(_) => None,
    });
    let values = values.collect::<Vec<_>>().join(",");
    let mut text = if values.is_empty() { values } else { format!("[{values}]") };
    if let Some(tag) = predicate.tag()? {
        text.push_str(&tag_text(&tag)?.to_utf8());
    }
    Ok(text)
}
