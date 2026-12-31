//! Enchantments in the tags of items, up to 1.20.3, that the client doesn't know: they are shown as lines of text
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/api/rewriters/EnchantmentRewriter.java

use super::Rules;
use super::item::backup_name;
use super::tagged_item::save;
use crate::Error;
use crate::item::Item;
use crate::java::{NULL, Tags, tag_to_int};
use crate::key::strip_minecraft_namespace;
use crate::nbt::{Compound, List, Tag, TagKind, Text};
use crate::text::convert;

/// What a step has told with `registerEnchantment`
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Unknown {
    pub names: &'static [(&'static str, &'static str)],
    /// Whether the lines of an item are JSON for the client
    pub is_json: bool,
}

const ENCHANTMENTS: &str = "Enchantments";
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

pub(crate) fn to_server(rules: Rules, item: &mut Item) {
    let Some(tag) = &mut item.tag else { return };
    for key in [ENCHANTMENTS, STORED] {
        // The lines are restored with everything else that is shown
        if let Some(original @ Tag::List(_)) = tag.remove(&backup_name(rules, key)) {
            tag.put(key, original);
        }
    }
}

fn hide(rules: Rules, tag: &mut Compound, key: &str) -> Result<(), Error> {
    let unknown = rules.old_enchantments();
    let line_of = |enchantment: &Tag| -> Result<Option<Tag>, Error> {
        let Some(enchantment) = enchantment.as_compound() else { return Ok(None) };
        let Some(id) = enchantment.text("id") else { return Ok(None) };
        let id = strip_minecraft_namespace(&id);
        let Some((_, name)) = unknown.names.iter().find(|it| it.0 == id) else { return Ok(None) };
        let level = enchantment.number_tag("lvl").map_or(1, tag_to_int);
        let line = if unknown.is_json {
            convert::legacy_to_json_with(&Text::from(*name), &level_key(level))?
        } else {
            format!("{name} {}", roman_number(level)).into()
        };
        Ok(Some(Tag::String(line)))
    };
    let enchantments = tag.list_of(key, TagKind::Compound).ok_or(NULL)?;
    let lines = enchantments.tags().iter().map(line_of).collect::<Result<Vec<_>, _>>()?;
    if lines.iter().all(Option::is_none) {
        return Ok(());
    }
    let original = Tag::List(enchantments.clone());
    save(rules, tag, key, original);
    let enchantments = tag.list_of_mut(key, TagKind::Compound).ok_or(NULL)?;
    let mut is_hidden = lines.iter().map(Option::is_some);
    enchantments.retain_mut(|_| is_hidden.next() != Some(true));
    // So that the item still glows
    if key == ENCHANTMENTS && enchantments.tags().is_empty() {
        let mut nothing = Compound::new();
        nothing.put("id", Tag::String("".into()));
        nothing.put("lvl", Tag::Short(0));
        enchantments.push(Tag::Compound(nothing)).map_err(|_| NULL)?;
    }

    if tag.compound("display").is_none() {
        tag.put("display", Tag::Compound(Compound::new()));
    }
    let display = tag.compound_mut("display").ok_or(NULL)?;
    match display.list_of("Lore", TagKind::String).cloned() {
        Some(original) => save(rules, display, "Lore", Tag::List(original)),
        None => {
            display.put("Lore", Tag::List(List::of(TagKind::String)));
        }
    }
    let lore = display.list_of_mut("Lore", TagKind::String).ok_or(NULL)?;
    let below = std::mem::replace(lore, List::of(TagKind::String));
    for line in lines.into_iter().flatten().chain(below.into_tags()) {
        lore.push(line).map_err(|_| NULL)?;
    }
    Ok(())
}

fn level_key(level: i32) -> String {
    format!("enchantment.level.{level}")
}

pub(crate) fn roman_number(number: i32) -> String {
    let known = match number {
        1 => "I",
        2 => "II",
        3 => "III",
        4 => "IV",
        5 => "V",
        6 => "VI",
        7 => "VII",
        8 => "VIII",
        9 => "IX",
        10 => "X",
        _ => return level_key(number),
    };
    known.into()
}
