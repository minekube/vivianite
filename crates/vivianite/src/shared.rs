//! What many steps do in the same way, by ranges of the server's version

use crate::packet::{Direction, State};
use crate::protocol::Registry;
use crate::{PacketType, ProtocolVersion};

/// From the first version on, before the second one
struct Group {
    min: ProtocolVersion,
    max: Option<ProtocolVersion>,
    register: fn(&mut Shared<'_>),
}

// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocol/shared_registration/VersionedTemplateGroup.java
static GROUPS: &[Group] = &[Group { min: ProtocolVersion::V1_20_2, max: None, register: register_configuration_state_switching }];

/// Applies all groups whose range has the version of the server, sorted by the beginning of the range
// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocol/shared_registration/SharedRegistrations.java
pub(crate) fn apply(registry: &mut Registry) {
    let Some((client, server)) = registry.versions else { return };
    for group in GROUPS.iter().filter(|it| it.min <= server && it.max.is_none_or(|max| server < max)) {
        (group.register)(&mut Shared { registry, min: group.min, lower: client.min(server) });
    }
}

// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocol/shared_registration/RegistrationContext.java
struct Shared<'a> {
    registry: &'a mut Registry,
    min: ProtocolVersion,
    /// The older one of the two versions
    lower: ProtocolVersion,
}

impl Shared<'_> {
    /// Only if both versions have the packet, which came with the beginning of the range. `PacketBound.ADDED_AT_MIN`
    fn added_at_min(&mut self, name: &'static str, state: State, direction: Direction, register: impl FnOnce(&mut Registry, PacketType)) {
        if self.lower < self.min {
            return;
        }
        if let Some(packet) = self.registry.find(name, state, direction) {
            register(self.registry, packet);
        }
    }
}

// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocol/shared_registration/def/base/ConfigurationRegistrations.java
fn register_configuration_state_switching(shared: &mut Shared<'_>) {
    use Direction::{Clientbound, Serverbound};
    use State::{Configuration, Play};
    shared.added_at_min("CONFIGURATION_ACKNOWLEDGED", Play, Serverbound, |registry, packet| {
        registry.register(packet, |_, context| {
            context.connection.client_state = Configuration;
            Ok(())
        });
    });
    shared.added_at_min("START_CONFIGURATION", Play, Clientbound, |registry, packet| {
        registry.register(packet, |_, context| {
            context.connection.server_state = Configuration;
            Ok(())
        });
    });
    shared.added_at_min("FINISH_CONFIGURATION", Configuration, Serverbound, |registry, packet| {
        registry.register(packet, |_, context| {
            context.connection.client_state = Play;
            Ok(())
        });
    });
    shared.added_at_min("FINISH_CONFIGURATION", Configuration, Clientbound, |registry, packet| {
        registry.register(packet, |_, context| {
            context.connection.server_state = Play;
            Ok(())
        });
    });
}
