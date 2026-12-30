//! Server 1.19.4, client 1.19.3. In progress: only how entities move.

use crate::ErrorKind;
use crate::data::{EntityTypes, tables};
use crate::packets::{clientbound_play_1_19_3, clientbound_play_1_19_4 as play, serverbound_play_1_19_3, serverbound_play_1_19_4};
use crate::protocol::{PacketSets, Protocol, Registry};
use crate::types::VAR_INT;

static PACKETS: PacketSets = PacketSets {
    clientbound_from: &[play::ALL],
    clientbound_to: &[clientbound_play_1_19_3::ALL],
    serverbound_from: &[serverbound_play_1_19_3::ALL],
    serverbound_to: &[serverbound_play_1_19_4::ALL],
};

// Partly from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_19_4to1_19_3/Protocol1_19_4To1_19_3.java
pub(crate) struct Protocol1_19_4To1_19_3;

// Partly from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_19_4to1_19_3/rewriter/EntityPacketRewriter1_19_4.java
impl Protocol for Protocol1_19_4To1_19_3 {
    fn name(&self) -> &'static str {
        "Protocol1_19_4To1_19_3"
    }

    fn packets(&self) -> &'static PacketSets {
        &PACKETS
    }

    fn entity_types(&self) -> Option<&'static EntityTypes> {
        Some(&tables::ENTITY_TYPES_1_19_4)
    }

    #[allow(private_interfaces)]
    fn register(&self, registry: &mut Registry) {
        crate::shared::apply(registry);
        let text_display = tables::ENTITY_TYPES_1_19_4.named("TEXT_DISPLAY");
        for packet in [play::TELEPORT_ENTITY, play::MOVE_ENTITY_POS, play::MOVE_ENTITY_POS_ROT] {
            registry.register(packet, move |wrapper, context| {
                let entity = *wrapper.passthrough(VAR_INT)?;
                // Each line of its text is an armor stand that has to move too, also with what carries it
                if text_display.is_some() && context.entity(entity) == text_display {
                    return Err(ErrorKind::NotPorted("text displays").into());
                }
                Ok(())
            });
        }
    }
}
