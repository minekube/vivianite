//! Clients before 1.8 don't know armor stands. They see a zombie instead, or a text that floats in the air: the name of a horse that is so
//! young that nobody sees it, and that rides on a squid.
// Ported from: ViaRewind/common/src/main/java/com/viaversion/viarewind/protocol/v1_8to1_7_6_10/data/VirtualHologramEntity.java

use super::entities::{self, int, kind};
use crate::data::tables::ENTITY_TYPES_1_8;
use crate::entity_data::EntityData;
use crate::generated::api::aabb::AABB;
use crate::generated::api::rewind_vector3d::Vector3d;
use crate::generated::v1_8_to_1_7_6_10::entity_tracker1_8::EntityTracker1_8;
use crate::item::Item;
use crate::java::{self, Event, Others};
use crate::packets::clientbound_play_1_7_2_5::{
    ADD_MOB, REMOVE_ENTITIES, ROTATE_HEAD, SET_ENTITY_DATA, SET_ENTITY_LINK, SET_EQUIPPED_ITEM, TELEPORT_ENTITY,
};
use crate::types::{BOOLEAN, BYTE, INT, SHORT, UNSIGNED_BYTE, VAR_INT};
use crate::version_types::{COMPRESSED_NBT_ITEM, TYPES_1_7, TYPES_1_8};
use crate::{Context, Error, Wrapper};

/// Which one, by its id. What it is stands in the connection, as it sends packets itself.
// Instead of: VirtualHologramEntity #92ae85c7
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct VirtualHologramEntity(pub(crate) i32);

#[derive(Debug, Default)]
pub(crate) struct Holograms(java::Map<i32, Hologram>);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shown {
    /// Only its name
    Name,
    Zombie,
    ZombieWithoutGravity,
}

#[derive(Debug, Default)]
struct Hologram {
    /// The newest of each index. While the packet that they came in is rewritten: which index each had there, and how many with the same one
    /// come before it.
    data: Vec<(EntityData, Option<(i32, usize)>)>,
    equipment: [Option<Item>; 5],
    place: [f64; 3],
    /// What the client has for it, first itself
    ids: Option<Vec<i32>>,
    shown: Option<Shown>,
    name: Option<String>,
    yaw: f32,
    pitch: f32,
    head_yaw: f32,
    flags: i8,
    armor_stand_flags: i8,
    is_name_always_shown: i8,
    is_small: bool,
    is_marker: bool,
    is_sneaking: bool,
}

const SQUID: i16 = 94;
const BAT: i16 = 65;
const HORSE: i16 = 100;
const ZOMBIE: i16 = 54;
/// So young that the client doesn't draw it
const AGE_OF_HORSE: i32 = -1_700_000;

impl Hologram {
    /// `getOffset`: how much higher the squid is, so that what rides on it is at the right place
    fn offset(&self) -> f64 {
        match self.shown {
            Some(Shown::Name) if self.is_marker => 54.35,
            Some(Shown::Name) if self.is_small => 54.35 + 0.9875,
            Some(Shown::Name) => 54.35 + 0.9875 * 2.0,
            Some(Shown::ZombieWithoutGravity) if self.is_marker => -2.7375,
            Some(Shown::ZombieWithoutGravity) => -2.7375 + 1.48125,
            _ => -0.4,
        }
    }
}

pub(super) fn begin(context: &mut Context<'_>, entity: i32) -> Result<(), Error> {
    context.storage::<Holograms>()?.0.put(entity, Hologram::default()).map(drop)
}

pub(super) fn end(context: &mut Context<'_>, entity: i32) -> Result<(), Error> {
    context.storage::<Holograms>()?.0.remove(&entity);
    Ok(())
}

pub(super) fn end_all(context: &mut Context<'_>) -> Result<(), Error> {
    context.storage::<Holograms>()?.0.clear();
    Ok(())
}

