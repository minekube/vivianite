//! Server 1.13.2, client 1.14

pub(crate) mod chunks;
pub(crate) mod items;
pub(crate) mod texts;

use crate::generated::v1_13_2_to_1_14::RULES;
use crate::generated::v1_13_2_to_1_14::entity_tracker1_14::EntityTracker1_14;
use crate::java::Tags;
use crate::nbt::{List, Tag, TagKind, Text};
use crate::version_types::OPTIONAL_ITEM1_13_2;
use crate::{Context, Error, Wrapper, rewriter};

// Instead of: EntityTracker1_14.removeEntity/1 #8bf5b351
pub(crate) fn before_remove(context: &mut Context<'_>, entity: i32) -> Result<(), Error> {
    let tracker = context.storage::<EntityTracker1_14>()?;
    tracker.insentient_data.remove(&entity);
    tracker.sleeping_and_riptide_data.remove(&entity);
    tracker.player_entity_flags.remove(&entity);
    tracker.dying_entities.remove(&entity);
    Ok(())
}

// Instead of: PlayerPacketRewriter1_14.register/1 EDIT_BOOK #946781db
pub(crate) fn edit_book(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let Some(item) = wrapper.passthrough(&OPTIONAL_ITEM1_13_2)? else { return Ok(()) };
    rewriter::item::to_server(RULES, context, item)?;
    // Servers don't take a book without pages
    if let Some(tag) = &mut item.tag
        && tag.list_of("pages", TagKind::String).is_none()
    {
        tag.put("pages", Tag::List(List::from_tags(vec![Tag::String(Text::default())])));
    }
    Ok(())
}
