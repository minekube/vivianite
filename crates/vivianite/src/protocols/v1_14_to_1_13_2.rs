//! Server 1.14, client 1.13.2. In progress: only how entities move.

use crate::data::{EntityTypes, tables};
use crate::packets::{clientbound_play_1_13, clientbound_play_1_14 as play, serverbound_play_1_13, serverbound_play_1_14};
use crate::protocol::{PacketSets, Protocol, Registry};
use crate::state::Note;
use crate::types::{DOUBLE, SHORT, VAR_INT};

static PACKETS: PacketSets = PacketSets {
    clientbound_from: &[play::ALL],
    clientbound_to: &[clientbound_play_1_13::ALL],
    serverbound_from: &[serverbound_play_1_13::ALL],
    serverbound_to: &[serverbound_play_1_14::ALL],
};

/// How many parts a block has in a relative move
const PARTS: f64 = 4096.0;

// Partly from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_14to1_13_2/Protocol1_14To1_13_2.java
pub(crate) struct Protocol1_14To1_13_2;

// Partly from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_14to1_13_2/rewriter/EntityPacketRewriter1_14.java
// Partly from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/api/entities/storage/EntityPositionHandler.java
impl Protocol for Protocol1_14To1_13_2 {
    fn name(&self) -> &'static str {
        "Protocol1_14To1_13_2"
    }

    fn packets(&self) -> &'static PacketSets {
        &PACKETS
    }

    fn entity_types(&self) -> Option<&'static EntityTypes> {
        Some(&tables::ENTITY_TYPES_1_14)
    }

    #[allow(private_interfaces)]
    fn register(&self, registry: &mut Registry) {
        registry.register(play::TELEPORT_ENTITY, |wrapper, context| {
            let entity = *wrapper.passthrough(VAR_INT)?;
            let position = [*wrapper.passthrough(DOUBLE)?, *wrapper.passthrough(DOUBLE)?, *wrapper.passthrough(DOUBLE)?];
            if let Some(Note::Position(_)) = context.note(entity) {
                context.set_note(entity, Note::Position(position));
            }
            Ok(())
        });
        for packet in [play::MOVE_ENTITY_POS, play::MOVE_ENTITY_POS_ROT] {
            registry.register(packet, |wrapper, context| {
                let entity = *wrapper.passthrough(VAR_INT)?;
                let by = [*wrapper.passthrough(SHORT)?, *wrapper.passthrough(SHORT)?, *wrapper.passthrough(SHORT)?];
                if let Some(Note::Position([x, y, z])) = context.note(entity) {
                    let [dx, dy, dz] = by.map(|it| f64::from(it) / PARTS);
                    context.set_note(entity, Note::Position([x + dx, y + dy, z + dz]));
                }
                Ok(())
            });
        }
    }
}
