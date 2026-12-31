//! Particles had numbers before 1.13, with numbers behind them
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_13to1_12_2/data/ParticleIdMappings1_12_2.java

use super::blocks::old_state;
use crate::generated::v1_13_to_1_12_2::RULES;
use crate::item::Item;
use crate::java::{self, Event, NULL};
use crate::rewriter;
use crate::types::{BOOLEAN, FLOAT, INT, VAR_INT};
use crate::version_types::OPTIONAL_ITEM1_13;
use crate::{Context, Error, Wrapper};

/// What each of them was, `ParticleIdMappings1_12_2`
#[rustfmt::skip]
const PARTICLES: [i32; 50] = [
    16, 20, 35, 37, 4, 29, 9, 44, 42, 19,
    18, 30, 13, 41, 10, 25, 43, 15, 2, 1,
    46, 3, 6, 26, 21, 34, 14, 36, 33, 31,
    12, 27, 22, 23, 0, 24, 39, 11, 48, 12,
    45, 47, 7, 5, 17, 4, 4, 4, 18, 18,
];
const BLOCK: i32 = 3;
const DUST: i32 = 11;
const FALLING_DUST: i32 = 20;
const ITEM: i32 = 27;

/// Its number and what else is known of it, in one
fn of_block(state: i32) -> i32 {
    let old = old_state(state);
    (old >> 4) + ((old & 15) << 12)
}

fn of_item(context: &mut Context<'_>, item: Option<Item>) -> Result<[i32; 2], Error> {
    let mut item = item.ok_or(NULL)?;
    rewriter::item::to_client(RULES, context, &mut item, false)?;
    Ok([item.id, item.data.into()])
}

// Instead of: PlayerPacketRewriter1_13.registerPackets/0 LEVEL_PARTICLES #d22cae6f
pub(crate) fn particles(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let particle = wrapper.passthrough(INT)?;
    let id = *particle;
    let old = *java::at(&PARTICLES, id)?;
    *particle = old;
    wrapper.passthrough(BOOLEAN)?;
    for _ in 0..7 {
        wrapper.passthrough(FLOAT)?;
    }
    wrapper.passthrough(INT)?;
    match id {
        BLOCK | FALLING_DUST => match of_block(wrapper.read(VAR_INT)?) {
            // Air has none
            0 => wrapper.cancel(),
            block => wrapper.write(VAR_INT, block),
        },
        ITEM => {
            let item = wrapper.read(&OPTIONAL_ITEM1_13)?;
            for number in of_item(context, item)? {
                wrapper.write(VAR_INT, number);
            }
        }
        // Its color was where others have their speed
        DUST => {
            for place in 3..=6 {
                let value = wrapper.read(FLOAT)?;
                // A red of 0 was all of it
                let value = if place == 3 && value == 0.0 { f32::MIN_POSITIVE } else { value };
                wrapper.set(FLOAT, place, value)?;
            }
            wrapper.set(INT, 1, 0)?;
        }
        _ => {}
    }
    Ok(())
}

// Instead of: EntityPacketRewriter1_13.registerRewrites/0 AREA_EFFECT_CLOUD_9 #65b3af90
pub(crate) fn cloud(event: &mut Event<'_, '_>) -> Result<(), Error> {
    let particle = java::data_particle_mut(&mut event.data.value)?;
    let id = particle.id;
    let old = *java::at(&PARTICLES, id)?;
    let [first, second] = match id {
        // Air has no particle that breaks off, but glass does
        BLOCK | FALLING_DUST => [Some(of_block(particle.argument(0)?.int()?)).filter(|it| *it != 0).unwrap_or(102), 0],
        ITEM => {
            let item = particle.argument(0)?.item_mut()?.clone();
            of_item(event.context, item.or_nothing())?
        }
        _ => [0, 0],
    };
    for (index, value) in (9..).zip([old, first, second]) {
        event.extra.push(java::entity_data(index, 1, value));
    }
    event.cancel();
    Ok(())
}
