//! Since 1.9 one has to wait between two hits. A client that doesn't know that sees it as a title.
// Ported from: ViaRewind/common/src/main/java/com/viaversion/viarewind/protocol/v1_9to1_8/storage/CooldownStorage.java
// Ported from: ViaRewind/common/src/main/java/com/viaversion/viarewind/protocol/v1_9to1_8/cooldown/TitleCooldownVisualization.java
// Ported from: ViaRewind/common/src/main/java/com/viaversion/viarewind/protocol/v1_9to1_8/task/CooldownIndicatorTask.java
// Ported from: ViaRewind/common/src/main/java/com/viaversion/viarewind/protocol/v1_9to1_8/task/LevitationUpdateTask.java
// Partly from: ViaRewind/common/src/main/java/com/viaversion/viarewind/protocol/v1_9to1_8/cooldown/CooldownVisualization.java

use crate::generated::v1_9_to_1_8::block_place_destroy_tracker::BlockPlaceDestroyTracker;
use crate::generated::v1_9_to_1_8::last_title::{self, LastTitle};
use crate::generated::v1_9_to_1_8::levitation_storage::LevitationStorage;
use crate::json::Json;
use crate::packets::clientbound_play_1_8::{SET_ENTITY_MOTION, SET_TITLES};
use crate::types::{COMPONENT, INT, SHORT, VAR_INT};
use crate::{Context, Error, Wrapper};

// Instead of: CooldownStorage #190e48c7
#[derive(Debug, Clone)]
pub(crate) struct CooldownStorage {
    attack_speed: f64,
    last_hit: i64,
    /// Whether there is a title of ours, `None` if nothing is shown at all
    title: Option<bool>,
}

impl Default for CooldownStorage {
    fn default() -> Self {
        Self { attack_speed: 4.0, last_hit: 0, title: None }
    }
}

impl CooldownStorage {
    /// Each modifier has one of three operations, which are done one after the other
    pub(super) fn set_attack_speed(&mut self, base: f64, modifiers: &[(i8, f64)]) {
        let of = |operation| modifiers.iter().filter(move |it| it.0 == operation).map(|it| it.1);
        let mut speed = of(0).fold(base, |all, it| all + it);
        speed = of(1).fold(speed, |all, it| all + base * it);
        self.attack_speed = of(2).fold(speed, |all, it| all * (1.0 + it));
    }

    /// How much of the time is over, 1 for all of it
    fn progress(&self, now: i64, most: f64) -> f64 {
        let progress = now.wrapping_sub(self.last_hit) as f64 * self.attack_speed / 1000.0;
        if progress < 0.0 { 0.0 } else { crate::java::min(progress, most) }
    }
}

// Instead of: CooldownStorage.hit/0 #2dc4f3d0
pub(crate) fn hit(context: &mut Context<'_>) -> Result<(), Error> {
    let now = context.now();
    context.storage::<CooldownStorage>()?.last_hit = now;
    Ok(())
}

// Instead of: CooldownStorage.setLastHit/1 #01104750
pub(crate) fn set_last_hit(context: &mut Context<'_>, last_hit: i64) -> Result<(), Error> {
    context.storage::<CooldownStorage>()?.last_hit = last_hit;
    Ok(())
}

/// A player that levitates is pushed up
// Instead of: LevitationUpdateTask.run/0 #9362c951
pub(crate) fn levitate(context: &mut Context<'_>) -> Result<(), Error> {
    let levitation = context.storage::<LevitationStorage>()?;
    if !levitation.active {
        return Ok(());
    }
    let speed = levitation.amplifier.wrapping_add(1).wrapping_mul(360) as i16;
    // Java only writes down that there is none
    let Some(entity) = context.world().client_entity else { return Ok(()) };
    let mut packet = Wrapper::new(SET_ENTITY_MOTION);
    packet.write(VAR_INT, entity);
    packet.write(SHORT, 0);
    packet.write(SHORT, speed);
    packet.write(SHORT, 0);
    context.send_later(packet);
    Ok(())
}

// Instead of: CooldownIndicatorTask.run/0 #2c9c9d4a
pub(crate) fn tick(context: &mut Context<'_>) -> Result<(), Error> {
    let now = context.now();
    let last_mining = context.storage::<BlockPlaceDestroyTracker>()?.last_mining;
    let cooldown = context.storage::<CooldownStorage>()?;
    let progress = cooldown.progress(now, 1.5);
    if !(progress > 0.1 && progress < 1.1) {
        return end(context);
    }
    if now.wrapping_sub(last_mining) < 75 {
        cooldown.last_hit = 0;
        return end(context);
    }
    let progress = cooldown.progress(now, 1.0);
    let is_ours = *cooldown.title.get_or_insert(false);
    if is_ours && is_visible(context)? {
        return restore(context);
    }
    title(context, 0, |it| it.write(COMPONENT, Json::Text("".into())))?;
    title(context, 1, |it| it.write(COMPONENT, Json::Text(bar(progress).as_str().into())))?;
    title(context, 2, |it| [0, 2, 5].into_iter().for_each(|time| it.write(INT, time)))?;
    context.storage::<CooldownStorage>()?.title = Some(true);
    Ok(())
}

/// `buildProgressText`
fn bar(progress: f64) -> String {
    const PARTS: usize = 10;
    let done = ((PARTS as f64 * progress).floor() as usize).min(PARTS);
    format!("§8{}§7{}", "˙".repeat(done), "˙".repeat(PARTS - done))
}

fn title(context: &mut Context<'_>, action: i32, write: impl FnOnce(&mut Wrapper<'_>)) -> Result<(), Error> {
    let mut packet = Wrapper::new(SET_TITLES);
    packet.write(VAR_INT, action);
    write(&mut packet);
    context.send(packet)
}

/// `endCurrentVisualization`
fn end(context: &mut Context<'_>) -> Result<(), Error> {
    if context.storage::<CooldownStorage>()?.title.take() != Some(true) {
        return Ok(());
    }
    if is_visible(context)? {
        return restore(context);
    }
    title(context, 3, |_| ())
}

/// Whether there is still a title of the server
// Instead of: LastTitle.isVisible/0 #58150d63
pub(crate) fn is_visible(context: &mut Context<'_>) -> Result<bool, Error> {
    let now = context.now();
    let last = context.storage::<LastTitle>()?;
    Ok(last.title.is_some() && last.visible_until > now)
}

// Needs: LastTitle.remainingTimes/0
/// Shows the title of the server again
fn restore(context: &mut Context<'_>) -> Result<(), Error> {
    let times = last_title::remaining_times(context)?;
    title(context, 2, |it| times.into_iter().for_each(|time| it.write(INT, time)))?;
    let last = context.storage::<LastTitle>()?;
    let (main, subtitle) = (last.title.clone(), last.subtitle.clone());
    if let Some(subtitle) = subtitle {
        title(context, 1, |it| it.write(COMPONENT, subtitle))?;
    }
    if let Some(main) = main {
        title(context, 0, |it| it.write(COMPONENT, main))?;
    }
    if let Some(is_ours) = &mut context.storage::<CooldownStorage>()?.title {
        *is_ours = false;
    }
    Ok(())
}
