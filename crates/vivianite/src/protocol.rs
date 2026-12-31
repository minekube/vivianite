use crate::data::EntityTypes;
use crate::rewriter::Rules;
use crate::{Context, Direction, Error, ErrorKind, PacketSet, PacketType, ProtocolVersion, State, Wrapper};
use std::sync::Arc;

/// What a step does with a packet
pub(crate) type Start = fn(&mut Context<'_>) -> Result<(), Error>;
pub(crate) type Handler = Arc<dyn Fn(&mut Wrapper<'_>, &mut Context<'_>) -> Result<(), Error> + Send + Sync>;

/// `Protocol.transform` of a step that doesn't leave it as it is. It is asked for each packet before its handlers.
pub(crate) type Transform = fn(&mut Wrapper<'_>, &mut Context<'_>, Direction, State) -> Result<Turn, Error>;

/// What becomes of a packet that a step has looked at
pub(crate) enum Turn {
    /// `super.transform`: the handlers run that the packet has in this state
    Handle(State),
    /// It goes on to the next step
    Pass,
    Cancel,
}

/// A step between two versions, with its own handlers and what it changes about the shared ones
// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/protocol/Protocol.java
pub trait Protocol: Send + Sync {
    /// The name of the class in Java
    fn name(&self) -> &'static str;

    fn packets(&self) -> &'static PacketSets;

    /// What the shared handlers need to know, `None` if the step changes nothing that they care for
    #[doc(hidden)]
    #[allow(private_interfaces)]
    fn rewriters(&self) -> Option<Rules> {
        None
    }

    /// The entities of the server
    #[doc(hidden)]
    fn entity_types(&self) -> Option<&'static EntityTypes> {
        self.rewriters().map(|it| it.entity_types())
    }

    #[doc(hidden)]
    #[allow(private_interfaces)]
    fn register(&self, registry: &mut Registry);
}

/// The kinds of packets on both sides of a step
#[derive(Debug)]
pub struct PacketSets {
    /// As the server sends them
    pub clientbound_from: &'static [&'static PacketSet],
    pub clientbound_to: &'static [&'static PacketSet],
    /// As the client sends them
    pub serverbound_from: &'static [&'static PacketSet],
    pub serverbound_to: &'static [&'static PacketSet],
}

impl PacketSets {
    /// Before and after the step
    fn of(&self, direction: Direction) -> (&'static [&'static PacketSet], &'static [&'static PacketSet]) {
        match direction {
            Direction::Clientbound => (self.clientbound_from, self.clientbound_to),
            Direction::Serverbound => (self.serverbound_from, self.serverbound_to),
        }
    }
}

/// What becomes of a kind of packet
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MappedTo {
    /// It has no counterpart. A handler cancels it or makes another one of it.
    Nothing,
    Packet(PacketType),
    /// Its id stays, and nobody says which packet it is from there on, `PacketIdMapping`
    Same,
}

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/protocol/packet/mapping/PacketMapping.java
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/protocol/packet/mapping/PacketTypeMapping.java
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/protocol/packet/mapping/PacketIdMapping.java
#[derive(Clone)]
pub(crate) struct Mapping {
    pub(crate) to: MappedTo,
    pub(crate) handlers: Vec<Handler>,
}

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/protocol/packet/mapping/PacketMappings.java
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/protocol/packet/mapping/PacketArrayMappings.java
#[derive(Default)]
pub(crate) struct Mappings([Vec<Option<Mapping>>; State::ALL.len()]);

impl Mappings {
    pub(crate) fn get(&self, state: State, id: i32) -> Option<&Mapping> {
        self.0.get(state as usize)?.get(usize::try_from(id).ok()?)?.as_ref()
    }

    fn place(&mut self, state: State, id: u8) -> Option<&mut Option<Mapping>> {
        let packets = self.0.get_mut(state as usize)?;
        let id = usize::from(id);
        if packets.len() <= id {
            packets.resize(id + 1, None);
        }
        packets.get_mut(id)
    }

    /// The number of ids in a state that can have a mapping
    pub(crate) fn len(&self, state: State) -> usize {
        self.0.get(state as usize).map_or(0, Vec::len)
    }
}

/// Collects the handlers of a step. A mistake in a registration is not found by a user but by the test that builds all steps.
// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/api/protocol/AbstractProtocol.java
pub(crate) struct Registry {
    packets: &'static PacketSets,
    /// Of the client and the server, base protocols have none
    pub(crate) versions: Option<(ProtocolVersion, ProtocolVersion)>,
    pub(crate) rules: Option<Rules>,
    pub(crate) entity_types: Option<&'static EntityTypes>,
    /// `Protocol.init`: what a step does once for each connection, before its first packet
    pub(crate) start: Option<Start>,
    pub(crate) transform: Option<Transform>,
    clientbound: Mappings,
    serverbound: Mappings,
    pub(crate) problems: Vec<String>,
}

