//! The registries that a server sends while the client is configured, and dialogs, which are in one of them
// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/rewriter/RegistryDataRewriter.java
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/api/rewriters/BackwardsRegistryRewriter.java

use super::nbt::{self, MISSING, compound, compounds, is_key, list_of};
use super::{Rules, changes, full_name, text};
use crate::data::{Mapped, StepData};
use crate::key::strip_minecraft_namespace;
use crate::nbt::{Compound, List, Tag, TagKind};
use crate::state::Dimension;
use crate::types::{REGISTRY_ENTRY_ARRAY, RegistryEntry, STRING};
use crate::{Context, Error, ErrorKind, PacketType, Wrapper};

pub(crate) fn handle_packet(rules: Rules, wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let name = strip_minecraft_namespace(wrapper.passthrough(STRING)?).to_owned();
    let entries = wrapper.read(REGISTRY_ENTRY_ARRAY)?;
    let entries = rules.handle_registry(rules, context, &name, entries)?;
    wrapper.write(REGISTRY_ENTRY_ARRAY, entries);
    if rules.removed_registries().contains(&&*name) {
        wrapper.cancel();
    }
    Ok(())
}

/// `handle` of ViaBackwards or of ViaVersion. The name has no namespace.
pub(crate) fn handle(
    rules: Rules,
    context: &mut Context<'_>,
    name: &str,
    mut entries: Vec<RegistryEntry>,
) -> Result<Vec<RegistryEntry>, Error> {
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
    if name == "enchantment" {
        rules.enchantments(rules, context, &mut entries)?;
    }
    for tag in entries.iter_mut().filter_map(|it| it.tag.as_mut()) {
        handle_entry(rules, context, name, tag)?;
    }
    for (key, tag) in entries.iter_mut().filter_map(|it| it.tag.as_mut().map(|tag| (&it.key, tag))) {
        rules.handle_registry_entry(name, key, tag)?;
    }
    if let Some((_, added)) = rules.added_entries().iter().find(|it| it.0 == name) {
        let is_known = |key: &str| entries.iter().any(|it| strip_minecraft_namespace(&it.key) == strip_minecraft_namespace(key));
        let missing = made(added)?.into_iter().filter(|it| !is_known(&it.key)).collect::<Vec<_>>();
        entries.extend(missing);
    }
    rules.track_dimensions(context, name, &entries)?;
    Ok(entries)
}

