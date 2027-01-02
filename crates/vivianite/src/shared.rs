//! What many steps do in the same way and the generator only calls. All other shared registrations are part of the generated steps.

use crate::packet::Direction::{self, Clientbound, Serverbound};
use crate::packet::State::{self, Configuration, Play};
use crate::protocol::Registry;
use crate::rewriter::registry;
use crate::{Context, Error, Wrapper};

// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocol/shared_registration/def/base/ConfigurationRegistrations.java
pub(crate) fn configuration_state_switching(registry: &mut Registry) {
    let rules = registry.rules;
    let registry_data = registry.mapped("REGISTRY_DATA", Configuration);
    always(registry, Play, Serverbound, "CONFIGURATION_ACKNOWLEDGED", |_, context| {
        if context.connection.server_state == Configuration {
            context.connection.client_state = Configuration;
        }
        Ok(())
    });
    always(registry, Play, Clientbound, "START_CONFIGURATION", move |_, context| {
        context.connection.server_state = Configuration;
        rules.map_or(Ok(()), |it| crate::rewriter::entity::clear(it, context))?;
        context.clear_entities();
        context.world().client_entity = None;
        rules.and_then(|it| it.after_reset()).map_or(Ok(()), |after| after(context))
    });
    always(registry, Configuration, Serverbound, "FINISH_CONFIGURATION", |_, context| {
        if context.connection.server_state == Play {
            context.connection.client_state = Play;
        }
        Ok(())
    });
    always(registry, Configuration, Clientbound, "FINISH_CONFIGURATION", move |_, context| {
        if let (Some(rules), Some(registry_data)) = (rules.filter(|it| it.has_registries()), registry_data) {
            registry::send_missing(rules, context, registry_data)?;
        }
        context.connection.server_state = Play;
        Ok(())
    });
}

/// A handler that every step has
fn always<F>(registry: &mut Registry, state: State, direction: Direction, name: &'static str, handler: F)
where
    F: Fn(&mut Wrapper<'_>, &mut Context<'_>) -> Result<(), Error> + Send + Sync + 'static,
{
    if let Some(packet) = registry.find(name, state, direction) {
        registry.register(packet, handler);
    }
}
