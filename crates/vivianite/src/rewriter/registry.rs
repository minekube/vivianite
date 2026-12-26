//! The registries that a server sends while the client is configured, and dialogs, which are in one of them
// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/rewriter/RegistryDataRewriter.java
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/api/rewriters/BackwardsRegistryRewriter.java

use super::nbt::{self, MISSING, compound, compounds, is_key, list_of};
use super::{Rules, changes, full_name, text};
use crate::data::{Mapped, StepData};
use crate::key::strip_minecraft_namespace;
use crate::nbt::{Compound, List, Tag, TagKind};
use crate::protocol::Registry;
use crate::state::Dimension;
use crate::types::{REGISTRY_ENTRY_ARRAY, RegistryEntry, STRING};
use crate::{Context, Error, ErrorKind, PacketType, Wrapper};

pub(crate) fn register(registry: &mut Registry, rules: Rules, packet: PacketType) {
    registry.register(packet, move |wrapper, context| {
        let name = strip_minecraft_namespace(wrapper.passthrough(STRING)?).to_owned();
        let mut entries = wrapper.read(REGISTRY_ENTRY_ARRAY)?;
        handle(rules, context, &name, &mut entries)?;
        wrapper.write(REGISTRY_ENTRY_ARRAY, entries);
        if rules.removed_registries().contains(&&*name) {
            wrapper.cancel();
        }
        Ok(())
    });
}

fn handle(rules: Rules, context: &mut Context<'_>, name: &str, entries: &mut Vec<RegistryEntry>) -> Result<(), Error> {
    if rules.is_backwards() {
        for tag in entries.iter_mut().filter_map(|it| it.tag.as_mut()) {
            if name.ends_with("_sound_variant") {
                handle_sound_variant(rules, as_compound(tag)?);
            } else if name == "worldgen/biome" {
                handle_biome_sounds(rules, as_compound(tag)?)?;
            }
        }
    }
    context.add_registry(name, entries.iter().map(|it| strip_minecraft_namespace(&it.key)))?;
    for tag in entries.iter_mut().filter_map(|it| it.tag.as_mut()) {
        handle_entry(rules, name, tag)?;
    }
    for tag in entries.iter_mut().filter_map(|it| it.tag.as_mut()) {
        rules.handle_registry_entry(name, tag)?;
    }
    if let Some((_, added)) = rules.added_entries().iter().find(|it| it.0 == name) {
        let is_known = |key: &str| entries.iter().any(|it| strip_minecraft_namespace(&it.key) == strip_minecraft_namespace(key));
        let missing = added().into_iter().filter(|it| !is_known(&it.key)).collect::<Vec<_>>();
        entries.extend(missing);
    }
    match name {
        "worldgen/biome" => context.world().biomes = i32::try_from(entries.len()).unwrap_or(i32::MAX),
        "dimension_type" => context.world().dimensions = dimensions(entries)?,
        _ => {}
    }
    Ok(())
}

/// Java casts and fails
fn as_compound(tag: &mut Tag) -> Result<&mut Compound, Error> {
    tag.as_compound_mut().ok_or_else(|| MISSING.into())
}

fn handle_entry(rules: Rules, name: &str, tag: &mut Tag) -> Result<(), Error> {
    match name {
        "enchantment" => handle_enchantment(rules, as_compound(tag)?),
        "trim_material" => {
            handle_texts(rules, tag, &["description"])?;
            if changes(&rules.data().items) {
                text::rename(as_compound(tag)?.get_mut("ingredient"), &rules.data().items);
            }
            Ok(())
        }
        "jukebox_song" => {
            handle_texts(rules, tag, &["description"])?;
            if rules.is_backwards() {
                handle_sound(rules, Some(as_compound(tag)?), "sound_event");
            }
            Ok(())
        }
        "trim_pattern" | "instrument" => handle_texts(rules, tag, &["description"]),
        "painting_variant" => handle_texts(rules, tag, &["title", "author"]),
        "worldgen/biome" => handle_biome(rules, as_compound(tag)?),
        "worldgen/block_state_provider" => handle_block_state_provider(rules, as_compound(tag)?),
        "dimension_type" => match compound(as_compound(tag)?, "attributes") {
            Some(attributes) => handle_environment(rules, attributes),
            None => Ok(()),
        },
        "timeline" => handle_timeline(rules, as_compound(tag)?),
        "dialog" if rules.data().items.is_some() => update_dialog(rules, as_compound(tag)?),
        _ => Ok(()),
    }
}

