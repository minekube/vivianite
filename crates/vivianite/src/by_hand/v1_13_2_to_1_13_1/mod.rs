//! Server 1.13.2, client 1.13.1

use crate::by_hand::v1_13_1_to_1_13_2::write_particles;
use crate::generated::versions::TYPES_1_13;
use crate::item::ItemFormat;
use crate::{Context, Error, Wrapper};

// Instead of: EntityPacketRewriter1_13_2.updateEntityData/1 #5af98100
pub(crate) fn update_entity_data(wrapper: &mut Wrapper<'_>, _: &mut Context<'_>) -> Result<(), Error> {
    write_particles(wrapper, &TYPES_1_13, ItemFormat::Numbered)
}
