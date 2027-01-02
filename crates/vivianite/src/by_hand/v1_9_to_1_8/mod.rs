//! Clients of 1.8 know one hand, no cooldown and no boss bars

pub(crate) mod boss_bars;
pub(crate) mod cooldown;
pub(crate) mod entities;
pub(crate) mod items;

use crate::by_hand::v1_8_to_1_7_6_10::chat::shown_items;
use crate::chunk::BLOCKS_PER_SECTION;
use crate::chunk::old::{OldChunk, SECTIONS, SectionLight, chunk_1_8, chunk_1_9_1};
use crate::chunk::{Palette, Section};
use crate::generated::v1_9_to_1_8::RULES;
use crate::generated::v1_9_to_1_8::command_block_state::{decorate_command, is_command_block};
use crate::generated::v1_9_to_1_8::command_block_state_storage::{self, CommandBlockStateStorage};
use crate::generated::v1_9_to_1_8::player_position_tracker::PlayerPositionTracker;
use crate::generated::v1_9_to_1_8::window_tracker::WindowTracker;
use crate::item::Item;
use crate::java::{self, NULL};
use crate::json::Json;
use crate::nbt::{Compound, Tag};
use crate::packets::clientbound_play_1_8::{CHAT, CONTAINER_SET_SLOT, OPEN_SCREEN, SET_HEALTH};
use crate::packets::clientbound_play_1_9::BLOCK_ENTITY_DATA;
use crate::rewriter::legacy_items;
use crate::state::Environment;
use crate::text::SerializerVersion;
use crate::types::{
    BLOCK_POSITION1_8, BYTE, BlockPosition, COMPONENT, FLOAT, INT, NAMED_COMPOUND_TAG, SHORT, STRING, UNSIGNED_BYTE, VAR_INT,
};
use crate::version_types::{ITEM1_8_SHORT_ARRAY, OPTIONAL_ITEM1_8};
use crate::{Context, Error, Wrapper};

// Instead of: CommandBlockStateStorage.unloadChunk/2 #29c4d8c7
pub(crate) fn unload(context: &mut Context<'_>, x: i32, z: i32) -> Result<(), Error> {
    let known = &mut context.storage::<CommandBlockStateStorage>()?.command_block_states;
    java::remove_from_map(known, |it, _| Ok(it.x >> 4 == x && it.z >> 4 == z)).map(|_| ())
}

// Instead of: WorldPacketRewriter1_9.registerPackets/0 FORGET_LEVEL_CHUNK #6b994077
pub(crate) fn forget_chunk(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let (x, z) = (wrapper.read(INT)?, wrapper.read(INT)?);
    unload(context, x, z)?;
    wrapper.write(chunk_1_8(context.world().environment), OldChunk::forgotten(x, z));
    Ok(())
}

