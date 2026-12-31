//! Enchantments had numbers until 1.12.2. Those that have none are lines in the description of the item.

use super::items::own;
use crate::Error;
use crate::by_hand::v1_12_2_to_1_13::names::{enchantment, enchantment_back};
use crate::java::{self, NULL, Tags as _};
use crate::key::strip_minecraft_namespace;
use crate::nbt::{Compound, List, Tag, TagKind};
use crate::rewriter::old_enchantments::roman_number;

const UNKNOWN: [(&str, &str); 4] = [
    ("minecraft:loyalty", "\u{a7}7Loyalty"),
    ("minecraft:impaling", "\u{a7}7Impaling"),
    ("minecraft:riptide", "\u{a7}7Riptide"),
    ("minecraft:channeling", "\u{a7}7Channeling"),
];

fn numbered(id: i16, level: i16) -> Tag {
    let mut new = Compound::new();
    new.put("id", Tag::Short(id));
    new.put("lvl", Tag::Short(level));
    Tag::Compound(new)
}

/// What Java makes of the name of an enchantment that nobody knows
fn name_of(id: &str) -> Result<String, Error> {
    let name = id.split_once(':').map(|it| it.1).filter(|it| !it.is_empty()).unwrap_or(id);
    let first = java::upper_unit(java::char_at(name, 0)?);
    Ok(format!("\u{a7}7{}{}", java::character(first), java::lower_case(&java::substring(name, 1, None)?)))
}

// Instead of: BlockItemPacketRewriter1_13.rewriteEnchantmentsToClient/2 #80c7674a
pub(crate) fn to_client(tag: &mut Compound, is_stored: bool) -> Result<(), Error> {
    let key = if is_stored { "StoredEnchantments" } else { "Enchantments" };
    let Some(enchantments) = tag.list_of(key, TagKind::Compound) else { return Ok(()) };
    let mut lost = List::of(TagKind::Compound);
    let mut new = List::of(TagKind::Compound);
    let mut lore = Vec::new();
    let mut has_level = false;
    for enchantment in java::compounds(enchantments) {
        let (Some(id), Some(level)) = (enchantment.text("id"), enchantment.number_tag("lvl")) else { continue };
        let level = java::tag_to_int(level).min(i16::MAX.into()) as i16;
        let mut line = |name: &str| lore.push(Tag::String(format!("{name} {}", roman_number(level.into())).into()));
        if let Some((_, name)) = UNKNOWN.iter().find(|it| it.0 == id) {
            line(name);
            java::add(&mut lost, Tag::Compound(enchantment.clone()))?;
        } else if !id.is_empty() {
            let old = match (enchantment_back(strip_minecraft_namespace(&id)), id.strip_prefix("viaversion:legacy/")) {
                (Some(old), _) => old,
                (None, Some(number)) => java::parse_short(Some(number))?,
                (None, None) => {
                    java::add(&mut lost, Tag::Compound(enchantment.clone()))?;
                    line(&name_of(&id)?);
                    continue;
                }
            };
            has_level |= level != 0;
            java::add(&mut new, numbered(old, level))?;
        }
    }

    // So that the item still glows, or doesn't
    if !is_stored && !has_level {
        let flags = tag.number_tag("HideFlags").map(java::tag_to_byte);
        match flags {
            None => tag.put(own("|DummyEnchant"), Tag::Byte(0)),
            Some(flags) => tag.put(own("|OldHideFlags"), Tag::Int(flags.into())),
        };
        if new.tags().is_empty() {
            java::add(&mut new, numbered(0, 0))?;
        }
        tag.put("HideFlags", Tag::Int(i32::from(flags.unwrap_or(0)) | 1));
    }

    if !lost.tags().is_empty() {
        tag.put(own(&format!("|{key}")), Tag::List(lost));
        if !lore.is_empty() {
            add_lines(tag, lore)?;
        }
    }
    tag.remove("Enchantments");
    tag.put(if is_stored { key } else { "ench" }, Tag::List(new));
    Ok(())
}

/// Puts lines above those that an item has
fn add_lines(tag: &mut Compound, lore: Vec<Tag>) -> Result<(), Error> {
    if tag.compound("display").is_none() {
        tag.put("display", Tag::Compound(Compound::new()));
    }
    let display = tag.compound_mut("display").ok_or(NULL)?;
    let below = display.list_of("Lore", TagKind::String).cloned();
    let mut lines = List::of(TagKind::String);
    for line in lore.into_iter().chain(below.iter().flat_map(|it| it.tags().iter().cloned())) {
        java::add(&mut lines, line)?;
    }
    display.put("Lore", Tag::List(lines));
    match below {
        None => tag.put(own("|DummyLore"), Tag::Byte(0)),
        Some(below) if !below.tags().is_empty() => tag.put(own("|OldLore"), Tag::List(below)),
        Some(_) => None,
    };
    Ok(())
}

// Instead of: BlockItemPacketRewriter1_13.rewriteEnchantmentsToServer/2 #087dcd50
pub(crate) fn to_server(tag: &mut Compound, is_stored: bool) -> Result<(), Error> {
    let key = if is_stored { "StoredEnchantments" } else { "Enchantments" };
    let Some(enchantments) = tag.list_of(if is_stored { key } else { "ench" }, TagKind::Compound) else { return Ok(()) };
    let mut all = Vec::new();
    for one in java::compounds(enchantments) {
        let number = |name| one.number_tag(name).map_or(0, java::tag_to_short);
        all.push((number("id"), number("lvl")));
    }
    let mut has_dummy = false;
    if !is_stored {
        if let Some(Tag::Int(flags)) = tag.remove(&own("|OldHideFlags")) {
            tag.put("HideFlags", Tag::Int((flags as i8).into()));
            has_dummy = true;
        } else if tag.remove(&own("|DummyEnchant")).is_some() {
            tag.remove("HideFlags");
            has_dummy = true;
        }
    }

    let mut new = List::of(TagKind::Compound);
    for (id, level) in all {
        if has_dummy && (id, level) == (0, 0) {
            continue;
        }
        let mut named = Compound::new();
        named.put("id", Tag::String(enchantment(id).unwrap_or_else(|| format!("viaversion:legacy/{id}")).into()));
        named.put("lvl", Tag::Short(level));
        java::add(&mut new, Tag::Compound(named))?;
    }
    // Java never looks for those of a book
    let lost = own("|Enchantments");
    if let Some(them) = tag.list_of(&lost, TagKind::Compound).cloned() {
        for one in them.into_tags() {
            java::add(&mut new, one)?;
        }
        tag.remove(&lost);
    }

    if tag.compound("display").is_none() {
        tag.put("display", Tag::Compound(Compound::new()));
    }
    if let Some(lore) = tag.list_of(&own("|OldLore"), TagKind::String).cloned() {
        // Java puts them beside it if there are none
        let display = tag.compound_mut("display").ok_or(NULL)?;
        let holder = if display.list_of("Lore", TagKind::String).is_some() { display } else { &mut *tag };
        holder.put("Lore", Tag::List(lore));
        tag.remove(&own("|OldLore"));
    } else if tag.remove(&own("|DummyLore")).is_some() {
        let display = tag.compound_mut("display").ok_or(NULL)?;
        display.remove("Lore");
        if display.is_empty() {
            tag.remove("display");
        }
    }
    if !is_stored {
        tag.remove("ench");
    }
    tag.put(key, Tag::List(new));
    Ok(())
}
