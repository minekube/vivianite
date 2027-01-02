//! Books, whose pages were texts with colours, and windows

use super::players::set_player_equipment;
use crate::generated::v1_8_to_1_7_6_10::entity_tracker1_8::is_spectator;
use crate::generated::v1_8_to_1_7_6_10::{RULES, inventory_tracker};
use crate::item::Item;
use crate::java::{self, Tags};
use crate::nbt::{List, Tag, TagKind, Text};
use crate::rewriter::item::{base_to_client, base_to_server};
use crate::rewriter::{legacy_enchantments, legacy_texts};
use crate::types::UNSIGNED_BYTE;
use crate::version_types::{COMPRESSED_NBT_ITEM_ARRAY, ITEM1_8_SHORT_ARRAY};
use crate::{Context, Error, Wrapper};

// Needs: InventoryTracker.get/1
// Needs: EntityTracker1_8.isSpectator/0
// Needs: PlayerSessionStorage.setPlayerEquipment/3

const WRITTEN_BOOK: i32 = 387;

/// Where the pages of the server are kept
fn old_pages() -> String {
    format!("{}|pages", RULES.backup_name())
}

// Instead of: BlockItemPacketRewriter1_8.handleItemToClient/2 #d3de7dd5
pub(crate) fn to_client(context: &mut Context<'_>, item: &mut Item, _: bool) -> Result<(), Error> {
    if item.is_hole() {
        return Ok(());
    }
    base_to_client(RULES, context, item, false)?;
    legacy_enchantments::to_client(RULES, item)?;
    let Some(tag) = item.tag.as_mut().filter(|_| item.id == WRITTEN_BOOK) else { return Ok(()) };
    let Some(pages) = tag.list_of_mut("pages", TagKind::String) else { return Ok(()) };
    let mut old = List::of(TagKind::String);
    for page in java::strings_mut(pages) {
        let text = page.to_utf8().into_owned();
        java::add(&mut old, Tag::String(Text::from(&*text)))?;
        *page = (&*legacy_texts::json_text_to_text(context, &text)?.to_utf8()).into();
    }
    tag.put(&*old_pages(), Tag::List(old));
    Ok(())
}

// Instead of: BlockItemPacketRewriter1_8.handleItemToServer/2 #aa8b0262
pub(crate) fn to_server(context: &mut Context<'_>, item: &mut Item) -> Result<(), Error> {
    if item.is_hole() {
        return Ok(());
    }
    base_to_server(RULES, context, item)?;
    legacy_enchantments::to_server(RULES, item)?;
    let Some(tag) = item.tag.as_mut().filter(|_| item.id == WRITTEN_BOOK) else { return Ok(()) };
    if let Some(pages) = tag.list_of(&old_pages(), TagKind::String).cloned() {
        tag.remove("pages");
        tag.put("pages", Tag::List(pages));
    }
    Ok(())
}

const ENCHANTING_TABLE: i16 = 4;

// Instead of: BlockItemPacketRewriter1_8.registerPackets/0 CONTAINER_SET_CONTENT #ae73b57f
pub(crate) fn window(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let window = *wrapper.passthrough(UNSIGNED_BYTE)?;
    let mut items = wrapper.read(&ITEM1_8_SHORT_ARRAY)?;
    if inventory_tracker::get(context, window)? == ENCHANTING_TABLE {
        // The client has no place for lapis lazuli
        java::check(items.len() >= 2)?;
        items.remove(1);
    }
    for item in &mut items {
        to_client(context, item, false)?;
    }
    if window == 0 {
        let player = context.connection.uuid.ok_or(java::NULL)?;
        let is_spectator = is_spectator(context)?;
        for (place, item) in items.iter_mut().enumerate().take(9).skip(5) {
            set_player_equipment(context, player, Some(item), 8 - place as i32)?;
            if is_spectator {
                *item = Item::hole();
            }
        }
        java::check(items.len() >= 9)?;
        if is_spectator
            && let Some(profile) = super::profiles::get(context, player)?
            && let Some(helmet) = items.get_mut(5)
        {
            *helmet = profile.skull(player)?;
        }
    }
    wrapper.write(&COMPRESSED_NBT_ITEM_ARRAY, items);
    Ok(())
}
