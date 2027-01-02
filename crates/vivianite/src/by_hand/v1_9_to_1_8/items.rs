//! Potions and spawn eggs have a number instead of a name in 1.8

use crate::generated::v1_8_to_1_9::entity_ids1_8::{ENTITY_ID_TO_NAME, ENTITY_NAME_TO_ID};
use crate::generated::v1_8_to_1_9::potion_id_mappings1_9::{POTION_INDEX, POTION_NAME_TO_ID, potion_name_from_damage};
use crate::generated::v1_9_to_1_8::RULES;
use crate::generated::v1_9_to_1_8::potion_id_mappings1_8::POTION_NAME_INDEX;
use crate::item::Item;
use crate::java::{self, NULL, Tags};
use crate::key::strip_minecraft_namespace;
use crate::nbt::{Compound, List, Tag, TagKind, Text};
use crate::rewriter::item::backup_name;
use crate::rewriter::{legacy_enchantments, legacy_items};
use crate::{Context, Error};

// Needs: EntityIds1_8.ENTITY_ID_TO_NAME
// Needs: EntityIds1_8.ENTITY_NAME_TO_ID
// Needs: PotionIdMappings1_8.POTION_NAME_INDEX
// Needs: PotionIdMappings1_9.POTION_INDEX
// Needs: PotionIdMappings1_9.POTION_NAME_TO_ID
// Needs: PotionIdMappings1_9.potionNameFromDamage/1

/// `VALID_ATTRIBUTES`: those that 1.8 knows
pub(crate) fn is_known_attribute(name: &str) -> bool {
    matches!(
        name,
        "generic.maxHealth"
            | "generic.followRange"
            | "generic.knockbackResistance"
            | "generic.movementSpeed"
            | "generic.attackDamage"
            | "horse.jumpStrength"
            | "zombie.spawnReinforcements"
    )
}

const SPAWN_EGG: i32 = 383;
const POTION: i32 = 373;
const SPLASH_POTION: i32 = 438;
const LINGERING_POTION: i32 = 441;
/// What 1.8 has in the data of potions that one drinks, and of those that one throws
const DRINKABLE: i32 = 8192;
/// What luck looks like, which 1.8 doesn't have
const LEAPING: i32 = 8203;
const SPLASH: i32 = 16384;
const SHIELD: i32 = 442;
const ELYTRA: i32 = 443;

/// `display` that the client only has because of us
fn own_display<'a>(tag: &'a mut Compound, no_display: &str) -> Result<&'a mut Compound, Error> {
    tag.put("display", Tag::Compound(Compound::new()));
    tag.put(no_display, Tag::Byte(1));
    tag.compound_mut("display").ok_or(NULL.into())
}

/// `SPLASH_MAPPINGS`: the potion that broke, as 1.8 has it in the data of the item
// Instead of: PotionIdMappings1_8.getIdForSplash/1 #bf1f3d4e
pub(crate) fn id_for_splash(id: i32) -> Result<i32, Error> {
    const LUCK: i32 = 36;
    if id == LUCK {
        return Ok(LEAPING | SPLASH);
    }
    Ok(POTION_INDEX.iter().find(|it| it.1 == id && it.0 >= 0).map_or(0, |it| it.0) | SPLASH)
}

