//! What the step knows of entities, and the packets that it sends for those it has made up

use crate::entity_data::EntityData;
use crate::generated::v1_19_4_to_1_19_3::linked_entity_storage::LinkedEntityStorage;
use crate::java::{self, entity_type};
use crate::json::Json;
use crate::packets::clientbound_play_1_19_3 as packets;
use crate::state::MAX_ENTITIES;
use crate::types::{BOOLEAN, BYTE, DOUBLE, SHORT, UUID, VAR_INT, VAR_INT_ARRAY_PRIMITIVE};
use crate::version_types::VersionTypes;
use crate::{Context, Error, ErrorKind, Wrapper};
use std::collections::HashSet;

/// How far the lines of a text are from each other, and how much lower a text is than the name of an armor stand
pub(super) const LINE_HEIGHT: f64 = 0.25;
const TYPES: &VersionTypes = &crate::generated::versions::TYPES_1_19_3;

/// The ids of the entities that the server doesn't know
#[derive(Default)]
struct Generated(HashSet<i32>);

pub(super) type Place = (f64, f64, f64);

pub(super) fn storage<'a>(context: &'a mut Context<'_>, entity: i32) -> Option<&'a mut LinkedEntityStorage> {
    context.note(entity)
}

pub(super) fn is_text(context: &Context<'_>, entity: i32) -> bool {
    context.entity(entity) == Some(entity_type!(ENTITY_TYPES_1_19_4, "TEXT_DISPLAY"))
}

/// The entities that stand for the other lines of a text, if it has any
pub(super) fn lines(context: &mut Context<'_>, entity: i32) -> Option<Vec<i32>> {
    storage(context, entity)?.entities.clone()
}

/// `riddenTextDisplayStorage(…) != null`: a text of several lines, which has to follow what it rides on
fn is_ridden_text(context: &mut Context<'_>, entity: i32, vehicle: i32) -> bool {
    is_text(context, entity) && storage(context, entity).is_some_and(|it| it.entities.is_some() && it.vehicle_id == Some(vehicle))
}

fn riders(context: &mut Context<'_>, vehicle: i32) -> Vec<i32> {
    let mut riders = storage(context, vehicle).and_then(|it| it.passengers.clone()).unwrap_or_default();
    riders.retain(|it| is_ridden_text(context, *it, vehicle));
    riders
}

/// Moves what the step knows of an entity, and gives its new place
fn shift(context: &mut Context<'_>, entity: i32, (x, y, z): Place) -> Option<Place> {
    let storage = storage(context, entity)?;
    (storage.x, storage.y, storage.z) = (storage.x + x, storage.y + y, storage.z + z);
    Some((storage.x, storage.y, storage.z))
}

/// Entities that are at another place now, with the texts on them
pub(super) fn teleported(context: &mut Context<'_>, entity: i32, (x, y, z): Place) -> Result<(), Error> {
    let Some(storage) = storage(context, entity) else { return Ok(()) };
    let way = (x - storage.x, y - storage.y, z - storage.z);
    (storage.x, storage.y, storage.z) = (x, y, z);
    if is_text(context, entity) {
        teleport_lines(context, entity)?;
    }
    for rider in riders(context, entity) {
        if let Some(place) = shift(context, rider, way) {
            teleport_text(context, rider, place)?;
        }
    }
    Ok(())
}

pub(super) fn moved(context: &mut Context<'_>, entity: i32, by: [i16; 3]) -> Result<(), Error> {
    let [x, y, z] = by.map(|it| f64::from(it) / 4096.0);
    if shift(context, entity, (x, y, z)).is_none() {
        return Ok(());
    }
    if is_text(context, entity) {
        move_lines(context, entity, by)?;
    }
    for rider in riders(context, entity) {
        shift(context, rider, (x, y, z));
        send_move(context, rider, by)?;
        move_lines(context, rider, by)?;
    }
    Ok(())
}

/// The entity of a text and those of its other lines
pub(super) fn teleport_text(context: &mut Context<'_>, entity: i32, (x, y, z): Place) -> Result<(), Error> {
    send_teleport(context, entity, (x, y - LINE_HEIGHT, z))?;
    teleport_lines(context, entity)
}

fn teleport_lines(context: &mut Context<'_>, entity: i32) -> Result<(), Error> {
    let Some(storage) = storage(context, entity) else { return Ok(()) };
    let (x, y, z) = (storage.x, storage.y, storage.z);
    let lines = storage.entities.clone().unwrap_or_default();
    (0_i32..).zip(lines).try_for_each(|(line, it)| send_teleport(context, it, (x, y + LINE_HEIGHT * f64::from(line), z)))
}

