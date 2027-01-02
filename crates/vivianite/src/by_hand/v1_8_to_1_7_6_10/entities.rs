//! What an entity is told besides its place, and who is known by which name

use super::holograms::{self, VirtualHologramEntity};
use super::items;
use crate::data::EntityType;
use crate::data::tables::{DATA_INDEXES_1_7, ENTITY_TYPES_1_8};
use crate::entity_data::{Data, EntityData, Kind};
use crate::generated::v1_8_to_1_7_6_10::RULES;
use crate::generated::v1_8_to_1_7_6_10::entity_tracker1_8::{self, EntityTracker1_8};
use crate::generated::v1_8_to_1_7_6_10::player_session_storage::PlayerSessionStorage;
use crate::java::{self, Event};
use crate::packets::clientbound_play_1_7_2_5::SET_ENTITY_LINK;
use crate::rewriter::legacy_items;
use crate::types::{BOOLEAN, INT};
use crate::{Context, Error, ErrorKind, Wrapper};

// Needs: EntityTracker1_8.despawnNametagHiderEntity/1
// Needs: EntityTracker1_8.getItemFrameRotation/1
// Needs: EntityTracker1_8.setItemFrameRotation/2
// Needs: EntityTracker1_8.setMapItemFrame/2
// Needs: EntityTracker1_8.getPassenger/1
// Needs: EntityTracker1_8.removeFromVehicle/1

/// The kinds of 1.7, of which those that 1.8 has too are the same there
pub(super) mod kind {
    pub(in super::super) const BYTE: i32 = 0;
    pub(in super::super) const INT: i32 = 2;
    pub(in super::super) const STRING: i32 = 4;
    pub(in super::super) const ITEM: i32 = 5;
}

/// A baby, as 1.8 only says that it is one
const AGE_OF_BABIES: i32 = -25000;

pub(super) fn int(value: i32) -> Data {
    Data::Bytes(Kind::Fixed(4), value.to_be_bytes().into())
}

// Instead of: EntityPacketRewriter1_8.handleEntityData/2 #25d59a34
pub(crate) fn data(event: &mut Event<'_, '_>) -> Result<(), Error> {
    let index = event.data.index;
    let done = rewrite(event);
    // Java has the same data in both places
    holograms::keep_rewritten(event.context, event.entity, index, event.data)?;
    done
}

pub(super) fn rewrite(event: &mut Event<'_, '_>) -> Result<(), Error> {
    let of_type = event.of_type.ok_or(java::NULL)?;
    let Some(known) = DATA_INDEXES_1_7.of_new(&ENTITY_TYPES_1_8, of_type, event.data.index) else {
        event.cancel();
        return Ok(());
    };
    let Some(old_kind) = known.old_kind else {
        event.cancel();
        return Ok(());
    };
    let new_kind = known.new_kind.ok_or(java::NULL)?;
    // `setTypeAndValue`: each kind has a class of its own
    java::check(event.data.kind == new_kind)?;
    event.data.of = None;
    event.data.kind = old_kind;
    event.data.index = known.old;
    match old_kind {
        kind::INT if new_kind == kind::BYTE => {
            let value = i32::from(java::data::<i8>(&event.data.value)?);
            event.data.value = int(if value < 0 && known.name == "ABSTRACT_AGEABLE_AGE" { AGE_OF_BABIES } else { value });
        }
        kind::INT if known.name == "ABSTRACT_MINECART_BLOCK_INSIDE" => {
            // 1.7 has the data of the block in the upper 16 bits
            let Data::Bytes(Kind::Fixed(4), bytes) = &event.data.value else { return Err(java::thrown()) };
            let block = i32::from_be_bytes(*bytes.first_chunk().ok_or(java::thrown())?);
            let (id, data) = mapped_block(block)?;
            event.data.value = int(id | data << 16);
        }
        kind::BYTE if known.name == "ITEM_FRAME_ROTATION" => {
            let rotation = java::data::<i8>(&event.data.value)?;
            entity_tracker1_8::set_item_frame_rotation(event.context, event.entity, rotation.into())?;
            let rotation = entity_tracker1_8::get_item_frame_rotation(event.context, event.entity)?;
            java::put_data(event.data, rotation);
        }
        kind::BYTE if known.name == "ENDERMAN_CARRIED_BLOCK" => {
            // 1.8 has the id and the data in one number
            let (id, data) = mapped_block(java::data::<i16>(&event.data.value)?.into())?;
            java::put_data(event.data, id as i8);
            event.extra.push(java::entity_data(ENDERMAN_CARRIED_BLOCK_DATA, kind::BYTE, data as i8));
        }
        kind::BYTE if known.name == "PLAYER_SKIN_FLAGS" => {
            let has_cape = java::data::<i8>(&event.data.value)? & 1 != 0;
            java::put_data(event.data, if has_cape { 0_i8 } else { 2 });
        }
        kind::ITEM => {
            if known.name == "ITEM_FRAME_ITEM" {
                let is_map = java::data_item(&event.data.value)?.is_some_and(|it| it.id == MAP);
                let before = entity_tracker1_8::get_item_frame_rotation(event.context, event.entity)?;
                entity_tracker1_8::set_map_item_frame(event.context, event.entity, is_map)?;
                // The server doesn't send the rotation again if only the item is another one
                let rotation = entity_tracker1_8::get_item_frame_rotation(event.context, event.entity)?;
                if rotation != before && !event.has_at(NEW_ITEM_FRAME_ROTATION)? {
                    event.extra.push(java::entity_data(ITEM_FRAME_ROTATION, kind::BYTE, rotation));
                }
            }
            let Data::Item(item) = &mut event.data.value else { return Err(java::thrown()) };
            items::to_client(event.context, item, false)?;
        }
        _ => {}
    }
    Ok(())
}

