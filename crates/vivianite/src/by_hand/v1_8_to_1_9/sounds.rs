//! What sounds are called since 1.9, and which of them the client makes itself
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_8to1_9/data/SoundEffectMappings1_9.java
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_8to1_9/data/SoundCategories1_8.java

use std::collections::VecDeque;

use crate::data::tables::OLD_SOUNDS_1_8;
use crate::key::strip_minecraft_namespace;
use crate::types::{BlockPosition, INT, STRING, VAR_INT};
use crate::{Context, Error, Wrapper};

/// How long the client is said to make the sounds of a block itself, in milliseconds
const RECENTLY: i64 = 250;
const MOST: usize = 1000;

/// The blocks that the player has worked at, the last ones at the end. Java has a cache of Guava that throws some of them away earlier, when
/// there are more than 1000 within a quarter of a second.
#[derive(Debug, Default)]
struct Interactions(VecDeque<(BlockPosition, i64)>);

// Instead of: EntityTracker1_9.addBlockInteraction/1 #380f83ff
pub(crate) fn add_interaction(context: &mut Context<'_>, place: BlockPosition) -> Result<(), Error> {
    let now = context.now();
    let all = &mut context.storage::<Interactions>()?.0;
    all.retain(|it| it.0 != place && now.wrapping_sub(it.1) < RECENTLY);
    if all.len() >= MOST {
        all.pop_front();
    }
    all.push_back((place, now));
    Ok(())
}

// Instead of: WorldPacketRewriter1_9.register/1 CUSTOM_SOUND #18eb56ea
pub(crate) fn custom_sound(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let name = wrapper.read(STRING)?;
    let name = strip_minecraft_namespace(&name);
    let known = OLD_SOUNDS_1_8.get(name);
    wrapper.write(STRING, known.map_or(name, |it| it.new).into());
    wrapper.write(VAR_INT, known.map_or(0, |it| it.category));
    if !known.is_some_and(|it| it.is_of_breaking) {
        return Ok(());
    }
    let mut next = || Ok::<_, Error>((f64::from(*wrapper.passthrough(INT)?) / 8.0).floor() as i32);
    let (x, y, z) = (next()?, next()?, next()?);
    let now = context.now();
    let is_near = |a: i32, b: i32| a.wrapping_sub(b).wrapping_abs() <= 1;
    let mut recent = context.storage::<Interactions>()?.0.iter().filter(|it| now.wrapping_sub(it.1) < RECENTLY);
    if recent.any(|(it, _)| is_near(it.x, x) && is_near(it.y, y) && is_near(it.z, z)) {
        wrapper.cancel();
    }
    Ok(())
}
