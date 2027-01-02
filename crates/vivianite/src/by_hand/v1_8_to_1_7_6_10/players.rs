//! Players as others see them, and what only they are told. The client doesn't know spectators, who get a head without a body.

use super::entities::update;
use super::holograms::{self, VirtualHologramEntity};
use super::profiles::{Profile, SPECTATOR, get, storage};
use super::{entities, items};
use crate::by_hand::v1_7_6_10_to_1_7_2_5;
use crate::data::tables::ENTITY_TYPES_1_8;
use crate::generated::v1_8_to_1_7_6_10::RULES;
use crate::generated::v1_8_to_1_7_6_10::entity_tracker1_8::{
    self, EntityTracker1_8, add_player, check_nametag_visibility, get_player_entity_id, set_client_entity_game_mode,
};
use crate::generated::v1_8_to_1_7_6_10::inventory_tracker::InventoryTracker;
use crate::generated::v1_8_to_1_7_6_10::player_session_storage::{PlayerSessionStorage, get_player_equipment};
use crate::generated::v1_8_to_1_7_6_10::scoreboard_tracker::ScoreboardTracker;
use crate::item::Item;
use crate::java::{self, NULL, Tags};
use crate::json::Json;
use crate::nbt::{Compound, TagKind};
use crate::packets::clientbound_play_1_7_2_5 as to;
use crate::packets::serverbound_play_1_8 as to_server;
use crate::rewriter::{self, legacy_texts};
use crate::types::INT_ARRAY;
use crate::types::{
    BOOLEAN, BYTE, DOUBLE, FLOAT, INT, OPTIONAL_COMPONENT, OPTIONAL_POSITION1_8, PROFILE_PROPERTY_ARRAY, REMAINING_BYTES, SHORT,
    SHORT_BYTE_ARRAY, STRING, Type, UNSIGNED_BYTE, UUID, VAR_INT, VAR_INT_ARRAY_PRIMITIVE,
};
use crate::version_types::{COMPRESSED_NBT_ITEM, OPTIONAL_ITEM1_8, TYPES_1_7, TYPES_1_8};
use crate::{Context, EXTRA_PACKET, Error, ProtocolVersion, Wrapper};

// Needs: EntityTracker1_8.addPlayer/2
// Needs: EntityTracker1_8.checkNametagVisibility/1
// Needs: EntityTracker1_8.getPlayerEntityId/1
// Needs: EntityTracker1_8.setClientEntityGameMode/1
// Needs: PlayerSessionStorage.getPlayerEquipment/2

/// `getProtocolInfo().getUuid()`
fn own_uuid(context: &Context<'_>) -> Result<u128, Error> {
    Ok(context.connection.uuid.ok_or(NULL)?)
}

const SURVIVAL: u8 = 0;

/// 1.7 shows no blocks that an adventurer may break, so who asks for it has survival there
fn replaced<T: From<u8> + PartialEq>(context: &Context<'_>, game_mode: T) -> T {
    const ADVENTURE: u8 = 2;
    if context.route().settings().replace_adventure && game_mode == T::from(ADVENTURE) { T::from(SURVIVAL) } else { game_mode }
}

/// `equals(clientEntityIdOrNull())`
fn looks_through_own_eyes(context: &mut Context<'_>) -> Result<bool, Error> {
    let own = context.world().client_entity;
    Ok(context.storage::<EntityTracker1_8>()?.spectating_client_entity_id == own)
}

