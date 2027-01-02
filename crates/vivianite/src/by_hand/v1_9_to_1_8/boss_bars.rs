//! A boss bar is a wither that the client can't see for 1.8, 48 blocks in front of the player
// Ported from: ViaRewind/common/src/main/java/com/viaversion/viarewind/protocol/v1_9to1_8/storage/BossBarStorage.java
// Ported from: ViaRewind/common/src/main/java/com/viaversion/viarewind/protocol/v1_9to1_8/data/WitherBossBar.java

use super::entities;
use crate::entity_data::EntityData;
use crate::generated::v1_9_to_1_8::player_position_tracker::PlayerPositionTracker;
use crate::generated::versions::TYPES_1_8;
use crate::java::{self, Map, cos, sin, to_radians};
use crate::packets::clientbound_play_1_8::{ADD_MOB, REMOVE_ENTITIES, SET_ENTITY_DATA, TELEPORT_ENTITY};
use crate::types::{BOOLEAN, BYTE, INT, SHORT, UNSIGNED_BYTE, VAR_INT, VAR_INT_ARRAY_PRIMITIVE};
use crate::{Context, Error, Wrapper};

/// The first entity of ours. Java counts them for all players together, decision 130.
const FIRST: i32 = i32::MAX - 10000;

const BYTES: i32 = 0;
const INTS: i32 = 2;
const FLOATS: i32 = 3;
const STRINGS: i32 = 4;

// Instead of: BossBarStorage #f60bc600
// Instead of: WitherBossBar #b0ad5e83
#[derive(Debug, Clone, Default)]
pub(crate) struct BossBarStorage {
    bars: Map<u128, Wither>,
    made: i32,
}

#[derive(Debug, Clone)]
struct Wither {
    entity: i32,
    title: String,
    health: f32,
    place: [f64; 3],
}

impl Wither {
    fn place(&self) -> [i32; 3] {
        self.place.map(|it| (it * 32.0) as i32)
    }

    fn show(&self, context: &mut Context<'_>) {
        let mut packet = Wrapper::new(ADD_MOB);
        packet.write(VAR_INT, self.entity);
        packet.write(UNSIGNED_BYTE, 64);
        self.place().into_iter().for_each(|it| packet.write(INT, it));
        (0..3).for_each(|_| packet.write(BYTE, 0));
        (0..3).for_each(|_| packet.write(SHORT, 0));
        let data = vec![
            java::entity_data(0, BYTES, 0x20_i8),
            java::entity_data(2, STRINGS, self.title.clone()),
            java::entity_data(3, BYTES, 1_i8),
            java::entity_data(6, FLOATS, self.health * 300.0),
            EntityData { index: 20, kind: INTS, value: entities::int(880), of: None },
        ];
        packet.write(&TYPES_1_8.entity_data, data);
        context.send_later(packet);
    }

    fn hide(&self, context: &mut Context<'_>) {
        let mut packet = Wrapper::new(REMOVE_ENTITIES);
        packet.write(VAR_INT_ARRAY_PRIMITIVE, vec![self.entity]);
        context.send_later(packet);
    }

    fn update(&self, context: &mut Context<'_>) {
        let mut packet = Wrapper::new(SET_ENTITY_DATA);
        packet.write(VAR_INT, self.entity);
        let data = vec![java::entity_data(2, STRINGS, self.title.clone()), java::entity_data(6, FLOATS, self.health * 300.0)];
        packet.write(&TYPES_1_8.entity_data, data);
        context.send_later(packet);
    }

    /// `setPlayerLocation`
    fn go_to(&mut self, player: Place, context: &mut Context<'_>) {
        let (yaw, pitch) = (to_radians(player.yaw.into()), to_radians(player.pitch.into()));
        let [x, y, z] = player.place;
        self.place = [x - cos(pitch) * sin(yaw) * 48.0, y - sin(pitch) * 48.0, z + cos(pitch) * cos(yaw) * 48.0];
        let mut packet = Wrapper::new(TELEPORT_ENTITY);
        packet.write(VAR_INT, self.entity);
        self.place().into_iter().for_each(|it| packet.write(INT, it));
        packet.write(BYTE, 0);
        packet.write(BYTE, 0);
        packet.write(BOOLEAN, false);
        context.send_later(packet);
    }
}

