//! What steps do with items that still have a tag, up to 1.20.3
// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/rewriter/ItemRewriter.java
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/api/rewriters/BackwardsItemRewriter.java
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/api/rewriters/BackwardsItemRewriterBase.java
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/item/DataItemWithExtras.java
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/api/data/MappedItem.java

use super::item::backup_name;
use super::{Rules, changes_ids, text};
use crate::item::Item;
use crate::item::rewrite::{Rewriting, Role};
use crate::java::{self, NULL, Tags};
use crate::json::Json;
use crate::nbt::{Compound, Tag, TagKind, Text};
use crate::{Context, Error, ProtocolVersion};

/// `DataItemWithExtras`: the texts of an item as they were when the first step of ViaBackwards saw it. Later steps look at the same ones,
/// so what a step before them has changed is lost if they change something, too.
#[derive(Debug, Clone)]
pub(crate) struct ReadTexts {
    name: Option<Json>,
    pub(crate) lore: Option<Vec<Json>>,
}

/// What is no JSON is a text
fn parse(text: &Text) -> Result<Json, Error> {
    match Json::parse_text(text) {
        Err(error) if java::is_caught(&error, true) => Ok(Json::Text(text.clone())),
        result => result,
    }
}

impl ReadTexts {
    fn of(display: &Compound) -> Result<Self, Error> {
        let name = if let Some(Tag::String(name)) = display.get("Name") { Some(parse(name)?) } else { None };
        let lore = display.list_of("Lore", TagKind::String);
        let lore = lore.map(|it| it.tags().iter().filter_map(Tag::as_text).map(parse).collect::<Result<_, _>>()).transpose()?;
        Ok(Self { name, lore })
    }
}

pub(crate) fn to_client(rules: Rules, context: &mut Context<'_>, item: &mut Item) -> Result<(), Error> {
    if item.is_hole() {
        return Ok(());
    }
    if rules.backs_up_items() {
        if rules.has_texts() {
            texts_to_client(rules, context, item)?;
        }
        if to_mapped(rules, context, item)? {
            return Ok(());
        }
    }
    move_id(rules, item, true);
    Ok(())
}

/// For who has the item and doesn't look at what `handleItemToClient` gives back: `DataItemWithExtras` is another object with the same tag, so
/// the id stays the old one
pub(crate) fn to_client_and_forget(rules: Rules, context: &mut Context<'_>, item: &mut Item) -> Result<(), Error> {
    let display = item.tag.as_ref().and_then(|it| it.get("display")).and_then(Tag::as_compound);
    let is_another = rules.backs_up_items() && rules.has_texts() && item.read_texts.is_none() && display.is_some();
    let id = item.id;
    super::item::to_client(rules, context, item, false)?;
    if is_another {
        item.id = id;
        item.read_texts = None;
    }
    Ok(())
}

pub(crate) fn to_server(rules: Rules, _: &mut Context<'_>, item: &mut Item) -> Result<(), Error> {
    if item.is_hole() {
        return Ok(());
    }
    move_id(rules, item, false);
    if rules.backs_up_items()
        && let Some(tag) = &mut item.tag
    {
        if let Some(Tag::Compound(display)) = tag.get_mut("display") {
            restore_display(rules, display);
        }
        if let Some(Tag::Int(id)) = tag.remove(&backup_name(rules, "id")) {
            item.id = id;
        }
    }
    Ok(())
}

fn move_id(rules: Rules, item: &mut Item, to_client: bool) {
    if changes_ids(&rules.data().items) {
        item.id = Rewriting { rules, to_client }.id(Role::Item, item.id).unwrap_or(-1);
    }
}

fn texts_to_client(rules: Rules, context: &mut Context<'_>, item: &mut Item) -> Result<(), Error> {
    let Some(Tag::Compound(display)) = item.tag.as_mut().and_then(|it| it.get_mut("display")) else { return Ok(()) };
    if item.read_texts.is_none() {
        item.read_texts = Some(Box::new(ReadTexts::of(display)?));
    }
    let Some(texts) = &item.read_texts else { return Ok(()) };
    if let Some(name) = &texts.name {
        let mut new = name.clone();
        text::process_text(rules, context, Some(&mut new))?;
        if new != *name {
            let Some(Tag::String(raw)) = display.get("Name") else { return Err(NULL.into()) };
            let raw = Tag::String(raw.clone());
            save(rules, display, "Name", raw);
            display.put("Name", Tag::String(new.to_text()));
        }
    }
    let mut is_changed = false;
    for (index, line) in texts.lore.iter().flatten().enumerate() {
        let mut new = line.clone();
        text::process_text(rules, context, Some(&mut new))?;
        if new == *line {
            continue;
        }
        if !is_changed {
            is_changed = true;
            let raw = Tag::List(display.list_of("Lore", TagKind::String).ok_or(NULL)?.clone());
            save(rules, display, "Lore", raw);
        }
        let raw = display.list_of_mut("Lore", TagKind::String).and_then(|it| it.iter_mut().nth(index)).ok_or(NULL)?;
        *raw = Tag::String(new.to_text());
    }
    Ok(())
}

/// Only the first one that a step had is kept
pub(crate) fn save(rules: Rules, tag: &mut Compound, name: &str, original: Tag) {
    let name = backup_name(rules, name);
    if !tag.contains(&name) {
        tag.put(name, original);
    }
}

/// Whether the client doesn't have the item, so that another one stands for it
fn to_mapped(rules: Rules, context: &Context<'_>, item: &mut Item) -> Result<bool, Error> {
    let data = rules.data();
    let Some(model) = data.custom_models.as_ref().and_then(|it| it.get(item.id)) else { return Ok(false) };
    let name = data.item_name(item.id).ok_or(NULL)?;
    let tag = item.tag.get_or_insert_default();
    tag.put(backup_name(rules, "id"), Tag::Int(item.id));
    item.id = Rewriting { rules, to_client: true }.id(Role::Item, item.id).unwrap_or(-1);
    if !tag.contains("CustomModelData") {
        tag.put("CustomModelData", Tag::Int(model));
    }
    if tag.get("display").and_then(Tag::as_compound).is_none() {
        tag.put("display", Tag::Compound(Compound::new()));
    }
    if let Some(Tag::Compound(display)) = tag.get_mut("display")
        && !display.contains("Name")
    {
        let quoted = |it: String| Json::Text(it.into()).to_text().to_utf8().into_owned();
        let shown = quoted(super::item::mapped_name(rules, name));
        // Packs of resources can translate it where a text can say what it is without them
        let text = if context.route().client() >= ProtocolVersion::V1_19_4 {
            format!("\"translate\":{},\"fallback\":{shown}", quoted(format!("vb.item.{name}")))
        } else {
            format!("\"text\":{shown}")
        };
        display.put("Name", Tag::String(format!("{{\"italic\":false,\"color\":\"white\",{text}}}\n").into()));
        display.put(backup_name(rules, "customName"), Tag::Byte(0));
    }
    Ok(true)
}

/// `restoreDisplayTag`
fn restore_display(rules: Rules, display: &mut Compound) {
    if display.remove(&backup_name(rules, "customName")).is_some() {
        display.remove("Name");
    } else if let Some(name @ Tag::String(_)) = display.remove(&backup_name(rules, "Name")) {
        display.put("Name", name);
    }
    if let Some(lore @ Tag::List(_)) = display.remove(&backup_name(rules, "Lore")) {
        display.put("Lore", lore);
    }
}
