//! Particles whose numbers became names and values of their own
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_12_2to1_13/data/ParticleIdMappings1_13.java

use crate::generated::v1_12_2_to_1_13::RULES;
use crate::generated::v1_12_2_to_1_13::world_packet_rewriter1_13::to_new_id;
use crate::item::{Item, ItemFormat};
use crate::java;
use crate::particle::{Argument, Particle};
use crate::rewriter;
use crate::{Context, Error};

/// What each of them is now, or nothing
#[rustfmt::skip]
const PARTICLES: [i32; 49] = [
    34, 19, 18, 21, 4, 43, 22, 42, 32, 6,
    14, 37, 30, 12, 26, 17, 0, 44, 10, 9,
    1, 24, 32, 33, 35, 15, 23, 31, -1, 5,
    DUST, 29, 34, 28, 25, 2, ITEM, BLOCK, BLOCK, 36,
    -1, 13, 8, 16, 7, 40, FALLING_DUST, 41, 38,
];
const DUST: i32 = 11;
const ITEM: i32 = 27;
const BLOCK: i32 = 3;
const FALLING_DUST: i32 = 20;

// Instead of: ParticleIdMappings1_13.rewriteParticle/2 #80a99802
pub(crate) fn particle(context: &mut Context<'_>, id: i32, data: &[i32]) -> Result<Option<Particle>, Error> {
    if id >= PARTICLES.len() as i32 {
        return Ok(None);
    }
    let mut particle = Particle::new(*java::at(&PARTICLES, id)?);
    match particle.id {
        // Java gives it one of four colors
        DUST => {
            let red = random_channel(context);
            let blue = random_channel(context);
            particle.arguments = [red, 0.0, blue, 1.0].map(Argument::Float).into();
        }
        ITEM => {
            let (item, damage) = match data {
                [item] => (*item, 0),
                [item, damage] => (*item, *damage as i16),
                _ => return Ok(Some(particle)),
            };
            let mut item = Item { data: damage, ..Item::new(item, 1) };
            rewriter::item::to_client(RULES, context, &mut item, false)?;
            particle.add(Argument::OldItem(item, ItemFormat::Numbered));
        }
        BLOCK | FALLING_DUST => {
            let mut block = *java::at(data, 0)?;
            if id == 46 && block & 0xFFF == 160 {
                block = block & !0xFFF | 95;
            }
            particle.add(Argument::VarInt(to_new_id((block & 0xFFF) << 4 | block >> 12 & 0xF)?));
        }
        _ => {}
    }
    Ok(Some(particle))
}

fn random_channel(context: &mut Context<'_>) -> f32 {
    if java::random_i32(context) < 0 { 1.0 } else { 0.0 }
}