// Instead of: EntityPacketRewriter1_8.registerPackets/0 LOGIN #e54792c7
pub(crate) fn login(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let entity = *wrapper.passthrough(INT)?;
    let game_mode = replaced(context, wrapper.read(UNSIGNED_BYTE)?);
    wrapper.write(UNSIGNED_BYTE, game_mode);
    let dimension = *wrapper.passthrough(BYTE)?;
    (0..2).try_for_each(|_| wrapper.passthrough(UNSIGNED_BYTE).map(drop))?;
    wrapper.passthrough(STRING)?;
    wrapper.read(BOOLEAN)?; // Whether the client shows less in F3
    rewriter::entity::track_player(context, RULES, entity)?;
    rewriter::entity::set_environment(context, dimension.into());
    let player = own_uuid(context)?;
    add_player(context, entity, player)?;
    set_client_entity_game_mode(context, game_mode.into())?;
    *context.storage::<ScoreboardTracker>()? = ScoreboardTracker::default();
    Ok(())
}

// Instead of: EntityPacketRewriter1_8.registerPackets/0 REMOVE_ENTITIES #024d08e6
pub(crate) fn remove(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let entities = wrapper.read(VAR_INT_ARRAY_PRIMITIVE)?;
    for id in &entities {
        rewriter::entity::remove(RULES, context, *id)?;
    }
    wrapper.cancel();
    for part in entities.chunks(i8::MAX as usize) {
        let mut packet = Wrapper::new(to::REMOVE_ENTITIES);
        packet.write(INT_ARRAY, part.to_vec());
        context.send(packet)?;
    }
    Ok(())
}

// Instead of: EntityPacketRewriter1_8.registerPackets/0 SET_ENTITY_DATA #6b1e90e6
pub(crate) fn data(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let entity = wrapper.read(VAR_INT)?;
    let mut data = wrapper.read(&TYPES_1_8.entity_data)?;
    if context.storage::<EntityTracker1_8>()?.holograms.contains(&entity) {
        wrapper.cancel();
        holograms::sync(context, &VirtualHologramEntity(entity), &data)?;
    } else if context.entity(entity).is_some() {
        RULES.handle_entity(RULES, context, entity, &mut data)?;
    } else {
        wrapper.cancel();
    }
    if context.world().client_entity.ok_or(NULL)? == entity {
        update(context, &data)?;
    }
    wrapper.write(INT, entity);
    wrapper.write(&TYPES_1_7.entity_data, data);
    Ok(())
}

// Instead of: EntityPacketRewriter1_8.registerPackets/0 ADD_PLAYER #13cee752
pub(crate) fn add(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let entity = *wrapper.passthrough(VAR_INT)?;
    let player = wrapper.read(UUID)?;
    wrapper.write(STRING, java::uuid(player));
    let mut head = None;
    match get(context, player)? {
        None => {
            wrapper.write(STRING, String::new());
            wrapper.write(VAR_INT, 0);
        }
        Some(profile) => {
            wrapper.write(STRING, shortened(&profile.name, 16)?);
            wrapper.write(VAR_INT, profile.properties.len() as i32);
            for it in &profile.properties {
                wrapper.write(STRING, it.name.clone());
                wrapper.write(STRING, it.value.clone());
                wrapper.write(STRING, it.signature.clone().unwrap_or_default());
            }
            if profile.game_mode == SPECTATOR {
                head = Some(profile.skull(player)?);
            }
        }
    }
    if let Some(head) = head {
        for slot in 0..5 {
            equip(context, entity, slot, if slot == 4 { head.clone() } else { Item::hole() })?;
        }
    }
    add_player(context, entity, player)?;
    (0..3).try_for_each(|_| wrapper.passthrough(INT).map(drop))?;
    (0..2).try_for_each(|_| wrapper.passthrough(BYTE).map(drop))?;
    wrapper.passthrough(SHORT)?;
    let mut data = wrapper.read(&TYPES_1_8.entity_data)?;
    let of_type = ENTITY_TYPES_1_8.named("PLAYER").ok_or(NULL)?;
    entities::before_add(context, entity, of_type)?;
    context.add_entity(entity, of_type)?;
    RULES.handle_entity(RULES, context, entity, &mut data)?;
    wrapper.write(&TYPES_1_7.entity_data, data);
    check_nametag_visibility(context, entity)
}