fn handle_texts(rules: Rules, tag: &mut Tag, names: &[&str]) -> Result<(), Error> {
    let Some(tag) = tag.as_compound_mut() else { return Ok(()) };
    names.iter().try_for_each(|it| text::process(rules, tag.get_mut(it)))
}

fn dimensions(entries: &[RegistryEntry]) -> Result<Vec<Dimension>, Error> {
    let mut dimensions = Vec::<Dimension>::new();
    for (id, entry) in entries.iter().enumerate() {
        let name = strip_minecraft_namespace(&entry.key);
        let (min_y, height) = match &entry.tag {
            Some(tag) => {
                let number = |name| tag.as_compound().and_then(|it| it.get(name)).and_then(Tag::as_i32).ok_or(MISSING);
                (number("min_y")?, number("height")?)
            }
            None => match name {
                "overworld" | "overworld_caves" => (-64, 384),
                "the_nether" | "the_end" => (0, 256),
                _ => return Err(ErrorKind::Malformed("a dimension that nobody knows").into()),
            },
        };
        let dimension = Dimension { name: name.into(), id: i32::try_from(id).unwrap_or(i32::MAX), min_y, height };
        match dimensions.iter_mut().find(|it| it.name == name) {
            Some(known) => *known = dimension,
            None => dimensions.push(dimension),
        }
    }
    Ok(dimensions)
}

/// Registries that the server hasn't sent although entries are added to them
pub(crate) fn send_missing(rules: Rules, context: &mut Context<'_>, packet: PacketType) -> Result<(), Error> {
    for (name, added) in rules.added_entries() {
        if context.world().registries.get(name).is_none() {
            send(context, packet, name, added())?;
        }
    }
    Ok(())
}

pub(crate) fn send(context: &mut Context<'_>, packet: PacketType, name: &str, entries: Vec<RegistryEntry>) -> Result<(), Error> {
    let mut wrapper = Wrapper::new(packet);
    wrapper.write(STRING, name.into());
    wrapper.write(REGISTRY_ENTRY_ARRAY, entries);
    context.send(wrapper)
}

/// `entriesFromTag` of a tag that is stored in the way of files, with an empty name
pub(crate) fn entries_from_file(file: &[u8]) -> Result<Vec<RegistryEntry>, Error> {
    let mut input = crate::nbt::Reader::new(file);
    let tag = Compound::read_root(&mut input, &mut crate::nbt::Limiter::new(i32::MAX), true)?.ok_or(MISSING)?;
    Ok(tag.into_entries().map(|(key, tag)| RegistryEntry { key: key.to_utf8().into_owned(), tag: Some(tag) }).collect())
}

/// `updateType`: a name or a list of names. Tags stay, and what the client doesn't have becomes the first thing of the registry.
fn handle_type(tag: Option<&mut Tag>, registry: &Option<Mapped>) {
    let Some(registry) = registry.as_ref().filter(|it| !it.is_full_identity()) else { return };
    let rename = |tag: &mut Tag| {
        let Tag::String(name) = tag else { return };
        let old = name.to_utf8();
        if strip_minecraft_namespace(&old).starts_with('#') {
            return;
        }
        if let Some(new) = registry.new_name(&old).or_else(|| registry.mapped_name(0)) {
            *name = full_name(new).into();
        }
    };
    match tag {
        Some(Tag::List(list)) if list.kind() == Some(TagKind::String) => list.iter_mut().for_each(rename),
        Some(tag) => rename(tag),
        None => {}
    }
}

// Enchantments

fn handle_enchantment(rules: Rules, tag: &mut Compound) -> Result<(), Error> {
    let data = rules.data();
    text::process(rules, tag.get_mut("description"))?;
    if changes(&data.items) {
        for name in ["supported_items", "primary_items"] {
            for item in list_of(tag, name, TagKind::String).into_iter().flat_map(List::iter_mut) {
                text::rename(Some(item), &data.items);
            }
        }
    }
    let Some(effects) = compound(tag, "effects") else { return Ok(()) };
    for (_, effect) in effects.iter_mut() {
        match effect {
            Tag::Compound(effect) => handle_nested_effect(rules, effect)?,
            Tag::List(list) if list.kind() == Some(TagKind::Compound) => {
                list.iter_mut().filter_map(Tag::as_compound_mut).try_for_each(|it| handle_nested_effect(rules, it))?;
            }
            _ => {}
        }
    }
    if data.attributes.is_some() {
        let attributes = nbt::find_compounds(effects, "attributes").into_iter().flat_map(List::iter_mut);
        attributes.filter_map(Tag::as_compound_mut).for_each(|it| handle_type(it.get_mut("attribute"), &data.attributes));
    }
    Ok(())
}

