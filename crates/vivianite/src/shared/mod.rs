//! What many steps do in the same way, by ranges of the server's version

mod packets;

use crate::packet::{Direction, State};
use crate::protocol::Registry;
use crate::rewriter::Rules;
use crate::{Context, Error, PacketType, ProtocolVersion, Wrapper};

/// From the first version on, before the second one
struct Group {
    min: ProtocolVersion,
    max: Option<ProtocolVersion>,
    register: fn(&mut Shared<'_>),
}

/// Applies all groups whose range has the version of the server, sorted by the beginning of the range
// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocol/shared_registration/SharedRegistrations.java
pub(crate) fn apply(registry: &mut Registry) {
    let Some((client, server)) = registry.versions else { return };
    for group in packets::GROUPS.iter().filter(|it| it.min <= server && it.max.is_none_or(|max| server < max)) {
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

type Register = fn(&mut Registry, Rules, PacketType);

impl Shared<'_> {
    /// Whether both versions have what came with the beginning of the range. `PacketBound.ADDED_AT_MIN`
    fn has_added(&self) -> bool {
        self.lower >= self.min
    }

    fn find(&mut self, state: State, direction: Direction, name: &'static str) -> Option<PacketType> {
        self.registry.find(name, state, direction)
    }

    /// A handler that every step has
    fn always<F>(&mut self, state: State, direction: Direction, name: &'static str, handler: F)
    where
        F: Fn(&mut Wrapper<'_>, &mut Context<'_>) -> Result<(), Error> + Send + Sync + 'static,
    {
        if let Some(packet) = self.find(state, direction, name) {
            self.registry.register(packet, handler);
        }
    }

    /// Handlers of packets from the server for steps that change something
    fn clientbound(&mut self, state: State, all: &[(&'static str, Register)]) {
        self.register(state, Direction::Clientbound, all);
    }

    fn register(&mut self, state: State, direction: Direction, all: &[(&'static str, Register)]) {
        let Some(rules) = self.registry.rules else { return };
        for (name, register) in all {
            if let Some(packet) = self.find(state, direction, name) {
                register(self.registry, rules, packet);
            }
        }
    }

    fn not_ported(&mut self, state: State, direction: Direction, names: &[&'static str], what: &'static str) {
        if self.registry.rules.is_none() {
            return;
        }
        for name in names {
            if let Some(packet) = self.find(state, direction, name) {
                self.registry.not_ported(packet, what);
            }
        }
    }
}