/// Block entities are only in the chunk of a newer server, whose steps hand it on with what a chunk of 1.9 doesn't say
// Instead of: WorldPacketRewriter1_9.registerPackets/0 LEVEL_CHUNK #9fdb8118
pub(crate) fn chunk(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let environment = context.world().environment;
    let mut chunk = wrapper.read(chunk_1_9_1(environment))?;
    for tag in chunk.block_entities.iter_mut() {
        let tag = tag.as_mut().ok_or(NULL)?;
        let Some(position) = position_of(tag)? else { continue };
        let section = usize::try_from(position.y >> 4).ok().and_then(|it| chunk.sections.get(it)?.as_ref());
        let place = (position.y & 0xF) << 8 | (position.z & 0xF) << 4 | position.x & 0xF;
        let state = section.map_or(Ok(-1), |it| it.blocks.id(place as usize))?;
        if is_command_block(state)? {
            command_block_state_storage::store_or_remove(context, position, state)?;
            decorate_command(Some(tag), state)?;
        }
    }
    for section in chunk.sections.iter_mut().flatten() {
        section.blocks.try_set_ids(|it| legacy_items::block_id(RULES, it))?;
    }
    // This would tell a client of 1.8 to forget it
    if chunk.biomes.is_some() && chunk.mask.first().is_none_or(|it| *it as i32 == 0) {
        let dark = || Box::new([0; BLOCKS_PER_SECTION / 2]);
        let sky = (environment == Environment::Normal).then(dark);
        chunk.mask = vec![1];
        chunk.sections = vec![None; SECTIONS];
        if let Some(first) = chunk.sections.first_mut() {
            *first = Some(Section { filled: 0, fluids: 0, blocks: Palette::single(0), biomes: Palette::empty() });
        }
        chunk.light = vec![Some(SectionLight { block: dark(), sky })];
    }
    let entities = std::mem::take(&mut chunk.block_entities);
    wrapper.write(chunk_1_8(environment), chunk);
    for tag in entities.into_iter().flatten() {
        let (Some(position), Some(id)) = (position_of(&tag)?, tag.get("id")) else { continue };
        let Tag::String(id) = id else { return Err(NULL.into()) };
        let action = match &*id.to_utf8() {
            "minecraft:mob_spawner" => 1,
            "minecraft:command_block" => 2,
            "minecraft:beacon" => 3,
            "minecraft:skull" => 4,
            "minecraft:flower_pot" => 5,
            "minecraft:banner" => 6,
            _ => continue,
        };
        let mut packet = Wrapper::new(BLOCK_ENTITY_DATA);
        packet.write(BLOCK_POSITION1_8, position);
        packet.write(UNSIGNED_BYTE, action);
        packet.write(NAMED_COMPOUND_TAG, Some(tag));
        context.send_through_later(packet);
    }
    Ok(())
}

/// Nothing if it says none. Java wants whole numbers.
fn position_of(tag: &Compound) -> Result<Option<BlockPosition>, Error> {
    let (Some(x), Some(y), Some(z)) = (tag.get("x"), tag.get("y"), tag.get("z")) else { return Ok(None) };
    let (Tag::Int(x), Tag::Int(y), Tag::Int(z)) = (x, y, z) else { return Err(NULL.into()) };
    Ok(Some(BlockPosition { x: *x, y: *y, z: *z }))
}

const BREWING_STAND: &str = "minecraft:brewing_stand";
/// Where the blaze powder is, for which there is no place in 1.8
const FUEL: usize = 4;

// Needs: CommandBlockState.decorateCommand/2
// Needs: CommandBlockStateStorage.state/1
// Instead of: WorldPacketRewriter1_9.registerPackets/0 BLOCK_ENTITY_DATA #664ea41f
pub(crate) fn block_entity(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let position = *wrapper.passthrough(BLOCK_POSITION1_8)?;
    let action = *wrapper.passthrough(UNSIGNED_BYTE)?;
    let mut tag = wrapper.passthrough(NAMED_COMPOUND_TAG)?.as_mut();
    if action == 2 {
        decorate_command(tag.as_deref_mut(), command_block_state_storage::state(context, position)?)?;
    }
    let tag = tag.ok_or(NULL)?;
    if let Some(Tag::Compound(mut spawned)) = tag.remove("SpawnData")
        && let Some(id @ Tag::String(_)) = spawned.remove("id")
    {
        tag.put("EntityId", id);
    }
    Ok(())
}

/// A hit is sent after the player has moved
// Instead of: PlayerPositionTracker.queueAnimation/1 #245943e3
pub(crate) fn queue_animation(wrapper: &mut Wrapper<'static>, context: &mut Context<'_>) -> Result<(), Error> {
    context.storage::<PlayerPositionTracker>()?.animations.add(wrapper.take())
}

