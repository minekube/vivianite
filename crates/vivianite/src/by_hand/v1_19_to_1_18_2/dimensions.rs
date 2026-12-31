use std::collections::BTreeMap;

use crate::data::tables;
use crate::generated::api::tag_util;
use crate::generated::v1_19_to_1_18_2::RULES;
use crate::generated::v1_19_to_1_18_2::last_death_position::LastDeathPosition;
use crate::java::{self, NULL, Tags};
use crate::key::strip_minecraft_namespace;
use crate::nbt::{Compound, Tag};
use crate::queued::Packed;
use crate::rewriter::chat::ChatTypes;
use crate::rewriter::{self, nbt};
use crate::types::{BOOLEAN, BYTE, INT, LONG, NAMED_COMPOUND_TAG, OPTIONAL_GLOBAL_POSITION, STRING, STRING_ARRAY, VAR_INT};
use crate::{Context, Error, ErrorKind, Wrapper};

/// What the server has said about dimensions as the player came. The kinds of messages are [`ChatTypes`].
#[derive(Debug, Clone, Default)]
struct Dimensions(BTreeMap<String, Packed>);

// Instead of: DimensionRegistryStorage.dimension/1 #38cc13f0
pub(crate) fn dimension(context: &mut Context<'_>, name: &str) -> Result<Option<Compound>, Error> {
    context.storage::<Dimensions>()?.0.get(strip_minecraft_namespace(name)).map(Packed::tag).transpose()
}

// Instead of: DimensionRegistryStorage.chatType/1 #e550da20
pub(crate) fn chat_type(context: &mut Context<'_>, id: i32) -> Result<Option<Compound>, Error> {
    context.storage::<ChatTypes>()?.get(id, tables::CHAT_TYPES_1_19_1)
}

// Instead of: EntityPacketRewriter1_19.registerPackets/0 LOGIN #c2164505
pub(crate) fn login(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let player = *wrapper.passthrough(INT)?;
    wrapper.passthrough(BOOLEAN)?; // Hardcore
    wrapper.passthrough(BYTE)?; // Gamemode, and the one before
    wrapper.passthrough(BYTE)?;
    wrapper.passthrough(STRING_ARRAY)?;
    let mut registry = wrapper.read(NAMED_COMPOUND_TAG)?.ok_or(NULL)?;
    let name = wrapper.read(STRING)?;

    let mut known = BTreeMap::new();
    let mut dimension = None;
    for entry in java::compounds(nbt::entries(&mut registry, "dimension_type").ok_or(NULL)?) {
        let own = entry.text("name").ok_or(NULL)?;
        let own = strip_minecraft_namespace(&own);
        let element = entry.compound("element").ok_or(NULL)?;
        known.insert(own.to_owned(), Packed::new(element.clone())?);
        if dimension.is_none() && own == strip_minecraft_namespace(&name) {
            dimension = Some(element.clone());
        }
    }
    let dimension = dimension.ok_or(ErrorKind::Malformed("a dimension that nobody knows"))?;
    context.storage::<Dimensions>()?.0 = known;
    for biome in java::compounds_mut(nbt::entries(&mut registry, "worldgen/biome").ok_or(NULL)?) {
        biome.compound_mut("element").ok_or(NULL)?.put("category", Tag::String("none".into()));
    }
    rewriter::entity::track_biomes(context, &mut registry)?;
    let chat_types = tag_util::remove_registry_entries(&mut registry, "chat_type")?.ok_or(NULL)?;
    let kept = context.storage::<ChatTypes>()?;
    kept.clear();
    for chat_type in java::compounds(&chat_types) {
        kept.add(java::tag_to_int(chat_type.number_tag("id").ok_or(NULL)?), chat_type)?;
    }

    if let Some(height) = dimension.number_tag("height") {
        context.world().sections = java::tag_to_int(height) >> 4;
    }
    if let Some(min_y) = dimension.number_tag("min_y") {
        context.world().min_y = java::tag_to_int(min_y);
    }
    wrapper.write(NAMED_COMPOUND_TAG, Some(registry));
    wrapper.write(NAMED_COMPOUND_TAG, Some(dimension));
    let world = wrapper.passthrough(STRING)?.clone();
    wrapper.passthrough(LONG)?; // Seed
    for _ in 0..3 {
        wrapper.passthrough(VAR_INT)?; // The most players, and how far they see
    }
    for _ in 0..4 {
        wrapper.passthrough(BOOLEAN)?;
    }
    let position = wrapper.read(OPTIONAL_GLOBAL_POSITION)?;
    *context.storage()? = position.map(|position| LastDeathPosition { position });
    rewriter::entity::track_world_name(context, RULES, &world)?;
    rewriter::entity::track_player(context, RULES, player)
}