fn shortened(text: &str, length: i32) -> Result<String, Error> {
    if java::length(text) > length { java::substring(text, 0, Some(length)) } else { Ok(text.to_owned()) }
}

fn equip(context: &mut Context<'_>, entity: i32, slot: i16, item: Item) -> Result<(), Error> {
    context.spend(EXTRA_PACKET + item.tag.as_ref().map_or(0, Compound::size))?;
    let mut packet = Wrapper::new(to::SET_EQUIPPED_ITEM);
    packet.write(INT, entity);
    packet.write(SHORT, slot);
    packet.write(&COMPRESSED_NBT_ITEM, Some(item));
    context.send_later(packet);
    Ok(())
}

// Instead of: EntityPacketRewriter1_8.registerPackets/0 SET_EQUIPPED_ITEM #3725b5ab
pub(crate) fn equipment(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let entity = wrapper.read(VAR_INT)?;
    wrapper.write(INT, entity);
    let slot = *wrapper.passthrough(SHORT)?;
    let mut item = wrapper.read(&OPTIONAL_ITEM1_8)?.unwrap_or_else(Item::hole);
    items::to_client(context, &mut item, false)?;
    let is_own = context.world().client_entity.ok_or(NULL)? == entity;
    if slot > if is_own { 3 } else { 4 } {
        wrapper.cancel();
    }
    if context.storage::<EntityTracker1_8>()?.holograms.contains(&entity) {
        holograms::set_equipment(context, &VirtualHologramEntity(entity), slot.into(), Some(&item))?;
    }
    if let Some(player) = context.storage::<EntityTracker1_8>()?.entity_id_to_uuid.get(&entity).copied() {
        remember_equipment(context, player, Some(&item), slot.into())?;
        if get(context, player)?.is_some_and(|it| it.game_mode == SPECTATOR) {
            wrapper.cancel();
        }
    }
    wrapper.write(&COMPRESSED_NBT_ITEM, Some(item));
    Ok(())
}

/// What the player has put on itself. In Java it is the very item of the packet, which goes on to the step for 1.7.2, and that changes heads.
/// Only so does the client know whose head it is when it gets it again, as nobody changes the packet that says so then.
// Instead of: PlayerSessionStorage.setPlayerEquipment/3 #fd665913
pub(crate) fn set_player_equipment(context: &mut Context<'_>, player: u128, item: Option<&Item>, slot: i32) -> Result<(), Error> {
    let mut item = item.cloned();
    // A spectator doesn't get the packet
    if !entity_tracker1_8::is_spectator(context)? {
        as_client_has(context, item.as_mut())?;
    }
    remember_equipment(context, player, item.as_ref(), slot)
}

/// What the step after this one makes of an item in a window
fn as_client_has(context: &Context<'_>, item: Option<&mut Item>) -> Result<(), Error> {
    if context.route().client() <= ProtocolVersion::V1_7_2 { v1_7_6_10_to_1_7_2_5::to_client(item) } else { Ok(()) }
}

/// Nothing is something that somebody can wear too
pub(crate) fn remember_equipment(context: &mut Context<'_>, player: u128, item: Option<&Item>, slot: i32) -> Result<(), Error> {
    let worn = context.storage::<PlayerSessionStorage>()?.player_equipment.or_put(player, java::array(Item::hole(), 5)?)?;
    if let Some(worn) = usize::try_from(slot).ok().and_then(|it| worn.get_mut(it)) {
        *worn = item.cloned().unwrap_or_else(Item::hole);
    }
    Ok(())
}

// Instead of: EntityTracker1_8.isPlayerNametagHidden/1 #397eaaa1
pub(crate) fn is_nametag_hidden(context: &mut Context<'_>, entity: i32) -> Result<bool, Error> {
    let Some(player) = context.storage::<EntityTracker1_8>()?.entity_id_to_uuid.get(&entity).copied() else { return Ok(false) };
    let Some(name) = get(context, player)?.map(|it| it.name.clone()) else { return Ok(false) };
    super::world::is_nametag_hidden(context, &name)
}