// Instead of: BlockItemPacketRewriter1_9.registerPackets/0 CONTAINER_SET_CONTENT #983db498
pub(crate) fn window_items(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let window = *wrapper.passthrough(UNSIGNED_BYTE)?;
    let mut all = wrapper.read(&ITEM1_8_SHORT_ARRAY)?;
    all.iter_mut().try_for_each(|it| items::to_client(context, it, false))?;
    if window == 0 && all.len() == 46 {
        // The second hand
        all.pop();
    } else {
        let is_stand = {
            let known = context.storage::<WindowTracker>()?.types.get(&window);
            known.is_some_and(|it| java::equals_ignore_case(it, Some(BREWING_STAND)))
        };
        if is_stand {
            if all.len() <= FUEL {
                return Err(NULL.into());
            }
            let brewing = brewing_items(context, window)?;
            brewing.iter_mut().zip(&all).for_each(|(place, item)| place.clone_from(item));
            let fuel = all.remove(FUEL);
            update_brewing_stand(context, Some(&fuel), window)?;
        }
    }
    wrapper.write(&ITEM1_8_SHORT_ARRAY, all);
    Ok(())
}

/// What lies in a brewing stand
// Instead of: WindowTracker.getBrewingItems/1 #ab2a59ee
pub(crate) fn brewing_items<'a>(context: &'a mut Context<'_>, window: i16) -> Result<&'a mut Vec<Item>, Error> {
    let all = &mut context.storage::<WindowTracker>()?.brewing_items;
    if !all.contains(&window) {
        all.put(window, vec![Item::default(); FUEL])?;
    }
    all.get_mut(&window).ok_or(NULL.into())
}

/// The title says how much blaze powder there is
// Instead of: WindowTracker.updateBrewingStand/3 #28ac7501
pub(crate) fn update_brewing_stand(context: &mut Context<'_>, fuel: Option<&Item>, window: i16) -> Result<(), Error> {
    let fuel = fuel.filter(|it| !it.is_hole());
    if fuel.is_some_and(|it| it.id != 377) {
        return Ok(());
    }
    let amount = fuel.map_or(0, |it| it.amount);
    let mut open = Wrapper::new(OPEN_SCREEN);
    open.write(UNSIGNED_BYTE, window);
    open.write(STRING, BREWING_STAND.into());
    let title = format!(
        r#"{{"extra":[{{"translate":"container.brewing"}},{{"color":"dark_gray","text":": "}},{{"color":"dark_red","text":"{amount} "}},{{"color":"dark_red","translate":"item.blazePowder.name"}}],"text":""}}"#
    );
    open.write(COMPONENT, Json::parse(&title)?);
    open.write(UNSIGNED_BYTE, 420);
    context.send_later(open);
    for (place, item) in brewing_items(context, window)?.clone().into_iter().enumerate() {
        let mut slot = Wrapper::new(CONTAINER_SET_SLOT);
        slot.write(BYTE, window as i8);
        slot.write(SHORT, place as i16);
        slot.write(&OPTIONAL_ITEM1_8, item.or_nothing());
        context.send_later(slot);
    }
    Ok(())
}

// Instead of: PlayerPacketRewriter1_9.registerPackets/0 CLIENTBOUND/CHAT #0b8c7e2a
pub(crate) fn chat(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let mut message = wrapper.read(COMPONENT)?;
    shown_items(context, &mut message, SerializerVersion::V1_8, items::to_client)?;
    wrapper.write(COMPONENT, message);
    Ok(())
}

/// The client only sees that it is dead when it has no health
// Instead of: PlayerPacketRewriter1_9.registerPackets/0 PLAYER_COMBAT #4ab91f7f
pub(crate) fn combat(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    if *wrapper.passthrough(VAR_INT)? != 2 {
        return Ok(());
    }
    let entity = *wrapper.passthrough(VAR_INT)?;
    wrapper.passthrough(INT)?; // Killer
    if entity != context.world().client_entity.ok_or(NULL)? {
        return Ok(());
    }
    let message = wrapper.passthrough(COMPONENT)?.clone();
    let mut health = Wrapper::new(SET_HEALTH);
    health.write(FLOAT, 0.0);
    health.write(VAR_INT, 0);
    health.write(FLOAT, 0.0);
    context.send_later(health);
    let mut chat = Wrapper::new(CHAT);
    chat.write(COMPONENT, message);
    chat.write(BYTE, 2);
    context.send_later(chat);
    Ok(())
}
