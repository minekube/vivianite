//! Server 1.21.9, client 1.21.7. In progress: only how entities move.

use crate::ErrorKind;
use crate::data::{EntityTypes, tables};
use crate::math::to_legacy_velocity;
use crate::packets::{
    clientbound_configuration_1_21_6, clientbound_configuration_1_21_9 as configuration, clientbound_play_1_21_6,
    clientbound_play_1_21_9 as play, serverbound_configuration_1_21_6, serverbound_configuration_1_21_9, serverbound_play_1_21_6,
};
use crate::protocol::{PacketSets, Protocol, Registry};
use crate::types::{LOW_PRECISION_VECTOR, SHORT, VAR_INT};

static PACKETS: PacketSets = PacketSets {
    clientbound_from: &[play::ALL, configuration::ALL],
    clientbound_to: &[clientbound_play_1_21_6::ALL, clientbound_configuration_1_21_6::ALL],
    serverbound_from: &[serverbound_play_1_21_6::ALL, serverbound_configuration_1_21_6::ALL],
    serverbound_to: &[serverbound_play_1_21_6::ALL, serverbound_configuration_1_21_9::ALL],
};

// Partly from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_21_9to1_21_7/Protocol1_21_9To1_21_7.java
pub(crate) struct Protocol1_21_9To1_21_7;

// Partly from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_21_9to1_21_7/rewriter/EntityPacketRewriter1_21_9.java
impl Protocol for Protocol1_21_9To1_21_7 {
    fn name(&self) -> &'static str {
        "Protocol1_21_9To1_21_7"
    }

    fn packets(&self) -> &'static PacketSets {
        &PACKETS
    }

    fn entity_types(&self) -> Option<&'static EntityTypes> {
        Some(&tables::ENTITY_TYPES_1_21_9)
    }

    #[allow(private_interfaces)]
    fn register(&self, registry: &mut Registry) {
        crate::shared::apply(registry);
        let mannequin = tables::ENTITY_TYPES_1_21_9.named("MANNEQUIN");
        for packet in [
            play::TELEPORT_ENTITY,
            play::ENTITY_POSITION_SYNC,
            play::MOVE_ENTITY_POS,
            play::MOVE_ENTITY_POS_ROT,
            play::MOVE_ENTITY_ROT,
            play::ROTATE_HEAD,
        ] {
            registry.register(packet, move |wrapper, context| {
                let entity = *wrapper.passthrough(VAR_INT)?;
                if mannequin.is_some() && context.entity(entity) == mannequin {
                    return Err(ErrorKind::NotPorted("mannequins").into());
                }
                Ok(())
            });
        }
        registry.register(play::SET_ENTITY_MOTION, |wrapper, _| {
            wrapper.passthrough(VAR_INT)?; // Entity
            let motion = wrapper.read(LOW_PRECISION_VECTOR)?;
            for axis in [motion.x, motion.y, motion.z] {
                wrapper.write(SHORT, to_legacy_velocity(axis));
            }
            Ok(())
        });
    }
}
