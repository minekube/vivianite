use crate::generated::v1_20_3_to_1_20_5::RULES;
use crate::generated::v1_20_3_to_1_20_5::block_item_packet_rewriter1_20_5 as rewriter;
use crate::generated::v1_20_3_to_1_20_5::protocol_storables1_20_5::ProtocolStorables1_20_5;
use crate::generated::v1_20_3_to_1_20_5::tag_keys::TagKeys;
use crate::java::Set;
use crate::key::strip_minecraft_namespace;
use crate::rewriter::{block, tag};
use crate::types::{STRING, VAR_INT, VAR_INT_ARRAY_PRIMITIVE};
use crate::{Context, Error, Wrapper};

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

/// The names of all tags are kept, as an item may only name one that is there
// Instead of: Protocol1_20_3To1_20_5.At82.handleGeneric/1 #8f693e68
pub(crate) fn handle_tags(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    tag::handle_generic(RULES, wrapper, context)?;
    wrapper.reset_reader();
    let mut identifiers = Set::default();
    for _ in 0..*wrapper.passthrough(VAR_INT)? {
        wrapper.passthrough(STRING)?;
        for _ in 0..*wrapper.passthrough(VAR_INT)? {
            identifiers.add(strip_minecraft_namespace(wrapper.passthrough(STRING)?).to_owned())?;
            wrapper.passthrough(VAR_INT_ARRAY_PRIMITIVE)?;
        }
    }
    context.storage::<ProtocolStorables1_20_5>()?.tag_keys = Some(TagKeys { identifiers });
    Ok(())
}
