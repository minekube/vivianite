//! What an entity is told besides its place, and what goes with it when it goes
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_8to1_9/provider/EntityIdProvider.java

use super::boss_bars;
use super::items::to_client;
use crate::data::tables::{DATA_INDEXES_1_9, ENTITY_TYPES_1_9};
use crate::entity_data::{Data, EntityData, Kind};
use crate::generated::v1_8_to_1_9::entity_tracker1_9::EntityTracker1_9;
use crate::item::Item;
use crate::java::{self, Event, NULL};
use crate::json::Json;
use crate::nbt::Text;
use crate::packets::clientbound_play_1_9::SET_EQUIPPED_ITEM;
use crate::text::SerializerVersion;
use crate::text::convert::{convert_json_or_empty, plain_to_json};
use crate::types::VAR_INT;
use crate::version_types::OPTIONAL_ITEM1_8;
use crate::{Context, Error, ProtocolVersion, Wrapper};

/// The kinds of 1.8
mod old {
    pub(super) const BYTE: i32 = 0;
    pub(super) const SHORT: i32 = 1;
    pub(super) const INT: i32 = 2;
    pub(super) const FLOAT: i32 = 3;
}

/// The kinds of 1.9
mod new {
    pub(super) const BYTE: i32 = 0;
    pub(super) const VAR_INT: i32 = 1;
    pub(super) const FLOAT: i32 = 2;
    pub(super) const STRING: i32 = 3;
    pub(super) const COMPONENT: i32 = 4;
    pub(super) const ITEM: i32 = 5;
    pub(super) const BOOLEAN: i32 = 6;
    pub(super) const ROTATIONS: i32 = 7;
    pub(super) const OPTIONAL_UUID: i32 = 11;
    pub(super) const OPTIONAL_BLOCK_STATE: i32 = 12;
}

/// Eats, aims or drinks
const IS_USING: i8 = 1 << 4;

fn number(data: &EntityData) -> Option<i32> {
    let Data::Bytes(Kind::Fixed(_), bytes) = &data.value else { return None };
    match data.kind {
        old::BYTE => bytes.first().map(|it| (*it as i8).into()),
        old::SHORT => bytes.first_chunk().map(|it| i16::from_be_bytes(*it).into()),
        old::INT => bytes.first_chunk().map(|it| i32::from_be_bytes(*it)),
        old::FLOAT => bytes.first_chunk().map(|it| f32::from_be_bytes(*it) as i32),
        _ => None,
    }
}

// Instead of: EntityPacketRewriter1_9.handleEntityData/2 #181ef6ce
pub(crate) fn data(event: &mut Event<'_, '_>) -> Result<(), Error> {
    let known = event.of_type.and_then(|it| DATA_INDEXES_1_9.of_old(&ENTITY_TYPES_1_9, it, event.data.index));
    let Some((known, Some(new_kind))) = known.map(|it| (it, it.new_kind)) else {
        event.cancel();
        return Ok(());
    };
    // Every value has to be of the type that it should be in 1.8. Only the block of an enderman can be any number.
    let is_expected = Some(event.data.kind) == known.old_kind;
    java::check(is_expected || new_kind == new::OPTIONAL_BLOCK_STATE)?;
    let old = number(event.data);
    let number = old.ok_or(NULL);
    event.data.index = known.new;
    event.data.kind = new_kind;
    event.data.of = None;
    match new_kind {
        new::BYTE => {
            let value = number? as i8;
            java::put_data(event.data, value);
            if known.name == "ENTITY_STATUS" {
                // Clients until 1.8 don't look at these two, which are for glowing and flying since then
                java::put_data(event.data, value & !(0xC0_u8 as i8));
                if event.of_type == ENTITY_TYPES_1_9.named("PLAYER") {
                    event.extra.push(java::entity_data(5, new::BYTE, i8::from(value & IS_USING != 0)));
                }
            }
        }
        new::OPTIONAL_UUID => {
            let owner = java::data::<String>(&event.data.value)?;
            let mut bytes = vec![0];
            if let Some(uuid) = Some(owner).filter(|it| !it.is_empty()).and_then(|it| java::parse_uuid(&it).ok()) {
                bytes = vec![1];
                bytes.extend_from_slice(&uuid.to_be_bytes());
            }
            event.data.value = Data::Bytes(Kind::Optional(16), bytes);
        }
        new::VAR_INT => java::put_data(event.data, number?),
        new::BOOLEAN => {
            let value = number?;
            java::put_data(event.data, if known.name == "ABSTRACT_AGEABLE_AGE" { value < 0 } else { value != 0 });
        }
        new::ITEM => {
            let item = java::data_item_mut(&mut event.data.value)?;
            to_client(event.context, item, false)?;
        }
        new::COMPONENT => {
            let text = java::data::<String>(&event.data.value)?;
            java::put_data(event.data, to_json(&text)?);
        }
        new::OPTIONAL_BLOCK_STATE => event.data.value = Data::OptionalBlockState(number?),
        // They are written in the same way
        new::FLOAT | new::STRING | new::ROTATIONS => {}
        _ => return Err(java::thrown()),
    }
    Ok(())
}

/// `STRING_TO_JSON`
pub(super) fn to_json(text: &str) -> Result<Json, Error> {
    convert_json_or_empty(&Text::from(text), SerializerVersion::V1_8, SerializerVersion::V1_9)
}

