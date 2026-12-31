//! A dragon or a wither has a boss bar for 1.8 when the player is near it. Since 1.9 the server sends them.
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_8to1_9/provider/BossBarProvider.java
// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/legacy/bossbar/CommonBoss.java

use crate::data::tables::ENTITY_TYPES_1_9;
use crate::generated::v1_8_to_1_9::entity_tracker1_9::EntityTracker1_9;
use crate::java::{self, Map};
use crate::json::Json;
use crate::packets::clientbound_play_1_9::BOSS_EVENT;
use crate::types::{BYTE, COMPONENT, FLOAT, UUID, VAR_INT, Vector};
use crate::{Context, Error, Wrapper};

/// How long the edges of the box around it are, times 64
const RANGE_OF_WITHER: f64 = (0.9 + 3.5 + 0.9) / 3.0 * 64.0;
const RANGE_OF_DRAGON: f64 = (16.0 + 8.0 + 16.0) / 3.0 * 64.0;

const ADD: i32 = 0;
const REMOVE: i32 = 1;
const UPDATE_HEALTH: i32 = 2;
const UPDATE_TITLE: i32 = 3;

/// The bars of all dragons and withers, by their entities
#[derive(Debug, Clone)]
struct BossBars {
    bars: Map<i32, Bar>,
    places: Map<i32, Vector>,
    /// The only one that the client sees, whose entity can be gone already
    shown: Option<(i32, u128)>,
}

impl Default for BossBars {
    fn default() -> Self {
        Self { bars: Map::in_line(), places: Map::default(), shown: None }
    }
}

#[derive(Debug, Clone)]
struct Bar {
    uuid: u128,
    title: Json,
    health: f32,
}

fn packet(uuid: u128, action: i32) -> Wrapper<'static> {
    let mut packet = Wrapper::new(BOSS_EVENT);
    packet.write(UUID, uuid);
    packet.write(VAR_INT, action);
    packet
}

/// Which section of the world it is in
fn section(place: f64) -> i32 {
    place.floor() as i32 >> 4
}

/// Shows the one that is the farthest away of all that can be seen
// Instead of: EntityTracker1_9.updateShownBossBar/0 #48ccd4f9
pub(crate) fn update_shown(context: &mut Context<'_>) -> Result<(), Error> {
    let player = context.storage::<EntityTracker1_9>()?.player_position;
    let bars = context.storage::<BossBars>()?;
    if bars.bars.is_empty() && bars.shown.is_none() {
        return Ok(());
    }
    let shown = bars.shown;
    let known = bars.bars.entries()?.filter_map(|(id, bar)| Some((*id, bar.uuid, *bars.places.get(id)?))).collect::<Vec<_>>();
    let mut best = None;
    let mut best_distance = -1;
    for (entity, uuid, place) in known {
        let (x, y, z) = (place.x - player.x, place.y - player.y, place.z - player.z);
        let is_dragon = context.entity(entity) == ENTITY_TYPES_1_9.named("ENDER_DRAGON");
        let range = if is_dragon { RANGE_OF_DRAGON } else { RANGE_OF_WITHER };
        if x * x + y * y + z * z >= range * range {
            continue;
        }
        let distance = [(place.x, player.x), (place.y, player.y), (place.z, player.z)]
            .into_iter()
            .fold(0_i32, |all, (a, b)| all.wrapping_add(section(a).wrapping_sub(section(b)).wrapping_abs()));
        if distance > best_distance || distance == best_distance && shown.is_some_and(|it| it.0 == entity) {
            best = Some((entity, uuid));
            best_distance = distance;
        }
    }
    if best == shown {
        return Ok(());
    }
    if let Some(shown) = shown {
        context.send_later(packet(shown.1, REMOVE));
    }
    let bars = context.storage::<BossBars>()?;
    bars.shown = best;
    if let Some(bar) = best.and_then(|it| bars.bars.get(&it.0)) {
        let mut added = packet(bar.uuid, ADD);
        added.write(COMPONENT, bar.title.clone());
        added.write(FLOAT, bar.health);
        added.write(VAR_INT, 0); // Pink
        added.write(VAR_INT, 0); // Not divided
        added.write(BYTE, 0);
        context.send_later(added);
    }
    Ok(())
}

// Instead of: EntityTracker1_9.setBossPosition/2 #e05d0f5e
pub(crate) fn set_place(context: &mut Context<'_>, entity: i32, place: Vector) -> Result<(), Error> {
    if !is_boss(context, entity) {
        return Ok(());
    }
    context.storage::<BossBars>()?.places.put(entity, place)?;
    update_shown(context)
}

// Instead of: EntityTracker1_9.moveBoss/4 #38506191
pub(crate) fn go(context: &mut Context<'_>, entity: i32, x: f64, y: f64, z: f64) -> Result<(), Error> {
    let Some(place) = context.storage::<BossBars>()?.places.get(&entity).copied() else { return Ok(()) };
    set_place(context, entity, Vector { x: place.x + x, y: place.y + y, z: place.z + z })
}

fn is_boss(context: &Context<'_>, entity: i32) -> bool {
    let of_type = context.entity(entity);
    of_type.is_some() && ["WITHER", "ENDER_DRAGON"].iter().any(|it| of_type == ENTITY_TYPES_1_9.named(it))
}

/// The part of `EntityTracker1_9.removeEntity` that is about boss bars
pub(super) fn before_remove(context: &mut Context<'_>, entity: i32) -> Result<(), Error> {
    let bars = context.storage::<BossBars>()?;
    bars.places.remove(&entity);
    bars.bars.remove(&entity);
    if bars.shown.is_some_and(|it| it.0 == entity) { update_shown(context) } else { Ok(()) }
}

/// Changes a bar, or makes one with what the server has said first
fn change(
    context: &mut Context<'_>,
    entity: i32,
    (title, health): (Json, f32),
    change: impl FnOnce(&mut Bar) -> Wrapper<'static>,
) -> Result<(), Error> {
    let bars = context.storage::<BossBars>()?;
    if let Some(bar) = bars.bars.get_mut(&entity) {
        let packet = change(bar);
        if bars.shown.is_some_and(|it| it.0 == entity) {
            context.send_later(packet);
        }
        return Ok(());
    }
    let uuid = java::random_uuid(context);
    context.storage::<BossBars>()?.bars.put(entity, Bar { uuid, title, health })?;
    update_shown(context)
}

pub(super) fn set_title(context: &mut Context<'_>, entity: i32, title: Json) -> Result<(), Error> {
    change(context, entity, (title.clone(), 1.0), |bar| {
        let mut packet = packet(bar.uuid, UPDATE_TITLE);
        bar.title = title.clone();
        packet.write(COMPONENT, title);
        packet
    })
}

/// `default_title` for one that the server hasn't given any
pub(super) fn set_health(context: &mut Context<'_>, entity: i32, health: f32, default_title: Json) -> Result<(), Error> {
    java::check((0.0..=1.0).contains(&health))?;
    change(context, entity, (default_title, health), |bar| {
        let mut packet = packet(bar.uuid, UPDATE_HEALTH);
        bar.health = health;
        packet.write(FLOAT, health);
        packet
    })
}
