//! Server 26.3, client 26.2. In progress: only how entities move.

use crate::data::{EntityTypes, tables};
use crate::packets::{
    clientbound_configuration_1_21_9, clientbound_configuration_26_3 as configuration, clientbound_play_26_1,
    clientbound_play_26_3 as play, serverbound_configuration_1_21_9, serverbound_play_26_1, serverbound_play_26_3,
};
use crate::protocol::{PacketSets, Protocol, Registry};
use crate::types::{BOOLEAN, BYTE, DOUBLE, SHORT, VAR_INT};
use crate::{Error, Wrapper};

static PACKETS: PacketSets = PacketSets {
    clientbound_from: &[play::ALL, configuration::ALL],
    clientbound_to: &[clientbound_play_26_1::ALL, clientbound_configuration_1_21_9::ALL],
    serverbound_from: &[serverbound_play_26_1::ALL, serverbound_configuration_1_21_9::ALL],
    serverbound_to: &[serverbound_play_26_3::ALL, serverbound_configuration_1_21_9::ALL],
};

// Partly from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v26_3to26_2/Protocol26_3To26_2.java
pub(crate) struct Protocol26_3To26_2;

// Partly from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v26_3to26_2/rewriter/EntityPacketRewriter26_3.java
impl Protocol for Protocol26_3To26_2 {
    fn name(&self) -> &'static str {
        "Protocol26_3To26_2"
    }

    fn packets(&self) -> &'static PacketSets {
        &PACKETS
    }

    fn entity_types(&self) -> Option<&'static EntityTypes> {
        Some(&tables::ENTITY_TYPES_26_3)
    }

    #[allow(private_interfaces)]
    fn register(&self, registry: &mut Registry) {
        crate::shared::apply(registry);
        registry.register(play::MOVE_ENTITY_POS, |wrapper, _| {
            wrapper.passthrough(VAR_INT)?; // Entity
            let properties = wrapper.read(VAR_INT)?;
            handle_move(wrapper, properties)?;
            wrapper.write(BOOLEAN, properties & 1 != 0); // On the ground
            Ok(())
        });
        registry.register(play::MOVE_ENTITY_POS_ROT, |wrapper, _| {
            wrapper.passthrough(VAR_INT)?; // Entity
            let properties = wrapper.read(VAR_INT)?;
            handle_move(wrapper, properties)?;
            wrapper.passthrough(BYTE)?; // Yaw
            wrapper.passthrough(BYTE)?; // Pitch
            wrapper.write(BOOLEAN, properties & 1 != 0); // On the ground
            Ok(())
        });
        registry.register(play::MOVE_ENTITY_ROT, |wrapper, _| {
            wrapper.passthrough(VAR_INT)?; // Entity
            let is_on_ground = wrapper.read(BOOLEAN)?;
            wrapper.passthrough(BYTE)?; // Yaw
            wrapper.passthrough(BYTE)?; // Pitch
            wrapper.write(BOOLEAN, is_on_ground);
            Ok(())
        });
        registry.register(play::ENTITY_POSITION_SYNC, |wrapper, _| sync_position(wrapper));
        let cushion = tables::ENTITY_TYPES_26_3.named("CUSHION");
        registry.register(play::SET_ENTITY_MOTION, move |wrapper, context| {
            let entity = *wrapper.passthrough(VAR_INT)?;
            if cushion.is_some() && context.entity(entity) == cushion {
                wrapper.cancel(); // It stands still, whatever plugins want
            }
            Ok(())
        });
    }
}

/// Older clients get the sum of all steps, they have a fixed time for the way
fn handle_move(wrapper: &mut Wrapper<'_>, properties: i32) -> Result<(), Error> {
    let steps = (properties as u32) >> 1;
    if steps == 0 {
        for _ in 0..3 {
            wrapper.passthrough(SHORT)?;
        }
        return Ok(());
    }
    let mut sum = [0_i16; 3];
    for _ in 0..steps {
        wrapper.read(VAR_INT)?; // Ticks until it
        for axis in &mut sum {
            *axis = axis.wrapping_add(wrapper.read(SHORT)?);
        }
    }
    sum.into_iter().for_each(|it| wrapper.write(SHORT, it));
    Ok(())
}

/// Of a path only its end is left, and the speed of its last step
fn sync_position(wrapper: &mut Wrapper<'_>) -> Result<(), Error> {
    wrapper.passthrough(VAR_INT)?; // Entity
    if wrapper.read(VAR_INT)? == 0 {
        for _ in 0..3 {
            wrapper.passthrough(DOUBLE)?;
        }
        (0..3).for_each(|_| wrapper.write(DOUBLE, 0.0));
        return Ok(());
    }
    let steps = wrapper.read(VAR_INT)?;
    let (mut position, mut previous, mut ticks) = ([0.0; 3], [0.0; 3], 0);
    for _ in 0..steps {
        previous = position;
        for axis in &mut position {
            *axis = wrapper.read(DOUBLE)?;
        }
        ticks = wrapper.read(VAR_INT)?;
    }
    position.into_iter().for_each(|it| wrapper.write(DOUBLE, it));
    let is_moving = steps > 1 && ticks > 0;
    for (to, from) in position.into_iter().zip(previous) {
        wrapper.write(DOUBLE, if is_moving { (to - from) / f64::from(ticks) } else { 0.0 });
    }
    Ok(())
}