impl Registry {
    /// `AbstractProtocol.initialize`
    pub(crate) fn build(protocol: &dyn Protocol, versions: Option<(ProtocolVersion, ProtocolVersion)>) -> Self {
        let mut registry = Self {
            packets: protocol.packets(),
            versions,
            rules: protocol.rewriters(),
            entity_types: protocol.entity_types(),
            start: None,
            transform: None,
            clientbound: Mappings::default(),
            serverbound: Mappings::default(),
            problems: Vec::new(),
        };
        protocol.register(&mut registry);
        registry.register_id_changes(Direction::Clientbound);
        registry.register_id_changes(Direction::Serverbound);
        registry
    }

    /// Takes what Java registers for a step that isn't finished, a line of the oracle for each packet. Numbers change as they do there, and
    /// what Java reads and nothing here does is an error.
    pub(crate) fn outline(&mut self, step: &'static str, handlers: &str) {
        self.problems.clear();
        for line in handlers.lines() {
            let columns: Vec<_> = line.split(' ').collect();
            let &[name, direction, state, id, to, what] = columns.as_slice() else { continue };
            let state = State::ALL.into_iter().find(|it| format!("{it:?}").eq_ignore_ascii_case(state));
            let (Some(state), Ok(id), true) = (state, id.parse(), name == step) else { continue };
            let direction = if direction == "to-client" { Direction::Clientbound } else { Direction::Serverbound };
            let to = to.parse().ok().map(|id| PacketType { name: "OUTLINE", id, state, direction });
            let place = PacketType { name: "OUTLINE", id, state, direction };
            let known = self.mappings(direction).get(state, id.into());
            if known.is_some_and(|it| !it.handlers.is_empty()) {
                if what != "read" {
                    self.problems.push(format!("Java doesn't read {line}"));
                }
                continue;
            }
            let not_ported: Handler = Arc::new(move |_, _| Err(ErrorKind::NotPorted(step).into()));
            let handlers = if what == "read" { vec![not_ported] } else { Vec::new() };
            if let Some(place) = self.place(place) {
                *place = Some(Mapping { to: to.map_or(MappedTo::Nothing, MappedTo::Packet), handlers });
            }
        }
    }

    pub(crate) fn mappings(&self, direction: Direction) -> &Mappings {
        match direction {
            Direction::Clientbound => &self.clientbound,
            Direction::Serverbound => &self.serverbound,
        }
    }

    fn place(&mut self, packet: PacketType) -> Option<&mut Option<Mapping>> {
        match packet.direction {
            Direction::Clientbound => self.clientbound.place(packet.state, packet.id),
            Direction::Serverbound => self.serverbound.place(packet.state, packet.id),
        }
    }

    /// Finds the packet with this name before the step. The shared registrations name packets of older versions.
    pub(crate) fn find(&mut self, name: &'static str, state: State, direction: Direction) -> Option<PacketType> {
        let found = by_name(self.packets.of(direction).0, state, name);
        if found.is_none() {
            self.problems.push(format!("There is no packet {name} in {state:?}"));
        }
        found
    }

    /// Finds the packet with this name that the client gets
    pub(crate) fn mapped(&self, name: &str, state: State) -> Option<PacketType> {
        by_name(self.packets.clientbound_to, state, name)
    }

    /// `registerClientbound` and `registerServerbound`
    pub(crate) fn register<F>(&mut self, packet: PacketType, handler: F)
    where
        F: Fn(&mut Wrapper<'_>, &mut Context<'_>) -> Result<(), Error> + Send + Sync + 'static,
    {
        match by_name(self.packets.of(packet.direction).1, packet.state, packet.name) {
            Some(to) => self.add(packet, MappedTo::Packet(to), vec![Arc::new(handler)]),
            None => self.problems.push(format!("{} has no counterpart of the same name", packet.name)),
        }
    }

    /// Makes another kind of packet of it
    pub(crate) fn register_to<F>(&mut self, packet: PacketType, to: PacketType, handler: F)
    where
        F: Fn(&mut Wrapper<'_>, &mut Context<'_>) -> Result<(), Error> + Send + Sync + 'static,
    {
        self.add(packet, MappedTo::Packet(to), vec![Arc::new(handler)]);
    }

    /// Makes another kind of packet of it without a look at what it holds
    pub(crate) fn rename(&mut self, packet: PacketType, to: PacketType) {
        self.add(packet, MappedTo::Packet(to), Vec::new());
    }

