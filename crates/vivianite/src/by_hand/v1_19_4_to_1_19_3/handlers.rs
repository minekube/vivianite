use super::displays::{self, LINE_HEIGHT, is_text, lines, storage};
use super::texts::contains_new_line;
use crate::data::tables;
use crate::generated::v1_19_4_to_1_19_3::RULES;
use crate::generated::v1_19_4_to_1_19_3::linked_entity_storage::LinkedEntityStorage;
use crate::java::{self, Event, NULL, entity_type};
use crate::packets::clientbound_play_1_19_3 as packets;
use crate::rewriter;
use crate::text::SerializerVersion;
use crate::types::{BYTE, DOUBLE, SHORT, UUID, VAR_INT, VAR_INT_ARRAY_PRIMITIVE};
use crate::{Context, Error, ErrorKind, Wrapper};

/// Each line of a text is an entity with several packets. A text with more lines than anybody can see isn't shown.
const MAX_LINES: usize = 1024;

/// Keeps the place of each entity, as a text of several lines has to follow the ones it rides on
// Instead of: EntityPacketRewriter1_19_4.registerPackets/0 ADD_ENTITY #96e75a22
pub(crate) fn add_entity(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let entity = *wrapper.passthrough(VAR_INT)?;
    wrapper.passthrough(UUID)?;
    let of_type = *wrapper.passthrough(VAR_INT)?;
    let x = *wrapper.passthrough(DOUBLE)?;
    let shown_y = wrapper.passthrough(DOUBLE)?;
    let y = *shown_y;
    if of_type == tables::ENTITY_TYPES_1_19_4.id(entity_type!(ENTITY_TYPES_1_19_4, "TEXT_DISPLAY")) {
        *shown_y = y - LINE_HEIGHT;
    }
    let z = *wrapper.passthrough(DOUBLE)?;
    for _ in 0..3 {
        wrapper.passthrough(BYTE)?; // Pitch, yaw, and the one of the head
    }
    let data = *wrapper.passthrough(VAR_INT)?;
    context.add_entity(entity, java::entity_type_of(&tables::ENTITY_TYPES_1_19_4, of_type)?)?;
    let shown_type = RULES.new_entity(of_type);
    if shown_type != of_type {
        wrapper.set(VAR_INT, 1, shown_type)?;
    }
    if context.entity(entity) == Some(entity_type!(ENTITY_TYPES_1_19_4, "FALLING_BLOCK")) {
        wrapper.set(VAR_INT, 2, java::valid_new_id(tables::V1_19_4_TO_1_19_3.block_states.as_ref(), data)?)?;
    }
    context.set_note(entity, LinkedEntityStorage { x, y, z, ..LinkedEntityStorage::default() });
    rewriter::entity::send_spawn_data(RULES, wrapper, context, packets::SET_ENTITY_DATA)
}

// Instead of: EntityPacketRewriter1_19_4.registerPackets/0 TELEPORT_ENTITY #ce9d37ea
pub(crate) fn teleport_entity(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let entity = *wrapper.passthrough(VAR_INT)?;
    let x = *wrapper.passthrough(DOUBLE)?;
    let shown_y = wrapper.passthrough(DOUBLE)?;
    let y = *shown_y;
    if is_text(context, entity) {
        *shown_y = y - LINE_HEIGHT;
    }
    let z = *wrapper.passthrough(DOUBLE)?;
    displays::teleported(context, entity, (x, y, z))
}

// Instead of: EntityPacketRewriter1_19_4.registerPackets/0 MOVE_ENTITY_POS_ROT #f701b2d6
// Instead of: EntityPacketRewriter1_19_4.registerPackets/0 MOVE_ENTITY_POS #f701b2d6
pub(crate) fn move_entity(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let entity = *wrapper.passthrough(VAR_INT)?;
    if storage(context, entity).is_none() {
        return Ok(());
    }
    let by = [*wrapper.passthrough(SHORT)?, *wrapper.passthrough(SHORT)?, *wrapper.passthrough(SHORT)?];
    displays::moved(context, entity, by)
}

// Instead of: EntityPacketRewriter1_19_4.registerPackets/0 SET_PASSENGERS #659bf80f
pub(crate) fn set_passengers(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let vehicle = *wrapper.passthrough(VAR_INT)?;
    let passengers = wrapper.read(VAR_INT_ARRAY_PRIMITIVE)?;
    let Some(known) = storage(context, vehicle) else {
        wrapper.write(VAR_INT_ARRAY_PRIMITIVE, passengers);
        return Ok(());
    };
    // Those that still ride come back below
    for before in known.passengers.clone().unwrap_or_default() {
        if let Some(it) = storage(context, before).filter(|it| it.vehicle_id == Some(vehicle)) {
            it.vehicle_id = None;
        }
    }
    let mut shown = Vec::new();
    let mut has_text = false;
    for &passenger in &passengers {
        let is_text = is_text(context, passenger);
        has_text |= is_text;
        if is_text && let Some(it) = storage(context, passenger) {
            it.vehicle_id = Some(vehicle);
        }
        if !is_text || lines(context, passenger).is_none() {
            shown.push(passenger);
            continue;
        }
        // Nobody knows how high an entity is, so a place near to it stays
        let place = |it: &mut LinkedEntityStorage| (it.x, it.y, it.z);
        let (Some(to), Some(from)) = (storage(context, vehicle).map(place), storage(context, passenger).map(place)) else { continue };
        let (x, y, z) = (from.0 - to.0, from.1 - to.1, from.2 - to.2);
        if x * x + y * y + z * z > 16.0 {
            put(context, passenger, to);
            displays::teleport_text(context, passenger, to)?;
        }
    }
    if let Some(it) = storage(context, vehicle) {
        it.passengers = has_text.then(|| passengers.to_vec());
    }
    wrapper.write(VAR_INT_ARRAY_PRIMITIVE, shown);
    Ok(())
}