const MAP: i32 = 358;
/// Indexes of 1.7, and the one that 1.8 has for the rotation
const ENDERMAN_CARRIED_BLOCK_DATA: i32 = 17;
const ITEM_FRAME_ROTATION: i32 = 3;
const NEW_ITEM_FRAME_ROTATION: i32 = 9;

/// The id and the data of what the client has for a block whose data stand in front of its id
fn mapped_block(block: i32) -> Result<(i32, i32), Error> {
    let raw = legacy_items::block_id(RULES, (block & 0xfff) << 4 | block >> 12 & 15)?;
    Ok((raw >> 4, raw & 15))
}

// Instead of: EntityTracker1_8.addEntity/2 #186dbf55
pub(crate) fn before_add(context: &mut Context<'_>, entity: i32, of_type: EntityType) -> Result<(), Error> {
    if Some(of_type) == ENTITY_TYPES_1_8.named("ARMOR_STAND") {
        holograms::begin(context, entity)?;
        context.storage::<EntityTracker1_8>()?.holograms.put(entity, VirtualHologramEntity(entity))?;
    }
    Ok(())
}

// Instead of: EntityTracker1_8.removeEntity/1 #f024a02d
pub(crate) fn before_remove(context: &mut Context<'_>, entity: i32) -> Result<(), Error> {
    if context.storage::<EntityTracker1_8>()?.holograms.contains(&entity) {
        holograms::delete(context, &VirtualHologramEntity(entity))?;
        holograms::end(context, entity)?;
        context.storage::<EntityTracker1_8>()?.holograms.remove(&entity);
    }
    if context.storage::<EntityTracker1_8>()?.player_nametag_hider_entities.contains(&entity) {
        entity_tracker1_8::despawn_nametag_hider_entity(context, entity)?;
    }
    let tracker = context.storage::<EntityTracker1_8>()?;
    if let Some(player) = tracker.entity_id_to_uuid.remove(&entity) {
        tracker.entity_uuid_to_id.remove(&player);
        context.storage::<PlayerSessionStorage>()?.player_equipment.remove(&player);
    }
    let tracker = context.storage::<EntityTracker1_8>()?;
    tracker.map_item_frames.remove(&entity);
    tracker.item_frame_rotations.remove(&entity);
    tracker.vehicles.remove(&entity);
    entity_tracker1_8::remove_from_vehicle(context, entity)
}

/// Without this each entity that goes would be told to the one that it rides on
pub(crate) fn before_clear(context: &mut Context<'_>) -> Result<(), Error> {
    context.storage::<EntityTracker1_8>()?.vehicles.clear();
    Ok(())
}

// Instead of: EntityTracker1_8.clearEntities/0 #dcec5577
pub(crate) fn after_clear(context: &mut Context<'_>) -> Result<(), Error> {
    let tracker = context.storage::<EntityTracker1_8>()?;
    tracker.holograms.clear();
    tracker.extra_hologram_ids.clear();
    tracker.player_nametag_hider_entities.clear();
    tracker.map_item_frames.clear();
    tracker.item_frame_rotations.clear();
    holograms::end_all(context)
}

/// The player looks through its own eyes again
// Instead of: EntityTracker1_8.setClientEntityId/1 #6607c038
pub(crate) fn before_client_entity(context: &mut Context<'_>, entity: i32) -> Result<(), Error> {
    context.storage::<EntityTracker1_8>()?.spectating_client_entity_id = Some(entity);
    Ok(())
}

/// The client forgets who rides on an entity when what hid its name goes. Until then it can be somebody else.
// Instead of: EntityTracker1_8.resendPassenger/1 #49791372
pub(crate) fn resend_passenger(context: &mut Context<'_>, vehicle: i32) -> Result<(), Error> {
    context.run_later(vehicle, |context, vehicle| {
        let passenger = entity_tracker1_8::get_passenger(context, vehicle)?;
        if passenger == -1 {
            return Ok(());
        }
        let mut packet = Wrapper::new(SET_ENTITY_LINK);
        packet.write(INT, passenger);
        packet.write(INT, vehicle);
        packet.write(BOOLEAN, false);
        context.send(packet)
    });
    Ok(())
}

/// Remembers what the player looks like, with the newest value of each index
// Instead of: EntityTracker1_8.updateEntityData/1 #4d4b01f3
pub(crate) fn update(context: &mut Context<'_>, new: &[EntityData]) -> Result<(), Error> {
    let known = &mut context.storage::<EntityTracker1_8>()?.entity_data;
    known.retain(|it| !new.iter().any(|other| other.index == it.index));
    if known.len() + new.len() > java::MAX_REMEMBERED {
        return Err(ErrorKind::Limit("the data of a player").into());
    }
    known.extend_from_slice(new);
    Ok(())
}