// Instead of: EntityTracker1_8.checkNametagVisbility/1 #c9908e2b
pub(crate) fn check_nametags(context: &mut Context<'_>, name: &str) -> Result<(), Error> {
    for player in storage(context)?.named(name).to_vec() {
        let entity = get_player_entity_id(context, player)?;
        if entity == -1 {
            return Ok(());
        }
        check_nametag_visibility(context, entity)?;
    }
    Ok(())
}

/// What moves with a mob that has to be changed for the client
// Instead of: EntityPacketRewriter1_8.registerPackets/0 ADD_MOB #942479e2
pub(crate) fn add_mob(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let entity = *wrapper.passthrough(VAR_INT)?;
    let id = i32::from(*wrapper.passthrough(UNSIGNED_BYTE)?);
    let place = [*wrapper.passthrough(INT)?, *wrapper.passthrough(INT)?, *wrapper.passthrough(INT)?];
    let [yaw, pitch, head_yaw] = [*wrapper.passthrough(BYTE)?, *wrapper.passthrough(BYTE)?, *wrapper.passthrough(BYTE)?].map(degrees);
    (0..3).try_for_each(|_| wrapper.passthrough(SHORT).map(drop))?;
    let mut data = wrapper.read(&TYPES_1_8.entity_data)?;
    let of_type = ENTITY_TYPES_1_8.by_id(id);
    if let Some(of_type) = of_type {
        entities::before_add(context, entity, of_type)?;
        context.add_entity(entity, of_type)?;
    }
    if of_type.is_some() && of_type == ENTITY_TYPES_1_8.named("ARMOR_STAND") {
        wrapper.cancel();
        let hologram = VirtualHologramEntity(entity);
        let [x, y, z] = place.map(|it| f64::from(it) / 32.0);
        holograms::set_position(context, &hologram, x, y, z)?;
        holograms::set_rotation(context, &hologram, yaw, pitch)?;
        holograms::set_head_yaw(context, &hologram, head_yaw)?;
        holograms::sync_state(context, &hologram, &data)?;
    }
    if let Some(of_type) = context.entity(entity) {
        RULES.handle_entity(RULES, context, entity, &mut data)?;
        if let Some(replacement) = rewriter::entity_data::replacement(RULES, of_type) {
            wrapper.set(UNSIGNED_BYTE, 0, replacement.id(RULES) as i16)?;
            if replacement.spawn.is_some() {
                replacement.create_data(context, &mut data)?;
            }
        }
    }
    wrapper.write(&TYPES_1_7.entity_data, data);
    Ok(())
}

fn degrees(angle: i8) -> f32 {
    f32::from(angle) * 360.0 / 256.0
}

// Instead of: EntityTracker1_8.checkNametagVisibilities/0 #b0e0ef41
pub(crate) fn check_all_nametags(context: &mut Context<'_>) -> Result<(), Error> {
    let all: Vec<i32> = context.storage::<EntityTracker1_8>()?.entity_id_to_uuid.entries()?.map(|it| *it.0).collect();
    for entity in all {
        if context.entity(entity).is_some() {
            check_nametag_visibility(context, entity)?;
        }
    }
    Ok(())
}

