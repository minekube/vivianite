//! Llamas are donkeys before 1.11, and nothing is shown above the items

use crate::chunk::old::chunk_1_9_3;
use crate::generated::v1_11_to_1_10::RULES;
use crate::generated::v1_11_to_1_10::block_item_packet_rewriter1_11::{get_new_item, get_new_slot_id};
use crate::generated::v1_11_to_1_10::chested_horse_storage::ChestedHorseStorage;
use crate::generated::v1_11_to_1_10::window_tracker::WindowTracker;
use crate::item::Item;
use crate::java::{NULL, Tags as _, at_mut, entity_type};
use crate::json::{Json, Object};
use crate::packets::clientbound_play_1_9_3::CHAT;
use crate::text::convert::json_to_legacy;
use crate::types::{BYTE, COMPONENT, SHORT, UNSIGNED_BYTE, VAR_INT};
use crate::version_types::{ITEM1_8_SHORT_ARRAY, OPTIONAL_ITEM1_8};
use crate::{Context, Error, Wrapper, rewriter};

// Needs: BlockItemPacketRewriter1_11.getNewSlotId/2
// Needs: BlockItemPacketRewriter1_11.getNewItem/3

/// The entity whose inventory is open, if it is one that can be ridden
fn ridden(context: &mut Context<'_>) -> Result<Option<i32>, Error> {
    let window = context.storage::<WindowTracker>()?;
    Ok((window.inventory.as_deref() == Some("EntityHorse")).then_some(window.entity_id))
}

// Instead of: BlockItemPacketRewriter1_11.isLlama/1 #05284ee4
pub(crate) fn is_llama(context: &mut Context<'_>) -> Result<bool, Error> {
    Ok(ridden(context)?.and_then(|it| context.entity(it)) == Some(entity_type!(ENTITY_TYPES_1_11, "LLAMA")))
}

// Instead of: BlockItemPacketRewriter1_11.getChestedHorse/1 #497e7ed7
pub(crate) fn chested_horse(context: &mut Context<'_>) -> Result<Option<ChestedHorseStorage>, Error> {
    let Some(id) = ridden(context)?.filter(|it| context.entity(*it).is_some()) else { return Ok(None) };
    Ok(Some(context.note_of::<ChestedHorseStorage>(id)?.ok_or(NULL)?.clone()))
}

// Instead of: BlockItemPacketRewriter1_11.registerPackets/0 CONTAINER_SET_SLOT #bd509ae9
pub(crate) fn window_item(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    wrapper.passthrough(BYTE)?;
    wrapper.passthrough(SHORT)?;
    if let Some(item) = wrapper.passthrough(&OPTIONAL_ITEM1_8)? {
        rewriter::item::to_client(RULES, context, item, false)?;
    }
    if !is_llama(context)? {
        return Ok(());
    }
    let Some(horse) = chested_horse(context)? else { return Ok(()) };
    let slot = get_new_slot_id(&horse, (*wrapper.get(SHORT, 0)?).into())?;
    wrapper.set(SHORT, 0, slot as i16)?;
    let before = wrapper.get(&OPTIONAL_ITEM1_8, 0)?.clone().unwrap_or_else(Item::hole);
    let item = get_new_item(&horse, slot, &before)?.filter(|it| !it.is_hole());
    wrapper.set(&OPTIONAL_ITEM1_8, 0, item)
}

// Instead of: BlockItemPacketRewriter1_11.registerPackets/0 CONTAINER_SET_CONTENT #23247bb3
pub(crate) fn window_items(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    wrapper.passthrough(UNSIGNED_BYTE)?;
    let items = wrapper.passthrough(&ITEM1_8_SHORT_ARRAY)?;
    for item in items.iter_mut() {
        rewriter::item::to_client(RULES, context, item, true)?;
    }
    if !is_llama(context)? {
        return Ok(());
    }
    let Some(horse) = chested_horse(context)? else { return Ok(()) };
    items.resize_with(if horse.chested { 53 } else { 38 }, Item::hole);
    for slot in (0..items.len() as i32).rev() {
        let item = at_mut(items, slot)?.clone();
        *at_mut(items, get_new_slot_id(&horse, slot)?)? = item.clone();
        *at_mut(items, slot)? = get_new_item(&horse, slot, &item)?.unwrap_or_else(Item::hole);
    }
    Ok(())
}

// Instead of: BlockItemPacketRewriter1_11.registerPackets/0 LEVEL_CHUNK #1dafedcd
pub(crate) fn chunk(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let environment = context.world().environment;
    let chunk = wrapper.passthrough(chunk_1_9_3(environment))?;
    rewriter::legacy_items::chunk(RULES, chunk)?;
    // Only signs, as in Java
    for tag in &mut chunk.block_entities {
        if let Some(id) = tag.as_mut().ok_or(NULL)?.text_tag_mut("id")
            && id.to_utf8() == "minecraft:sign"
        {
            *id = "Sign".into();
        }
    }
    Ok(())
}

/// What is shown above the items is a message
// Instead of: PlayerPacketRewriter1_11.register/1 SET_TITLES #7c25139e
pub(crate) fn titles(wrapper: &mut Wrapper<'_>, _: &mut Context<'_>) -> Result<(), Error> {
    let action = wrapper.passthrough(VAR_INT)?;
    if *action > 2 {
        *action -= 1;
    } else if *action == 2 {
        let text = json_to_legacy(&wrapper.read(COMPONENT)?)?;
        wrapper.clear();
        wrapper.set_packet_type(CHAT);
        wrapper.write(COMPONENT, Json::Object(Object::of(vec![("text".into(), Json::Text(text))])));
        wrapper.write(BYTE, 2);
    }
    Ok(())
}
