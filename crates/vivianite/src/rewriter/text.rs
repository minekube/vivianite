//! Texts, which can show items and entities and ask for a dialog
// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/rewriter/text/ComponentRewriterBase.java
// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/rewriter/text/NBTComponentRewriter.java
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/api/rewriters/text/NBTComponentRewriter.java
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/api/data/TranslatableMappings.java

use super::nbt::{self, MISSING};
use super::{Rules, changes, full_name, registry};
use crate::data::Mapped;
use crate::nbt::{Compound, List, Tag, TagKind};
use crate::types::{TRUSTED_OPTIONAL_TAG, TRUSTED_TAG};
use crate::{Error, Wrapper};

/// `processTag`. A tag can't be nested deeper than it was read.
pub(crate) fn process(rules: Rules, tag: Option<&mut Tag>) -> Result<(), Error> {
    match tag {
        Some(Tag::List(list)) => process_list(rules, list),
        Some(Tag::Compound(tag)) => process_compound(rules, tag),
        _ => Ok(()),
    }
}

fn process_list(rules: Rules, list: &mut List) -> Result<(), Error> {
    list.iter_mut().try_for_each(|it| process(rules, Some(it)))
}

fn process_compound(rules: Rules, tag: &mut Compound) -> Result<(), Error> {
    if let Some(Tag::String(translate)) = tag.get_mut("translate") {
        if let Some(new) = rules.translations().and_then(|it| it.get(&translate.to_utf8())) {
            *translate = new.into();
        }
        if let Some(Tag::List(with)) = tag.get_mut("with") {
            process_list(rules, with)?;
        }
    }
    if let Some(Tag::List(extra)) = tag.get_mut("extra") {
        process_list(rules, extra)?;
    }
    if let Some(event) = nbt::compound(tag, "hover_event") {
        handle_hover_event(rules, event)?;
    }
    if let Some(event) = nbt::compound(tag, "click_event")
        && nbt::text(event, "action").as_deref() == Some("show_dialog")
        && let Some(dialog) = nbt::compound(event, "dialog")
    {
        registry::update_dialog(rules, dialog)?;
    }
    Ok(())
}

fn handle_hover_event(rules: Rules, event: &mut Compound) -> Result<(), Error> {
    match nbt::text(event, "action").as_deref() {
        Some("show_text") => process(rules, event.get_mut("value")),
        Some("show_entity") => {
            process(rules, event.get_mut("name"))?;
            rename(event.get_mut("id"), &rules.data().entities);
            Ok(())
        }
        Some("show_item") => handle_show_item(rules, event),
        _ => Ok(()),
    }
}

/// Gives a text its new name, if there is one. `false` if there is none.
pub(super) fn rename(tag: Option<&mut Tag>, registry: &Option<Mapped>) -> bool {
    let Some(Tag::String(text)) = tag else { return true };
    let new = registry.as_ref().and_then(|it| it.new_name(&text.to_utf8()));
    if let Some(new) = new {
        *text = full_name(new).into();
    }
    new.is_some()
}

/// An item as a tag
pub(crate) fn handle_show_item(rules: Rules, item: &mut Compound) -> Result<(), Error> {
    let data = rules.data();
    let id = item.get_mut("id").filter(|it| it.as_text().is_some()).ok_or(MISSING)?;
    rename(Some(id), &data.items);
    let id = id.as_text().map(|it| it.to_utf8().into_owned()).unwrap_or_default();
    let Some(components) = nbt::compound(item, "components") else { return Ok(()) };

    process(rules, nbt::find(components, "item_name"))?;
    process(rules, nbt::find(components, "custom_name"))?;
    if let Some(lore) = nbt::find_list(components, "lore") {
        process_list(rules, lore)?;
    }
    if let Some(book) = nbt::find_compound(components, "written_book_content") {
        for page in nbt::compounds(book, "pages").into_iter().flatten() {
            process(rules, page.get_mut("raw"))?;
            process(rules, page.get_mut("filtered"))?;
        }
    }
    if changes(&data.attributes)
        && let Some(modifiers) = nbt::find_compounds(components, "attribute_modifiers")
    {
        modifiers.retain_mut(|it| rename(it.as_compound_mut().and_then(|it| it.get_mut("type")), &data.attributes));
    }
    if let Some(container) = nbt::find_compounds(components, "container") {
        for slot in container.iter_mut().filter_map(Tag::as_compound_mut) {
            handle_show_item(rules, nbt::compound(slot, "item").ok_or(MISSING)?)?;
        }
    }
    for key in ["bundle_contents", "charged_projectiles"] {
        for item in nbt::find_compounds(components, key).into_iter().flat_map(List::iter_mut).filter_map(Tag::as_compound_mut) {
            handle_show_item(rules, item)?;
        }
    }
    for key in ["use_remainder", "sulfur_cube_content"] {
        if let Some(item) = nbt::find_compound(components, key) {
            handle_show_item(rules, item)?;
        }
    }
    handle_identifiers(rules, components);
    for key in REMOVED {
        remove_component(components, key);
    }
    rules.handle_show_item(&id, components);
    Ok(())
}

/// They have a lot that would have to be changed
const REMOVED: [&str; 9] = [
    "lock",
    "debug_stick_state",
    "equippable",
    "consumable",
    "blocks_attacks",
    "break_sound",
    "note_block_sound",
    "tool",
    "block_transformer",
];

/// Only the first one of these that is there. With a `!` the item doesn't have what it would have without it.
pub(crate) fn remove_component(components: &mut Compound, key: &str) {
    if !nbt::remove(components, key) && components.remove(&format!("!minecraft:{key}")).is_none() {
        components.remove(&format!("!{key}"));
    }
}

fn handle_identifiers(rules: Rules, components: &mut Compound) {
    let data = rules.data();
    if changes(&data.sounds) {
        for key in ["jukebox_playable", "instrument"] {
            let sound = nbt::find(components, key).and_then(Tag::as_compound_mut).and_then(|it| it.get_mut("sound_event"));
            match sound {
                Some(Tag::Compound(sound)) => rename(sound.get_mut("sound_id"), &data.sounds),
                sound => rename(sound, &data.sounds),
            };
        }
    }
    for (key, registry) in [("entity_data", &data.entities), ("block_entity_data", &data.block_entities)] {
        if changes(registry)
            && let Some(tag) = nbt::find_compound(components, key)
        {
            rename(tag.get_mut("id"), registry);
        }
    }
    if changes(&data.data_components)
        && let Some(display) = nbt::find_compound(components, "tooltip_display")
        && let Some(hidden) = nbt::list_of(display, "hidden_components", TagKind::String)
    {
        hidden.retain_mut(|it| rename(Some(it), &data.data_components));
    }
}

/// `passthroughAndProcess`
pub(crate) fn passthrough(rules: Rules, wrapper: &mut Wrapper<'_>) -> Result<(), Error> {
    process(rules, wrapper.passthrough(TRUSTED_TAG)?.as_mut())
}

/// `passthroughAndProcessOptional`
pub(crate) fn passthrough_optional(rules: Rules, wrapper: &mut Wrapper<'_>) -> Result<(), Error> {
    process(rules, wrapper.passthrough(TRUSTED_OPTIONAL_TAG)?.as_mut())
}