/// The client forgets what it knows about the player
// Instead of: PlayerPacketRewriter1_8.registerPackets/0 RESPAWN #b97a59f4
pub(crate) fn respawn(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let dimension = *wrapper.passthrough(INT)?;
    wrapper.passthrough(UNSIGNED_BYTE)?;
    let game_mode = replaced(context, wrapper.read(UNSIGNED_BYTE)?);
    wrapper.write(UNSIGNED_BYTE, game_mode);
    set_client_entity_game_mode(context, game_mode.into())?;
    // The client looks through its own eyes again, and the server says nothing of it
    let own = context.world().client_entity;
    context.storage::<EntityTracker1_8>()?.spectating_client_entity_id = own;
    if rewriter::entity::set_environment(context, dimension) {
        rewriter::entity::clear_others(context, RULES)?;
        let (entity, player) = (context.world().client_entity.ok_or(NULL)?, own_uuid(context)?);
        add_player(context, entity, player)?;
    }
    let known = &context.storage::<EntityTracker1_8>()?.entity_data;
    if known.is_empty() {
        return Ok(());
    }
    const HEALTH: i32 = 6;
    let data = known.iter().filter(|it| it.index != HEALTH).cloned().collect();
    let mut packet = Wrapper::new(to::SET_ENTITY_DATA);
    packet.write(INT, context.world().client_entity.ok_or(NULL)?);
    packet.write(&TYPES_1_7.entity_data, data);
    wrapper.add_follower(context.step, packet);
    Ok(())
}

// Instead of: PlayerPacketRewriter1_8.registerPackets/0 PLAYER_POSITION #ac78ef6e
pub(crate) fn position(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let [mut x, mut y, mut z] = [wrapper.read(DOUBLE)?, wrapper.read(DOUBLE)?, wrapper.read(DOUBLE)?];
    let [mut yaw, mut pitch] = [wrapper.read(FLOAT)?, wrapper.read(FLOAT)?];
    let flags = wrapper.read(BYTE)?;
    let is_relative = |flag: i8| flags & flag == flag;
    let player = context.storage::<PlayerSessionStorage>()?;
    if is_relative(0x01) {
        x += player.pos_x;
    }
    if is_relative(0x02) {
        y += player.pos_y;
    }
    player.received_pos_y = y;
    if is_relative(0x04) {
        z += player.pos_z;
    }
    if is_relative(0x08) {
        yaw += player.yaw;
    }
    if is_relative(0x10) {
        pitch += player.pitch;
    }
    let is_on_ground = player.on_ground;
    // The height of the eyes
    [x, y + f64::from(1.62_f32), z].into_iter().for_each(|it| wrapper.write(DOUBLE, it));
    [yaw, pitch].into_iter().for_each(|it| wrapper.write(FLOAT, it));
    wrapper.write(BOOLEAN, is_on_ground);
    if !looks_through_own_eyes(context)? {
        wrapper.cancel();
        // Clients of 1.8 answer here too, and servers since 1.9 don't listen to a player who hasn't
        let mut answer = Wrapper::new(to_server::MOVE_PLAYER_POS_ROT);
        [x, y, z].into_iter().for_each(|it| answer.write(DOUBLE, it));
        [yaw, pitch].into_iter().for_each(|it| answer.write(FLOAT, it));
        answer.write(BOOLEAN, false); // On ground
        context.send_later(answer);
    }
    Ok(())
}

// Instead of: PlayerPacketRewriter1_8.registerPackets/0 GAME_EVENT #49360299
pub(crate) fn game_event(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    const CHANGE_GAME_MODE: i16 = 3;
    let event = *wrapper.passthrough(UNSIGNED_BYTE)?;
    let mut game_mode = *wrapper.passthrough(FLOAT)? as i32;
    if event != CHANGE_GAME_MODE {
        return Ok(());
    }
    if game_mode == SPECTATOR || entity_tracker1_8::is_spectator(context)? {
        let player = own_uuid(context)?;
        for (slot, mut item) in (0_i16..).zip(worn(context, player, game_mode, 4)?) {
            if game_mode != SPECTATOR {
                // It is still the one that is remembered
                as_client_has(context, Some(&mut item))?;
                remember_equipment(context, player, Some(&item), slot.into())?;
            }
            let mut packet = Wrapper::new(to::CONTAINER_SET_SLOT);
            packet.write(BYTE, 0);
            packet.write(SHORT, 8 - slot);
            packet.write(&COMPRESSED_NBT_ITEM, Some(item));
            context.send_later(packet);
        }
    }
    if replaced(context, game_mode) != game_mode {
        game_mode = SURVIVAL.into();
        wrapper.set(FLOAT, 0, 0.0)?;
    }
    set_client_entity_game_mode(context, game_mode)
}

