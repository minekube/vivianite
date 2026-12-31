//! Containers whose state has a number, and books that are only texts, both since 1.17.1

use std::collections::BTreeMap;

use crate::generated::v1_17_1_to_1_17::protocol_storables1_17_1::ProtocolStorables1_17_1;
use crate::generated::versions::TYPES_1_17;
use crate::java::{self, Tags};
use crate::nbt::TagKind;
use crate::packets::clientbound_play_1_17::CONTAINER_SET_SLOT;
use crate::types::{BOOLEAN, BYTE, SHORT, STRING, UNSIGNED_BYTE, VAR_INT};
use crate::version_types::{ITEM1_13_2_SHORT_ARRAY, OPTIONAL_ITEM1_13_2};
use crate::{Context, Error, Wrapper};

/// Containers have a number in one byte, with a sign or without one, so there can't be many
// Instead of: InventoryStateIds #1bd4335d
#[derive(Debug, Clone, Default)]
pub(crate) struct InventoryStateIds(BTreeMap<i16, i32>);

impl InventoryStateIds {
    pub(crate) fn set(&mut self, container: i32, id: i32) {
        self.0.insert(container as i16, id);
    }
}

// Instead of: InventoryStateIds.setStateId/2 #235f9faa
pub(crate) fn set_state_id(context: &mut Context<'_>, container: i32, id: i32) -> Result<(), Error> {
    context.storage::<ProtocolStorables1_17_1>()?.inventory_state_ids.set(container, id);
    Ok(())
}

// Instead of: InventoryStateIds.removeStateId/1 #5cff9baf
pub(crate) fn remove_state_id(context: &mut Context<'_>, container: i32) -> Result<i32, Error> {
    Ok(context.storage::<ProtocolStorables1_17_1>()?.inventory_state_ids.0.remove(&(container as i16)).unwrap_or(i32::MAX))
}

/// The item at the mouse got a packet of its own before. Java also keeps it here, where nobody asks for it: the step to 1.16.4 has another one.
// Instead of: Protocol1_17_1To1_17.registerPackets/0 CONTAINER_SET_CONTENT #dd156ba5
pub(crate) fn container_set_content(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let container = *wrapper.passthrough(UNSIGNED_BYTE)?;
    let state = wrapper.read(VAR_INT)?;
    set_state_id(context, container.into(), state)?;
    wrapper.passthrough_and_map(&TYPES_1_17.items, &ITEM1_13_2_SHORT_ARRAY)?;
    let carried = wrapper.read(&OPTIONAL_ITEM1_13_2)?;
    let mut cursor = Wrapper::new(CONTAINER_SET_SLOT);
    cursor.write(BYTE, -1);
    cursor.write(SHORT, -1);
    cursor.write(&OPTIONAL_ITEM1_13_2, carried);
    context.send(cursor)
}

const MAX_PAGES: usize = 200;
const MAX_PAGE_LENGTH: i32 = 8192;
const MAX_TITLE_LENGTH: i32 = 128;

fn limited(text: String, max: i32) -> Result<String, Error> {
    if java::length(&text) > max { java::substring(&text, 0, Some(max)) } else { Ok(text) }
}

// Instead of: Protocol1_17_1To1_17.registerPackets/0 EDIT_BOOK #5cab9ade
pub(crate) fn edit_book(wrapper: &mut Wrapper<'_>, _: &mut Context<'_>) -> Result<(), Error> {
    let item = wrapper.read(&OPTIONAL_ITEM1_13_2)?;
    let is_signed = wrapper.read(BOOLEAN)?;
    wrapper.passthrough(VAR_INT)?; // Slot
    let tag = item.and_then(|it| it.tag);
    let pages = tag.as_ref().and_then(|it| it.list_of("pages", TagKind::String));
    let title = tag.as_ref().and_then(|it| it.text("title"));
    let (Some(pages), true) = (pages, title.is_some() || !is_signed) else {
        wrapper.write(VAR_INT, 0);
        wrapper.write(BOOLEAN, false);
        return Ok(());
    };
    let pages = pages.tags().iter().take(MAX_PAGES);
    wrapper.write(VAR_INT, pages.len() as i32);
    for page in pages.filter_map(|it| it.as_text()) {
        wrapper.write(STRING, limited(page.to_utf8().into_owned(), MAX_PAGE_LENGTH)?);
    }
    wrapper.write(BOOLEAN, is_signed);
    if let Some(title) = title.filter(|_| is_signed) {
        wrapper.write(STRING, limited(title, MAX_TITLE_LENGTH)?);
    }
    Ok(())
}
