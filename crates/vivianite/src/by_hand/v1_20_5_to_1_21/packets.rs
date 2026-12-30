use super::paintings::PAINTINGS;
use crate::data::tables;
use crate::generated::v1_20_5_to_1_21::RULES;
use crate::generated::v1_20_5_to_1_21::wolf_variant_registry_marker::WolfVariantRegistryMarker;
use crate::java::{self, NULL, Tags};
use crate::key::strip_minecraft_namespace;
use crate::nbt::{Compound, List, Tag, TagKind};
use crate::packets::clientbound_configuration_1_21::REGISTRY_DATA;
use crate::rewriter;
use crate::types::{REGISTRY_ENTRY_ARRAY, RegistryEntry, STRING};
use crate::{Context, Error, Wrapper};

/// Sends the registries that the server doesn't have
// Needs: Enchantments1_20_5.ENCHANTMENTS
// Instead of: EntityPacketRewriter1_21.registerPackets/0 FINISH_CONFIGURATION #4f8bb804
pub(crate) fn finish_configuration(_: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let paintings = PAINTINGS.iter().map(|&(width, height, name)| {
        let mut tag = Compound::new();
        tag.put("width", Tag::Int(width));
        tag.put("height", Tag::Int(height));
        tag.put("asset_id", Tag::String(name.into()));
        (name.to_owned(), Tag::Compound(tag))
    });
    send(context, "minecraft:painting_variant", paintings)?;

    let mut file = java::file(tables::ENCHANTMENTS_1_21)?.ok_or(NULL)?;
    let Some(Tag::List(enchantments)) = file.remove("entries") else { return Err(NULL.into()) };
    let names = &crate::generated::v1_20_3_to_1_20_5::enchantments1_20_5::ENCHANTMENTS;
    if enchantments.tags().len() < names.len() {
        return Err(NULL.into());
    }
    send(context, "minecraft:enchantment", (0..).map_while(|id| names.id_to_key(id)).map(str::to_owned).zip(enchantments.into_tags()))?;

    let songs = java::file(tables::JUKEBOX_SONGS_1_21)?.ok_or(NULL)?;
    send(context, "minecraft:jukebox_song", songs.into_entries().map(|(name, tag)| (name.to_utf8().into_owned(), tag)))?;

    if context.known_storage::<WolfVariantRegistryMarker>().is_none() {
        let mut pale = Compound::new();
        pale.put("wild_texture", Tag::String("minecraft:entity/wolf/wolf".into()));
        pale.put("angry_texture", Tag::String("minecraft:entity/wolf/wolf_angry".into()));
        pale.put("biomes", Tag::List(List::of(TagKind::String)));
        pale.put("tame_texture", Tag::String("minecraft:entity/wolf/wolf_tame".into()));
        send(context, "minecraft:wolf_variant", [("minecraft:pale".to_owned(), Tag::Compound(pale))].into_iter())?;
    }
    Ok(())
}

fn send(context: &mut Context<'_>, name: &str, entries: impl Iterator<Item = (String, Tag)>) -> Result<(), Error> {
    let mut packet = Wrapper::new(REGISTRY_DATA);
    packet.write(STRING, name.to_owned());
    packet.write(REGISTRY_ENTRY_ARRAY, entries.map(|(key, tag)| RegistryEntry { key, tag: Some(tag) }).collect());
    context.send(packet)
}

/// What a hint in a text says about an item
// Instead of: ComponentRewriter1_21.handleShowItem/3 #fb853ebb
// Needs: Protocol1_20_5To1_21.mapAttributeUUID/2
pub(crate) fn show_item(context: &mut Context<'_>, item: &mut Compound, mut components: Option<&mut Compound>) -> Result<(), Error> {
    rewriter::text::show_item(RULES, context, item, components.as_deref_mut())?;
    let id = item.text("id").ok_or(NULL)?;
    if matches!(strip_minecraft_namespace(&id), "trident" | "piglin_banner_pattern") {
        let rarity = Tag::String("common".into());
        match &mut components {
            None => {
                let mut components = Compound::new();
                components.put("minecraft:rarity", rarity);
                item.put("components", Tag::Compound(components));
            }
            Some(components) if !components.contains("rarity") && !components.contains("minecraft:rarity") => {
                components.put("minecraft:rarity", rarity);
            }
            Some(_) => {}
        }
    }
    let attributes = components.and_then(|it| rewriter::nbt::find_compound(it, "attribute_modifiers"));
    let Some(modifiers) = attributes.and_then(|it| it.list_of_mut("modifiers", TagKind::Compound)) else { return Ok(()) };
    for modifier in modifiers.iter_mut().filter_map(Tag::as_compound_mut) {
        let uuid = uuid_of(modifier.get("uuid"));
        let id = crate::generated::v1_20_5_to_1_21::protocol1_20_5_to1_21::map_attribute_uuid(uuid, modifier.text("name").as_deref())?;
        modifier.put("id", Tag::String(id.as_str().into()));
    }
    Ok(())
}

/// `modifierUuid`. Those that were JSON before can be in lists of other numbers, each maybe in a compound of its own.
fn uuid_of(tag: Option<&Tag>) -> u128 {
    let parts = match tag {
        Some(Tag::IntArray(all)) => all.to_vec(),
        Some(Tag::ByteArray(all)) => all.iter().map(|it| i32::from(it.cast_signed())).collect(),
        Some(Tag::LongArray(all)) => all.iter().map(|it| *it as i32).collect(),
        Some(Tag::List(all)) => {
            let number = |it: &Tag| it.as_compound().map_or(Some(it), |it| it.get(""))?.as_i32();
            all.tags().iter().map(number).collect::<Option<_>>().unwrap_or_default()
        }
        _ => Vec::new(),
    };
    java::uuid_of_ints(&parts).unwrap_or(0)
}