    /// The registrations with a state, whose packets are the same on both sides
    pub(crate) fn register_same<F>(&mut self, packet: PacketType, handler: F)
    where
        F: Fn(&mut Wrapper<'_>, &mut Context<'_>) -> Result<(), Error> + Send + Sync + 'static,
    {
        self.put(packet, MappedTo::Same, vec![Arc::new(handler)]);
    }

    /// The step isn't whole without something that isn't ported
    pub(crate) fn refuse(&mut self, what: &str) {
        self.problems.push(format!("Not ported: {what}"));
    }

    /// `cancelClientbound` and `cancelServerbound`
    pub(crate) fn cancel(&mut self, packet: PacketType) {
        let cancel = |wrapper: &mut Wrapper<'_>, _: &mut Context<'_>| {
            wrapper.cancel();
            Ok(())
        };
        self.add(packet, MappedTo::Nothing, vec![Arc::new(cancel)]);
    }

    /// The same for one that Java only knows by its number, which it keeps
    pub(crate) fn cancel_number(&mut self, packet: PacketType) {
        let cancel = |wrapper: &mut Wrapper<'_>, _: &mut Context<'_>| {
            wrapper.cancel();
            Ok(())
        };
        self.add(packet, MappedTo::Same, vec![Arc::new(cancel)]);
    }

    /// Registers a packet that becomes nothing: its handler cancels it
    pub(crate) fn register_nothing<F>(&mut self, packet: PacketType, handler: F)
    where
        F: Fn(&mut Wrapper<'_>, &mut Context<'_>) -> Result<(), Error> + Send + Sync + 'static,
    {
        self.add(packet, MappedTo::Nothing, vec![Arc::new(handler)]);
    }

    /// Adds a handler that runs after those that are there, even if they have cancelled the packet
    pub(crate) fn append<F>(&mut self, packet: PacketType, handler: F)
    where
        F: Fn(&mut Wrapper<'_>, &mut Context<'_>) -> Result<(), Error> + Send + Sync + 'static,
    {
        match self.place(packet) {
            Some(Some(mapping)) => mapping.handlers.push(Arc::new(handler)),
            _ => self.register(packet, handler),
        }
    }

    /// Puts a handler in the place of those that a shared registration has added
    pub(crate) fn replace<F>(&mut self, packet: PacketType, handler: F)
    where
        F: Fn(&mut Wrapper<'_>, &mut Context<'_>) -> Result<(), Error> + Send + Sync + 'static,
    {
        match self.place(packet) {
            Some(Some(mapping)) => mapping.handlers = vec![Arc::new(handler)],
            _ => self.problems.push(format!("{} has no handler to replace", packet.name)),
        }
    }

    fn add(&mut self, packet: PacketType, to: MappedTo, handlers: Vec<Handler>) {
        // The steps next to 1.20 have packets of the configuration without saying which ones there are
        let known = |sets: &[&PacketSet], it: PacketType| {
            sets.iter().all(|set| set.state != it.state)
                || sets.iter().any(|set| set.state == it.state && set.types.get(usize::from(it.id)) == Some(&it))
        };
        let (from, after) = self.packets.of(packet.direction);
        if !known(from, packet) || matches!(to, MappedTo::Packet(it) if !known(after, it)) {
            self.problems.push(format!("{} is taken from the wrong version", packet.name));
        }
        self.put(packet, to, handlers);
    }

    fn put(&mut self, packet: PacketType, to: MappedTo, handlers: Vec<Handler>) {
        let Some(place) = self.place(packet) else { return };
        let is_new = place.is_none();
        *place = Some(Mapping { to, handlers });
        if !is_new {
            self.problems.push(format!("{} is already registered", packet.name));
        }
    }

    /// Packets of the same name have other ids after the step
    fn register_id_changes(&mut self, direction: Direction) {
        let (from, to) = self.packets.of(direction);
        for packet in from.iter().flat_map(|set| set.types).copied() {
            let is_registered = self.mappings(direction).get(packet.state, packet.id.into()).is_some();
            if is_registered || !to.iter().any(|it| it.state == packet.state) {
                continue;
            }
            match by_name(to, packet.state, packet.name) {
                Some(after) if after.id != packet.id => self.add(packet, MappedTo::Packet(after), Vec::new()),
                Some(_) => {}
                None => self.problems.push(format!("{} has no counterpart and no handler", packet.name)),
            }
        }
    }
}

fn by_name(sets: &[&PacketSet], state: State, name: &str) -> Option<PacketType> {
    sets.iter().filter(|it| it.state == state).find_map(|it| it.by_name(name))
}