/// What a player shows after a change to or from a spectator, whose head is on the last place
fn worn(context: &mut Context<'_>, player: u128, game_mode: i32, count: usize) -> Result<Vec<Item>, Error> {
    let mut all = vec![Item::hole(); count];
    if game_mode == SPECTATOR {
        if let (Some(last), Some(profile)) = (all.last_mut(), get(context, player)?) {
            *last = profile.skull(player)?;
        }
        return Ok(all);
    }
    for (slot, item) in (0..).zip(&mut all) {
        *item = get_player_equipment(context, player, slot)?.unwrap_or_else(Item::hole);
    }
    Ok(all)
}

/// A line in the list of players
fn list(context: &mut Context<'_>, name: String, ping: Option<i32>) {
    let mut packet = Wrapper::new(to::PLAYER_INFO);
    packet.write(STRING, name);
    packet.write(BOOLEAN, ping.is_some());
    packet.write(SHORT, ping.unwrap_or(0) as i16);
    context.send_later(packet);
}

fn display_name(context: &mut Context<'_>, name: Option<Json>) -> Result<Option<String>, Error> {
    let Some(mut name) = name else { return Ok(None) };
    Ok(Some(legacy_texts::json_to_text(context, &mut name)?.to_utf8().into_owned()))
}

// Instead of: PlayerPacketRewriter1_8.registerPackets/0 PLAYER_INFO #d764f6c7
pub(crate) fn info(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    wrapper.cancel();
    let action = wrapper.read(VAR_INT)?;
    let count = wrapper.read(VAR_INT)?;
    for _ in 0..count {
        let player = wrapper.read(UUID)?;
        match action {
            0 => {
                let name = wrapper.read(STRING)?;
                let properties = wrapper.read(PROFILE_PROPERTY_ARRAY)?;
                let (game_mode, ping) = (wrapper.read(VAR_INT)?, wrapper.read(VAR_INT)?);
                let shown = wrapper.read(OPTIONAL_COMPONENT)?;
                let display_name = display_name(context, shown)?;
                let before = storage(context)?.remove(player);
                let shown =
                    storage(context)?.put(player, Profile { name, display_name, shown: String::new(), properties, ping, game_mode })?;
                if let Some(before) = before.filter(|it| it.shown != shown) {
                    list(context, before.shown, None);
                }
                list(context, shown, Some(ping));
            }
            1 => {
                let game_mode = wrapper.read(VAR_INT)?;
                let Some(before) = get(context, player)?.map(|it| it.game_mode).filter(|it| *it != game_mode) else { continue };
                if game_mode == SPECTATOR || before == SPECTATOR {
                    let entity = get_player_entity_id(context, player)?;
                    let is_own = entity == context.world().client_entity.ok_or(NULL)?;
                    if entity != -1 {
                        for (slot, item) in (0..).zip(worn(context, player, game_mode, if is_own { 4 } else { 5 })?) {
                            equip(context, entity, slot, item)?;
                        }
                    }
                }
                if let Some(it) = get(context, player)? {
                    it.game_mode = game_mode;
                }
            }
            2 => {
                let ping = wrapper.read(VAR_INT)?;
                let Some(profile) = get(context, player)?.filter(|it| it.ping != ping) else { continue };
                profile.ping = ping;
                let shown = profile.shown.clone();
                list(context, shown, Some(ping));
            }
            3 => {
                let name = wrapper.read(OPTIONAL_COMPONENT)?;
                if get(context, player)?.is_none() {
                    continue;
                }
                let name = display_name(context, name)?;
                let Some(profile) = get(context, player)?.filter(|it| it.display_name != name) else { continue };
                let (before, ping) = (profile.shown.clone(), profile.ping);
                list(context, before, None);
                let after = storage(context)?.show_as(player, name)?;
                list(context, after, Some(ping));
            }
            4 => {
                let Some(profile) = storage(context)?.remove(player) else { continue };
                list(context, profile.shown, None);
            }
            _ => {}
        }
    }
    Ok(())
}

