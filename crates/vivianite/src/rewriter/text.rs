//! Texts, which can show items and entities and ask for a dialog
// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/rewriter/text/ComponentRewriterBase.java
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/rewriter/text/NBTComponentRewriter.java
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/api/rewriters/text/NBTComponentRewriter.java
// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/rewriter/text/JsonNBTComponentRewriter.java
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/api/rewriters/text/JsonNBTComponentRewriter.java
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/api/data/TranslatableMappings.java

use super::nbt::{self, MISSING};
use super::{Rules, changes, full_name, registry};
use crate::data::Mapped;
use crate::item::components::{MOB_EFFECTS, POTIONS};
use crate::item::shape::Enum;
use crate::json::{Json, Object};
use crate::key::strip_minecraft_namespace;
use crate::nbt::{Compound, List, Tag, TagKind, Text};
use crate::text::{SerializerVersion, WRONG_SYNTAX};
use crate::types::{COMPONENT, TRUSTED_OPTIONAL_TAG, TRUSTED_TAG};
use crate::{Context, Error, ErrorKind, ProtocolVersion, Wrapper};
use std::borrow::Cow;

/// How texts are written before 1.21.5, `JsonNBTComponentRewriter`: an event has its `contents`, and the texts in an item are JSON in a
/// string. A few steps change how that is written. Without a version they leave alone what needs one.
#[derive(Debug, Clone, Copy)]
pub(crate) struct OldTexts {
    pub(crate) input: Option<SerializerVersion>,
    pub(crate) output: Option<SerializerVersion>,
}

fn hover_event_key(rules: Rules) -> &'static str {
    if rules.old_texts().is_some() { "hoverEvent" } else { "hover_event" }
}

/// `processTag`. A tag can't be nested deeper than it was read.
pub(crate) fn process(rules: Rules, context: &mut Context<'_>, tag: Option<&mut Tag>) -> Result<(), Error> {
    if !rules.has_texts() {
        return Ok(());
    }
    match tag {
        Some(Tag::List(list)) => process_list(rules, context, list),
        Some(Tag::Compound(tag)) => rules.handle_text(rules, context, tag),
        _ => Ok(()),
    }
}

fn process_list(rules: Rules, context: &mut Context<'_>, list: &mut List) -> Result<(), Error> {
    list.iter_mut().try_for_each(|it| process(rules, context, Some(it)))
}

/// `processCompoundTag`
pub(crate) fn process_compound(rules: Rules, context: &mut Context<'_>, tag: &mut Compound) -> Result<(), Error> {
    if let Some(Tag::String(translate)) = tag.get_mut("translate") {
        rules.handle_translate(rules, context, translate)?;
        if let Some(Tag::List(with)) = tag.get_mut("with") {
            process_list(rules, context, with)?;
        }
    }
    if let Some(Tag::List(extra)) = tag.get_mut("extra") {
        process_list(rules, context, extra)?;
    }
    if let Some(event) = nbt::compound(tag, hover_event_key(rules)) {
        rules.handle_hover_event(rules, context, event)?;
    }
    if rules.old_texts().is_none()
        && let Some(event) = nbt::compound(tag, "click_event")
    {
        rules.handle_click_event(rules, context, event)?;
    }
    Ok(())
}

/// `TranslatableRewriter.mappedTranslationKey`
pub(crate) fn mapped_key(rules: Rules, key: &str) -> Option<&'static str> {
    rules.translations()?.get(key)
}

pub(crate) fn handle_translate(rules: Rules, key: &mut Text) -> Result<(), Error> {
    if let Some(new) = rules.mapped_translation(&key.to_utf8())? {
        *key = new.into();
    }
    Ok(())
}

pub(crate) fn handle_click_event(rules: Rules, context: &mut Context<'_>, event: &mut Compound) -> Result<(), Error> {
    if nbt::text(event, "action").as_deref() == Some("show_dialog")
        && let Some(dialog) = nbt::compound(event, "dialog")
    {
        registry::update_dialog(rules, context, dialog)?;
    }
    Ok(())
}

