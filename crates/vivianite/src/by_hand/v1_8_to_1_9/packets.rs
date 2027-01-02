//! What the generator doesn't write for this step

use super::command_blocks;
use super::entities::{player, to_json};
use crate::chunk::old::{CHUNKS_1_8, chunk_1_8, chunk_1_9_1};
use crate::connection::Options;
use crate::generated::api::game_mode::{self, GameMode};
use crate::generated::v1_8_to_1_9::RULES;
use crate::generated::v1_8_to_1_9::entity_tracker1_9::EntityTracker1_9;
use crate::generated::v1_8_to_1_9::inventory_tracker::InventoryTracker;
use crate::generated::v1_8_to_1_9::movement_tracker;
use crate::java::{self, Map, NULL};
use crate::json::{Json, Object};
use crate::packets::clientbound_play_1_9::{CONTAINER_SET_DATA, FORGET_LEVEL_CHUNK, LEVEL_CHUNK};
use crate::types::{BYTE, COMPONENT, DOUBLE, INT, SHORT, STRING, UNSIGNED_BYTE, UUID, VAR_INT};
use crate::{Context, Error, Output, Wrapper, rewriter};

// Needs: GameMode.getById/1
// Needs: MovementTracker.handleRespawn/0

/// A client before 1.9 knew the name of the game mode itself
// Instead of: PlayerPacketRewriter1_9.register/1 CHAT #b417fb36
pub(crate) fn chat(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let text = wrapper.read(STRING)?;
    wrapper.write(COMPONENT, to_json(&text)?);
    wrapper.passthrough(BYTE)?;
    let Json::Object(message) = wrapper.get_mut(COMPONENT, 0)? else { return Err(java::thrown()) };
    let Some(key) = message.get("translate") else { return Ok(()) };
    if key.as_text().ok_or_else(java::thrown)? != "gameMode.changed" {
        return Ok(());
    }
    let mode = context.storage::<EntityTracker1_9>()?.game_mode.ok_or(NULL)?;
    let mut name = Object::default();
    let mode = match mode {
        GameMode::NOT_SET => "",
        GameMode::SURVIVAL => "Survival Mode",
        GameMode::CREATIVE => "Creative Mode",
        GameMode::ADVENTURE => "Adventure Mode",
        GameMode::SPECTATOR => "Spectator Mode",
    };
    name.put("text", Json::Text(mode.into()));
    name.put("color", Json::Text("gray".into()));
    name.put("italic", Json::Bool(true));
    message.put("with", Json::Array(vec![Json::Object(name)]));
    Ok(())
}

/// Which chunks are loaded isn't remembered, as only `chunk-border-fix` asks for it, which is off
// Instead of: PlayerPacketRewriter1_9.register/1 RESPAWN #d2cd103f
pub(crate) fn respawn(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let world = *wrapper.passthrough(INT)?;
    // Java takes the difficulty for the game mode
    let mode = *wrapper.passthrough(UNSIGNED_BYTE)?;
    wrapper.passthrough(UNSIGNED_BYTE)?;
    wrapper.passthrough(STRING)?;
    movement_tracker::handle_respawn(context)?;
    command_blocks::send_permission(context)?;
    let player = context.world().client_entity;
    let tracker = context.storage::<EntityTracker1_9>()?;
    tracker.game_mode = Some(game_mode::get_by_id(mode.into())?);
    if let Some(player) = player {
        tracker.vehicle_map.remove(&player);
    }
    if rewriter::entity::set_environment(context, world) {
        rewriter::entity::clear_others(context, RULES)?;
        command_blocks::unload_all(context)?;
    }
    Ok(())
}

/// Later versions only have it while a player joins, so whoever has the connection does it.
/// `CompressionProvider` changes the channel of its platform.
// Instead of: PlayerPacketRewriter1_9.register/1 SET_COMPRESSION #c12c1683
pub(crate) fn compression(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    wrapper.cancel();
    let options = Options { bits: Options::COMPRESSION, compression_threshold: wrapper.read(VAR_INT)? };
    context.output(Output::ReadFromServer(options));
    context.output(Output::WriteToServer(options));
    Ok(())
}

