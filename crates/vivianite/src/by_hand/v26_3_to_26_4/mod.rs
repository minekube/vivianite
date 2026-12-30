//! The exchange of keys goes through the owner of the connection, and registries come from our tables

pub(crate) mod blocks;
pub(crate) mod items;
pub(crate) mod max_damage;

use crate::data::tables;
use crate::packets::clientbound_configuration_26_3 as configuration;
use crate::rewriter::registry;
use crate::types::{BOOLEAN, BYTE_ARRAY_PRIMITIVE, STRING};
use crate::{Context, Error, KeyRequest, Wrapper};

// Instead of: MappingData26_4.loadExtras/1 #b51979d6
// Instead of: Protocol26_3To26_4.registerPackets/0 FINISH_CONFIGURATION #4be673ab
pub(crate) fn send_registries(_: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    for (name, file) in
        [("block_sound_set", tables::BLOCK_SOUND_SET_REGISTRY_26_4), ("dispense_behavior", tables::DISPENSE_BEHAVIOR_REGISTRY_26_4)]
    {
        registry::send(context, configuration::REGISTRY_DATA, name, registry::entries_from_file(file)?)?;
    }
    Ok(())
}

// Instead of: Protocol26_3To26_4.handleEncryptionRequest/1 #1668075a
pub(crate) fn handle_encryption_request(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let request = KeyRequest::Rsa {
        server_id: wrapper.read(STRING)?,
        server_key: wrapper.read(BYTE_ARRAY_PRIMITIVE)?,
        challenge: wrapper.read(BYTE_ARRAY_PRIMITIVE)?,
        should_authenticate: wrapper.read(BOOLEAN)?,
    };
    wrapper.cancel();
    context.exchange_keys(request, |wrapper, secret, challenge| {
        wrapper.write(BYTE_ARRAY_PRIMITIVE, secret);
        wrapper.write(BYTE_ARRAY_PRIMITIVE, challenge);
    });
    Ok(())
}

/// On our side of the connection no key waits for this
// Instead of: Protocol26_3To26_4.registerPackets/0 OPTIONS_APPLIED #861c22c4
pub(crate) fn handle_applied_options(wrapper: &mut Wrapper<'_>, _: &mut Context<'_>) -> Result<(), Error> {
    wrapper.cancel();
    Ok(())
}
