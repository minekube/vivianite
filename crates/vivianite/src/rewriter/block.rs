// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/rewriter/BlockRewriter.java

use super::{Rules, changes_ids};
use crate::PacketType;
use crate::protocol::Registry;
use crate::types::{BLOCK_POSITION1_14, INT, LONG, TRUSTED_COMPOUND_TAG, UNSIGNED_BYTE, VAR_INT, VAR_LONG_BLOCK_CHANGE_ARRAY};

const BLOCK_BREAKS: i32 = 2001;

pub(crate) fn register_block_event(registry: &mut Registry, rules: Rules, packet: PacketType) {
    if !changes_ids(&rules.data().blocks) {
        return;
    }
    registry.register(packet, move |wrapper, _| {
        wrapper.passthrough(BLOCK_POSITION1_14)?;
        wrapper.passthrough(UNSIGNED_BYTE)?; // Action
        wrapper.passthrough(UNSIGNED_BYTE)?; // Its parameter
        let block = wrapper.passthrough(VAR_INT)?;
        match rules.new_block(*block) {
            Some(new) => *block = new,
            None => wrapper.cancel(),
        }
        Ok(())
    });
}

pub(crate) fn register_block_update(registry: &mut Registry, rules: Rules, packet: PacketType) {
    if !changes_ids(&rules.data().block_states) {
        return;
    }
    registry.register(packet, move |wrapper, _| {
        wrapper.passthrough(BLOCK_POSITION1_14)?;
        let state = wrapper.passthrough(VAR_INT)?;
        *state = rules.new_block_state(*state);
        Ok(())
    });
}

pub(crate) fn register_section_blocks_update_1_20(registry: &mut Registry, rules: Rules, packet: PacketType) {
    if !changes_ids(&rules.data().block_states) {
        return;
    }
    registry.register(packet, move |wrapper, _| {
        wrapper.passthrough(LONG)?; // Position of the section
        for change in wrapper.passthrough(VAR_LONG_BLOCK_CHANGE_ARRAY)? {
            change.block = rules.new_block_state(change.block);
        }
        Ok(())
    });
}

/// `registerLevelEvent1_21`
pub(crate) fn register_level_event_1_21(registry: &mut Registry, rules: Rules, packet: PacketType) {
    let data = rules.data();
    if !changes_ids(&data.items) && !changes_ids(&data.block_states) {
        return;
    }
    registry.register(packet, move |wrapper, _| {
        let id = *wrapper.passthrough(INT)?;
        wrapper.passthrough(BLOCK_POSITION1_14)?;
        let state = wrapper.passthrough(INT)?;
        if id == BLOCK_BREAKS && data.block_states.is_some() {
            *state = rules.new_block_state(*state);
        }
        Ok(())
    });
}

pub(crate) fn register_block_entity_data_1_18(registry: &mut Registry, rules: Rules, packet: PacketType) {
    registry.register(packet, move |wrapper, context| {
        wrapper.passthrough(BLOCK_POSITION1_14)?;
        let of_type = wrapper.read(VAR_INT)?;
        let new = rules.data().block_entities.as_ref().map_or(Some(of_type), |it| it.ids.get(of_type));
        let Some(new) = new else {
            wrapper.cancel();
            return Ok(());
        };
        wrapper.write(VAR_INT, new);
        match wrapper.passthrough(TRUSTED_COMPOUND_TAG)? {
            Some(tag) => rules.handle_block_entity(context, new, tag),
            None => Ok(()),
        }
    });
}
