//! What an entity is told besides its place, and who is known by which name

use super::holograms::{self, VirtualHologramEntity};
use super::items;
use crate::data::EntityType;
use crate::data::tables::{DATA_INDEXES_1_7, ENTITY_TYPES_1_8};
use crate::entity_data::{Data, EntityData, Kind};
use crate::generated::v1_8_to_1_7_6_10::entity_tracker1_8::{self, EntityTracker1_8};
use crate::generated::v1_8_to_1_7_6_10::player_session_storage::PlayerSessionStorage;
use crate::java::{self, Event};
use crate::{Context, Error, ErrorKind};

// Needs: EntityTracker1_8.despawnNametagHiderEntity/1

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

// Instead of: EntityPacketRewriter1_8.handleEntityData/2 #e8c529d7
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
        kind::BYTE if known.name == "ITEM_FRAME_ROTATION" => {
            let value = java::data::<i8>(&event.data.value)? % 4;
            java::put_data(event.data, value);
        }
        kind::BYTE if known.name == "PLAYER_SKIN_FLAGS" => {
            let has_cape = java::data::<i8>(&event.data.value)? & 1 != 0;
            java::put_data(event.data, if has_cape { 0_i8 } else { 2 });
        }
        kind::ITEM => {
            let Data::Item(item) = &mut event.data.value else { return Err(java::thrown()) };
            items::to_client(event.context, item, false)?;
        }
        _ => {}
    }
    Ok(())
}

// Instead of: EntityTracker1_8.addEntity/2 #186dbf55
pub(crate) fn before_add(context: &mut Context<'_>, entity: i32, of_type: EntityType) -> Result<(), Error> {
    if Some(of_type) == ENTITY_TYPES_1_8.named("ARMOR_STAND") {
        holograms::begin(context, entity)?;
        context.storage::<EntityTracker1_8>()?.holograms.put(entity, VirtualHologramEntity(entity))?;
    }
    Ok(())
}

// Instead of: EntityTracker1_8.removeEntity/1 #5fb132c0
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
    Ok(())
}

// Instead of: EntityTracker1_8.clearEntities/0 #43e4f38e
pub(crate) fn after_clear(context: &mut Context<'_>) -> Result<(), Error> {
    let tracker = context.storage::<EntityTracker1_8>()?;
    tracker.holograms.clear();
    tracker.extra_hologram_ids.clear();
    tracker.vehicles.clear();
    tracker.player_nametag_hider_entities.clear();
    holograms::end_all(context)
}

/// Whoever looks through its own eyes still does
// Instead of: EntityTracker1_8.setClientEntityId/1 #cf6bb7ba
pub(crate) fn before_client_entity(context: &mut Context<'_>, entity: i32) -> Result<(), Error> {
    let own = context.world().client_entity;
    let watched = &mut context.storage::<EntityTracker1_8>()?.spectating_client_entity_id;
    if *watched == own {
        *watched = Some(entity);
    }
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