/// Clients before 1.8 have no titles, and nobody shows them in another way: `TitleRenderProvider` is for the platforms.
// Instead of: PlayerPacketRewriter1_8.registerPackets/0 SET_TITLES #aeb52a2f
pub(crate) fn title(wrapper: &mut Wrapper<'_>, _: &mut Context<'_>) -> Result<(), Error> {
    wrapper.cancel();
    wrapper.read(VAR_INT).map(drop)
}

// Instead of: PlayerPacketRewriter1_8.registerPackets/0 RESOURCE_PACK #82a10dcd
pub(crate) fn resource_pack(wrapper: &mut Wrapper<'_>, _: &mut Context<'_>) -> Result<(), Error> {
    wrapper.write(STRING, "MC|RPack".to_owned());
    let url = wrapper.read(STRING)?;
    wrapper.write(SHORT_BYTE_ARRAY, url.into_bytes());
    wrapper.read(STRING)?; // Hash
    Ok(())
}

// Instead of: PlayerPacketRewriter1_8.registerPackets/0 CUSTOM_PAYLOAD #e52c70c3
pub(crate) fn payload_to_client(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let channel = wrapper.read(STRING)?;
    wrapper.cancel();
    match payload(wrapper, context, channel) {
        // Java goes on without the packet
        Err(error) if java::is_caught(&error, true) => Ok(()),
        result => result,
    }
}

fn payload(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>, channel: String) -> Result<(), Error> {
    let mut content = Vec::new();
    match &*channel {
        "MC|TrList" => {
            INT.write(&mut content, &wrapper.read(INT)?)?;
            let size = wrapper.read(UNSIGNED_BYTE)?;
            UNSIGNED_BYTE.write(&mut content, &size)?;
            let mut trade_item = |wrapper: &mut Wrapper<'_>, content: &mut Vec<u8>| {
                let mut item = wrapper.read(&OPTIONAL_ITEM1_8)?.unwrap_or_else(Item::hole);
                items::to_client(context, &mut item, false)?;
                COMPRESSED_NBT_ITEM.write(content, &Some(item))
            };
            for _ in 0..size {
                trade_item(wrapper, &mut content)?;
                trade_item(wrapper, &mut content)?;
                let has_second = wrapper.read(BOOLEAN)?;
                BOOLEAN.write(&mut content, &has_second)?;
                if has_second {
                    trade_item(wrapper, &mut content)?;
                }
                BOOLEAN.write(&mut content, &wrapper.read(BOOLEAN)?)?; // Whether it is off
                wrapper.read(INT)?; // How often it was used, and how often it can be
                wrapper.read(INT)?;
            }
        }
        "MC|Brand" => content = wrapper.read(STRING)?.into_bytes(),
        _ => {}
    }
    // Another step can have read or written some of it as something else
    wrapper.write_body(&mut content)?;
    if content.len() > i16::MAX as usize {
        return Ok(());
    }
    let mut packet = Wrapper::new(to::CUSTOM_PAYLOAD);
    packet.write(STRING, channel);
    packet.write(SHORT_BYTE_ARRAY, content);
    context.send(packet)
}

/// Spectators don't have the menu to find other players, so they write whom they want to see
const TELEPORT: &str = "/stp ";

/// `split(" ")`, which leaves out what is empty at the end
fn words(text: &str) -> Vec<&str> {
    text.trim_end_matches(' ').split(' ').collect()
}

