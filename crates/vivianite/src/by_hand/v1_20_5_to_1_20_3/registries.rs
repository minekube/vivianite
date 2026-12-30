use crate::generated::v1_20_5_to_1_20_3::registry_data_storage::RegistryDataStorage;
use crate::packets::clientbound_configuration_1_20_3::REGISTRY_DATA;
use crate::types::COMPOUND_TAG;
use crate::{Context, Error, Wrapper};

/// All registries in one packet. Java keeps them afterwards, but nobody asks for them again before they are cleared.
// Instead of: Protocol1_20_5To1_20_3.sendRegistryData/1 #c4b32b35
pub(crate) fn send_registry_data(context: &mut Context<'_>) -> Result<(), Error> {
    let storage = context.storage::<RegistryDataStorage>()?;
    if storage.sent_registry_data || storage.registry_data.is_empty() {
        return Ok(());
    }
    let registries = std::mem::take(&mut storage.registry_data);
    let mut packet = Wrapper::new(REGISTRY_DATA);
    packet.write(COMPOUND_TAG, Some(registries));
    context.send(packet)?;
    context.storage::<RegistryDataStorage>()?.sent_registry_data = true;
    Ok(())
}
