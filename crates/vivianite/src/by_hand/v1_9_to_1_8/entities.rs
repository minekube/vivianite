//! What an entity is told besides its place, whom it carries, and how fast it can hit

use super::cooldown::CooldownStorage;
use super::items::{is_known_attribute, to_client};
use crate::data::tables::{DATA_INDEXES_1_9, ENTITY_TYPES_1_9};
use crate::entity_data::{Data, Kind};
use crate::generated::v1_9_to_1_8::RULES;
use crate::generated::v1_9_to_1_8::entity_packet_rewriter1_9::send_delayed_potion_spawn;
use crate::generated::v1_9_to_1_8::entity_tracker1_9::EntityTracker1_9;
use crate::java::{self, Event};
use crate::packets::clientbound_play_1_8::SET_ENTITY_LINK;
use crate::rewriter::legacy_items;
use crate::types::{BOOLEAN, BYTE, DOUBLE, INT, STRING, UUID, VAR_INT};
use crate::{Context, Error, Wrapper};

// Needs: EntityPacketRewriter1_9.sendDelayedPotionSpawn/3

const BYTES: i32 = 0;
const SHORTS: i32 = 1;
const INTS: i32 = 2;
const STRINGS: i32 = 4;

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

/// Whether an entity eats, aims or drinks
const IS_USING: i8 = 1 << 4;

/// Four bytes, as numbers were written before 1.9
pub(super) fn int(value: i32) -> Data {
    Data::Bytes(Kind::Fixed(4), value.to_be_bytes().into())
}

fn short(value: i32) -> Data {
    Data::Bytes(Kind::Fixed(2), (value as i16).to_be_bytes().into())
}

/// `(Integer) value`
fn integer(value: &Data) -> Result<i32, Error> {
    java::data_number(value)?.ok_or(java::NULL.into())
}

/// The owner of a tamed animal. Anything that isn't there is `null` for Java, whatever it would have been.
fn owner(data: &Data) -> Result<Option<u128>, Error> {
    let Data::Bytes(Kind::Optional(_), bytes) = data else { return Err(java::thrown()) };
    match bytes.split_first() {
        Some((1, uuid)) => Ok(Some(u128::from_be_bytes(uuid.try_into().map_err(|_| java::thrown())?))),
        _ => Ok(None),
    }
}

// Instead of: EntityPacketRewriter1_9.handleEntityData/2 #4b8e3807
pub(crate) fn data(event: &mut Event<'_, '_>) -> Result<(), Error> {
    let entity = event.entity;
    if event.of_type.is_some()
        && event.of_type == ENTITY_TYPES_1_9.named("POTION")
        && let Data::Item(item) = &event.data.value
        && !item.is_hole()
    {
        let mut item = item.clone();
        send_delayed_potion_spawn(event, &mut item)?;
        event.cancel();
        return Ok(());
    }
    if event.data.index == 0 {
        let status = java::data::<i8>(&event.data.value)?;
        let tracker = event.context.storage::<EntityTracker1_9>()?;
        tracker.status.put(entity, status.into())?;
        if tracker.hand_active.contains(&entity) {
            java::set_data(event.data, status | IS_USING)?;
        }
    }
    let known = event.of_type.and_then(|it| DATA_INDEXES_1_9.of_new(&ENTITY_TYPES_1_9, it, event.data.index));
    let Some(known) = known else {
        event.cancel();
        return Ok(());
    };
    let (Some(old_kind), Some(new_kind)) = (known.old_kind, known.new_kind) else {
        if known.name == "PLAYER_HAND" {
            let is_active = java::data::<i8>(&event.data.value)? & 1 != 0;
            let tracker = event.context.storage::<EntityTracker1_9>()?;
            if is_active {
                tracker.hand_active.add(entity)?;
            } else {
                tracker.hand_active.remove(&entity);
            }
            let status = tracker.status.get(&entity).copied().unwrap_or(0) as i8;
            let status = if is_active { status | IS_USING } else { status & !IS_USING };
            event.extra.push(java::entity_data(0, BYTES, status));
        }
        event.cancel();
        return Ok(());
    };
    let value = event.data.value.clone();
    event.data.index = known.old;
    event.data.kind = old_kind;
    event.data.of = None;
    match new_kind {
        new::BYTE if old_kind == INTS => event.data.value = int(java::data::<i8>(&value)?.into()),
        // Java looks whether the value fits
        new::BYTE => _ = java::data::<i8>(&value)?,
        new::FLOAT => _ = java::data::<f32>(&value)?,
        new::STRING => _ = java::data::<String>(&value)?,
        new::ROTATIONS if matches!(value, Data::Bytes(Kind::Fixed(12), _)) => {}
        new::ROTATIONS => return Err(java::thrown()),
        new::OPTIONAL_UUID if old_kind == STRINGS => {
            java::put_data(event.data, owner(&value)?.map(java::uuid).unwrap_or_default());
        }
        new::OPTIONAL_BLOCK_STATE => {
            event.cancel();
            let mut data = java::entity_data(known.old, SHORTS, 0_i8);
            data.value = short(mapped_block(integer(&value)?)?);
            event.extra.push(data);
        }
        new::VAR_INT => {
            let number = integer(&value)?;
            match old_kind {
                BYTES => java::put_data(event.data, number as i8),
                SHORTS => event.data.value = short(number),
                INTS if known.name == "ABSTRACT_MINECART_BLOCK" => event.data.value = int(mapped_block(number)?),
                INTS => event.data.value = int(number),
                _ => {}
            }
        }
        // A text has never been one of the client
        new::COMPONENT => return Err(java::thrown()),
        new::BOOLEAN => {
            let is = java::data::<bool>(&value)?;
            let yes = if known.name == "ABSTRACT_AGEABLE_AGE" { -1 } else { 1 };
            java::put_data(event.data, if is { yes } else { 0_i8 });
        }
        new::ITEM => {
            let Data::Item(item) = &mut event.data.value else { return Err(java::thrown()) };
            to_client(event.context, item, false)?;
        }
        _ => event.cancel(),
    }
    Ok(())
}

