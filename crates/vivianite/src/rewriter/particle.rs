// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/rewriter/ParticleRewriter.java

use super::{Rules, item, sound};
use crate::particle::{Particle, Reader};
use crate::protocol::Registry;
use crate::types::{BOOLEAN, DOUBLE, FLOAT, INT, OPTIONAL_SOUND_EVENT, VAR_INT};
use crate::{Context, Error, PacketType, Wrapper};

/// `ParticleRewriter.rewriteParticle` without what is particular about a step
pub(crate) fn rewrite(rules: Rules, context: &mut Context<'_>, particle: &mut Particle) -> Result<(), Error> {
    let reader = usize::try_from(particle.id).ok().and_then(|it| item::types(rules).ok()?.0.particle.readers.get(it).copied()).flatten();
    match reader {
        Some(Reader::BlockState) => {
            let state = particle.argument(0)?.int_mut()?;
            *state = rules.new_block_state(*state);
        }
        Some(Reader::Item) => item::to_client(rules, context, particle.argument(0)?.item_mut()?, false)?,
        _ => {}
    }
    particle.id = rules.data().particles.as_ref().and_then(|it| it.ids.get(particle.id)).unwrap_or(0);
    Ok(())
}

pub(crate) fn passthrough(rules: Rules, wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let (before, after) = item::types(rules)?;
    let mut particle = wrapper.read(&before.particle)?;
    rules.rewrite_particle(rules, context, &mut particle)?;
    wrapper.write(&after.particle, particle);
    Ok(())
}

pub(crate) fn register_level_particles_26_3(registry: &mut Registry, rules: Rules, packet: PacketType) {
    registry.register(packet, move |wrapper, context| passthrough(rules, wrapper, context));
}

pub(crate) fn register_explode_1_21_9(registry: &mut Registry, rules: Rules, packet: PacketType) {
    registry.register(packet, move |wrapper, context| {
        explosion(wrapper)?;
        if *wrapper.passthrough(BOOLEAN)? {
            for _ in 0..3 {
                wrapper.passthrough(DOUBLE)?; // How the player is moved
            }
        }
        passthrough(rules, wrapper, context)?;
        sound::handle_sound(rules, wrapper)?;
        block_particles(rules, wrapper, context)
    });
}

pub(crate) fn register_explode_26_4(registry: &mut Registry, rules: Rules, packet: PacketType) {
    registry.register(packet, move |wrapper, context| {
        explosion(wrapper)?;
        if *wrapper.passthrough(BOOLEAN)? {
            passthrough(rules, wrapper, context)?;
        }
        let sound = wrapper.read(OPTIONAL_SOUND_EVENT)?;
        wrapper.write(OPTIONAL_SOUND_EVENT, sound.and_then(|it| sound::rewrite_optional(rules, it)));
        block_particles(rules, wrapper, context)
    });
}

/// Where and how strong it is
pub(crate) fn explosion(wrapper: &mut Wrapper<'_>) -> Result<(), Error> {
    for _ in 0..3 {
        wrapper.passthrough(DOUBLE)?; // Position
    }
    wrapper.passthrough(FLOAT)?; // Power
    wrapper.passthrough(INT)?; // Number of blocks
    Ok(())
}

/// `passthroughExplosionBlockParticles`
pub(crate) fn block_particles(rules: Rules, wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    for _ in 0..*wrapper.passthrough(VAR_INT)? {
        passthrough(rules, wrapper, context)?;
        wrapper.passthrough(FLOAT)?; // Scale
        wrapper.passthrough(FLOAT)?; // Speed
        wrapper.passthrough(VAR_INT)?; // How often it is chosen
    }
    Ok(())
}