/// `handleNestedComponent`: a text in an item, which old versions write as JSON into a string
fn process_nested(rules: Rules, context: &mut Context<'_>, tag: Option<&mut Tag>) -> Result<(), Error> {
    let Some(old) = rules.old_texts() else { return process(rules, context, tag) };
    let Some(Tag::String(text)) = tag else { return Ok(()) };
    let (Some(input), Some(output)) = (old.input, old.output) else { return Err(MISSING.into()) };
    let mut tag = input.to_tag(&input.read_text(text)?.ok_or(MISSING)?)?;
    context.in_text(|context| process(rules, context, Some(&mut tag)))?;
    *text = output.to_text(&output.read_tag(&tag)?)?;
    Ok(())
}

/// What an event has in its `value` in very old versions, `ComponentUtil.deserializeShowItem`
fn legacy_value(event: &mut Compound, old: OldTexts) -> Result<Option<(Compound, SerializerVersion)>, Error> {
    let Some(input) = old.input else { return Ok(None) };
    let Some(value) = event.remove("value") else { return Ok(None) };
    match input.read_snbt(&input.read_tag(&value)?.plain_text(None)?)? {
        Tag::Compound(tag) => Ok(Some((tag, old.output.ok_or(MISSING)?))),
        _ => Err(ErrorKind::Malformed("an event of a text").into()),
    }
}

fn move_text(from: &mut Compound, to: &mut Compound, name: &str) -> Result<(), Error> {
    let text = from.remove(name).filter(|it| it.as_text().is_some()).ok_or(MISSING)?;
    to.put(name, text);
    Ok(())
}

/// `convertLegacyEntityContents`
pub(crate) fn convert_legacy_entity(rules: Rules, event: &mut Compound) -> Result<(), Error> {
    let Some(old) = rules.old_texts() else { return Ok(()) };
    let Some((mut tag, output)) = legacy_value(event, old)? else { return Ok(()) };
    let mut contents = Compound::new();
    move_text(&mut tag, &mut contents, "type")?;
    move_text(&mut tag, &mut contents, "id")?;
    let name = tag.get("name").and_then(Tag::as_text).ok_or(MISSING)?;
    contents.put("name", output.to_tag(&output.read_text(name)?.ok_or(MISSING)?)?);
    event.put("contents", Tag::Compound(contents));
    Ok(())
}

/// `convertLegacyItemContents`
pub(crate) fn convert_legacy_item(rules: Rules, event: &mut Compound) -> Result<(), Error> {
    let Some(old) = rules.old_texts() else { return Ok(()) };
    let Some((mut tag, output)) = legacy_value(event, old)? else { return Ok(()) };
    let mut contents = Compound::new();
    move_text(&mut tag, &mut contents, "id")?;
    contents.put("count", tag.remove("count").filter(|it| matches!(it, Tag::Int(_))).ok_or(MISSING)?);
    if let Some(of_item @ Tag::Compound(_)) = tag.get("tag") {
        contents.put("tag", Tag::String(output.to_snbt(of_item)?));
    }
    event.put("contents", Tag::Compound(contents));
    Ok(())
}

