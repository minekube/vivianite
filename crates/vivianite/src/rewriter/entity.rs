// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/rewriter/EntityRewriter.java
// Partly from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/api/rewriters/EntityRewriter.java
// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/data/entity/EntityTrackerBase.java

use super::nbt::{MISSING, compound, compounds, find_compound, list_of, text};
use super::{Rules, changes_ids};
use crate::data::EntityType;
use crate::java;
use crate::key::strip_minecraft_namespace;
use crate::nbt::{Compound, Tag, TagKind};
use crate::protocol::Registry;
use crate::state::{Dimension, Environment};
use crate::types::{
    BOOLEAN, BYTE, DOUBLE, FLOAT, INT, LONG, LOW_PRECISION_VECTOR, STRING, STRING_ARRAY, UNSIGNED_BYTE, UUID, VAR_INT,
    VAR_INT_ARRAY_PRIMITIVE,
};
use crate::{Context, Direction, Error, ErrorKind, PacketType, Wrapper};

const CREATIVE: i32 = 1;

/// `defaultSpawnDataHandler`: data that an entity needs even if the server never sends any
pub(crate) fn default_data_handler(
    rules: Rules,
    packet: PacketType,
) -> impl Fn(&mut Wrapper<'_>, &mut Context<'_>) -> Result<(), Error> + Send + Sync + 'static {
    move |wrapper, context| {
        let entity = *wrapper.get(VAR_INT, 0)?;
        let mut data = Vec::new();
        rules.handle_entity(rules, context, entity, &mut data)?;
        if data.is_empty() {
            return Ok(());
        }
        // The first ones of the server are still to come
        context.forget_sent(entity);
        context.send_now(wrapper, Direction::Clientbound)?;
        let mut packet = Wrapper::new(packet);
        packet.write(VAR_INT, entity);
        packet.write(&super::item::types(rules)?.1.entity_data, data);
        context.send(packet)
    }
}

/// Types that the handlers ask for
#[derive(Clone, Copy)]
pub(crate) struct Kinds {
    player: Option<EntityType>,
    falling_block: Option<EntityType>,
}

impl Kinds {
    pub(crate) fn of(rules: Rules) -> Self {
        // Steps without names of entities give the type itself
        let player = if rules.data().entities.is_some() { rules.entity_type_named("player") } else { rules.entity_types().named("PLAYER") };
        Self { player, falling_block: rules.entity_type_named("falling_block") }
    }
}