/// Takes it out of the connection as long as it sends something
fn with(
    context: &mut Context<'_>,
    &VirtualHologramEntity(entity): &VirtualHologramEntity,
    does: impl FnOnce(&mut Context<'_>, i32, &mut Hologram) -> Result<(), Error>,
) -> Result<(), Error> {
    let mut hologram = std::mem::take(context.storage::<Holograms>()?.0.get_mut(&entity).ok_or(java::NULL)?);
    let done = does(context, entity, &mut hologram);
    if let Some(it) = context.storage::<Holograms>()?.0.get_mut(&entity) {
        *it = hologram;
    }
    done
}

// Instead of: VirtualHologramEntity.setPosition/3 #b583733c
pub(crate) fn set_position(context: &mut Context<'_>, this: &VirtualHologramEntity, x: f64, y: f64, z: f64) -> Result<(), Error> {
    with(context, this, |context, entity, it| {
        if it.place == [x, y, z] {
            return Ok(());
        }
        it.place = [x, y, z];
        send_place(context, entity, it)
    })
}

// Instead of: VirtualHologramEntity.setRelativePosition/3 #9bfc2b35
pub(crate) fn set_relative_position(context: &mut Context<'_>, this: &VirtualHologramEntity, x: f64, y: f64, z: f64) -> Result<(), Error> {
    with(context, this, |context, entity, it| {
        if [x, y, z] == [0.0; 3] {
            return Ok(());
        }
        let [old_x, old_y, old_z] = it.place;
        it.place = [old_x + x, old_y + y, old_z + z];
        send_place(context, entity, it)
    })
}

// Instead of: VirtualHologramEntity.setRotation/2 #eb1c5654
pub(crate) fn set_rotation(context: &mut Context<'_>, this: &VirtualHologramEntity, yaw: f32, pitch: f32) -> Result<(), Error> {
    with(context, this, |context, entity, it| {
        if it.yaw == yaw && it.head_yaw == yaw && it.pitch == pitch {
            return Ok(());
        }
        (it.yaw, it.head_yaw, it.pitch) = (yaw, yaw, pitch);
        send_place(context, entity, it)
    })
}

// Instead of: VirtualHologramEntity.setHeadYaw/1 #84a3622f
pub(crate) fn set_head_yaw(context: &mut Context<'_>, this: &VirtualHologramEntity, yaw: f32) -> Result<(), Error> {
    with(context, this, |context, entity, it| {
        if it.head_yaw == yaw {
            return Ok(());
        }
        it.head_yaw = yaw;
        send_place(context, entity, it)
    })
}

// Instead of: VirtualHologramEntity.setEquipment/2 #6e43f252
pub(crate) fn set_equipment(context: &mut Context<'_>, this: &VirtualHologramEntity, slot: i32, item: Option<&Item>) -> Result<(), Error> {
    let it = context.storage::<Holograms>()?.0.get_mut(&this.0).ok_or(java::NULL)?;
    if let Some(place) = usize::try_from(slot).ok().and_then(|slot| it.equipment.get_mut(slot)) {
        *place = item.filter(|it| !it.is_hole()).cloned();
    }
    Ok(())
}

// Instead of: VirtualHologramEntity.syncState/2 #c53ad7dd
pub(crate) fn sync_state(context: &mut Context<'_>, this: &VirtualHologramEntity, new: &[EntityData]) -> Result<(), Error> {
    sync(context, this, new)?;
    // The handler of the packet rewrites the same data next
    with(context, this, |_, _, it| {
        for (known, mark) in &mut it.data {
            *mark = new.iter().filter(|it| it.index == known.index).count().checked_sub(1).map(|before| (known.index, before));
        }
        Ok(())
    })
}

pub(super) fn sync(context: &mut Context<'_>, this: &VirtualHologramEntity, new: &[EntityData]) -> Result<(), Error> {
    with(context, this, |context, entity, it| {
        for data in new {
            it.data.retain(|known| known.0.index != data.index);
            // What the step before has made has the types of 1.8 too, but only a step that rewrites it says so
            it.data.push((EntityData { of: data.of.or(Some(&TYPES_1_8)), ..data.clone() }, None));
        }
        // Those that were rewritten once have the types of 1.7, which Java doesn't take for the same
        for (data, _) in it.data.iter().filter(|it| it.0.of.is_some()) {
            match (data.index, data.kind) {
                (0, kind::BYTE) => it.flags = java::data(&data.value)?,
                (2, kind::STRING) => it.name = Some(java::data::<String>(&data.value)?).filter(|it| !it.is_empty()),
                (3, kind::BYTE) => it.is_name_always_shown = java::data(&data.value)?,
                (10, kind::BYTE) => it.armor_stand_flags = java::data(&data.value)?,
                _ => {}
            }
        }
        let is_invisible = it.flags & 0x20 != 0;
        it.is_sneaking = it.flags & 0x02 != 0;
        it.is_small = it.armor_stand_flags & 0x01 != 0;
        it.is_marker = it.armor_stand_flags & 0x10 != 0;
        let has_gravity = it.armor_stand_flags & 0x02 == 0;
        let before = it.shown;
        it.shown = Some(if is_invisible && it.name.is_some() && it.is_name_always_shown == 1 {
            Shown::Name
        } else if has_gravity {
            Shown::Zombie
        } else {
            Shown::ZombieWithoutGravity
        });
        if it.shown != before {
            send_removal(context, entity, it)?;
            send_spawn(context, entity, it)
        } else {
            send_data(context, it)?;
            send_place(context, entity, it)
        }
    })
}

/// After a spawn the data are rewritten as those of every other entity, and in Java they are the same as those that it has remembered
pub(super) fn keep_rewritten(context: &mut Context<'_>, entity: i32, index: i32, data: &EntityData) -> Result<(), Error> {
    let known = context.storage::<Holograms>()?.0.get_mut(&entity);
    let Some(it) = known.and_then(|it| it.data.iter_mut().find(|it| it.1.is_some_and(|it| it.0 == index))) else { return Ok(()) };
    match it.1.take() {
        Some((_, before @ 1..)) => it.1 = Some((index, before - 1)),
        _ => it.0 = data.clone(),
    }
    Ok(())
}

// Instead of: VirtualHologramEntity.deleteEntity/0 #c7f8bb62
pub(crate) fn delete(context: &mut Context<'_>, this: &VirtualHologramEntity) -> Result<(), Error> {
    with(context, this, send_removal)
}

// Instead of: VirtualHologramEntity.getBoundingBox/0 #ebf188ec
pub(crate) fn bounding_box(context: &mut Context<'_>, this: &VirtualHologramEntity) -> Result<AABB, Error> {
    let it = context.storage::<Holograms>()?.0.get(&this.0).ok_or(java::NULL)?;
    let (width, height) = if it.is_small { (0.25, 0.9875) } else { (0.5, 1.975) };
    let [x, y, z] = it.place;
    let min = Vector3d { x: x - width / 2.0, y, z: z - width / 2.0 };
    let max = Vector3d { x: x + width / 2.0, y: y + height, z: z + width / 2.0 };
    Ok(AABB { min: Some(min), max: Some(max) })
}

/// An angle in one byte
fn angle(degrees: f32) -> i8 {
    (degrees / 360.0 * 256.0) as i32 as i8
}

/// `updateLocation`
fn send_place(context: &mut Context<'_>, entity: i32, it: &mut Hologram) -> Result<(), Error> {
    let Some(ids) = &it.ids else { return Ok(()) };
    let [x, y, z] = it.place;
    if it.shown == Some(Shown::Zombie) {
        teleport(context, entity, [x, y, z], [it.yaw, it.pitch])?;
        return send_head(context, it);
    }
    let squid = *ids.get(1).ok_or_else(java::thrown)?;
    teleport(context, squid, [x, y + it.offset(), z], [0.0; 2])?;
    if it.shown == Some(Shown::ZombieWithoutGravity) { send_head(context, it) } else { Ok(()) }
}

/// `sendHeadYaw`: the body follows the head, and who rides on something turns with the body of that
fn send_head(context: &mut Context<'_>, it: &Hologram) -> Result<(), Error> {
    for id in it.ids.iter().flatten() {
        let mut head = Wrapper::new(ROTATE_HEAD);
        head.write(INT, *id);
        head.write(BYTE, angle(it.head_yaw));
        context.send(head)?;
    }
    Ok(())
}

fn teleport(context: &mut Context<'_>, entity: i32, place: [f64; 3], turned: [f32; 2]) -> Result<(), Error> {
    let mut packet = Wrapper::new(TELEPORT_ENTITY);
    packet.write(INT, entity);
    place.iter().for_each(|it| packet.write(INT, (it * 32.0) as i32));
    turned.iter().for_each(|it| packet.write(BYTE, angle(*it)));
    context.send(packet)
}

/// `spawnEntity`
fn send_mob(context: &mut Context<'_>, entity: i32, kind: i16, place: [f64; 3], data: Vec<EntityData>) -> Result<(), Error> {
    let mut packet = Wrapper::new(ADD_MOB);
    packet.write(VAR_INT, entity);
    packet.write(UNSIGNED_BYTE, kind);
    place.iter().for_each(|it| packet.write(INT, (it * 32.0) as i32));
    (0..3).for_each(|_| packet.write(BYTE, 0));
    (0..3).for_each(|_| packet.write(SHORT, 0));
    packet.write(&TYPES_1_7.entity_data, data);
    context.send(packet)
}

/// `sendEntityDataUpdate`
fn send_data(context: &mut Context<'_>, it: &Hologram) -> Result<(), Error> {
    let (Some(ids), Some(shown)) = (&it.ids, it.shown) else { return Ok(()) };
    let mut packet = Wrapper::new(SET_ENTITY_DATA);
    packet.write(INT, *ids.first().ok_or_else(java::thrown)?);
    let data = if shown == Shown::Name { data_of_name(it) } else { data_of_zombie(context, it)? };
    packet.write(&TYPES_1_7.entity_data, data);
    context.send(packet)
}

/// `writeZombieMeta`
fn data_of_zombie(context: &mut Context<'_>, it: &Hologram) -> Result<Vec<EntityData>, Error> {
    let mut all: Vec<_> = it.data.iter().map(|it| &it.0).filter(|it| (0..=9).contains(&it.index)).cloned().collect();
    if it.is_small {
        all.push(EntityData { of: Some(&TYPES_1_8), ..java::entity_data(12, kind::BYTE, 1_i8) });
    }
    let mut place = 0;
    while let Some(data) = all.get_mut(place) {
        let mut event = Event {
            context,
            types: &ENTITY_TYPES_1_8,
            entity: -1,
            of_type: ENTITY_TYPES_1_8.named("ZOMBIE"),
            data,
            others: Others { all: &mut [], extra_before: 0 },
            extra: &mut Vec::new(),
            is_cancelled: false,
            keeps_type: false,
        };
        if entities::rewrite(&mut event).is_err() || event.is_cancelled {
            all.remove(place);
        } else {
            place += 1;
        }
    }
    Ok(all)
}

/// `writeHologramMeta`
fn data_of_name(it: &Hologram) -> Vec<EntityData> {
    vec![
        java::entity_data(0, kind::BYTE, if it.is_sneaking { 2_i8 } else { 0 }),
        EntityData { index: 12, kind: kind::INT, of: None, value: int(AGE_OF_HORSE) },
        java::entity_data(10, kind::STRING, it.name.clone().unwrap_or_default()),
        java::entity_data(11, kind::BYTE, it.is_name_always_shown),
    ]
}

/// `sendSpawnPacket`
fn send_spawn(context: &mut Context<'_>, entity: i32, it: &mut Hologram) -> Result<(), Error> {
    let [x, y, z] = it.place;
    let squid = (i32::MAX - 16000).wrapping_sub(entity);
    let invisible = || vec![java::entity_data(0, kind::BYTE, 32_i8)];
    let ids = match it.shown {
        Some(Shown::Zombie) => {
            send_mob(context, entity, ZOMBIE, it.place, Vec::new())?;
            vec![entity]
        }
        Some(Shown::Name) => {
            send_mob(context, entity, HORSE, [x, y + (it.offset() + 0.68), z], Vec::new())?;
            vec![entity, squid]
        }
        // Gravity does nothing to the squid, and the bat in between turns the body
        _ => {
            let bat = i32::MIN.wrapping_add(entity);
            send_mob(context, entity, ZOMBIE, it.place, Vec::new())?;
            send_mob(context, bat, BAT, it.place, invisible())?;
            vec![entity, squid, bat]
        }
    };
    if ids.len() > 1 {
        send_mob(context, squid, SQUID, [x, y + it.offset(), z], invisible())?;
    }
    for &id in ids.iter().filter(|it| **it != entity) {
        context.storage::<EntityTracker1_8>()?.extra_hologram_ids.put(id, entity)?;
    }
    it.ids = Some(ids);
    send_data(context, it)?;
    if it.shown != Some(Shown::Name) {
        send_equipment(context, entity, it)?;
    }
    match (it.shown, it.ids.as_deref()) {
        (Some(Shown::Zombie), _) => send_place(context, entity, it),
        (_, Some(&[zombie, squid, bat])) => {
            attach(context, bat, squid)?;
            attach(context, zombie, bat)?;
            send_head(context, it)
        }
        _ => attach(context, entity, squid),
    }
}

/// `attachEntity`
fn attach(context: &mut Context<'_>, passenger: i32, vehicle: i32) -> Result<(), Error> {
    let mut packet = Wrapper::new(SET_ENTITY_LINK);
    packet.write(INT, passenger);
    packet.write(INT, vehicle);
    packet.write(BOOLEAN, false);
    context.send(packet)
}

fn send_equipment(context: &mut Context<'_>, entity: i32, it: &Hologram) -> Result<(), Error> {
    for (slot, item) in (0..).zip(&it.equipment) {
        let Some(item) = item else { continue };
        let mut packet = Wrapper::new(SET_EQUIPPED_ITEM);
        packet.write(INT, entity);
        packet.write(SHORT, slot);
        packet.write(&COMPRESSED_NBT_ITEM, Some(item.clone()));
        context.send(packet)?;
    }
    Ok(())
}

fn send_removal(context: &mut Context<'_>, entity: i32, it: &mut Hologram) -> Result<(), Error> {
    let Some(ids) = it.ids.take() else { return Ok(()) };
    let mut packet = Wrapper::new(REMOVE_ENTITIES);
    packet.write(BYTE, ids.len() as i8);
    for id in ids {
        if id != entity {
            context.storage::<EntityTracker1_8>()?.extra_hologram_ids.remove(&id);
        }
        packet.write(INT, id);
    }
    context.send(packet)
}