// Instead of: BlockItemPacketRewriter1_9.handleItemToClient/2 #7044c5b7
pub(crate) fn to_client(context: &mut Context<'_>, item: &mut Item, _: bool) -> Result<(), Error> {
    if item.is_hole() {
        return Ok(());
    }
    let original = item.id;
    legacy_items::to_client(RULES, context, item)?;
    legacy_enchantments::to_client(RULES, item)?;
    let no_display = backup_name(RULES, "noDisplay");

    if item.data != 0
        && let Some(tag) = &mut item.tag
        && let Some(unbreakable) = tag.byte_tag("Unbreakable").filter(|it| *it != 0)
    {
        tag.put(backup_name(RULES, "Unbreakable"), Tag::Byte(unbreakable));
        tag.remove("Unbreakable");
        if tag.compound("display").is_none() {
            own_display(tag, &no_display)?;
        }
        let display = tag.compound_mut("display").ok_or(NULL)?;
        if display.list_of("Lore", TagKind::String).is_none() {
            display.put("Lore", Tag::List(List::of(TagKind::String)));
        }
        java::add(display.list_mut("Lore").ok_or(NULL)?, Tag::String("§9Unbreakable".into()))?;
    }

    if item.id == SPAWN_EGG && item.data == 0 {
        let mut data = 0;
        if let Some(tag) = &mut item.tag
            && let Some(name) = tag.compound("EntityTag").and_then(|it| it.text_tag("id")).cloned()
        {
            if let Some(id) = java::find(&ENTITY_NAME_TO_ID, &*name.to_utf8()) {
                data = id;
            } else if tag.compound("display").is_none() {
                let mut shown = Text::from("§rSpawn ").as_bytes().to_vec();
                shown.extend_from_slice(name.as_bytes());
                own_display(tag, &no_display)?.put("Name", Tag::String(Text::from_bytes(shown)));
            }
        }
        item.data = data as i16;
    }

    if matches!(item.id, POTION | SPLASH_POTION | LINGERING_POTION) {
        let mut data = 0;
        if let Some(tag) = &mut item.tag
            && let Some(potion) = tag.text("Potion")
        {
            let potion = strip_minecraft_namespace(&potion);
            // The new one is shown as one like it
            data = if potion == "luck" { LEAPING } else { java::find(&POTION_NAME_TO_ID, potion).unwrap_or(0) };
            let kind = match item.id {
                SPLASH_POTION => "_splash",
                LINGERING_POTION => "_lingering",
                _ => "",
            };
            let name = java::find(&POTION_NAME_INDEX, format!("{potion}{kind}").as_str());
            if let Some(name) = name.map(|it| Tag::String(it.into())) {
                match tag.compound("display").map(|it| it.contains("Name")) {
                    None => _ = own_display(tag, &no_display)?.put("Name", name),
                    Some(false) => {
                        tag.put(backup_name(RULES, "noName"), Tag::Byte(1));
                        tag.compound_mut("display").ok_or(NULL)?.put("Name", name);
                    }
                    Some(true) => {}
                }
            }
        }
        if item.id != POTION {
            if item.id == LINGERING_POTION {
                item.tag.get_or_insert_default().put(backup_name(RULES, "lingering"), Tag::Byte(1));
            }
            item.id = POTION;
            data = data & !DRINKABLE | SPLASH;
        }
        item.data = data as i16;
    }

    if let Some(tag) = &mut item.tag
        && let Some(modifiers) = tag.list_of("AttributeModifiers", TagKind::Compound).cloned()
    {
        tag.put(backup_name(RULES, "AttributeModifiers"), Tag::List(modifiers));
        if let Some(modifiers) = tag.list_mut("AttributeModifiers") {
            modifiers.retain_mut(|it| {
                it.as_compound().and_then(|it| it.text_tag("AttributeName")).is_none_or(|it| is_known_attribute(&it.to_utf8()))
            });
        }
    }

    if original == ELYTRA {
        let tag = item.tag.get_or_insert_default();
        if tag.compound("display").is_none() {
            tag.put("display", Tag::Compound(Compound::new()));
        }
        tag.compound_mut("display").ok_or(NULL)?.put("color", Tag::Int(0x73_7373));
    }
    if original == SHIELD {
        let patterns =
            item.tag.as_ref().and_then(|it| it.compound("BlockEntityTag")).and_then(|it| it.list_of("Patterns", TagKind::Compound));
        if patterns.is_none_or(|it| it.tags().is_empty()) {
            // Brown
            item.data = 3;
            item.tag.get_or_insert_default().put(backup_name(RULES, "noData"), Tag::Byte(1));
        }
    }
    Ok(())
}

// Instead of: BlockItemPacketRewriter1_9.handleItemToServer/2 #b5fe37ae
pub(crate) fn to_server(context: &mut Context<'_>, item: &mut Item) -> Result<(), Error> {
    if item.is_hole() {
        return Ok(());
    }
    legacy_items::to_server(RULES, context, item)?;
    legacy_enchantments::to_server(RULES, item)?;
    if item.id == SPAWN_EGG && item.data != 0 {
        if item.tag.as_ref().is_none_or(|it| !it.contains("EntityTag"))
            && let Some(name) = java::find(&ENTITY_ID_TO_NAME, i32::from(item.data))
        {
            let mut entity = Compound::new();
            entity.put("id", Tag::String(name.into()));
            item.tag.get_or_insert_default().put("EntityTag", Tag::Compound(entity));
        }
        item.data = 0;
    }
    if item.id == POTION {
        if item.data >= 16384 {
            item.id = SPLASH_POTION;
            item.data -= 8192;
        }
        if item.tag.is_none() {
            let name = if item.data == 8192 { "water".into() } else { potion_name_from_damage(item.data)? };
            let mut tag = Compound::new();
            tag.put("Potion", Tag::String(format!("minecraft:{name}").as_str().into()));
            item.tag = Some(tag);
        }
        item.data = 0;
    }
    let Some(tag) = &mut item.tag else { return Ok(()) };
    if tag.remove(&backup_name(RULES, "noData")).is_some() {
        item.data = 0;
    }
    // Where nothing is left the item has no tag any more, and there is nothing else to give back
    if tag.remove(&backup_name(RULES, "lingering")).is_some() {
        item.id = LINGERING_POTION;
        if tag.is_empty() {
            item.tag = None;
            return Ok(());
        }
    }
    if tag.remove(&backup_name(RULES, "noDisplay")).is_some() {
        tag.remove("display");
        if tag.is_empty() {
            item.tag = None;
            return Ok(());
        }
    }
    if tag.remove(&backup_name(RULES, "noName")).is_some()
        && let Some(display) = tag.compound_mut("display")
    {
        display.remove("Name");
    }
    if item.id == ELYTRA
        && let Some(display) = tag.compound_mut("display")
    {
        display.remove("color");
        if display.is_empty() {
            tag.remove("display");
            if tag.is_empty() {
                item.tag = None;
                return Ok(());
            }
        }
    }
    if let Some(old) = tag.remove(&backup_name(RULES, "Unbreakable")) {
        tag.put("Unbreakable", old);
        if let Some(display) = tag.compound_mut("display")
            && let Some(lore) = display.list_of_mut("Lore", TagKind::String)
        {
            java::remove_strings(lore, |it| Ok(*it == *"§9Unbreakable"))?;
            if lore.tags().is_empty() {
                display.remove("Lore");
            }
        }
    }
    if let Some(old) = tag.remove(&backup_name(RULES, "AttributeModifiers")) {
        tag.put("AttributeModifiers", old);
    }
    Ok(())
}