/// `handleBlockState`, for a block whose data stand in front of its id
fn mapped_block(state: i32) -> Result<i32, Error> {
    Ok(legacy_items::block(RULES, state & 0xfff, state >> 12 & 15)?.map_or(state, |it| it.id | it.data << 12))
}

/// The client only takes the first passenger off by itself
// Instead of: EntityTracker1_9.removeEntity/1 #5f516a9d
pub(crate) fn before_remove(context: &mut Context<'_>, entity: i32) -> Result<(), Error> {
    for passenger in context.storage::<EntityTracker1_9>()?.vehicles.remove(&entity).into_iter().flatten() {
        let mut packet = Wrapper::new(SET_ENTITY_LINK);
        packet.write(INT, passenger);
        packet.write(INT, -1);
        packet.write(BOOLEAN, false);
        context.send_later(packet);
    }
    let tracker = context.storage::<EntityTracker1_9>()?;
    tracker.offsets.remove(&entity);
    tracker.status.remove(&entity);
    tracker.hand_active.remove(&entity);
    tracker.pending_potions.remove(&entity);
    tracker.vehicles.retain(|passengers| {
        if let Some(place) = passengers.iter().position(|it| *it == entity) {
            passengers.remove(place);
        }
        !passengers.is_empty()
    });
    Ok(())
}

// Instead of: EntityTracker1_9.getPassengers/1 #55d80483
pub(crate) fn passengers(context: &mut Context<'_>, vehicle: i32) -> Result<Vec<i32>, Error> {
    Ok(context.storage::<EntityTracker1_9>()?.vehicles.get(&vehicle).cloned().unwrap_or_default())
}

// Instead of: EntityPacketRewriter1_9.registerPackets/0 UPDATE_ATTRIBUTES #b3c243b2
pub(crate) fn attributes(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let entity = *wrapper.passthrough(VAR_INT)?;
    let is_player = entity == context.world().client_entity.ok_or(java::NULL)?;
    let size = *wrapper.passthrough(INT)?;
    let mut removed = 0;
    for _ in 0..size {
        let key = wrapper.read(STRING)?;
        let value = wrapper.read(DOUBLE)?;
        let count = wrapper.read(VAR_INT)?;
        let is_known = is_known_attribute(&key);
        if is_known {
            wrapper.write(STRING, key.clone());
            wrapper.write(DOUBLE, value);
            wrapper.write(VAR_INT, count);
        }
        let mut modifiers = Vec::new();
        for _ in 0..count {
            let (uuid, amount, operation) = (wrapper.read(UUID)?, wrapper.read(DOUBLE)?, wrapper.read(BYTE)?);
            if is_known {
                wrapper.write(UUID, uuid);
                wrapper.write(DOUBLE, amount);
                wrapper.write(BYTE, operation);
            } else {
                modifiers.push((operation, amount));
            }
        }
        if !is_known {
            if is_player && key == "generic.attackSpeed" {
                context.storage::<CooldownStorage>()?.set_attack_speed(value, &modifiers);
            }
            removed += 1;
        }
    }
    wrapper.set(INT, 0, size.wrapping_sub(removed))
}