#[derive(Clone, Copy)]
struct Place {
    place: [f64; 3],
    yaw: f32,
    pitch: f32,
}

fn player(context: &mut Context<'_>) -> Result<Place, Error> {
    let player = context.storage::<PlayerPositionTracker>()?;
    Ok(Place { place: [player.pos_x, player.pos_y, player.pos_z], yaw: player.yaw, pitch: player.pitch })
}

fn storage<'a>(context: &'a mut Context<'_>) -> Result<&'a mut BossBarStorage, Error> {
    context.storage::<BossBarStorage>()
}

/// A wither without any would die
fn alive(health: f32) -> f32 {
    if health <= 0.0 { 0.0001 } else { health }
}

/// The client shows the name of the entity if there is no title. It is `replaceEmptyTitle`.
fn shown(title: &str) -> String {
    if title.is_empty() { "§r".into() } else { title.into() }
}

// Instead of: BossBarStorage.add/3 #7844ab1f
pub(crate) fn add(context: &mut Context<'_>, uuid: u128, title: &str, health: f32) -> Result<(), Error> {
    let player = player(context)?;
    let made = &mut storage(context)?.made;
    let mut wither = Wither { entity: FIRST.wrapping_add(*made), title: shown(title), health: alive(health), place: [0.0; 3] };
    *made = made.wrapping_add(1);
    wither.go_to(player, context);
    wither.show(context);
    storage(context)?.bars.put(uuid, wither)?;
    Ok(())
}

// Instead of: BossBarStorage.remove/1 #fe93144a
pub(crate) fn remove(context: &mut Context<'_>, uuid: u128) -> Result<(), Error> {
    if let Some(wither) = storage(context)?.bars.remove(&uuid) {
        wither.hide(context);
    }
    Ok(())
}

fn change(context: &mut Context<'_>, uuid: u128, change: impl FnOnce(&mut Wither)) -> Result<(), Error> {
    let Some(wither) = storage(context)?.bars.get_mut(&uuid) else { return Ok(()) };
    change(wither);
    let wither = wither.clone();
    wither.update(context);
    Ok(())
}

// Instead of: BossBarStorage.updateHealth/2 #86d726b7
pub(crate) fn update_health(context: &mut Context<'_>, uuid: u128, health: f32) -> Result<(), Error> {
    change(context, uuid, |it| it.health = alive(health))
}

// Instead of: BossBarStorage.updateTitle/2 #b8ae6fe7
pub(crate) fn update_title(context: &mut Context<'_>, uuid: u128, title: &str) -> Result<(), Error> {
    change(context, uuid, |it| it.title = shown(title))
}

/// All of them, in the order of Java
fn uuids(context: &mut Context<'_>) -> Result<Vec<u128>, Error> {
    let bars = &storage(context)?.bars;
    if bars.is_empty() {
        return Ok(Vec::new());
    }
    Ok(bars.entries()?.map(|it| *it.0).collect())
}

// Instead of: BossBarStorage.updateLocation/0 #fd553e5c
pub(crate) fn update_location(context: &mut Context<'_>) -> Result<(), Error> {
    let all = uuids(context)?;
    if all.is_empty() {
        return Ok(());
    }
    let player = player(context)?;
    for uuid in all {
        let Some(mut wither) = storage(context)?.bars.get(&uuid).cloned() else { continue };
        wither.go_to(player, context);
        storage(context)?.bars.put(uuid, wither)?;
    }
    Ok(())
}

/// The client forgets all entities of a world that it leaves
// Instead of: BossBarStorage.reset/0 #a9ce881d
pub(crate) fn reset(context: &mut Context<'_>) -> Result<(), Error> {
    update_location(context)?;
    for uuid in uuids(context)? {
        let Some(wither) = storage(context)?.bars.get(&uuid).cloned() else { continue };
        wither.hide(context);
        wither.show(context);
    }
    Ok(())
}