/// What a step does before it forgets an entity, `EntityTracker.removeEntity`. Perhaps it never knew it.
pub(crate) type BeforeRemove = fn(&mut Context<'_>, i32) -> Result<(), Error>;

/// What it does after it has forgotten all of them, `EntityTracker.clearEntities`
pub(crate) type AfterClear = fn(&mut Context<'_>) -> Result<(), Error>;

pub(crate) fn remove(rules: Rules, context: &mut Context<'_>, id: i32) -> Result<(), Error> {
    if let Some(before) = rules.before_remove() {
        before(context, id)?;
    }
    context.remove_entity(id);
    Ok(())
}

/// All entities go, in the order of their ids. In Java it is the order of a hash map, which depends on what was in it before.
pub(crate) fn clear(rules: Rules, context: &mut Context<'_>) -> Result<(), Error> {
    if let Some(before) = rules.before_remove() {
        for id in context.entities() {
            before(context, id)?;
        }
    }
    context.clear_entities();
    rules.after_clear().map_or(Ok(()), |after| after(context))
}

pub(crate) fn register_remove_entities(registry: &mut Registry, rules: Rules, packet: PacketType) {
    registry.register(packet, move |wrapper, context| {
        for &id in wrapper.passthrough(VAR_INT_ARRAY_PRIMITIVE)?.iter() {
            remove(rules, context, id)?;
        }
        Ok(())
    });
}

/// `defaultSpawnDataHandler`: some entities have data that the server doesn't send. They come right behind the packet, which goes first.
pub(crate) fn send_spawn_data(rules: Rules, wrapper: &mut Wrapper<'_>, context: &mut Context<'_>, packet: PacketType) -> Result<(), Error> {
    let id = *wrapper.get(VAR_INT, 0)?;
    let mut data = Vec::new();
    rules.handle_entity(rules, context, id, &mut data)?;
    if data.is_empty() {
        return Ok(());
    }
    // The first data of the server are still the first ones
    context.forget_sent(id);
    context.send_now(wrapper, Direction::Clientbound)?;
    let mut spawn = Wrapper::new(packet);
    spawn.write(VAR_INT, id);
    spawn.write(&super::item::types(rules)?.1.entity_data, data);
    context.send(spawn)
}

pub(crate) fn register_game_event(registry: &mut Registry, packet: PacketType) {
    registry.register(packet, |wrapper, context| {
        if *wrapper.passthrough(UNSIGNED_BYTE)? == 3 {
            let gamemode = f64::from(*wrapper.passthrough(FLOAT)? + 0.5).floor() as i32;
            context.world().insta_build = gamemode == CREATIVE;
        }
        Ok(())
    });
}

pub(crate) fn register_player_abilities(registry: &mut Registry, packet: PacketType) {
    registry.register(packet, |wrapper, context| {
        context.world().insta_build = *wrapper.passthrough(BYTE)? & 1 << 3 != 0;
        Ok(())
    });
}

pub(crate) fn register_mob_effect(registry: &mut Registry, rules: Rules, packet: PacketType) {
    if !changes_ids(&rules.data().mob_effects) {
        return;
    }
    registry.register(packet, move |wrapper, _| {
        wrapper.passthrough(VAR_INT)?; // Entity
        let effect = wrapper.passthrough(VAR_INT)?;
        match rules.data().mob_effects.as_ref().and_then(|it| it.ids.get(*effect)) {
            Some(new) => *effect = new,
            None => wrapper.cancel(),
        }
        Ok(())
    });
}

/// `registerTrackerWithData1_21_9`
pub(crate) fn register_tracker_with_data_1_21_9(registry: &mut Registry, rules: Rules, packet: PacketType) {
    let kinds = Kinds::of(rules);
    registry.register(packet, move |wrapper, context| {
        let id = *wrapper.passthrough(VAR_INT)?;
        wrapper.passthrough(UUID)?;
        let type_id = *wrapper.passthrough(VAR_INT)?;
        for _ in 0..3 {
            wrapper.passthrough(DOUBLE)?; // Position
        }
        wrapper.passthrough(LOW_PRECISION_VECTOR)?; // Movement
        for _ in 0..3 {
            wrapper.passthrough(BYTE)?; // Pitch, yaw and yaw of the head
        }
        wrapper.passthrough(VAR_INT)?; // Data
        wrapper.set(VAR_INT, 1, rules.new_entity(type_id))?;
        let of_type = rules.entity_type(type_id);
        if let Some(of_type) = of_type {
            context.add_entity(id, of_type)?;
        }
        if of_type == kinds.falling_block {
            let state = wrapper.get_mut(VAR_INT, 2)?;
            *state = rules.new_block_state(*state);
        }
        Ok(())
    });
}

/// `registerLogin26_3`, and `registerLogin26_4` without a seed
pub(crate) fn register_login(registry: &mut Registry, rules: Rules, packet: PacketType, has_seed: bool) {
    let kinds = Kinds::of(rules);
    registry.register(packet, move |wrapper, context| {
        let id = *wrapper.passthrough(INT)?;
        passthrough_login(wrapper)?;
        let dimension = *wrapper.passthrough(VAR_INT)?;
        let world = wrapper.passthrough(STRING)?;
        enter_world(context, rules, kinds, dimension, world)?;
        if has_seed {
            wrapper.passthrough(LONG)?;
        }
        context.world().insta_build = *wrapper.passthrough(VAR_INT)? == CREATIVE;
        track(context, kinds, id)
    });
}

/// What stands between the id of the player and the dimension since 1.20.2
pub(crate) fn passthrough_login(wrapper: &mut Wrapper<'_>) -> Result<(), Error> {
    wrapper.passthrough(BOOLEAN)?; // Hardcore
    wrapper.passthrough(STRING_ARRAY)?; // Worlds
    wrapper.passthrough(VAR_INT)?; // The most players
    wrapper.passthrough(VAR_INT)?; // View distance
    wrapper.passthrough(VAR_INT)?; // Simulation distance
    wrapper.passthrough(BOOLEAN)?; // Reduced debug info
    wrapper.passthrough(BOOLEAN)?; // Show death screen
    wrapper.passthrough(BOOLEAN)?; // Limited crafting
    Ok(())
}

pub(crate) fn register_respawn(registry: &mut Registry, rules: Rules, packet: PacketType, has_seed: bool) {
    let kinds = Kinds::of(rules);
    registry.register(packet, move |wrapper, context| {
        let dimension = *wrapper.passthrough(VAR_INT)?;
        let world = wrapper.passthrough(STRING)?;
        enter_world(context, rules, kinds, dimension, world)?;
        if has_seed {
            wrapper.passthrough(LONG)?;
        }
        context.world().insta_build = *wrapper.passthrough(VAR_INT)? == CREATIVE;
        Ok(())
    });
}

/// `trackWorldDataByKey1_20_5`
pub(crate) fn track_world(context: &mut Context<'_>, rules: Rules, dimension: i32, name: &str) -> Result<(), Error> {
    enter_world(context, rules, Kinds::of(rules), dimension, name)
}

/// `trackWorldDataByKey`: before 1.20.5 a dimension had only a name, and nobody was told its number
pub(crate) fn track_world_named(context: &mut Context<'_>, rules: Rules, dimension: &str, name: &str) -> Result<(), Error> {
    use_heights(context, |it| it.name == strip_minecraft_namespace(dimension))?;
    change_world(context, rules, Kinds::of(rules), name)
}

/// `ClientWorld.setEnvironment`: whether it is another one. An id that isn't known never is the one before.
pub(crate) fn set_environment(context: &mut Context<'_>, id: i32) -> bool {
    std::mem::replace(&mut context.world().environment, Environment::of(id)).id() != id
}

/// `trackWorld`
pub(crate) fn track_world_name(context: &mut Context<'_>, rules: Rules, name: &str) -> Result<(), Error> {
    change_world(context, rules, Kinds::of(rules), name)
}

/// `dimensionData`
pub(crate) fn dimension(context: &mut Context<'_>, name: &str) -> Option<Dimension> {
    context.world().dimensions.iter().find(|it| it.name == strip_minecraft_namespace(name)).cloned()
}

/// `new DimensionDataImpl`, whose name is only known to the map that it is put in
pub(crate) fn dimension_of(id: i32, tag: &Compound) -> Result<Dimension, Error> {
    let number = |name| tag.get(name).and_then(Tag::as_i32).ok_or(MISSING);
    Ok(Dimension { name: String::new(), id, min_y: number("min_y")?, height: number("height")? })
}

/// `setDimensions`
pub(crate) fn set_dimensions(context: &mut Context<'_>, dimensions: java::Map<String, Dimension>) -> Result<(), Error> {
    context.world().dimensions = dimensions.entries()?.map(|(name, it)| Dimension { name: name.clone(), ..it.clone() }).collect();
    Ok(())
}

/// `trackBiomeSize`
pub(crate) fn track_biomes(context: &mut Context<'_>, registry: &mut Compound) -> Result<(), Error> {
    let biomes = find_compound(registry, "worldgen/biome").and_then(|it| list_of(it, "value", TagKind::Compound)).ok_or(MISSING)?;
    context.world().biomes = i32::try_from(biomes.tags().len()).unwrap_or(i32::MAX);
    Ok(())
}

/// `cacheDimensionData` of the tag that had all registries before 1.20.5
pub(crate) fn cache_dimensions(context: &mut Context<'_>, registry: &mut Compound) -> Result<(), Error> {
    let types = find_compound(registry, "dimension_type").and_then(|it| compounds(it, "value")).ok_or(MISSING)?;
    let mut dimensions = Vec::<Dimension>::new();
    for it in types {
        let id = it.get("id").and_then(Tag::as_i32);
        let name = text(it, "name").ok_or(MISSING)?;
        let element = compound(it, "element").ok_or(MISSING)?;
        let name = strip_minecraft_namespace(&name);
        let dimension = Dimension { name: name.into(), ..dimension_of(id.ok_or(MISSING)?, element)? };
        match dimensions.iter_mut().find(|it| it.name == name) {
            Some(known) => *known = dimension,
            None => dimensions.push(dimension),
        }
    }
    context.world().dimensions = dimensions;
    Ok(())
}

/// The heights of the dimension, or those of the overworld if nobody knows it
fn use_heights(context: &mut Context<'_>, is: impl Fn(&Dimension) -> bool) -> Result<(), Error> {
    let world = context.world();
    let known = world.dimensions.iter().find(|it| is(it));
    let known = known.or_else(|| world.dimensions.iter().find(|it| it.name == "overworld"));
    let known = known.ok_or(ErrorKind::Malformed("a dimension"))?;
    (world.sections, world.min_y) = (known.height >> 4, known.min_y);
    Ok(())
}

fn enter_world(context: &mut Context<'_>, rules: Rules, kinds: Kinds, dimension: i32, name: &str) -> Result<(), Error> {
    use_heights(context, |it| it.id == dimension)?;
    context.world().dimension = dimension;
    change_world(context, rules, kinds, name)
}

fn change_world(context: &mut Context<'_>, rules: Rules, kinds: Kinds, name: &str) -> Result<(), Error> {
    // Another world has other entities
    if context.world().name.as_deref().is_some_and(|it| it != name) {
        clear_entities(context, rules, kinds)?;
    }
    let world = context.world();
    if world.name.as_deref() != Some(name) {
        world.name = Some(name.into());
    }
    Ok(())
}

/// `EntityTracker.clearEntities`
pub(crate) fn clear_others(context: &mut Context<'_>, rules: Rules) -> Result<(), Error> {
    clear_entities(context, rules, Kinds::of(rules))
}

/// All but the player, of whom only the type is known afterwards
fn clear_entities(context: &mut Context<'_>, rules: Rules, kinds: Kinds) -> Result<(), Error> {
    clear(rules, context)?;
    match (context.world().client_entity, kinds.player) {
        (Some(id), Some(player)) => context.add_entity(id, player),
        _ => Ok(()),
    }
}

/// `trackPlayer`: the player has another id now, and nothing is known of it but the type
pub(crate) fn track_player(context: &mut Context<'_>, rules: Rules, id: i32) -> Result<(), Error> {
    track(context, Kinds::of(rules), id)
}

fn track(context: &mut Context<'_>, kinds: Kinds, id: i32) -> Result<(), Error> {
    enter(context, kinds, id)?;
    kinds.player.map_or(Ok(()), |player| context.add_entity(id, player))
}

/// `EntityTracker.setClientEntityId`: the player has another id now, and all that was known of it stays
pub(crate) fn set_client_entity(context: &mut Context<'_>, rules: Rules, id: i32) -> Result<(), Error> {
    enter(context, Kinds::of(rules), id)
}

fn enter(context: &mut Context<'_>, kinds: Kinds, id: i32) -> Result<(), Error> {
    if let Some(before) = context.world().client_entity.replace(id)
        && context.rename_entity(before, id)?
    {
        return Ok(());
    }
    kinds.player.map_or(Ok(()), |player| context.add_entity(id, player))
}
