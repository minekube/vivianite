//! Entities have one more thing in their data since 1.10

use crate::generated::v1_9_3_to_1_10::RULES;
use crate::generated::v1_9_3_to_1_10::entity_packet_rewriter1_10::type_from_id;
use crate::types::{BYTE, DOUBLE, SHORT, UNSIGNED_BYTE, UUID, VAR_INT};
use crate::version_types::TYPES_1_9;
use crate::{Context, Error, Wrapper, rewriter};

// Needs: EntityPacketRewriter1_10.typeFromId/1

// Instead of: EntityPacketRewriter1_10.registerPackets/0 ADD_MOB #95221487
pub(crate) fn add_mob(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let entity = *wrapper.passthrough(VAR_INT)?;
    wrapper.passthrough(UUID)?;
    let entity_type = *wrapper.passthrough(UNSIGNED_BYTE)?;
    for _ in 0..3 {
        wrapper.passthrough(DOUBLE)?;
    }
    for _ in 0..3 {
        wrapper.passthrough(BYTE)?;
    }
    for _ in 0..3 {
        wrapper.passthrough(SHORT)?;
    }
    let place = wrapper.passthrough_place(&TYPES_1_9.entity_data)?;
    // All entities have the ids that they had
    if let Some(entity_type) = type_from_id(entity_type.into())? {
        context.add_entity(entity, entity_type)?;
    }
    rewriter::entity_data::handle(RULES, context, entity, wrapper.at(&TYPES_1_9.entity_data, place)?)
}
