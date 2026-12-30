//! Enchantments that the client doesn't know: lines in the text of the item stand for them, and its custom data keep them
// Partly from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/api/rewriters/StructuredEnchantmentRewriter.java

use super::Rules;
use super::item::{MARKER, backup_name, remove_if_ours};
use crate::generated::api::enchantments::{self, Enchantments, TYPE1_20_5};
use crate::item::components::{CUSTOM_DATA, ENCHANTMENT_GLINT_OVERRIDE, ENCHANTMENTS1_20_5, LORE, STORED_ENCHANTMENTS1_20_5};
use crate::item::shape::Nbt;
use crate::item::{Component, Data, Entries, Item};
use crate::java::{NULL, Tags};
use crate::nbt::{Compound, List, Tag, TagKind};
use crate::text::SerializerVersion;
use crate::text::convert::legacy_to_json_with;
use crate::types::VarInt;
use crate::{Error, Input};

/// More of them come from nobody but somebody who has changed the custom data
const MOST: usize = 256;

fn boolean(value: bool) -> Data {
    Data::Bytes(vec![value.into()])
}

fn read_lore(bytes: &[u8]) -> Result<Vec<Tag>, Error> {
    let mut input = Input::new(bytes, Input::CLIENTBOUND_DEPTH);
    let mut lore = Vec::new();
    for _ in 0..VarInt::get(&mut input)? {
        lore.extend(Nbt::Any.read(&mut input)?);
    }
    Ok(lore)
}

fn write_lore(lore: &[Tag]) -> Result<Data, Error> {
    let mut bytes = Vec::new();
    VarInt::put(&mut bytes, lore.len() as i32);
    lore.iter().try_for_each(|it| it.write(&mut bytes))?;
    Ok(Data::Bytes(bytes))
}

fn custom_data(data: &mut Entries) -> Result<&mut Compound, Error> {
    if data.compound(&CUSTOM_DATA)?.is_none() {
        let mut tag = Compound::new();
        tag.put(MARKER, Tag::Byte(1));
        data.put_compound(&CUSTOM_DATA, tag);
    }
    data.compound(&CUSTOM_DATA)?.ok_or_else(|| NULL.into())
}

/// `rewriteEnchantmentsToClient`. `describe` tells how the line of an enchantment with its level looks.
pub(crate) fn to_client(
    rules: Rules,
    data: &mut Entries,
    key: &'static Component,
    is_stored: bool,
    new_id: impl Fn(i32) -> Result<i32, Error>,
    describe: impl Fn(i32, i32) -> Result<Option<Tag>, Error>,
) -> Result<(), Error> {
    let Some(mut all) = data.value(key, TYPE1_20_5)?.filter(|it| !it.enchantments.is_empty()) else { return Ok(()) };
    let mut updated = Vec::new();
    let mut removed = Vec::new();
    let mut lines = Vec::new();
    for (&id, &level) in all.enchantments.entries()? {
        match new_id(id)? {
            -1 => {
                removed.push(id);
                if let Some(line) = describe(id, level)?.filter(|_| all.show_in_tooltip) {
                    lines.push(line);
                }
            }
            new => updated.push((id, new, level)),
        }
    }
    if !removed.is_empty() {
        let name = backup_name(rules, key.name);
        let custom = custom_data(data)?;
        if !custom.contains(&name) {
            custom.put(name, as_tag(&all)?);
        }
    }
    for id in removed.iter().chain(updated.iter().map(|(id, ..)| id)) {
        all.enchantments.remove(id);
    }
    for (_, new, level) in updated {
        all.enchantments.put(new, level)?;
    }
    data.change_value(key, TYPE1_20_5, &all)?;

    if !removed.is_empty() {
        if !is_stored && all.enchantments.is_empty() {
            // It still shines
            let glint = data.bytes(&ENCHANTMENT_GLINT_OVERRIDE).map(|it| it.first() == Some(&1));
            let (name, value) = glint.map_or(("noglint", true), |it| ("glint", it));
            custom_data(data)?.put(backup_name(rules, name), Tag::Byte(value.into()));
            let ids = data.lookup();
            data.set(&ENCHANTMENT_GLINT_OVERRIDE, boolean(true), ids);
        }
        if all.show_in_tooltip {
            custom_data(data)?.put(backup_name(rules, &format!("show_{}", key.name)), Tag::Byte(1));
        }
    }
    if lines.is_empty() {
        return Ok(());
    }
    if let Some(lore) = data.bytes(&LORE).map(read_lore).transpose()? {
        let name = backup_name(rules, "lore");
        let custom = custom_data(data)?;
        if !custom.contains(&name) {
            // Not a list, as Java's can't have tags of different kinds
            let mut saved = Compound::new();
            for (place, line) in lore.iter().enumerate() {
                saved.put(place.to_string(), line.clone());
            }
            custom.put(name, Tag::Compound(saved));
        }
        lines.extend(lore);
    } else {
        custom_data(data)?.put(backup_name(rules, "nolore"), Tag::Byte(1));
    }
    let ids = data.lookup();
    data.set(&LORE, write_lore(&lines)?, ids);
    Ok(())
}