fn handle_nested_effect(rules: Rules, tag: &mut Compound) -> Result<(), Error> {
    if let Some(effect) = compound(tag, "effect") {
        handle_effect(rules, effect)?;
        for inner in compounds(effect, "effects").into_iter().flatten() {
            handle_effect(rules, inner)?;
        }
    }
    if let Some(requirements) = compound(tag, "requirements") {
        handle_term(rules.data(), requirements)?;
    }
    Ok(())
}

fn handle_effect(rules: Rules, effect: &mut Compound) -> Result<(), Error> {
    let data = rules.data();
    let Some(of) = nbt::text(effect, "type") else { return Ok(()) };
    match strip_minecraft_namespace(&of) {
        "attribute" => handle_type(effect.get_mut("attribute"), &data.attributes),
        "spawn_particles" => {
            if let Some(particle) = compound(effect, "particle") {
                handle_particle(rules, particle);
            }
        }
        "replace_disk" | "replace_block" => handle_block_state_provider(rules, compound(effect, "block_state").ok_or(MISSING)?)?,
        "play_sound" => handle_type(effect.get_mut("sound"), &data.sounds),
        _ => {}
    }
    Ok(())
}

/// The condition of an effect
fn handle_term(data: &StepData, term: &mut Compound) -> Result<(), Error> {
    let condition = nbt::text(term, "condition").or_else(|| nbt::text(term, "type"));
    let is = |key| is_key(condition.as_deref(), key);
    if is("inverted")? {
        compound(term, "term").map_or(Ok(()), |it| handle_term(data, it))
    } else if is("entity_properties")? {
        if let Some(predicate) = compound(term, "predicate") {
            handle_type(predicate.get_mut("type"), &data.entities);
            handle_type(predicate.get_mut("entity_type"), &data.entities);
        }
        Ok(())
    } else if is("block_state_property")? {
        handle_type(term.get_mut("block"), &data.blocks);
        Ok(())
    } else if is("match_block")? {
        *term = Compound::new();
        term.put("type", Tag::String("minecraft:all_of".into()));
        term.put("terms", Tag::List(List::of(TagKind::Compound)));
        Ok(())
    } else {
        compounds(term, "terms").into_iter().flatten().try_for_each(|it| handle_term(data, it))
    }
}

// Blocks and particles

fn handle_particle(rules: Rules, particle: &mut Compound) {
    handle_type(particle.get_mut("type"), &rules.data().particles);
    handle_block_state(rules, particle.get_mut("block_state"));
}

fn handle_block_state_provider(rules: Rules, provider: &mut Compound) -> Result<(), Error> {
    let Some(of) = nbt::text(provider, "type") else {
        handle_block(rules, provider);
        return Ok(());
    };
    match strip_minecraft_namespace(&of) {
        "simple" | "rotated" => handle_block_state(rules, provider.get_mut("state")),
        "weighted" => compounds(provider, "entries").ok_or(MISSING)?.for_each(|it| handle_block_state(rules, it.get_mut("data"))),
        "noise_threshold" => {
            handle_block_state(rules, provider.get_mut("default_state"));
            handle_block_states(rules, provider.get_mut("low_states"));
            handle_block_states(rules, provider.get_mut("high_states"));
        }
        "noise" | "dual_noise" => handle_block_states(rules, provider.get_mut("states")),
        "randomized_int_state" => handle_block_state_provider(rules, compound(provider, "source").ok_or(MISSING)?)?,
        "rule_based_state" => {
            if let Some(fallback) = compound(provider, "fallback") {
                handle_block_state_provider(rules, fallback)?;
            }
            provider.put("rules", Tag::List(List::of(TagKind::Compound)));
        }
        "copy_properties" => handle_block_state_provider(rules, compound(provider, "source_block_state_provider").ok_or(MISSING)?)?,
        _ => {}
    }
    Ok(())
}

