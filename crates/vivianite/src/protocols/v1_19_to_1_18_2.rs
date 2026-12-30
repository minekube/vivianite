//! Server 1.19, client 1.18.2. In progress: only how entities move.

use crate::data::{EntityTypes, tables};
use crate::packets::{clientbound_play_1_18, clientbound_play_1_19 as play, serverbound_play_1_17, serverbound_play_1_19};
use crate::protocol::{PacketSets, Protocol, Registry};
use crate::types::{DOUBLE, VAR_INT};

static PACKETS: PacketSets = PacketSets {
    clientbound_from: &[play::ALL],
    clientbound_to: &[clientbound_play_1_18::ALL],
    serverbound_from: &[serverbound_play_1_17::ALL],
    serverbound_to: &[serverbound_play_1_19::ALL],
};

// Partly from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_19to1_18_2/Protocol1_19To1_18_2.java
pub(crate) struct Protocol1_19To1_18_2;

// Partly from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_19to1_18_2/rewriter/EntityPacketRewriter1_19.java
impl Protocol for Protocol1_19To1_18_2 {
    fn name(&self) -> &'static str {
        "Protocol1_19To1_18_2"
    }

    fn packets(&self) -> &'static PacketSets {
        &PACKETS
    }

    fn entity_types(&self) -> Option<&'static EntityTypes> {
        Some(&tables::ENTITY_TYPES_1_19)
    }

    #[allow(private_interfaces)]
    fn register(&self, registry: &mut Registry) {
        crate::shared::apply(registry);
        let painting = tables::ENTITY_TYPES_1_19.named("PAINTING");
        registry.register(play::TELEPORT_ENTITY, move |wrapper, context| {
            let entity = *wrapper.passthrough(VAR_INT)?;
            if painting.is_some() && context.entity(entity) == painting {
                // Its picture, which says how far, is known from ADD_ENTITY. Without that Java does this.
                for _ in 0..3 {
                    *wrapper.passthrough(DOUBLE)? += 1.0;
                }
            }
            Ok(())
        });
    }
}
