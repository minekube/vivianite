//! Server 1.21.2, client 1.21. In progress: only how entities move.

use crate::math::pack_angle;
use crate::packets::{
    clientbound_configuration_1_21, clientbound_play_1_21, clientbound_play_1_21_2 as play, serverbound_configuration_1_20_5,
    serverbound_play_1_20_5, serverbound_play_1_21_2,
};
use crate::protocol::{PacketSets, Protocol, Registry};
use crate::types::{BYTE, DOUBLE, FLOAT, VAR_INT};

static PACKETS: PacketSets = PacketSets {
    clientbound_from: &[play::ALL, clientbound_configuration_1_21::ALL],
    clientbound_to: &[clientbound_play_1_21::ALL, clientbound_configuration_1_21::ALL],
    serverbound_from: &[serverbound_play_1_20_5::ALL, serverbound_configuration_1_20_5::ALL],
    serverbound_to: &[serverbound_play_1_21_2::ALL, serverbound_configuration_1_20_5::ALL],
};

// Partly from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_21_2to1_21/Protocol1_21_2To1_21.java
pub(crate) struct Protocol1_21_2To1_21;

// Partly from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_21_2to1_21/rewriter/EntityPacketRewriter1_21_2.java
impl Protocol for Protocol1_21_2To1_21 {
    fn name(&self) -> &'static str {
        "Protocol1_21_2To1_21"
    }

    fn packets(&self) -> &'static PacketSets {
        &PACKETS
    }

    #[allow(private_interfaces)]
    fn register(&self, registry: &mut Registry) {
        crate::shared::apply(registry);
        registry.register_to(play::ENTITY_POSITION_SYNC, clientbound_play_1_21::TELEPORT_ENTITY, |wrapper, _| {
            wrapper.passthrough(VAR_INT)?; // Entity
            for _ in 0..3 {
                wrapper.passthrough(DOUBLE)?; // Position
            }
            for _ in 0..3 {
                wrapper.read(DOUBLE)?; // Motion
            }
            let (yaw, pitch) = (wrapper.read(FLOAT)?, wrapper.read(FLOAT)?);
            wrapper.write(BYTE, pack_angle(yaw));
            wrapper.write(BYTE, pack_angle(pitch));
            Ok(())
        });
    }
}
