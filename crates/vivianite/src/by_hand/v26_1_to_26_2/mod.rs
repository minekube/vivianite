//! What the server says about its session, which nobody before 26.2 knows

use crate::java;
use crate::types::{PROFILE_PROPERTY_ARRAY, STRING, UUID};
use crate::{Context, Error, Wrapper};

/// Java has one session for all connections. Here each has its own, as there is nothing that all of them share.
// Instead of: Protocol26_1To26_2.registerPackets/0 LOGIN_FINISHED #42d8892a
pub(crate) fn handle_finished_login(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    wrapper.passthrough(UUID)?;
    wrapper.passthrough(STRING)?; // Name
    wrapper.passthrough(PROFILE_PROPERTY_ARRAY)?;
    wrapper.write(UUID, java::random_uuid(context));
    Ok(())
}