/// `trackDimensionAndBiomes`
pub(crate) fn track_dimensions(context: &mut Context<'_>, name: &str, entries: &[RegistryEntry]) -> Result<(), Error> {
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

fn handle_entry(rules: Rules, context: &mut Context<'_>, name: &str, tag: &mut Tag) -> Result<(), Error> {
    match name {
        "trim_material" => {
            handle_texts(rules, context, tag, &["description"])?;
            if changes(&rules.data().items) {
                text::rename(as_compound(tag)?.get_mut("ingredient"), &rules.data().items);
            }
            Ok(())
        }
        "jukebox_song" => {
            handle_texts(rules, context, tag, &["description"])?;
            if rules.is_backwards() {
                handle_sound(rules, Some(as_compound(tag)?), "sound_event");
            }
            Ok(())
        }
        "trim_pattern" | "instrument" => handle_texts(rules, context, tag, &["description"]),
        "painting_variant" => handle_texts(rules, context, tag, &["title", "author"]),
        "worldgen/biome" => handle_biome(rules, as_compound(tag)?),
        "worldgen/block_state_provider" => rules.block_state_provider(rules, Some(as_compound(tag)?)).map(|_| ()),
        "dimension_type" => match compound(as_compound(tag)?, "attributes") {
            Some(attributes) => handle_environment(rules, attributes),
            None => Ok(()),
        },
        "timeline" => handle_timeline(rules, as_compound(tag)?),
        "dialog" if rules.data().items.is_some() => update_dialog(rules, context, as_compound(tag)?),
        _ => Ok(()),
    }
}

fn handle_texts(rules: Rules, context: &mut Context<'_>, tag: &mut Tag, names: &[&str]) -> Result<(), Error> {
    let Some(tag) = tag.as_compound_mut() else { return Ok(()) };
    names.iter().try_for_each(|it| text::process(rules, context, tag.get_mut(it)))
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

fn made(added: &[super::NewEntries]) -> Result<Vec<RegistryEntry>, Error> {
    let mut entries = Vec::new();
    for make in added {
        entries.append(&mut make()?);
    }
    Ok(entries)
}

/// Registries that the server hasn't sent although entries are added to them
pub(crate) fn send_missing(rules: Rules, context: &mut Context<'_>, packet: PacketType) -> Result<(), Error> {
    for (name, added) in rules.added_entries() {
        if context.world().registries.get(name).is_none() {
            send(context, packet, name, made(added)?)?;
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
    Ok(entries_of(tag))
}

/// `entriesFromTag`
pub(crate) fn entries_of(tag: Compound) -> Vec<RegistryEntry> {
    tag.into_entries().map(|(key, tag)| RegistryEntry { key: key.to_utf8().into_owned(), tag: Some(tag) }).collect()
}

/// `updateType`: a name or a list of names. Tags stay, and what the client doesn't have becomes the first thing of the registry.
pub(crate) fn update_type(tag: &mut Compound, key: &str, registry: Option<&'static Mapped>) {
    let Some(registry) = registry.filter(|it| !it.is_full_identity()) else { return };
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
    match tag.get_mut(key) {
        Some(Tag::List(list)) if list.kind() == Some(TagKind::String) => list.iter_mut().for_each(rename),
        Some(tag) => rename(tag),
        None => {}
    }
}

// Enchantments

/// `updateEnchantments`
pub(crate) fn handle_enchantments(rules: Rules, context: &mut Context<'_>, entries: &mut [RegistryEntry]) -> Result<(), Error> {
    entries.iter_mut().filter_map(|it| it.tag.as_mut()).try_for_each(|it| handle_enchantment(rules, context, as_compound(it)?))
}

fn handle_enchantment(rules: Rules, context: &mut Context<'_>, tag: &mut Compound) -> Result<(), Error> {
    let data = rules.data();
    text::process(rules, context, tag.get_mut("description"))?;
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
        attributes.filter_map(Tag::as_compound_mut).try_for_each(|it| rules.registry_type(it, "attribute", data.attributes.as_ref()))?;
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
        rules.enchantment_term(rules, requirements)?;
    }
    Ok(())
}

/// `runEffectRewriters`
fn handle_effect(rules: Rules, effect: &mut Compound) -> Result<(), Error> {
    let data = rules.data();
    let Some(of) = nbt::text(effect, "type") else { return Ok(()) };
    let of = strip_minecraft_namespace(&of);
    if rules.removed_enchantment_effects().contains(&of) {
        become_all_of(effect, "effects");
        return Ok(());
    }
    match of {
        "attribute" => rules.registry_type(effect, "attribute", data.attributes.as_ref())?,
        "spawn_particles" => {
            if let Some(particle) = compound(effect, "particle") {
                rules.registry_particle(rules, particle)?;
            }
        }
        "replace_disk" | "replace_block" => {
            rules.block_state_provider(rules, compound(effect, "block_state"))?;
        }
        "apply_mob_effect" => remove_unmapped_effects(rules, effect, "to_apply"),
        _ => {}
    }
    if !rules.enchantment_effect(of, effect)? && of == "play_sound" {
        rules.registry_type(effect, "sound", data.sounds.as_ref())?;
    }
    Ok(())
}

/// `replaceWithDummyAllOf`
fn become_all_of(tag: &mut Compound, list: &str) {
    *tag = Compound::new();
    tag.put("type", Tag::String("minecraft:all_of".into()));
    tag.put(list, Tag::List(List::of(TagKind::Compound)));
}

/// The condition of an effect
pub(crate) fn handle_term(rules: Rules, term: &mut Compound) -> Result<(), Error> {
    let data = rules.data();
    let condition = nbt::text(term, "condition").or_else(|| nbt::text(term, "type"));
    let is = |key| is_key(condition.as_deref(), key);
    if is("inverted")? {
        compound(term, "term").map_or(Ok(()), |it| rules.enchantment_term(rules, it))
    } else if is("entity_properties")? {
        compound(term, "predicate").map_or(Ok(()), |it| handle_entity_predicate(rules, it))
    } else if is("damage_source_properties")? {
        if let Some(predicate) = compound(term, "predicate") {
            for name in ["source_entity", "direct_entity"] {
                compound(predicate, name).map_or(Ok(()), |it| handle_entity_predicate(rules, it))?;
            }
        }
        Ok(())
    } else if is("block_state_property")? {
        rules.registry_type(term, "block", data.blocks.as_ref())?;
        Ok(())
    } else if is("match_block")? {
        become_all_of(term, "terms");
        Ok(())
    } else {
        compounds(term, "terms").into_iter().flatten().try_for_each(|it| rules.enchantment_term(rules, it))
    }
}

/// `updateEntityPredicate`. A tag can't be nested deeper than it was read.
fn handle_entity_predicate(rules: Rules, predicate: &mut Compound) -> Result<(), Error> {
    let entities = rules.data().entities.as_ref();
    rules.registry_type(predicate, "type", entities)?;
    // With the namespace since 26.2
    let name = if predicate.contains("minecraft:entity_type") { "minecraft:entity_type" } else { "entity_type" };
    rules.registry_type(predicate, name, entities)?;
    if let Some(effects) = nbt::find_compound(predicate, "effects") {
        effects.retain(|name, _| !text::is_effect_unmapped(rules, &name.to_utf8()));
    }
    for name in ["vehicle", "passenger", "targeted_entity"] {
        nbt::find_compound(predicate, name).map_or(Ok(()), |it| handle_entity_predicate(rules, it))?;
    }
    Ok(())
}

/// `removeUnmappedMobEffects`
fn remove_unmapped_effects(rules: Rules, effect: &mut Compound, name: &str) {
    let is_gone = |it: &Tag| it.as_text().is_some_and(|it| text::is_effect_unmapped(rules, &it.to_utf8()));
    match effect.get_mut(name) {
        Some(Tag::List(effects)) => effects.retain_mut(|it| !is_gone(it)),
        Some(effect) if is_gone(effect) => *effect = Tag::List(List::of(TagKind::String)),
        _ => {}
    }
}

// Blocks and particles

/// `handleParticleData`
pub(crate) fn handle_particle(rules: Rules, particle: &mut Compound) -> Result<(), Error> {
    rules.registry_type(particle, "type", rules.data().particles.as_ref())?;
    block_state(rules, particle.get_mut("block_state")).map(|_| ())
}

/// `updateBlockStateProvider`: whether it is another one now
pub(crate) fn handle_block_state_provider(rules: Rules, provider: &mut Compound) -> Result<bool, Error> {
    let Some(of) = nbt::text(provider, "type") else {
        // It is a block itself
        let mut state = Tag::Compound(std::mem::take(provider));
        let is_changed = rules.block_state(rules, &mut state);
        if let Tag::Compound(state) = state {
            *provider = state;
        }
        return is_changed;
    };
    let inner = |provider: &mut Compound, name| rules.block_state_provider(rules, compound(provider, name));
    Ok(match strip_minecraft_namespace(&of) {
        "simple" | "rotated" => block_state(rules, provider.get_mut("state"))?,
        "weighted" => {
            let mut entries = compounds(provider, "entries").ok_or(MISSING)?;
            entries.try_fold(false, |is_changed, it| Ok::<_, Error>(is_changed | block_state(rules, it.get_mut("data"))?))?
        }
        "noise_threshold" => {
            block_state(rules, provider.get_mut("default_state"))?
                | block_states(rules, provider.get_mut("low_states"))?
                | block_states(rules, provider.get_mut("high_states"))?
        }
        "noise" | "dual_noise" => block_states(rules, provider.get_mut("states"))?,
        "randomized_int_state" => inner(provider, "source")?,
        "rule_based_state" => {
            if compound(provider, "fallback").is_some() {
                inner(provider, "fallback")?;
            }
            provider.put("rules", Tag::List(List::of(TagKind::Compound)));
            true
        }
        "copy_properties" => inner(provider, "source_block_state_provider")?,
        _ => false,
    })
}

fn block_states(rules: Rules, states: Option<&mut Tag>) -> Result<bool, Error> {
    let mut states = states.and_then(Tag::as_list_mut).into_iter().flat_map(List::iter_mut);
    states.try_fold(false, |is_changed, it| Ok(is_changed | rules.block_state(rules, it)?))
}

fn block_state(rules: Rules, state: Option<&mut Tag>) -> Result<bool, Error> {
    state.map_or(Ok(false), |it| rules.block_state(rules, it))
}

/// `updateBlockState`: a block that the client doesn't have becomes dirt
pub(crate) fn handle_block_state(rules: Rules, state: &mut Tag) -> bool {
    match state {
        Tag::Compound(state) => handle_block(rules, state),
        Tag::String(name) if is_block_gone(rules.data(), &name.to_utf8()) => {
            *name = DIRT.into();
            true
        }
        _ => false,
    }
}

const DIRT: &str = "minecraft:dirt";

fn handle_block(rules: Rules, state: &mut Compound) -> bool {
    let (name, properties) = match nbt::text(state, "Name") {
        Some(_) if rules.is_backwards() => ("Name", "Properties"),
        _ => ("id", "properties"),
    };
    let is_gone = nbt::text(state, name).is_some_and(|it| is_block_gone(rules.data(), &it));
    if is_gone {
        state.put(name, Tag::String(DIRT.into()));
        state.remove(properties);
    }
    is_gone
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
        rules.registry_particle(rules, compound(particle, "options").ok_or(MISSING)?)?;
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
        Some(Tag::Compound(modifier)) => handle_ambient_particles(rules, modifier.get_mut("argument"))?,
        particles => handle_ambient_particles(rules, particles)?,
    }
    if let Some(Tag::Compound(particle)) = nbt::find(tag, "visual/default_dripstone_particle") {
        if !particle.contains("argument") {
            rules.registry_particle(rules, particle)?;
        } else if let Some(particle) = compound(particle, "argument") {
            rules.registry_particle(rules, particle)?;
        }
    }
    Ok(())
}

fn handle_ambient_particles(rules: Rules, particles: Option<&mut Tag>) -> Result<(), Error> {
    let mut particles = particles.and_then(Tag::as_list_mut).into_iter().flat_map(List::iter_mut).filter_map(Tag::as_compound_mut);
    particles.try_for_each(|it| compound(it, "particle").map_or(Ok(()), |it| rules.registry_particle(rules, it)))
}

fn handle_timeline(rules: Rules, tag: &mut Compound) -> Result<(), Error> {
    let Some(tracks) = compound(tag, "tracks") else { return Ok(()) };
    remove_changed(rules, tracks);
    let frames = nbt::find_compound(tracks, "visual/ambient_particles").and_then(|it| compounds(it, "keyframes"));
    frames.into_iter().flatten().try_for_each(|it| handle_ambient_particles(rules, it.get_mut("value")))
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
    for music in compounds(effects, "music").into_iter().flatten() {
        handle_sound(rules, compound(music, "data"), "sound");
    }
    handle_sound(rules, Some(effects), "ambient_sound");
    let Some(attributes) = compound(biome, "attributes") else { return Ok(()) };
    if let Some(music) = nbt::find_compound(attributes, "audio/background_music") {
        for name in ["default", "creative", "underwater"] {
            handle_sound(rules, compound(music, name), "sound");
        }
    }
    if let Some(sounds) = nbt::find_compound(attributes, "audio/ambient_sounds") {
        handle_sound(rules, Some(sounds), "loop");
        // Additions are one or a list
        for name in ["mood", "additions"] {
            handle_sound(rules, compound(sounds, name), "sound");
        }
        for addition in compounds(sounds, "additions").into_iter().flatten() {
            handle_sound(rules, Some(addition), "sound");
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
pub(crate) fn update_dialog(rules: Rules, context: &mut Context<'_>, dialog: &mut Compound) -> Result<(), Error> {
    text::process(rules, context, dialog.get_mut("title"))?;
    text::process(rules, context, dialog.get_mut("external_title"))?;
    for input in compounds(dialog, "inputs").into_iter().flatten() {
        text::process(rules, context, input.get_mut("label"))?;
        if is_key(nbt::text(input, "type").as_deref(), "single_option")? {
            for option in compounds(input, "options").into_iter().flatten() {
                text::process(rules, context, option.get_mut("display"))?;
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
        compound(dialog, action).map_or(Ok(()), |it| handle_dialog_action(rules, context, it))?;
    }
    match strip_minecraft_namespace(&of) {
        "dialog_list" => {
            if list_of(dialog, "dialogs", TagKind::Compound).is_some() {
                compounds(dialog, "dialogs").into_iter().flatten().try_for_each(|it| update_dialog(rules, context, it))?;
            } else if let Some(dialog) = compound(dialog, "dialogs") {
                update_dialog(rules, context, dialog)?;
            }
        }
        "multi_action" => compounds(dialog, "actions").into_iter().flatten().try_for_each(|it| handle_dialog_action(rules, context, it))?,
        _ => {}
    }
    if list_of(dialog, "body", TagKind::Compound).is_some() {
        compounds(dialog, "body").into_iter().flatten().try_for_each(|it| handle_dialog_body(rules, context, it))
    } else {
        compound(dialog, "body").map_or(Ok(()), |it| handle_dialog_body(rules, context, it))
    }
}

fn handle_dialog_action(rules: Rules, context: &mut Context<'_>, action: &mut Compound) -> Result<(), Error> {
    text::process(rules, context, action.get_mut("label"))?;
    text::process(rules, context, action.get_mut("tooltip"))
}

fn handle_dialog_body(rules: Rules, context: &mut Context<'_>, body: &mut Compound) -> Result<(), Error> {
    let of = nbt::text(body, "type");
    if is_key(of.as_deref(), "plain_message")? {
        text::process(rules, context, body.get_mut("contents"))?;
    } else if is_key(of.as_deref(), "item")? {
        text::process(rules, context, body.get_mut("description"))?;
        if let Some(description) = compound(body, "description") {
            text::process(rules, context, description.get_mut("contents"))?;
        }
        match body.get_mut("item") {
            Some(item @ Tag::String(_)) => {
                text::rename(Some(item), &rules.data().items);
            }
            Some(Tag::Compound(item)) => text::handle_show_item(rules, context, item)?,
            _ if rules.has_texts() => return Err(MISSING.into()),
            _ => {}
        }
    }
    rules.handle_dialog_body(context, body)
}