fn move_lines(context: &mut Context<'_>, entity: i32, by: [i16; 3]) -> Result<(), Error> {
    lines(context, entity).unwrap_or_default().into_iter().try_for_each(|it| send_move(context, it, by))
}

/// `sendVehiclePassengers`: a text of several lines doesn't ride for the client
pub(super) fn send_passengers(context: &mut Context<'_>, vehicle: Option<i32>) -> Result<(), Error> {
    let Some(vehicle) = vehicle else { return Ok(()) };
    let Some(mut passengers) = storage(context, vehicle).and_then(|it| it.passengers.clone()) else { return Ok(()) };
    passengers.retain(|it| !is_text(context, *it) || lines(context, *it).is_none());
    send_riding(context, vehicle, passengers)
}

pub(super) fn send_riding(context: &mut Context<'_>, vehicle: i32, passengers: Vec<i32>) -> Result<(), Error> {
    let mut packet = Wrapper::new(packets::SET_PASSENGERS);
    packet.write(VAR_INT, vehicle);
    packet.write(VAR_INT_ARRAY_PRIMITIVE, passengers);
    context.send(packet)
}

pub(super) fn send_teleport(context: &mut Context<'_>, entity: i32, (x, y, z): Place) -> Result<(), Error> {
    let mut packet = Wrapper::new(packets::TELEPORT_ENTITY);
    packet.write(VAR_INT, entity);
    [x, y, z].into_iter().for_each(|it| packet.write(DOUBLE, it));
    packet.write(BYTE, 0); // Yaw
    packet.write(BYTE, 0); // Pitch
    packet.write(BOOLEAN, false); // On ground
    context.send(packet)
}

fn send_move(context: &mut Context<'_>, entity: i32, by: [i16; 3]) -> Result<(), Error> {
    let mut packet = Wrapper::new(packets::MOVE_ENTITY_POS);
    packet.write(VAR_INT, entity);
    by.into_iter().for_each(|it| packet.write(SHORT, it));
    packet.write(BOOLEAN, false); // On ground
    context.send(packet)
}

/// `sendLineData`: an armor stand that nobody sees but for its name
pub(super) fn send_line(context: &mut Context<'_>, entity: i32, text: Json) -> Result<(), Error> {
    let data: Vec<EntityData> = vec![
        java::entity_data(0, 0, 0x20_i8), // Invisible
        java::entity_data(2, 6, text),    // Its name
        java::entity_data(3, 8, true),    // Shows the name
        java::entity_data(5, 8, true),    // No gravity
        java::entity_data(15, 0, 0x11_i8),
    ];
    let mut packet = Wrapper::new(packets::SET_ENTITY_DATA);
    packet.write(VAR_INT, entity);
    packet.write(&TYPES.entity_data, data);
    context.send(packet)
}

/// A new entity for the client. Java asks for another random number if one is taken, here it is the next one.
pub(super) fn spawn(context: &mut Context<'_>, of_type: i32, (x, y, z): Place, data: i32) -> Result<i32, Error> {
    let random = (context.random_i64() as u64 >> 1) % 999_999;
    let known = &mut context.storage::<Generated>()?.0;
    if known.len() >= MAX_ENTITIES {
        return Err(ErrorKind::Limit("the number of entities").into());
    }
    let id = (0..999_999).map(|it| ((random + it) % 999_999) as i32 - 1_000_000).find(|it| known.insert(*it));
    let id = id.ok_or(ErrorKind::Limit("the number of entities"))?;

    let mut packet = Wrapper::new(packets::ADD_ENTITY);
    packet.write(VAR_INT, id);
    packet.write(UUID, java::random_uuid(context));
    packet.write(VAR_INT, of_type);
    [x, y, z].into_iter().for_each(|it| packet.write(DOUBLE, it));
    (0..3).for_each(|_| packet.write(BYTE, 0)); // Pitch, yaw, and the one of the head
    packet.write(VAR_INT, data);
    (0..3).for_each(|_| packet.write(SHORT, 0)); // Velocity
    context.send(packet)?;
    Ok(id)
}

/// `clearLinkedEntities`
pub(super) fn clear(context: &mut Context<'_>, entity: i32) -> Result<(), Error> {
    let Some(entities) = storage(context, entity).and_then(|it| it.entities.take()) else { return Ok(()) };
    let known = &mut context.storage::<Generated>()?.0;
    entities.iter().for_each(|it| _ = known.remove(it));
    let mut packet = Wrapper::new(packets::REMOVE_ENTITIES);
    packet.write(VAR_INT_ARRAY_PRIMITIVE, entities);
    context.send(packet)
}