fn handle_block_states(rules: Rules, states: Option<&mut Tag>) {
    states.and_then(Tag::as_list_mut).into_iter().flat_map(List::iter_mut).for_each(|it| handle_block_state(rules, Some(it)));
}

/// A block that the client doesn't have becomes dirt
fn handle_block_state(rules: Rules, state: Option<&mut Tag>) {
    match state {
        Some(Tag::Compound(state)) => handle_block(rules, state),
        Some(Tag::String(name)) if is_block_gone(rules.data(), &name.to_utf8()) => *name = DIRT.into(),
        _ => {}
    }
}

const DIRT: &str = "minecraft:dirt";

fn handle_block(rules: Rules, state: &mut Compound) {
    let (name, properties) = match nbt::text(state, "Name") {
        Some(_) if rules.is_backwards() => ("Name", "Properties"),
        _ => ("id", "properties"),
    };
    if nbt::text(state, name).is_some_and(|it| is_block_gone(rules.data(), &it)) {
        state.put(name, Tag::String(DIRT.into()));
        state.remove(properties);
    }
}

fn is_block_gone(data: &StepData, name: &str) -> bool {
    let Some(blocks) = &data.blocks else { return false };
    let is_changed = |id| data.changed_blocks.as_ref().is_some_and(|it| it.contains(id));
    blocks.id(name).is_none_or(is_changed)
}

// Worlds

fn handle_biome(rules: Rules, tag: &mut Compound) -> Result<(), Error> {
    if let Some(attributes) = compound(tag, "attributes") {
        handle_environment(rules, attributes)?;
    }
    if let Some(particle) = compound(tag, "effects").and_then(|it| compound(it, "particle")) {
        handle_particle(rules, compound(particle, "options").ok_or(MISSING)?);
    }
    Ok(())
}

fn remove_changed(rules: Rules, tag: &mut Compound) {
    for name in rules.data().changed_environment_attributes.iter().flat_map(|it| it.iter()) {
        nbt::remove(tag, name);
    }
}

fn handle_environment(rules: Rules, tag: &mut Compound) -> Result<(), Error> {
    remove_changed(rules, tag);
    match nbt::find(tag, "visual/ambient_particles") {
        Some(Tag::Compound(modifier)) => handle_ambient_particles(rules, modifier.get_mut("argument")),
        particles => handle_ambient_particles(rules, particles),
    }
    if let Some(Tag::Compound(particle)) = nbt::find(tag, "visual/default_dripstone_particle") {
        if !particle.contains("argument") {
            handle_particle(rules, particle);
        } else if let Some(particle) = compound(particle, "argument") {
            handle_particle(rules, particle);
        }
    }
    Ok(())
}

fn handle_ambient_particles(rules: Rules, particles: Option<&mut Tag>) {
    let particles = particles.and_then(Tag::as_list_mut).into_iter().flat_map(List::iter_mut).filter_map(Tag::as_compound_mut);
    particles.filter_map(|it| compound(it, "particle")).for_each(|it| handle_particle(rules, it));
}

fn handle_timeline(rules: Rules, tag: &mut Compound) -> Result<(), Error> {
    let Some(tracks) = compound(tag, "tracks") else { return Ok(()) };
    remove_changed(rules, tracks);
    let frames = nbt::find_compound(tracks, "visual/ambient_particles").and_then(|it| compounds(it, "keyframes"));
    frames.into_iter().flatten().for_each(|it| handle_ambient_particles(rules, it.get_mut("value")));
    Ok(())
}

// Sounds, which only ViaBackwards changes

fn handle_sound_variant(rules: Rules, tag: &mut Compound) {
    for sounds in tag.iter_mut().filter_map(|it| it.1.as_compound_mut()) {
        for (name, sound) in sounds.iter_mut() {
            match sound {
                Tag::Compound(event) => handle_sound(rules, Some(event), "sound_id"),
                sound => handle_sound_tag(rules, sound, *name == "sound_id"),
            }
        }
    }
}