/// `handleToClient` of a step whose data say which enchantments the client has. The ids stay as they are, `setRewriteIds(false)`.
pub(crate) fn hide_unknown(rules: Rules, item: &mut Item) -> Result<(), Error> {
    let ids = rules.data().enchantments.as_ref().ok_or(NULL)?;
    let names = rules.data().enchantment_names.as_ref();
    let describe = |id: i32, level: i32| {
        // Java writes `null` for one without a name
        let name = names.and_then(|it| it.get(id)).unwrap_or("null");
        let text = legacy_to_json_with(&format!("§7{name}").as_str().into(), &format!("enchantment.level.{level}"))?;
        let text = SerializerVersion::V1_20_3.read_text(&text)?.ok_or(NULL)?;
        SerializerVersion::V1_20_5.to_tag(&text).map(Some)
    };
    for (key, is_stored) in [(&ENCHANTMENTS1_20_5, false), (&STORED_ENCHANTMENTS1_20_5, true)] {
        let new_id = |id| Ok(ids.ids.get(id).map_or(-1, |_| id));
        to_client(rules, &mut item.components, key, is_stored, new_id, describe)?;
    }
    Ok(())
}

fn as_tag(all: &Enchantments) -> Result<Tag, Error> {
    let mut list = List::of(TagKind::Compound);
    for (&id, &level) in all.enchantments.entries()? {
        let mut tag = Compound::new();
        tag.put("id", Tag::Int(id));
        tag.put("lvl", Tag::Int(level));
        crate::java::add(&mut list, Tag::Compound(tag))?;
    }
    Ok(Tag::List(list))
}

/// `handleToServer`
pub(crate) fn to_server(rules: Rules, item: &mut Item) -> Result<(), Error> {
    let data = &mut item.components;
    if !data.has(&CUSTOM_DATA) {
        return Ok(());
    }
    restore(rules, data, &ENCHANTMENTS1_20_5)?;
    restore(rules, data, &STORED_ENCHANTMENTS1_20_5)?;
    remove_if_ours(data)
}

/// `rewriteEnchantmentsToServer`
fn restore(rules: Rules, data: &mut Entries, key: &'static Component) -> Result<(), Error> {
    let ids = data.lookup();
    let Some(custom) = data.compound(&CUSTOM_DATA)? else { return Ok(()) };
    let name = backup_name(rules, key.name);
    let is_ours = custom.list_of(&name, TagKind::Compound).is_some();
    let Some(Tag::List(saved)) = is_ours.then(|| custom.remove(&name)).flatten() else { return Ok(()) };
    let mut take = |name: &str| custom.remove(&backup_name(rules, name));

    let glint = take("glint");
    let had_no_glint = !matches!(glint, Some(Tag::Byte(_))) && take("noglint").is_some();
    let lore = match custom.get(&backup_name(rules, "lore")) {
        Some(Tag::Compound(_)) => custom.remove(&backup_name(rules, "lore")),
        _ => None,
    };
    let had_no_lore = lore.is_none() && custom.remove(&backup_name(rules, "nolore")).is_some();
    let is_shown = custom.remove(&backup_name(rules, &format!("show_{}", key.name))).is_some();

    if let Some(Tag::Byte(glint)) = glint {
        data.set(&ENCHANTMENT_GLINT_OVERRIDE, boolean(glint != 0), ids);
    } else if had_no_glint {
        data.remove(&ENCHANTMENT_GLINT_OVERRIDE);
    }
    if let Some(Tag::Compound(lore)) = lore {
        let lore = lore.into_entries().map(|it| it.1).collect::<Vec<_>>();
        data.set(&LORE, write_lore(&lore)?, ids);
    } else if had_no_lore {
        data.remove(&LORE);
    }
    let mut all = enchantments::new_2(is_shown)?;
    for tag in saved.tags().iter().take(MOST).filter_map(Tag::as_compound) {
        all.enchantments.put(tag.int("id"), tag.int("lvl"))?;
    }
    data.put_value(key, TYPE1_20_5, &all)
}
