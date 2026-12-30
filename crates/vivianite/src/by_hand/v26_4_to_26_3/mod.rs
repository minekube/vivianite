//! The exchange of keys goes through the owner of the connection

pub(crate) mod blocks;
pub(crate) mod items;

use crate::generated::v26_4_to_26_3::protocol_storables26_4::ProtocolStorables26_4;
use crate::java::NULL;
use crate::types::{BOOLEAN, BYTE_ARRAY_PRIMITIVE, KEY_SIGNATURE_BYTES, LONG, STRING};
use crate::{Context, Error, KeyRequest, Wrapper};

/// Only at the side of the server something of the login is held back
// Instead of: Protocol26_4To26_3.handleCompressedLoginAcknowledgement/1 #e6ee277e
pub(crate) fn handle_login_acknowledgement(_: &mut Wrapper<'_>, _: &mut Context<'_>) -> Result<bool, Error> {
    Ok(false)
}

// Instead of: Protocol26_4To26_3.handleEncryptionRequest/1 #8269bfb8
pub(crate) fn handle_encryption_request(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let (salt, server_id) = (wrapper.read(LONG)?, wrapper.read(STRING)?);
    let (server_key, should_authenticate) = (wrapper.read(BYTE_ARRAY_PRIMITIVE)?, wrapper.read(BOOLEAN)?);
    wrapper.cancel();
    let username = context.storage::<ProtocolStorables26_4>()?.username.clone().ok_or(NULL)?;
    let protocol = context.route().server();
    context.exchange_keys(
        KeyRequest::X25519 { salt, server_id, server_key, username, protocol, should_authenticate },
        |wrapper, key, proof| {
            wrapper.write(BYTE_ARRAY_PRIMITIVE, key);
            wrapper.write(KEY_SIGNATURE_BYTES, proof);
        },
    );
    Ok(())
}
