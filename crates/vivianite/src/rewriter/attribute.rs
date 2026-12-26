// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/rewriter/AttributeRewriter.java

use super::{Rules, changes_ids};
use crate::PacketType;
use crate::item::rewrite::Role;
use crate::protocol::Registry;
use crate::types::{BYTE, DOUBLE, STRING, VAR_INT};

pub(crate) fn register_1_21(registry: &mut Registry, rules: Rules, packet: PacketType) {
    if !changes_ids(&rules.data().attributes) {
        return;
    }
    // ViaVersion has the first attribute for what is missing, ViaBackwards drops it
    let missing = if rules.is_backwards() { None } else { Some(0) };
    registry.register(packet, move |wrapper, _| {
        wrapper.passthrough(VAR_INT)?; // Entity
        let size = *wrapper.passthrough(VAR_INT)?;
        let mut new_size = size;
        for _ in 0..size {
            let attribute = wrapper.read(VAR_INT)?;
            let Some(new) = rules.to_client(Role::Attribute, attribute).or(missing) else {
                new_size -= 1;
                wrapper.read(DOUBLE)?; // Base
                for _ in 0..wrapper.read(VAR_INT)? {
                    wrapper.read(STRING)?;
                    wrapper.read(DOUBLE)?; // Amount
                    wrapper.read(BYTE)?; // Operation
                }
                continue;
            };
            wrapper.write(VAR_INT, new);
            wrapper.passthrough(DOUBLE)?; // Base
            for _ in 0..*wrapper.passthrough(VAR_INT)? {
                wrapper.passthrough(STRING)?;
                wrapper.passthrough(DOUBLE)?; // Amount
                wrapper.passthrough(BYTE)?; // Operation
            }
        }
        if new_size != size {
            wrapper.set(VAR_INT, 1, new_size)?;
        }
        Ok(())
    });
}
