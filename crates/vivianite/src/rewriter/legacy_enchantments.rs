//! Enchantments with numbers, up to 1.12.2, that the client doesn't know: they are shown as lines of text
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/api/rewriters/LegacyEnchantmentRewriter.java

use super::Rules;
use super::item::backup_name;
use super::old_enchantments::roman_number;
use crate::Error;
use crate::item::Item;
use crate::java::{NULL, Tags, tag_to_int};
use crate::nbt::{Compound, List, Tag, TagKind};

/// What a step has told with `registerEnchantment`
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Unknown {
    pub names: &'static [(i16, &'static str)],
    /// Those that have no level
    pub without_level: &'static [i16],
    /// Whether an item without any other one gets one that is nothing, so that it still glows
    pub keeps_glowing: bool,
}

const ENCHANTMENTS: &str = "ench";
const STORED: &str = "StoredEnchantments";

pub(crate) fn to_client(rules: Rules, item: &mut Item) -> Result<(), Error> {
    let Some(tag) = &mut item.tag else { return Ok(()) };
    for key in [ENCHANTMENTS, STORED] {
        if tag.list(key).is_some() {
            hide(rules, tag, key)?;
        }
    }
    Ok(())
}

pub(crate) fn to_server(rules: Rules, item: &mut Item) -> Result<(), Error> {
    let Some(tag) = &mut item.tag else { return Ok(()) };
    for key in [ENCHANTMENTS, STORED] {
        if tag.list_of(&backup_name(rules, key), TagKind::Compound).is_some() {
            restore(rules, tag, key)?;
        }
    }
    Ok(())
}

fn short(tag: &Compound, key: &str) -> Option<i16> {
    tag.number_tag(key).map(|it| tag_to_int(it) as i16)
}

fn push(list: &mut List, tag: Tag) -> Result<(), Error> {
    list.push(tag).map_err(|_| NULL.into())
}

fn hide(rules: Rules, tag: &mut Compound, key: &str) -> Result<(), Error> {
    let unknown = rules.legacy_enchantments();
    let enchantments = tag.list_of_mut(key, TagKind::Compound).ok_or(NULL)?;
    let mut hidden = List::of(TagKind::Compound);
    let mut lore = Vec::new();
    for enchantment in std::mem::replace(enchantments, List::of(TagKind::Compound)).into_tags() {
        let it = enchantment.as_compound().ok_or(NULL)?;
        let name_of = |id: i16| unknown.names.iter().find(|it| it.0 == id).map(|it| (id, it.1));
        let Some((id, name)) = short(it, "id").and_then(name_of) else {
            push(enchantments, enchantment)?;
            continue;
        };
        let level = short(it, "lvl").unwrap_or(1);
        let is_alone = unknown.without_level.contains(&id);
        let line = if is_alone { String::from(name) } else { format!("{name} {}", roman_number(level.into())) };
        lore.push(Tag::String(line.into()));
        push(&mut hidden, enchantment)?;
    }
    if lore.is_empty() {
        return Ok(());
    }
    if unknown.keeps_glowing && key == ENCHANTMENTS && enchantments.tags().is_empty() {
        let mut nothing = Compound::new();
        nothing.put("id", Tag::Short(0));
        nothing.put("lvl", Tag::Short(0));
        push(enchantments, Tag::Compound(nothing))?;
        tag.put(backup_name(rules, "dummyEnchant"), Tag::Byte(0));
        let flags = tag.number_tag("HideFlags").map(|it| tag_to_int(it) as i8);
        if let Some(flags) = flags {
            tag.put(backup_name(rules, "oldHideFlags"), Tag::Int(flags.into()));
        }
        tag.put("HideFlags", Tag::Int(i32::from(flags.unwrap_or(0)) | 1));
    }
    tag.put(backup_name(rules, key), Tag::List(hidden));
    if tag.compound("display").is_none() {
        tag.put("display", Tag::Compound(Compound::new()));
    }
    let display = tag.compound_mut("display").ok_or(NULL)?;
    if display.list_of("Lore", TagKind::String).is_none() {
        display.put("Lore", Tag::List(List::of(TagKind::String)));
    }
    let shown = display.list_of_mut("Lore", TagKind::String).ok_or(NULL)?;
    let below = std::mem::replace(shown, List::of(TagKind::String));
    lore.into_iter().chain(below.into_tags()).try_for_each(|it| push(shown, it))
}

fn restore(rules: Rules, tag: &mut Compound, key: &str) -> Result<(), Error> {
    let mut enchantments = tag.list_of(key, TagKind::Compound).cloned().unwrap_or_else(|| List::of(TagKind::Compound));
    if key == ENCHANTMENTS && tag.remove(&backup_name(rules, "dummyEnchant")).is_some() {
        let is_nothing = |it: &Compound| short(it, "id").unwrap_or(0) == 0 && short(it, "lvl").unwrap_or(0) == 0;
        enchantments.retain_mut(|it| !it.as_compound().is_some_and(is_nothing));
        if let Some(Tag::Int(flags)) = tag.remove(&backup_name(rules, "oldHideFlags")) {
            tag.put("HideFlags", Tag::Int((flags as i8).into()));
        } else {
            tag.remove("HideFlags");
        }
    }
    let Some(Tag::List(hidden)) = tag.remove(&backup_name(rules, key)) else { return Err(NULL.into()) };
    let lines = hidden.tags().len();
    for enchantment in hidden.into_tags() {
        push(&mut enchantments, enchantment)?;
    }
    if let Some(display) = tag.compound_mut("display")
        && let Some(lore) = display.list_of_mut("Lore", TagKind::String)
    {
        // One after the other goes the first line that is equal to the first one, which is the first one
        let mut place = 0;
        lore.retain_mut(|_| {
            place += 1;
            place > lines
        });
        if lore.tags().is_empty() {
            display.remove("Lore");
            if display.is_empty() {
                tag.remove("display");
            }
        }
    }
    tag.put(key, Tag::List(enchantments));
    Ok(())
}