/// What hits with full strength at once: 20 hits in a second, with everything that newer clients count for it taken away
const SPEED: &str = "generic.attackSpeed";
const NO_CHANGES: [(u128, f64, i8); 3] = [
    // The weapon, then haste and fatigue
    (0xFA23_3E1C_4180_4865_B01B_BCCE_9785_ACA3, 0.0, 0),
    (0xAF8B_6E3F_3328_4C0A_AA36_5BA2_BB9D_BEF3, 0.0, 2),
    (0x55FC_ED67_E92A_486E_9800_B47F_202C_4386, 0.0, 2),
];

// Instead of: EntityPacketRewriter1_9.registerPackets/0 UPDATE_ATTRIBUTES #d90ff85d
pub(crate) fn attributes(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    if *wrapper.passthrough(VAR_INT)? != player(context)? {
        return Ok(());
    }
    let count = wrapper.read(INT)?;
    let mut all: Map<String, (f64, Vec<_>)> = Map::with_room(count)?;
    for _ in 0..count {
        let (key, value) = (wrapper.read(STRING)?, wrapper.read(DOUBLE)?);
        let changes = wrapper.read(VAR_INT)?;
        java::check(changes >= 0)?;
        let changes = (0..changes).map(|_| Ok((wrapper.read(UUID)?, wrapper.read(DOUBLE)?, wrapper.read(BYTE)?)));
        all.put(key, (value, changes.collect::<Result<_, Error>>()?))?;
    }
    all.put(SPEED.into(), (20.0, NO_CHANGES.into()))?;
    wrapper.write(INT, all.len() as i32);
    for (key, (value, changes)) in all.entries()? {
        wrapper.write(STRING, key.clone());
        wrapper.write(DOUBLE, *value);
        wrapper.write(VAR_INT, changes.len() as i32);
        for (id, amount, operation) in changes {
            wrapper.write(UUID, *id);
            wrapper.write(DOUBLE, *amount);
            wrapper.write(BYTE, *operation);
        }
    }
    Ok(())
}

/// The table for enchantments: what it offers and how strong that is were one number
// Instead of: ItemPacketRewriter1_9.registerPackets/0 CONTAINER_SET_DATA #ec61c088
pub(crate) fn window_property(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let window = *wrapper.passthrough(UNSIGNED_BYTE)?;
    let property = *wrapper.passthrough(SHORT)?;
    let value = *wrapper.passthrough(SHORT)?;
    let inventory = context.storage::<InventoryTracker>()?.inventory.as_deref();
    if !java::equals_ignore_case("minecraft:enchanting_table", inventory) || !(4..7).contains(&property) {
        return Ok(());
    }
    let mut enchantment = Wrapper::new(CONTAINER_SET_DATA);
    enchantment.write(UNSIGNED_BYTE, window);
    enchantment.write(SHORT, property);
    enchantment.write(SHORT, value & 0xFF);
    wrapper.add_follower(context.step, enchantment);
    wrapper.set(SHORT, 0, property + 3)?;
    wrapper.set(SHORT, 1, value >> 8)
}

// Instead of: WorldPacketRewriter1_9.register/1 LEVEL_CHUNK #43313c92
pub(crate) fn chunk(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let environment = context.world().environment;
    let chunk = wrapper.read(chunk_1_8(environment))?;
    if !chunk.is_forgotten() {
        wrapper.write(chunk_1_9_1(environment), chunk);
        return Ok(());
    }
    wrapper.set_packet_type(FORGET_LEVEL_CHUNK);
    wrapper.write(INT, chunk.x);
    wrapper.write(INT, chunk.z);
    command_blocks::unload(context, chunk.x, chunk.z)
}

// Instead of: WorldPacketRewriter1_9.register/1 MAP_BULK_CHUNK #c01c8fdd
pub(crate) fn chunks(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    wrapper.cancel();
    let environment = context.world().environment;
    for chunk in wrapper.read(CHUNKS_1_8)? {
        let mut packet = Wrapper::new(LEVEL_CHUNK);
        packet.write(chunk_1_9_1(environment), chunk);
        context.send(packet)?;
    }
    Ok(())
}