fn handle_biome_sounds(rules: Rules, biome: &mut Compound) -> Result<(), Error> {
    let effects = compound(biome, "effects").ok_or(MISSING)?;
    for name in ["mood_sound", "additions_sound", "music"] {
        handle_sound(rules, compound(effects, name), "sound");
    }
    handle_sound(rules, Some(effects), "ambient_sound");
    let Some(attributes) = compound(biome, "attributes") else { return Ok(()) };
    if let Some(music) = nbt::find_compound(attributes, "audio/background_music") {
        handle_sound(rules, compound(music, "default"), "sound");
    }
    if let Some(sounds) = nbt::find_compound(attributes, "audio/ambient_sounds") {
        for name in ["loop", "mood", "additions"] {
            handle_sound(rules, Some(sounds), name);
        }
    }
    Ok(())
}

fn handle_sound(rules: Rules, tag: Option<&mut Compound>, name: &str) {
    if let Some(sound) = tag.and_then(|it| it.get_mut(name)) {
        handle_sound_tag(rules, sound, name == "sound_id");
    }
}

fn handle_sound_tag(rules: Rules, sound: &mut Tag, is_id: bool) {
    let Tag::String(name) = &*sound else { return };
    let new = rules.data().sounds.as_ref().and_then(|it| it.new_name(&name.to_utf8()));
    let empty = || Tag::String("minecraft:intentionally_empty".into());
    *sound = match new {
        Some(new) => Tag::String(full_name(new).into()),
        None if is_id => empty(),
        None => {
            let mut event = Compound::new();
            event.put("sound_id", empty());
            Tag::Compound(event)
        }
    };
}

// Dialogs

/// `updateDialog`
pub(crate) fn update_dialog(rules: Rules, dialog: &mut Compound) -> Result<(), Error> {
    text::process(rules, dialog.get_mut("title"))?;
    text::process(rules, dialog.get_mut("external_title"))?;
    for input in compounds(dialog, "inputs").into_iter().flatten() {
        text::process(rules, input.get_mut("label"))?;
        if is_key(nbt::text(input, "type").as_deref(), "single_option")? {
            for option in compounds(input, "options").into_iter().flatten() {
                text::process(rules, option.get_mut("display"))?;
            }
        }
    }
    let of = nbt::text(dialog, "type").ok_or(MISSING)?;
    let actions: &[&str] = match strip_minecraft_namespace(&of) {
        "confirmation" => &["yes", "no"],
        "dialog_list" | "multi_action" | "server_links" => &["exit_action"],
        "notice" => &["action"],
        _ => &[],
    };
    for action in actions {
        compound(dialog, action).map_or(Ok(()), |it| handle_dialog_action(rules, it))?;
    }
    match strip_minecraft_namespace(&of) {
        "dialog_list" => {
            if list_of(dialog, "dialogs", TagKind::Compound).is_some() {
                compounds(dialog, "dialogs").into_iter().flatten().try_for_each(|it| update_dialog(rules, it))?;
            } else if let Some(dialog) = compound(dialog, "dialogs") {
                update_dialog(rules, dialog)?;
            }
        }
        "multi_action" => compounds(dialog, "actions").into_iter().flatten().try_for_each(|it| handle_dialog_action(rules, it))?,
        _ => {}
    }
    if list_of(dialog, "body", TagKind::Compound).is_some() {
        compounds(dialog, "body").into_iter().flatten().try_for_each(|it| handle_dialog_body(rules, it))
    } else {
        compound(dialog, "body").map_or(Ok(()), |it| handle_dialog_body(rules, it))
    }
}

fn handle_dialog_action(rules: Rules, action: &mut Compound) -> Result<(), Error> {
    text::process(rules, action.get_mut("label"))?;
    text::process(rules, action.get_mut("tooltip"))
}

fn handle_dialog_body(rules: Rules, body: &mut Compound) -> Result<(), Error> {
    let of = nbt::text(body, "type");
    if is_key(of.as_deref(), "plain_message")? {
        text::process(rules, body.get_mut("contents"))?;
    } else if is_key(of.as_deref(), "item")? {
        text::process(rules, body.get_mut("description"))?;
        if let Some(description) = compound(body, "description") {
            text::process(rules, description.get_mut("contents"))?;
        }
        match body.get_mut("item") {
            Some(item @ Tag::String(_)) => {
                text::rename(Some(item), &rules.data().items);
            }
            Some(Tag::Compound(item)) => text::handle_show_item(rules, item)?,
            _ => return Err(MISSING.into()),
        }
    }
    rules.handle_dialog_body(body)
}
