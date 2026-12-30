use crate::data::tables;
use crate::generated::v1_20_3_to_1_20_5::banner_patterns1_20_5::PATTERNS;
use crate::generated::v1_20_3_to_1_20_5::entity_packet_rewriter1_20_5 as rewriter;
use crate::generated::v1_20_3_to_1_20_5::protocol_storables1_20_5::ProtocolStorables1_20_5;
use crate::java::{self, NULL, Tags};
use crate::key::{KeyMappings, strip_minecraft_namespace};
use crate::nbt::{Compound, List, Tag, TagKind};
use crate::packets::clientbound_configuration_1_20_5::{REGISTRY_DATA, SELECT_KNOWN_PACKS};
use crate::rewriter::{self as shared, entity, nbt::find_compound};
use crate::types::{COMPOUND_TAG, REGISTRY_ENTRY_ARRAY, RegistryEntry, STRING, VAR_INT};
use crate::{Context, Error, ErrorKind, Wrapper};

/// Ids can have gaps, which are filled. Java makes room for each number.
const MAX_ENTRIES: usize = 1 << 16;

/// All registries were in one packet, which each have their own now
// Instead of: EntityPacketRewriter1_20_5.registerPackets/0 REGISTRY_DATA #bd7af533
// Needs: BannerPatterns1_20_5.PATTERNS
// Needs: EntityPacketRewriter1_20_5.checkSoundTag/2
// Needs: EntityPacketRewriter1_20_5.updateParticleFormat/2
pub(crate) fn registry_data(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let mut packs = Wrapper::new(SELECT_KNOWN_PACKS);
    packs.write(VAR_INT, 0); // Everything is sent here
    context.send(packs)?;

    let mut registries = wrapper.read(COMPOUND_TAG)?.ok_or(NULL)?;
    entity::cache_dimensions(context, &mut registries)?;
    entity::track_biomes(context, &mut registries)?;
    change_dimensions(&mut registries)?;
    change_biomes(&mut registries)?;
    for (_, registry) in registries.into_entries() {
        let Tag::Compound(mut registry) = registry else { return Err(ErrorKind::WrongType { found: "a registry" }.into()) };
        let name = registry.text("type").ok_or(NULL)?;
        let Some(Tag::List(entries)) = registry.remove("value") else { return Err(NULL.into()) };
        let entries = read_entries(context, strip_minecraft_namespace(&name), entries)?;
        let names = || KeyMappings::sent(entries.iter().map(|it| it.key.clone()).collect());
        match strip_minecraft_namespace(&name) {
            "trim_pattern" => context.storage::<ProtocolStorables1_20_5>()?.armor_trims.trim_patterns = names(),
            "trim_material" => context.storage::<ProtocolStorables1_20_5>()?.armor_trims.trim_materials = names(),
            _ => {}
        }
        send(context, name, entries)?;
    }
    wrapper.cancel();

    let mut wolf = Compound::new();
    for (name, texture) in [("wild_texture", "wolf"), ("tame_texture", "wolf_tame"), ("angry_texture", "wolf_angry")] {
        wolf.put(name, Tag::String(format!("entity/wolf/{texture}").into()));
    }
    wolf.put("biomes", Tag::List(List::of(TagKind::String)));
    send(context, "minecraft:wolf_variant".into(), vec![entry("pale", wolf)])?;

    let patterns = (0..PATTERNS.len() as i32).filter_map(|it| PATTERNS.id_to_key(it));
    let pattern = |name: &str| {
        let mut tag = Compound::new();
        tag.put("asset_id", Tag::String(name.into()));
        tag.put("translation_key", Tag::String(format!("block.minecraft.banner.{name}").into()));
        entry(name, tag)
    };
    send(context, "minecraft:banner_pattern".into(), patterns.map(pattern).collect())
}

fn entry(name: &str, tag: Compound) -> RegistryEntry {
    RegistryEntry { key: format!("minecraft:{name}"), tag: Some(Tag::Compound(tag)) }
}

fn send(context: &mut Context<'_>, name: String, entries: Vec<RegistryEntry>) -> Result<(), Error> {
    let mut packet = Wrapper::new(REGISTRY_DATA);
    packet.write(STRING, name);
    packet.write(REGISTRY_ENTRY_ARRAY, entries);
    context.send(packet)
}

