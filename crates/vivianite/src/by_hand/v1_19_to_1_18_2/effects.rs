use std::collections::BTreeMap;

use crate::types::{BYTE, OPTIONAL_NAMED_COMPOUND_TAG, VAR_INT};
use crate::{Context, Error, ErrorKind, Wrapper};

const BLINDNESS: i32 = 15;
const DARKNESS: i32 = 33;

/// How often the server has said that an entity has one of these effects, and not yet that it is over. Java has a list with an entry for
/// each time, in which it only looks whether there is one.
#[derive(Debug, Clone, Default)]
struct Affected(BTreeMap<i32, Times>);

#[derive(Debug, Clone, Copy, Default)]
struct Times {
    blindness: u32,
    darkness: u32,
}

impl Affected {
    const MAX: usize = 65536;

    fn change(&mut self, entity: i32, change: impl FnOnce(&mut Times)) -> Result<Times, Error> {
        if self.0.len() >= Self::MAX && !self.0.contains_key(&entity) {
            return Err(ErrorKind::Limit("entities that don't see").into());
        }
        let it = self.0.entry(entity).or_default();
        change(it);
        let now = *it;
        if now.blindness == 0 && now.darkness == 0 {
            self.0.remove(&entity);
        }
        Ok(now)
    }
}

// Instead of: EntityTracker1_19.removeEntity/1 #838cab31
pub(crate) fn before_remove(context: &mut Context<'_>, entity: i32) -> Result<(), Error> {
    let affected = context.storage::<Affected>()?;
    if affected.0.contains_key(&entity) {
        affected.change(entity, |it| {
            it.blindness = it.blindness.saturating_sub(1);
            it.darkness = it.darkness.saturating_sub(1);
        })?;
    }
    Ok(())
}

// Instead of: EntityPacketRewriter1_19.registerPackets/0 UPDATE_MOB_EFFECT #c0f6cdeb
pub(crate) fn update_mob_effect(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let entity = *wrapper.passthrough(VAR_INT)?;
    let effect = wrapper.passthrough(VAR_INT)?;
    let old = *effect;
    if old == DARKNESS {
        *effect = BLINDNESS;
    }
    wrapper.passthrough(BYTE)?; // Amplifier
    wrapper.passthrough(VAR_INT)?; // Duration
    wrapper.passthrough(BYTE)?; // Flags
    wrapper.read(OPTIONAL_NAMED_COMPOUND_TAG)?; // How the darkness comes and goes
    match old {
        DARKNESS => drop(context.storage::<Affected>()?.change(entity, |it| it.darkness = it.darkness.saturating_add(1))?),
        BLINDNESS => drop(context.storage::<Affected>()?.change(entity, |it| it.blindness = it.blindness.saturating_add(1))?),
        _ => {}
    }
    Ok(())
}

/// The client has one of both as long as the server says one
// Instead of: EntityPacketRewriter1_19.registerPackets/0 REMOVE_MOB_EFFECT #b6adb162
pub(crate) fn remove_mob_effect(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let entity = *wrapper.passthrough(VAR_INT)?;
    let effect = wrapper.passthrough(VAR_INT)?;
    match *effect {
        DARKNESS => {
            let now = context.storage::<Affected>()?.change(entity, |it| it.darkness = it.darkness.saturating_sub(1))?;
            if now.blindness == 0 {
                *effect = BLINDNESS;
            }
        }
        BLINDNESS => {
            let now = context.storage::<Affected>()?.change(entity, |it| it.blindness = it.blindness.saturating_sub(1))?;
            if now.darkness > 0 {
                wrapper.cancel();
            }
        }
        _ => {}
    }
    Ok(())
}