// Instead of: PlayerPacketRewriter1_8.registerPackets/0 SERVERBOUND/CHAT #33694baf
pub(crate) fn chat_to_server(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let message = wrapper.passthrough(STRING)?.clone();
    if !entity_tracker1_8::is_spectator(context)? || !java::lower_case(&message).starts_with(TELEPORT) {
        return Ok(());
    }
    let words = words(&message);
    let name = words.get(1).ok_or_else(java::thrown)?;
    let Some(player) = storage(context)?.first_named(name)? else { return Ok(()) };
    wrapper.cancel();
    let mut packet = Wrapper::new(to_server::TELEPORT_TO_ENTITY);
    packet.write(UUID, player);
    context.send_to_server(packet)
}

// Instead of: PlayerPacketRewriter1_8.registerPackets/0 COMMAND_SUGGESTION #c576b1a2
pub(crate) fn suggestion(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let message = wrapper.passthrough(STRING)?.clone();
    wrapper.write(OPTIONAL_POSITION1_8, None);
    if !java::lower_case(&message).starts_with(TELEPORT) {
        return Ok(());
    }
    wrapper.cancel();
    let words = words(&message);
    if words.len() > 2 {
        return Ok(());
    }
    let names = storage(context)?.beginning_with(words.get(1).copied().unwrap_or_default())?;
    let mut packet = Wrapper::new(to::COMMAND_SUGGESTIONS);
    packet.write(VAR_INT, names.len() as i32);
    names.into_iter().for_each(|it| packet.write(STRING, it));
    context.send_later(packet);
    Ok(())
}

/// `new String(bytes, UTF_8)`
fn text_of_rest(wrapper: &mut Wrapper<'_>) -> Result<String, Error> {
    Ok(String::from_utf8_lossy(&wrapper.read(REMAINING_BYTES)?).into_owned())
}

// Instead of: PlayerPacketRewriter1_8.registerPackets/0 SERVERBOUND/CUSTOM_PAYLOAD #32cd157a
pub(crate) fn payload_to_server(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let channel = wrapper.passthrough(STRING)?.clone();
    wrapper.read(SHORT)?; // Length
    match &*channel {
        "MC|TrSel" => {
            wrapper.passthrough(INT)?;
            wrapper.read(REMAINING_BYTES)?;
        }
        "MC|AdvCdm" => {
            let numbers = match *wrapper.passthrough(BYTE)? {
                0 => 3, // The place of a block
                1 => 1, // The id of a minecart
                _ => 0,
            };
            (0..numbers).try_for_each(|_| wrapper.passthrough(INT).map(drop))?;
            wrapper.passthrough(STRING)?;
            wrapper.write(BOOLEAN, true); // It remembers what comes out, which only 1.8 can change
            wrapper.read(REMAINING_BYTES)?;
        }
        "MC|Beacon" => {
            (0..2).try_for_each(|_| wrapper.passthrough(INT).map(drop))?;
            wrapper.read(REMAINING_BYTES)?;
        }
        "MC|ItemName" => {
            let name = text_of_rest(wrapper)?;
            wrapper.write(STRING, name);
            let windows = context.storage::<InventoryTracker>()?;
            let mut packet = Wrapper::new(to::CONTAINER_SET_DATA);
            packet.write(UNSIGNED_BYTE, windows.anvil_id);
            packet.write(SHORT, 0);
            packet.write(SHORT, windows.level_cost);
            context.send(packet)?;
        }
        "MC|BEdit" | "MC|BSign" => {
            let mut book = wrapper.read(&COMPRESSED_NBT_ITEM)?.unwrap_or_else(Item::hole);
            wrapper.read(REMAINING_BYTES)?;
            let pages = book.tag.as_mut().filter(|_| channel == "MC|BSign").and_then(|it| it.list_of_mut("pages", TagKind::String));
            for page in pages.into_iter().flat_map(java::strings_mut) {
                *page = Json::Text(std::mem::take(page)).to_text();
            }
            items::to_server(context, &mut book)?;
            wrapper.write(&OPTIONAL_ITEM1_8, Some(book));
        }
        "MC|Brand" => {
            let brand = text_of_rest(wrapper)?;
            wrapper.write(STRING, brand);
        }
        _ => {}
    }
    Ok(())
}
