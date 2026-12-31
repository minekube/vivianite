//! Items that were an id and a number until 1.12.2

use super::enchantments;
use super::texts::json_to_legacy;
use crate::generated::v1_12_2_to_1_13::spawn_egg_mappings1_13::{get_entity_id, get_spawn_egg_id};
use crate::generated::v1_13_to_1_12_2::RULES;
use crate::generated::v1_13_to_1_12_2::block_item_packet_rewriter1_13 as generated;
use crate::item::Item;
use crate::java::{self, Tags as _};
use crate::nbt::{Compound, Tag};
use crate::rewriter::item::{backup_name, base_to_client, base_to_server};
use crate::text::convert::legacy_to_json_text;
use crate::{Context, Error};

const MAP: i32 = 358;
const EGG: i32 = 383;
/// The egg of a bat, which stands for all that nobody knows
const EGG_OF_BAT: i32 = EGG << 16;

fn is_damageable(id: i32) -> bool {
    matches!(id, 256..=259 | 261 | 267..=279 | 283..=286 | 290..=294 | 298..=317 | 346 | 359 | 398 | 442 | 443)
}

/// The id with the number behind it, as the mappings have it
fn raw(id: i32, data: i16) -> i32 {
    id << 4 | i32::from(data) & 15
}

/// What Java keeps for itself, `extraNbtTag`
pub(super) fn own(name: &str) -> String {
    format!("{}{name}", backup_name(RULES, "2"))
}

// Instead of: BlockItemPacketRewriter1_13.handleItemToClient/2 #ccb1354d
// Needs: BlockItemPacketRewriter1_13.invertShieldAndBannerId/2
// Needs: BlockItemPacketRewriter1_13.rewriteCanPlaceToClient/2
pub(crate) fn to_client(context: &mut Context<'_>, item: &mut Item, _: bool) -> Result<(), Error> {
    if item.is_hole() {
        return Ok(());
    }
    let id = item.id;
    let kept = item.tag.as_mut().and_then(|it| it.remove(&own(""))).filter(java::is_number).map(|it| java::tag_to_int(&it));
    let new = match kept {
        Some(kept) => kept,
        None => {
            base_to_client(RULES, context, item, false)?;
            match (item.id, id) {
                // A box without a color is a purple one
                (-1, 362) => 229 << 16,
                (-1, _) => 1 << 16,
                _ => of_raw(item)?,
            }
        }
    };
    (item.id, item.data) = (new >> 16, new as i16);

    let Some(tag) = &mut item.tag else { return Ok(()) };
    if is_damageable(item.id)
        && let Some(damage) = tag.remove("Damage").filter(java::is_number)
        && kept.is_none()
    {
        item.data = java::tag_to_short(&damage);
    }
    if item.id == MAP
        && let Some(map) = tag.remove("map").filter(java::is_number)
        && kept.is_none()
    {
        let number = java::tag_to_int(&map);
        item.data = (number & 0x7FFF) as i16;
        if number > i16::MAX.into() {
            tag.put("map", map);
        }
    }
    invert_banner(item)?;
    let Some(tag) = &mut item.tag else { return Ok(()) };
    if let Some(Tag::Compound(display)) = tag.get_mut("display")
        && let Some(Tag::String(name)) = display.get("Name").cloned()
    {
        let new = json_to_legacy(context, &name)?;
        display.put(own("|Name"), Tag::String(name));
        display.put("Name", Tag::String(new));
    }
    for is_stored in [false, true] {
        enchantments::to_client(tag, is_stored)?;
    }
    for name in ["CanPlaceOn", "CanDestroy"] {
        generated::rewrite_can_place_to_client(tag, name)?;
    }
    Ok(())
}

fn invert_banner(item: &mut Item) -> Result<(), Error> {
    let Some(mut tag) = item.tag.take() else { return Ok(()) };
    generated::invert_shield_and_banner_id(item, &mut tag)?;
    item.tag = Some(tag);
    Ok(())
}

/// `itemIdToRaw`: the id and the number of an item that the mappings know. The entity of an egg stands in its tag.
fn of_raw(item: &mut Item) -> Result<i32, Error> {
    let Some(entity) = get_entity_id(item.id)? else { return Ok((item.id >> 4) << 16 | item.id & 15) };
    let tag = item.tag.get_or_insert_default();
    if !tag.contains("EntityTag") {
        let mut of_entity = Compound::new();
        of_entity.put("id", Tag::String(entity.into()));
        tag.put("EntityTag", Tag::Compound(of_entity));
    }
    Ok(EGG << 16)
}

// Instead of: BlockItemPacketRewriter1_13.handleItemToServer/2 #5547bba0
// Needs: BlockItemPacketRewriter1_13.rewriteCanPlaceToServer/2
pub(crate) fn to_server(context: &mut Context<'_>, item: &mut Item) -> Result<(), Error> {
    if item.is_hole() {
        return Ok(());
    }
    let (id, data) = (item.id, item.data);
    let original = id << 16 | i32::from(data) & 0xFFFF;
    let mut new = raw(id, data);
    if is_damageable(id) {
        item.tag.get_or_insert_default().put("Damage", Tag::Int(data.into()));
    }
    if id == MAP {
        let tag = item.tag.get_or_insert_default();
        if !tag.contains("map") {
            tag.put("map", Tag::Int(data.into()));
        }
    }
    invert_banner(item)?;
    if let Some(tag) = &mut item.tag {
        if let Some(Tag::Compound(display)) = tag.get_mut("display")
            && let Some(Tag::String(name)) = display.get("Name").cloned()
        {
            let name = match display.remove(&own("|Name")) {
                Some(Tag::String(original)) => original,
                _ => legacy_to_json_text(&name, false)?,
            };
            display.put("Name", Tag::String(name));
        }
        for is_stored in [false, true] {
            enchantments::to_server(tag, is_stored)?;
        }
        for name in ["CanPlaceOn", "CanDestroy"] {
            generated::rewrite_can_place_to_server(tag, name)?;
        }
        if id == EGG {
            new = egg(tag)?;
        }
        if tag.is_empty() {
            item.tag = None;
        }
    }

    item.id = new;
    base_to_server(RULES, context, item)?;
    if item.id != new && item.id != -1 {
        return Ok(());
    }
    item.id = id;
    let items = RULES.data().items.as_ref();
    if java::back_id(items, new)? == -1 {
        // The id is lost, so the item has to say it
        if !is_damageable(id) && id != MAP {
            item.tag.get_or_insert_default().put(own(""), Tag::Int(original));
        }
        new = match (id, item.data) {
            // A purple box is one without a color
            (229, _) => {
                (item.id, item.data) = (362, 0);
                return Ok(());
            }
            // A shrub is a dead bush
            (31, 0) => 32 << 4,
            _ if java::back_id(items, new & !15)? != -1 => new & !15,
            // A stone
            _ => 1 << 4,
        };
    }
    (item.id, item.data) = (java::back_id(items, new)?, 0);
    Ok(())
}

/// The egg of the entity in a tag, which goes out of it
fn egg(tag: &mut Compound) -> Result<i32, Error> {
    let Some(entity) = tag.compound_mut("EntityTag") else { return Ok(EGG_OF_BAT) };
    let Some(id) = entity.text("id") else { return Ok(EGG_OF_BAT) };
    let egg = get_spawn_egg_id(&id)?;
    if egg == -1 {
        return Ok(EGG_OF_BAT);
    }
    entity.remove("id");
    if entity.is_empty() {
        tag.remove("EntityTag");
    }
    Ok(egg)
}
