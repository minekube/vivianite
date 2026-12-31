// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/rewriter/ParticleRewriter.java

use super::{Rules, item, sound};
use crate::particle::{Argument, Particle, Reader};
use crate::protocol::Registry;
use crate::types::{BLOCK_POSITION1_14, BOOLEAN, DOUBLE, FLOAT, INT, OPTIONAL_SOUND_EVENT, STRING, VAR_INT};
use crate::version_types::old_item;
use crate::{Context, Error, PacketType, Wrapper};

fn is_falling_dust(rules: Rules, id: i32) -> bool {
    let names = rules.data().particles.as_ref().and_then(|it| it.names);
    names.and_then(|it| it.0.get(id)) == Some("falling_dust")
}

/// `ParticleRewriter.rewriteParticle` without what is particular about a step
pub(crate) fn rewrite(rules: Rules, context: &mut Context<'_>, particle: &mut Particle) -> Result<(), Error> {
    let reader = usize::try_from(particle.id).ok().and_then(|it| item::types(rules).ok()?.0.particle.readers.get(it).copied()).flatten();
    // 1.13 reads falling dust as four numbers, and then there is no block in it
    let is_block = match reader {
        Some(Reader::BlockState) => true,
        Some(Reader::Values(_)) => is_falling_dust(rules, particle.id),
        _ => false,
    };
    match reader {
        _ if is_block => {
            let state = particle.argument(0)?.int_mut()?;
            *state = rules.new_block_state(*state);
        }
        Some(Reader::Item) => {
            let argument = particle.argument(0)?;
            item::to_client(rules, context, argument.item_mut()?, false)?;
            let (before, after) = item::types(rules)?;
            if before.item.0 != after.item.0 {
                argument.set_item_format(after.item.0);
            }
        }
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

/// Whether the argument of a particle is a block, or an item
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/data/ParticleMappings.java
pub(crate) fn is_of(rules: Rules, id: i32, names: &[&str]) -> bool {
    rules.data().particles.as_ref().and_then(|it| it.name(id)).is_some_and(|it| names.contains(&it))
}

pub(crate) const BLOCKS: [&str; 5] = ["block", "falling_dust", "block_marker", "dust_pillar", "block_crumble"];

/// `ParticleData.write` of a particle that the step has rewritten: a value of the packet
pub(crate) fn put(rules: Rules, wrapper: &mut Wrapper<'_>, argument: &Argument) -> Result<(), Error> {
    match argument {
        Argument::VarInt(it) => wrapper.write(VAR_INT, *it),
        Argument::Int(it) => wrapper.write(INT, *it),
        Argument::Float(it) => wrapper.write(FLOAT, *it),
        Argument::Double(it) => wrapper.write(DOUBLE, *it),
        Argument::Text(it) => wrapper.write(STRING, it.clone()),
        Argument::Position(it) => wrapper.write(BLOCK_POSITION1_14, *it),
        Argument::Item(it) => wrapper.write(&item::types(rules)?.1.item, it.clone()),
        Argument::OldItem(it, format) => wrapper.write(old_item(*format), it.clone()),
    }
    Ok(())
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
