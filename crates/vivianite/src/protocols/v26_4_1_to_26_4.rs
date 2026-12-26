//! Server 26.4.1, client 26.4

use super::v26_4_to_26_4_1::{GAME_RULES, PACKETS};
use crate::packets::serverbound_play_26_3;
use crate::protocol::{PacketSets, Protocol, Registry};
use crate::types::{STRING, VAR_INT};

// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v26_4_1to26_4/Protocol26_4_1To26_4.java
pub(crate) struct Protocol26_4_1To26_4;

impl Protocol for Protocol26_4_1To26_4 {
    fn name(&self) -> &'static str {
        "Protocol26_4_1To26_4"
    }

    fn packets(&self) -> &'static PacketSets {
        &PACKETS
    }

    #[allow(private_interfaces)]
    fn register(&self, registry: &mut Registry) {
        registry.register(serverbound_play_26_3::SET_GAME_RULE, |wrapper, _| {
            let size = *wrapper.passthrough(VAR_INT)?;
            let mut mapped_size = 0;
            for _ in 0..size {
                let game_rule = GAME_RULES.key_to_id(&wrapper.read(STRING)?);
                let value = wrapper.read(STRING)?;
                if let Some(id) = game_rule {
                    wrapper.write(VAR_INT, id);
                    wrapper.write(STRING, value);
                    mapped_size += 1;
                }
            }
            if size != mapped_size {
                wrapper.set(VAR_INT, 0, mapped_size)?;
            }
            Ok(())
        });
    }
}