fn handle_old_hover_event(rules: Rules, context: &mut Context<'_>, event: &mut Compound) -> Result<(), Error> {
    match nbt::text(event, "action").as_deref() {
        Some("show_text") => {
            let key = if event.contains("value") { "value" } else { "contents" };
            process(rules, context, event.get_mut(key))
        }
        Some("show_entity") => {
            convert_legacy_entity(rules, event)?;
            let Some(contents) = nbt::compound(event, "contents") else { return Ok(()) };
            process(rules, context, contents.get_mut("name"))?;
            // `mappedEntityIdentifier`
            if changes(&rules.data().entities) {
                rename(contents.get_mut("type"), &rules.data().entities);
            }
            Ok(())
        }
        Some("show_item") => {
            convert_legacy_item(rules, event)?;
            // The step from 1.21.5 leaves the id beside the contents too, as one object that is in two places
            let outside = event.get("id").filter(|_| context.route().server() >= ProtocolVersion::V1_21_5).cloned();
            let Some(contents) = nbt::compound(event, "contents") else { return Ok(()) };
            let is_same = outside.is_some() && contents.get("id") == outside.as_ref();
            handle_show_item(rules, context, contents)?;
            if let Some(id) = contents.get("id").filter(|_| is_same).cloned() {
                event.put("id", id);
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

pub(crate) fn handle_hover_event(rules: Rules, context: &mut Context<'_>, event: &mut Compound) -> Result<(), Error> {
    if rules.old_texts().is_some() {
        return handle_old_hover_event(rules, context, event);
    }
    match nbt::text(event, "action").as_deref() {
        Some("show_text") => process(rules, context, event.get_mut("value")),
        Some("show_entity") => {
            process(rules, context, event.get_mut("name"))?;
            // `mappedEntityIdentifier`
            if changes(&rules.data().entities) {
                rename(event.get_mut("id"), &rules.data().entities);
            }
            Ok(())
        }
        Some("show_item") => handle_show_item(rules, context, event),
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
pub(crate) fn handle_show_item(rules: Rules, context: &mut Context<'_>, item: &mut Compound) -> Result<(), Error> {
    if !rules.has_texts() {
        return Ok(());
    }
    let mut components = nbt::compound(item, "components").map(std::mem::take);
    let result = rules.handle_show_item(rules, context, item, components.as_mut());
    if result.is_ok()
        && let Some(components) = &mut components
    {
        remove_unmapped_components(rules, components);
    }
    // It stays in the place that it had
    if let (Some(components), Some(place)) = (components, nbt::compound(item, "components")) {
        *place = components;
    }
    result
}

/// `removeUnmappedDataComponents`. What a step has already added in the way of the client stays.
fn remove_unmapped_components(rules: Rules, components: &mut Compound) {
    let Some(registry) = rules.data().data_components.as_ref().filter(|it| !it.is_full_identity()) else { return };
    components.retain(|name, _| {
        let name = name.to_utf8();
        let name = name.strip_prefix('!').unwrap_or(&name);
        registry.id(name).is_none() || registry.new_name(name).is_some()
    });
}

pub(crate) fn handle_book(rules: Rules, context: &mut Context<'_>, components: &mut Compound) -> Result<(), Error> {
    if rules.old_texts().is_some_and(|it| it.input.is_none()) {
        return Ok(());
    }
    if let Some(book) = nbt::find_compound(components, "written_book_content") {
        for page in nbt::compounds(book, "pages").into_iter().flatten() {
            process_nested(rules, context, page.get_mut("raw"))?;
            process_nested(rules, context, page.get_mut("filtered"))?;
        }
    }
    Ok(())
}

/// What all steps do with one. Its components aren't in it meanwhile.
pub(crate) fn show_item(
    rules: Rules,
    context: &mut Context<'_>,
    item: &mut Compound,
    components: Option<&mut Compound>,
) -> Result<(), Error> {
    let data = rules.data();
    let id = item.get_mut("id").filter(|it| it.as_text().is_some()).ok_or(MISSING)?;
    rename(Some(id), &data.items);
    let Some(components) = components else { return Ok(()) };

    process_nested(rules, context, nbt::find(components, "item_name"))?;
    process_nested(rules, context, nbt::find(components, "custom_name"))?;
    if let Some(lore) = nbt::find_list(components, "lore") {
        lore.iter_mut().try_for_each(|it| process_nested(rules, context, Some(it)))?;
    }
    rules.handle_book(rules, context, components)?;
    for key in ["sign_text_front", "sign_text_back"] {
        if let Some(sign) = nbt::find_compound(components, key) {
            process(rules, context, sign.get_mut("messages"))?;
            process(rules, context, sign.get_mut("filtered_messages"))?;
        }
    }
    if let Some(modifiers) = nbt::find_compounds(components, "attribute_modifiers") {
        for display in modifiers.iter_mut().filter_map(|it| nbt::compound(it.as_compound_mut()?, "display")) {
            process_nested(rules, context, display.get_mut("value"))?;
        }
        if changes(&data.attributes) {
            modifiers.retain_mut(|it| rename(it.as_compound_mut().and_then(|it| it.get_mut("type")), &data.attributes));
        }
    }
    for key in ["can_break", "can_place_on"] {
        handle_block_predicates(rules, components, key);
    }
    handle_effects(rules, components);
    if let Some(container) = nbt::find_compounds(components, "container") {
        for slot in container.iter_mut().filter_map(Tag::as_compound_mut) {
            handle_show_item(rules, context, nbt::compound(slot, "item").ok_or(MISSING)?)?;
        }
    }
    for key in ["bundle_contents", "charged_projectiles"] {
        for item in nbt::find_compounds(components, key).into_iter().flat_map(List::iter_mut).filter_map(Tag::as_compound_mut) {
            handle_show_item(rules, context, item)?;
        }
    }
    for key in ["use_remainder", "sulfur_cube_content"] {
        if let Some(item) = nbt::find_compound(components, key) {
            handle_show_item(rules, context, item)?;
        }
    }
    handle_identifiers(rules, components);
    for key in REMOVED {
        remove_component(components, key);
    }
    Ok(())
}

/// They have a lot that would have to be changed
const REMOVED: [&str; 13] = [
    "lock",
    "debug_stick_state",
    "equippable",
    "consumable",
    "blocks_attacks",
    "break_sound",
    "note_block_sound",
    "tool",
    "block_transformer",
    "repairable",
    "death_protection",
    "kinetic_weapon",
    "piercing_weapon",
];

/// `mapIdentifiers`
fn rename_all(names: &mut List, registry: &Option<Mapped>) {
    names.retain_mut(|it| rename(Some(it), registry));
}

fn handle_block_predicates(rules: Rules, components: &mut Compound, key: &str) {
    let blocks = &rules.data().blocks;
    if !changes(blocks) {
        return;
    }
    if let Some(predicates) = nbt::find_compounds(components, key) {
        predicates.iter_mut().filter_map(Tag::as_compound_mut).for_each(|it| handle_holder_set(it, "blocks", blocks));
    } else if let Some(predicate) = nbt::find_compound(components, key) {
        // One of them, or the list as it was before 1.21.5
        if nbt::list_of(predicate, "predicates", TagKind::Compound).is_none() {
            handle_holder_set(predicate, "blocks", blocks);
        } else if let Some(predicates) = nbt::compounds(predicate, "predicates") {
            predicates.for_each(|it| handle_holder_set(it, "blocks", blocks));
        }
    }
}

/// `handleHolderSet`: the name of a tag, of one thing, or a list of names
fn handle_holder_set(tag: &mut Compound, key: &str, registry: &Option<Mapped>) {
    match tag.get_mut(key) {
        Some(Tag::String(name)) if name.as_bytes().starts_with(b"#") => {}
        Some(name @ Tag::String(_)) => {
            if !rename(Some(name), registry) {
                *name = Tag::List(List::of(TagKind::String));
            }
        }
        _ => {
            if let Some(names) = nbt::list_of(tag, key, TagKind::String) {
                rename_all(names, registry);
            }
        }
    }
}

fn handle_effects(rules: Rules, components: &mut Compound) {
    let data = rules.data();
    let is_potion_gone = |name: &str| is_unmapped(name, &POTIONS, &data.potions);
    let mut is_removed = false;
    match nbt::find(components, "potion_contents") {
        Some(Tag::Compound(contents)) => {
            if nbt::text(contents, "potion").is_some_and(|it| is_potion_gone(&it)) {
                contents.remove("potion");
            }
            remove_effects(rules, nbt::list_of(contents, "custom_effects", TagKind::Compound));
        }
        Some(Tag::String(potion)) => is_removed = is_potion_gone(&potion.to_utf8()),
        _ => {}
    }
    if is_removed {
        remove_component(components, "potion_contents");
    }
    remove_effects(rules, nbt::find_compounds(components, "suspicious_stew_effects"));
}

fn remove_effects(rules: Rules, effects: Option<&mut List>) {
    if let Some(effects) = effects {
        effects.retain_mut(|it| !it.as_compound().and_then(|it| nbt::text(it, "id")).is_some_and(|it| is_effect_unmapped(rules, &it)));
    }
}

/// Whether the client doesn't have an effect, by its name
pub(super) fn is_effect_unmapped(rules: Rules, name: &str) -> bool {
    is_unmapped(name, &MOB_EFFECTS, &rules.data().mob_effects)
}

/// `isUnmapped`: in a registry whose names aren't a part of the data
fn is_unmapped(name: &str, names: &Enum, registry: &Option<Mapped>) -> bool {
    let Some(registry) = registry.as_ref().filter(|it| !it.is_full_identity()) else { return false };
    let name = strip_minecraft_namespace(name);
    let id = names.names.iter().position(|it| *it == name).and_then(|it| i32::try_from(it).ok());
    id.is_some_and(|it| registry.ids.get(it).is_none())
}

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
            && !rename(tag.get_mut("id"), registry)
        {
            remove_component(components, key);
        }
    }
    if changes(&data.data_components)
        && let Some(display) = nbt::find_compound(components, "tooltip_display")
        && let Some(hidden) = nbt::list_of(display, "hidden_components", TagKind::String)
    {
        rename_all(hidden, &data.data_components);
    }
}

/// `passthroughAndProcess`
pub(crate) fn passthrough(rules: Rules, wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    if rules.has_json_texts() {
        return passthrough_json(rules, wrapper, context);
    }
    process(rules, context, wrapper.passthrough(TRUSTED_TAG)?.as_mut())
}

/// `passthroughAndProcessOptional`
pub(crate) fn passthrough_optional(rules: Rules, wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    process(rules, context, wrapper.passthrough(TRUSTED_OPTIONAL_TAG)?.as_mut())
}

/// `processText` of whoever changes the texts of a step, if anybody does
pub(crate) fn process_text(rules: Rules, context: &mut Context<'_>, json: Option<&mut Json>) -> Result<(), Error> {
    if rules.has_texts() { process_json(rules, context, json) } else { Ok(()) }
}

/// `processText`. JSON can't be nested deeper than it was read.
pub(crate) fn process_json(rules: Rules, context: &mut Context<'_>, json: Option<&mut Json>) -> Result<(), Error> {
    match json {
        Some(Json::Array(all)) => all.iter_mut().try_for_each(|it| process_json(rules, context, Some(it))),
        Some(Json::Object(object)) => {
            process_json_object(rules, context, object)?;
            rules.own_json(object)
        }
        _ => Ok(()),
    }
}

/// `processText` of a string. One that isn't JSON is the text itself.
pub(crate) fn process_json_text(rules: Rules, context: &mut Context<'_>, text: &str) -> Result<Json, Error> {
    let mut json = match Json::parse(text) {
        Err(error) if crate::java::is_caught(&error, true) => return Ok(Json::Text(text.into())),
        result => result?,
    };
    match process_json(rules, context, Some(&mut json)) {
        Err(error) if *error.kind() == WRONG_SYNTAX => Ok(Json::Text(text.into())),
        result => result.map(|()| json),
    }
}

/// `handleTranslate` of a text that is JSON
pub(crate) fn handle_translate_json(rules: Rules, object: &mut Object, key: &str) -> Result<(), Error> {
    if let Some(new) = rules.mapped_translation(key)? {
        object.put("translate", Json::Text(new.into()));
    }
    Ok(())
}

fn process_json_object(rules: Rules, context: &mut Context<'_>, object: &mut Object) -> Result<(), Error> {
    let mut all = |json: Option<&mut Json>| if let Some(Json::Array(_)) = json { process_json(rules, context, json) } else { Ok(()) };
    if let Some(key) = object.get("translate").and_then(Json::as_text).map(Cow::into_owned) {
        rules.handle_translate_json(rules, object, &key)?;
        all(object.get_mut("with"))?;
    }
    all(object.get_mut("extra"))?;
    match object.get_mut(hover_event_key(rules)) {
        Some(Json::Object(event)) if rules.old_texts().is_some() => handle_old_json_hover_event(rules, context, event),
        Some(Json::Object(event)) => handle_json_hover_event(rules, context, event),
        _ => Ok(()),
    }
}

fn handle_old_json_hover_event(rules: Rules, context: &mut Context<'_>, event: &mut Object) -> Result<(), Error> {
    rules.before_json_hover_event(event)?;
    let action = match event.get("action") {
        Some(Json::Text(action)) => action.to_utf8().into_owned(),
        Some(Json::Bool(_) | Json::Number(_)) => return Ok(()),
        _ => return Err(MISSING.into()),
    };
    match action.as_str() {
        "show_text" => {
            let key = if event.get("value").is_some() { "value" } else { "contents" };
            process_json(rules, context, event.get_mut(key))?;
        }
        "show_entity" => {
            if let Some(Json::Object(contents)) = event.get_mut("contents") {
                process_json(rules, context, contents.get_mut("name"))?;
            }
        }
        _ => {}
    }
    rules.own_json_hover_event(context, event)
}

fn handle_json_hover_event(rules: Rules, context: &mut Context<'_>, event: &mut Object) -> Result<(), Error> {
    let Some(action) = event.get_mut("action").and_then(|it| it.as_text().map(|it| it.into_owned())) else { return Ok(()) };
    match action.as_str() {
        "show_text" => process_json(rules, context, event.get_mut("value"))?,
        "show_entity" => {
            process_json(rules, context, event.get_mut("name"))?;
            // `mappedEntityIdentifier`
            if changes(&rules.data().entities) {
                rename_json(event, &rules.data().entities);
            }
            // Java writes the name even if it stays the same, and then it is a text
            if let Some(id @ (Json::Bool(_) | Json::Number(_))) = event.get_mut("id")
                && let Some(text) = id.as_text()
            {
                *id = Json::Text(text.as_ref().into());
            }
        }
        "show_item" => {
            rename_json(event, &rules.data().items);
            event.remove("components");
        }
        _ => {}
    }
    Ok(())
}

fn rename_json(event: &mut Object, registry: &Option<Mapped>) {
    if let Some(id) = event.get_mut("id")
        && let Some(new) = id.as_text().and_then(|it| registry.as_ref()?.new_name(&it))
    {
        *id = Json::Text(full_name(new).into());
    }
}

/// In a login texts are JSON in every version
pub(crate) fn passthrough_json(rules: Rules, wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    process_json(rules, context, Some(wrapper.passthrough(COMPONENT)?))
}

/// What Java can't cast
pub(crate) const WRONG_JSON: ErrorKind = ErrorKind::Malformed("JSON of another kind");

/// `getAsJsonObject`
pub(crate) fn as_object(json: &Json) -> Result<&Object, Error> {
    if let Json::Object(it) = json { Ok(it) } else { Err(WRONG_JSON.into()) }
}

/// `getAsJsonArray`
pub(crate) fn as_array(json: &Json) -> Result<&[Json], Error> {
    if let Json::Array(it) = json { Ok(it) } else { Err(WRONG_JSON.into()) }
}

/// `getAsJsonPrimitive`
pub(crate) fn as_primitive(json: &Json) -> Result<&Json, Error> {
    if matches!(json, Json::Null | Json::Array(_) | Json::Object(_)) { Err(WRONG_JSON.into()) } else { Ok(json) }
}

/// `getAsString`: an array with one value is that value
pub(crate) fn text_of(mut json: &Json) -> Result<Cow<'_, str>, Error> {
    while let Json::Array(all) = json
        && let [only] = all.as_slice()
    {
        json = only;
    }
    json.as_text().ok_or_else(|| WRONG_JSON.into())
}

/// The levels of a component with enchantments, which may also stand in the component itself
pub(crate) fn retain_enchantments(enchantments: Option<&mut Compound>, keep: impl FnMut(&Text, &Tag) -> bool) {
    let Some(enchantments) = enchantments else { return };
    match nbt::compound(enchantments, "levels") {
        Some(levels) => levels.retain(keep),
        None => enchantments.retain(keep),
    }
}
