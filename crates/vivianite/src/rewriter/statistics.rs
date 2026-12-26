// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/rewriter/StatisticsRewriter.java

use super::{Rules, changes_ids};
use crate::PacketType;
use crate::protocol::Registry;
use crate::types::VAR_INT;

const CUSTOM: i32 = 8;

pub(crate) fn register(registry: &mut Registry, rules: Rules, packet: PacketType) {
    let data = rules.data();
    if ![&data.blocks, &data.items, &data.entities, &data.statistics].into_iter().any(changes_ids) {
        return;
    }
    registry.register(packet, move |wrapper, _| {
        let size = *wrapper.passthrough(VAR_INT)?;
        let mut new_size = size;
        for _ in 0..size {
            let category = wrapper.read(VAR_INT)?;
            let statistic = wrapper.read(VAR_INT)?;
            let value = wrapper.read(VAR_INT)?;
            let new = match (category, &data.statistics) {
                (CUSTOM, Some(statistics)) => match statistics.ids.get(statistic) {
                    Some(new) => new,
                    None => {
                        new_size -= 1;
                        continue;
                    }
                },
                (0, _) => rules.new_block(statistic).unwrap_or(-1),
                (1..=5, _) => rules.new_item(statistic).unwrap_or(-1),
                (6 | 7, _) => rules.new_entity(statistic),
                _ => statistic,
            };
            wrapper.write(VAR_INT, category);
            wrapper.write(VAR_INT, new);
            wrapper.write(VAR_INT, value);
        }
        if new_size != size {
            wrapper.set(VAR_INT, 0, new_size)?;
        }
        Ok(())
    });
}