fn change_dimensions(registries: &mut Compound) -> Result<(), Error> {
    let types = find_compound(registries, "dimension_type").and_then(|it| it.list_mut("value")).ok_or(NULL)?;
    for it in java::compounds_mut(types) {
        let element = it.compound_mut("element").ok_or(NULL)?;
        let Some(light) = element.compound_mut("monster_spawn_light_level") else { continue };
        let Some(Tag::Compound(value)) = light.remove("value") else { return Err(NULL.into()) };
        for name in ["min_inclusive", "max_inclusive"] {
            light.put(name, Tag::Int(value.int(name)));
        }
    }
    Ok(())
}

fn change_biomes(registries: &mut Compound) -> Result<(), Error> {
    let biomes = find_compound(registries, "worldgen/biome").and_then(|it| it.list_mut("value")).ok_or(NULL)?;
    for it in java::compounds_mut(biomes) {
        let effects = it.compound_mut("element").and_then(|it| it.compound_mut("effects")).ok_or(NULL)?;
        for name in ["mood_sound", "additions_sound", "music"] {
            rewriter::check_sound_tag(effects.compound_mut(name), "sound")?;
        }
        rewriter::check_sound_tag(Some(effects), "ambient_sound")?;
        if let Some(particle) = effects.compound_mut("particle") {
            let options = particle.compound_mut("options").ok_or(NULL)?;
            let kind = options.text("type").ok_or(NULL)?;
            rewriter::update_particle_format(options, strip_minecraft_namespace(&kind))?;
        }
    }
    Ok(())
}

/// The entries in the order of their ids. The last one with an id wins.
fn read_entries(context: &mut Context<'_>, name: &str, tags: List) -> Result<Vec<RegistryEntry>, Error> {
    let mut entries = Vec::<Option<RegistryEntry>>::new();
    for tag in tags.into_tags() {
        let Tag::Compound(mut tag) = tag else { return Err(NULL.into()) };
        let place = usize::try_from(tag.int("id")).ok().filter(|it| *it < MAX_ENTRIES).ok_or(ErrorKind::Limit("the id in a registry"))?;
        if entries.len() <= place {
            entries.resize(place + 1, None);
        }
        let entry = RegistryEntry { key: tag.text("name").ok_or(NULL)?, tag: tag.remove("element") };
        if let Some(it) = entries.get_mut(place) {
            *it = Some(entry);
        }
    }
    if name == "damage_type" {
        // Java doesn't fill the gaps of these before it looks at them
        let mut entries: Vec<_> = entries.into_iter().collect::<Option<_>>().ok_or(NULL)?;
        add_damage_types(&mut entries)?;
        return Ok(entries);
    }
    let first = entries.iter().flatten().next().cloned();
    let fill = |it: Option<RegistryEntry>| match it {
        Some(it) => Ok(it),
        // A name that nobody asks for
        None => Ok(RegistryEntry { key: java::uuid(java::random_uuid(context)), tag: first.as_ref().ok_or(NULL)?.tag.clone() }),
    };
    entries.into_iter().map(fill).collect()
}

/// The client needs all that it knows, and one that is new
fn add_damage_types(entries: &mut Vec<RegistryEntry>) -> Result<(), Error> {
    if !entries.iter().any(|it| strip_minecraft_namespace(&it.key) == "spit") {
        let mut spit = Compound::new();
        spit.put("scaling", Tag::String("when_caused_by_living_non_player".into()));
        spit.put("message_id", Tag::String("mob".into()));
        spit.put("exhaustion", Tag::Float(0.1));
        entries.push(entry("spit", spit));
    }
    let known = entries.len();
    let types = java::file(tables::DAMAGE_TYPES_1_20_3)?.ok_or(NULL)?;
    let mut types: Vec<_> = types.into_entries().map(|(name, tag)| (name.to_utf8().into_owned(), tag)).collect();
    for place in java::fast_order(types.iter().map(|it| &*it.0)) {
        let Some((name, tag)) = types.get_mut(place) else { continue };
        if entries.iter().take(known).any(|it| strip_minecraft_namespace(&it.key) == name) {
            continue;
        }
        let tag = std::mem::replace(tag, Tag::Byte(0));
        entries.push(RegistryEntry { key: shared::full_name(name), tag: Some(tag) });
    }
    Ok(())
}
