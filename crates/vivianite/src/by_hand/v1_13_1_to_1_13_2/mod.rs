//! Server 1.13.1, client 1.13.2: items are written in another way, also those of particles

use crate::entity_data::Data;
use crate::generated::versions::TYPES_1_13_2;
use crate::item::ItemFormat;
use crate::version_types::VersionTypes;
use crate::{Context, Error, Wrapper};

// Instead of: EntityPacketRewriter1_13_2.register/1 dataTypeHandler #7d9d7e46
pub(crate) fn data_types(wrapper: &mut Wrapper<'_>, _: &mut Context<'_>) -> Result<(), Error> {
    write_particles(wrapper, &TYPES_1_13_2, ItemFormat::NamedTagged)
}

/// Both ways it is the same, only the item is written in the way of the other version. The types have the same numbers.
pub(crate) fn write_particles(wrapper: &mut Wrapper<'_>, types: &'static VersionTypes, format: ItemFormat) -> Result<(), Error> {
    for data in wrapper.get_mut(&types.entity_data, 0)? {
        data.of = None;
        if let Data::Particle(it) = &mut data.value
            && it.id == 27
        {
            it.argument(0)?.set_item_format(format);
        }
    }
    Ok(())
}
