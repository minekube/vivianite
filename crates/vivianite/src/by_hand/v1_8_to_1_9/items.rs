//! Potions and spawn eggs have a name instead of a number since 1.9, and a furnace that burns is no item of its own

use crate::generated::v1_8_to_1_9::RULES;
use crate::generated::v1_8_to_1_9::entity_ids1_8::{ENTITY_ID_TO_NAME, ENTITY_NAME_TO_ID};
use crate::generated::v1_8_to_1_9::potion_id_mappings1_9::{POTION_NAME_TO_ID, potion_name_from_damage};
use crate::item::Item;
use crate::java::{self, NULL, Tags};
use crate::key::strip_minecraft_namespace;
use crate::nbt::{Compound, List, Tag, TagKind, Text};
use crate::rewriter::item::backup_name;
use crate::text::SerializerVersion::{self, V1_8, V1_9};
use crate::text::convert::{convert_json_or_empty, empty_json};
use crate::{Context, Error};

const FURNACE: i32 = 61;
const LIT_FURNACE: i32 = 62;
const SPAWN_EGG: i32 = 383;
const POTION: i32 = 373;
const SPLASH_POTION: i32 = 438;
const WRITTEN_BOOK: i32 = 387;
const HEAD: i32 = 397;

fn convert(page: &mut Text, from: SerializerVersion, to: SerializerVersion) -> Result<(), Error> {
    *page = convert_json_or_empty(page, from, to)?.to_text();
    Ok(())
}

// Instead of: ItemPacketRewriter1_9.handleItemToClient/2 #83714edb
pub(crate) fn to_client(_: &mut Context<'_>, item: &mut Item, _: bool) -> Result<(), Error> {
    if item.is_hole() {
        return Ok(());
    }
    if item.id == LIT_FURNACE {
        item.id = FURNACE;
        let tag = item.tag.get_or_insert_default();
        tag.put(backup_name(RULES, "lit_furnace"), Tag::Byte(1));
        if tag.compound("display").is_none() {
            let mut display = Compound::new();
            display.put(RULES.backup_name(), Tag::Byte(1));
            tag.put("display", Tag::Compound(display));
        }
        let display = tag.compound_mut("display").ok_or(NULL)?;
        if display.text_tag("Name").is_none() {
            display.put("Name", Tag::String("1.8 Lit Furnace".into()));
            display.put(backup_name(RULES, "custom_name"), Tag::Byte(1));
        }
    }
    if item.id == SPAWN_EGG && item.data != 0 {
        let tag = item.tag.get_or_insert_default();
        if let Some(name) = java::find(&ENTITY_ID_TO_NAME, i32::from(item.data)) {
            let mut entity = tag.compound("EntityTag").cloned().unwrap_or_default();
            entity.put("id", Tag::String(name.into()));
            tag.put("EntityTag", Tag::Compound(entity));
        }
        item.data = 0;
    }
    if item.id == POTION {
        if item.data >= 16384 {
            item.id = SPLASH_POTION;
            item.data -= 8192;
        }
        let name = java::namespaced(&potion_name_from_damage(item.data)?);
        item.tag.get_or_insert_default().put("Potion", Tag::String(name.as_str().into()));
        item.data = 0;
    }
    if item.id == WRITTEN_BOOK {
        let tag = item.tag.get_or_insert_default();
        let pages = tag.list_of("pages", TagKind::String).cloned();
        tag.put(backup_name(RULES, "pages"), Tag::List(pages.clone().unwrap_or_else(|| List::of(TagKind::String))));
        if pages.is_none() {
            let mut pages = List::of(TagKind::String);
            java::add(&mut pages, Tag::String(empty_json().to_text()))?;
            tag.put("pages", Tag::List(pages));
        } else if let Some(pages) = tag.list_mut("pages") {
            // One that is wrong stays as it is
            java::strings_mut(pages).for_each(|it| drop(convert(it, V1_8, V1_9)));
        }
    }
    Ok(())
}

// Instead of: ItemPacketRewriter1_9.handleItemToServer/2 #d99a7231
pub(crate) fn to_server(_: &mut Context<'_>, item: &mut Item) -> Result<(), Error> {
    if item.is_hole() {
        return Ok(());
    }
    if item.id == FURNACE
        && let Some(tag) = &mut item.tag
        && tag.remove(&backup_name(RULES, "lit_furnace")).is_some()
    {
        item.id = LIT_FURNACE;
        if let Some(display) = tag.compound_mut("display") {
            if display.remove(&backup_name(RULES, "custom_name")).is_some() {
                display.remove("Name");
            }
            if display.remove(RULES.backup_name()).is_some() {
                tag.remove("display");
                if tag.is_empty() {
                    item.tag = None;
                }
            }
        }
    }
    if item.id == SPAWN_EGG && item.data == 0 {
        let mut data = 0;
        if let Some(tag) = &mut item.tag
            && let Some(entity) = tag.compound_mut("EntityTag")
        {
            if let Some(id) = entity.text_tag("id") {
                data = java::find(&ENTITY_NAME_TO_ID, &*id.to_utf8()).unwrap_or(0);
            }
            entity.remove("id");
            if entity.is_empty() {
                tag.remove("EntityTag");
            }
        }
        item.tag.take_if(|it| it.is_empty());
        item.data = data as i16;
    }
    let is_splash = item.id == SPLASH_POTION;
    if item.id == POTION || is_splash {
        item.id = POTION;
        let mut data = 0;
        if let Some(tag) = &mut item.tag
            && let Some(potion) = tag.text("Potion")
        {
            if let Some(id) = java::find(&POTION_NAME_TO_ID, strip_minecraft_namespace(&potion)) {
                data = if is_splash { id + 8192 } else { id };
            }
            tag.remove("Potion");
        }
        item.tag.take_if(|it| it.is_empty());
        item.data = data as i16;
    }
    if item.id == WRITTEN_BOOK
        && let Some(tag) = &mut item.tag
    {
        match tag.remove(&backup_name(RULES, "pages")) {
            // The ones of the server are better than those that were changed for the client
            Some(Tag::List(pages)) if !pages.tags().is_empty() => drop(tag.put("pages", Tag::List(pages))),
            Some(Tag::List(_)) => {
                tag.remove("pages");
                if tag.is_empty() {
                    item.tag = None;
                }
            }
            _ => {
                if tag.list_of("pages", TagKind::String).is_some()
                    && let Some(pages) = tag.list_mut("pages")
                {
                    java::strings_mut(pages).try_for_each(|it| convert(it, V1_9, V1_8))?;
                }
            }
        }
    }
    // What the server doesn't know
    if matches!(item.id, 198..=212 | 432..=448) || item.id == HEAD && item.data == 5 {
        item.id = 1;
        item.data = 0;
    }
    Ok(())
}