fn put(context: &mut Context<'_>, entity: i32, (x, y, z): displays::Place) {
    if let Some(it) = storage(context, entity) {
        (it.x, it.y, it.z) = (x, y, z);
    }
}

/// A text is the name of an armor stand, which has only one line. All lines but the last one get armor stands of their own.
// Instead of: EntityPacketRewriter1_19_4.registerRewrites/0 TEXT_DISPLAY_22 #216f7459
pub(crate) fn show_text(event: &mut Event<'_, '_>) -> Result<(), Error> {
    let entity = event.entity;
    event.data.index = 2;
    event.data.kind = 6;
    let text = java::data_json(&event.data.value)?; // Java doesn't change the type of anything else
    event.extra.push(java::entity_data(3, 8, true)); // Shows the name
    let text = text.ok_or(NULL)?;
    let context = &mut *event.context;
    let version = SerializerVersion::V1_19_4;
    let mut parts = if contains_new_line(&text) { version.read_json(&text)?.ok_or(NULL)?.split("\n")? } else { Vec::new() };
    if parts.len() <= 1 {
        if lines(context, entity).is_some() {
            displays::clear(context, entity)?;
            let vehicle = storage(context, entity).and_then(|it| it.vehicle_id);
            displays::send_passengers(context, vehicle)?; // It can ride again
        }
        return Ok(());
    }
    let last = parts.pop().ok_or(NULL)?;
    java::set_data(event.data, version.to_json(&last)?)?;
    if parts.len() > MAX_LINES {
        return Err(ErrorKind::Limit("the lines of a text").into());
    }

    let Some(known) = storage(context, entity) else { return Ok(()) };
    let vehicle = known.vehicle_id;
    let mut entities = known.entities.clone();
    if entities.as_ref().is_none_or(|it| it.len() != parts.len()) {
        displays::clear(context, entity)?;
        // As long as it rode for the client nobody knew where it was
        let ridden = vehicle.filter(|_| entities.is_none()).and_then(|it| storage(context, it).map(|it| (it.x, it.y, it.z)));
        if let Some(place) = ridden {
            put(context, entity, place);
        }
        let Some((x, y, z)) = storage(context, entity).map(|it| (it.x, it.y, it.z)) else { return Ok(()) };
        let armor_stand = tables::ENTITY_TYPES_1_19_3.id(entity_type!(ENTITY_TYPES_1_19_3, "ARMOR_STAND"));
        let mut made = Vec::with_capacity(parts.len());
        for line in (0_i32..).take(parts.len()) {
            made.push(displays::spawn(context, armor_stand, (x, y + LINE_HEIGHT * f64::from(line), z), 0)?);
        }
        if let Some(it) = storage(context, entity) {
            it.entities = Some(made.clone());
        }
        entities = Some(made);
        if ridden.is_some() {
            displays::send_passengers(context, vehicle)?;
            displays::send_teleport(context, entity, (x, y - LINE_HEIGHT, z))?;
        }
    }
    for (line, text) in entities.into_iter().flatten().zip(parts.into_iter().rev()) {
        displays::send_line(context, line, version.to_json(&text)?)?;
    }
    Ok(())
}

/// A block that stands still is a falling one that rides on an armor stand
// Instead of: EntityPacketRewriter1_19_4.registerRewrites/0 BLOCK_DISPLAY_22 #d45107d2
pub(crate) fn show_block(event: &mut Event<'_, '_>) -> Result<(), Error> {
    let state = java::data_number(&event.data.value)?.ok_or(NULL)?;
    let (entity, context) = (event.entity, &mut *event.context);
    let Some((x, y, z)) = storage(context, entity).map(|it| (it.x, it.y, it.z)) else { return Ok(()) };
    displays::clear(context, entity)?;
    let falling_block = tables::ENTITY_TYPES_1_19_3.id(entity_type!(ENTITY_TYPES_1_19_3, "FALLING_BLOCK"));
    let made = displays::spawn(context, falling_block, (x, y, z), state)?;
    if let Some(it) = storage(context, entity) {
        it.entities = Some(vec![made]);
    }
    displays::send_riding(context, entity, vec![made])
}

// Instead of: EntityTracker1_19_4.removeEntity/1 #9f9e1805
pub(crate) fn before_remove(context: &mut Context<'_>, entity: i32) -> Result<(), Error> {
    displays::clear(context, entity)
}