/// It also counts as what the player has in it, whoever it is for
// Instead of: EntityTracker1_9.setSecondHand/2 #33eb6fb7
pub(crate) fn set_second_hand(context: &mut Context<'_>, entity: i32, item: Option<&Item>) -> Result<(), Error> {
    context.storage::<EntityTracker1_9>()?.item_in_second_hand = item.cloned();
    let mut packet = Wrapper::new(SET_EQUIPPED_ITEM);
    packet.write(VAR_INT, entity);
    packet.write(VAR_INT, 1);
    packet.write(&OPTIONAL_ITEM1_8, item.cloned());
    context.send_later(packet);
    Ok(())
}

// Instead of: EntityTracker1_9.setSecondHand/1 #f5a70fa6
pub(crate) fn set_own_second_hand(context: &mut Context<'_>, item: Option<&Item>) -> Result<(), Error> {
    let player = player(context)?;
    set_second_hand(context, player, item)
}

fn shield() -> Item {
    Item { id: 442, amount: 1, ..Item::default() }
}

fn has(all: &[EntityData], index: i32) -> Option<&EntityData> {
    all.iter().find(|it| it.index == index)
}

/// What the player and those around them need besides, and the boss bars. Those that this adds are not looked at.
// Instead of: EntityTracker1_9.handleEntityData/2 #75913841
pub(crate) fn more_data(context: &mut Context<'_>, entity: i32, all: &mut Vec<EntityData>) -> Result<(), Error> {
    let Some(of_type) = context.entity(entity) else { return Ok(()) };
    let is = |name: &str| Some(of_type) == ENTITY_TYPES_1_9.named(name);
    let (is_skeleton, is_horse, is_player) = (is("SKELETON"), is("HORSE"), is("PLAYER"));
    let (is_dragon, is_wither) = (is("ENDER_DRAGON"), is("WITHER"));
    for place in 0..all.len() {
        // Its arms are up
        if is_skeleton && has(all, 12).is_none() {
            all.push(java::entity_data(12, new::BOOLEAN, true));
        }
        let Some(data) = all.get_mut(place) else { break };
        // A client of 1.8 shows no armor then, a newer one no horse
        if is_horse && data.index == 16 && !(0..=3).contains(&java::data::<i32>(&data.value)?) {
            java::put_data(data, 0);
        }
        if is_player && data.index == 0 {
            let is_using = java::data::<i8>(&data.value)? & IS_USING != 0;
            // Others that block with a sword get a shield. Newer clients block with the sword itself.
            if entity != context.world().client_entity.ok_or(NULL)? && context.route().client() < ProtocolVersion::V1_21_4 {
                let is_blocking = is_using && context.storage::<EntityTracker1_9>()?.valid_blocking.contains(&entity);
                set_second_hand(context, entity, is_blocking.then(shield).as_ref())?;
            }
        } else if is_player && data.index == 12 {
            let is_left = java::data::<i8>(&data.value)? < 0;
            all.push(java::entity_data(13, new::BYTE, i8::from(!is_left)));
        } else if (is_dragon || is_wither) && data.index == 2 {
            let title = java::data::<String>(&data.value)?;
            let title = if title.is_empty() { name_of_boss(is_dragon) } else { plain_to_json(&title) };
            boss_bars::set_title(context, entity, title)?;
        } else if (is_dragon || is_wither) && data.index == 6 {
            let health = java::data::<f32>(&data.value)? / if is_dragon { 200.0 } else { 300.0 };
            boss_bars::set_health(context, entity, java::max(0.0, java::min(health, 1.0)), name_of_boss(is_dragon))?;
        }
    }
    Ok(())
}

fn name_of_boss(is_dragon: bool) -> Json {
    let mut name = crate::json::Object::default();
    name.put("translate", Json::Text(if is_dragon { "entity.EnderDragon.name" } else { "entity.WitherBoss.name" }.into()));
    Json::Object(name)
}

// Instead of: EntityTracker1_9.removeEntity/1 #0025456e
pub(crate) fn before_remove(context: &mut Context<'_>, entity: i32) -> Result<(), Error> {
    let tracker = context.storage::<EntityTracker1_9>()?;
    tracker.vehicle_map.remove(&entity);
    tracker.vehicle_map.retain(|vehicle| *vehicle != entity);
    tracker.uuid_map.remove(&entity);
    tracker.valid_blocking.remove(&entity);
    tracker.known_holograms.remove(&entity);
    boss_bars::before_remove(context, entity)
}

/// Entities other than players have none in 1.8
// Instead of: EntityTracker1_9.getEntityUUID/1 #b2b8beae
pub(crate) fn uuid(context: &mut Context<'_>, entity: i32) -> Result<u128, Error> {
    if let Some(known) = context.storage::<EntityTracker1_9>()?.uuid_map.get(&entity) {
        return Ok(*known);
    }
    let uuid = java::random_uuid(context);
    context.storage::<EntityTracker1_9>()?.uuid_map.put(entity, uuid)?;
    Ok(uuid)
}

/// `EntityIdProvider`, for which nobody has another one
// Instead of: EntityTracker1_9.getProvidedEntityId/0 #1d2e7e91
pub(crate) fn player(context: &mut Context<'_>) -> Result<i32, Error> {
    context.world().client_entity.ok_or(NULL.into())
}
