use crate::data::EntityType;
use crate::path::{STEPS, Step};
use crate::protocol::{MappedTo, PacketSets, Protocol, Registry};
use crate::protocols::base;
use crate::rewriter::Rules;
use crate::{Direction, Error, ErrorKind, PacketType, ProtocolVersion, State, find_path};
use std::sync::OnceLock;

/// A step with its handlers. Each is built once per process, when it is needed for the first time.
pub(crate) struct Built {
    pub(crate) name: &'static str,
    pub(crate) registry: Registry,
}

impl Built {
    pub(crate) fn new(protocol: &dyn Protocol) -> Self {
        Self { name: protocol.name(), registry: Registry::build(protocol) }
    }

    fn of(step: &Step) -> Result<&'static Self, Error> {
        static BUILT: [OnceLock<Built>; 102] = [const { OnceLock::new() }; 102];
        let not_ported = ErrorKind::NotPorted(step.name);
        let place = STEPS.iter().position(|it| it.name == step.name).and_then(|it| BUILT.get(it));
        let (Some(place), Some(protocol)) = (place, step.protocol()) else { return Err(not_ported.into()) };
        Ok(place.get_or_init(|| Self::new(protocol)))
    }
}

/// A step that nobody has begun
struct Unported;

impl Protocol for Unported {
    fn name(&self) -> &'static str {
        "Unported"
    }

    fn packets(&self) -> &'static PacketSets {
        &PacketSets { clientbound_from: &[], clientbound_to: &[], serverbound_from: &[], serverbound_to: &[] }
    }

    #[allow(private_interfaces)]
    fn register(&self, _: &mut Registry) {}
}

/// What a server can choose, with the defaults of upstream
// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/configuration/AbstractViaConfig.java
#[derive(Debug, Clone, Default)]
pub struct Settings {
    /// Makes the borders of biomes for clients since 26.4 as those of 26.3 made them, instead of straight ones. Needs more time
    /// for each chunk.
    pub emulate_26_3_biome_zoom: bool,
    /// Reads the items in clicks of clients from 1.20.5 to 1.21.4. Otherwise they are thrown away unread, as they can cost much, and
    /// the server sends the whole container again. The other way round than `ignore-1_20_5-1_21_4-click-items`.
    pub reads_1_20_5_click_items: bool,
    /// Clients since 1.20.5 on older servers see stacks that are larger than their items allow
    pub handle_invalid_item_count: bool,
    /// Items inside of others keep their original for clients since 1.20.5 on older servers, as those outside do
    pub backup_nested_items: bool,
    /// A server before 1.9 is told of a block with the sword by the main hand, without the delay of the shield
    pub no_delay_shield_blocking: bool,
    /// Clients before 1.13 look where a server tells them to
    pub fix_1_13_face_player: bool,
    /// Clients before 1.17 answer pings of the server as if they were about their inventory, instead of us at once
    pub handle_pings_as_inv_acknowledgements: bool,
    /// Clients of 1.7 are in survival instead of adventure
    pub replace_adventure: bool,
    /// Clients before 1.9 see something similar in place of particles that they don't know, instead of nothing
    pub replace_particles: bool,
    /// Clients since 1.20.5 stay on an older server that sends something broken
    pub lenient_1_20_5_errors: bool,
}

impl Settings {
    /// What ViaProxy sets, and with it vialite. Not its delay for the suggestions of commands: with that Via 5.13.2 never asks the server for them.
    // Partly from: ViaProxy/src/main/java/net/raphimc/viaproxy/protocoltranslator/ProtocolTranslator.java
    pub const VIA_PROXY: Self = Self {
        emulate_26_3_biome_zoom: false,
        reads_1_20_5_click_items: true,
        handle_invalid_item_count: true,
        backup_nested_items: true,
        no_delay_shield_blocking: true,
        fix_1_13_face_player: true,
        handle_pings_as_inv_acknowledgements: true,
        replace_adventure: true,
        replace_particles: true,
        lenient_1_20_5_errors: true,
    };
}

/// Everything between two versions that is the same for all connections
pub struct Route {
    settings: Settings,
    client: ProtocolVersion,
    server: ProtocolVersion,
    /// The base protocols, then the steps from the client to the server
    steps: Vec<&'static Built>,
    base: usize,
    clientbound: Folded,
    serverbound: Folded,
}

impl std::fmt::Debug for Route {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.steps.iter().map(|it| it.name)).finish()
    }
}

impl Route {
    /// Which step has this name
    pub(crate) fn place_of(&self, name: &str) -> Option<usize> {
        self.steps.iter().position(|it| it.name == name)
    }

    /// Fails if there is no way, or if a step of it is not ported yet
    pub fn new(client: ProtocolVersion, server: ProtocolVersion) -> Result<Self, Error> {
        Self::with_settings(client, server, Settings::default())
    }

    pub fn with_settings(client: ProtocolVersion, server: ProtocolVersion, settings: Settings) -> Result<Self, Error> {
        Self::of(client, server, settings, Built::of)
    }

    /// Also takes steps that nobody has ported, to test the others within a chain. What Java registers for each step, as the oracle writes it
    /// down, says which numbers change and what is missing. That is an error only when a packet needs it. Never freed.
    #[doc(hidden)]
    pub fn outline(client: ProtocolVersion, server: ProtocolVersion, handlers: &str) -> Result<Self, Error> {
        Self::of(client, server, Settings::default(), |step| {
            if step.protocol().is_some() {
                return Built::of(step);
            }
            let mut registry = Registry::build(&Unported);
            registry.outline(step.name, handlers);
            Ok(Box::leak(Box::new(Built { name: step.name, registry })))
        })
    }

    fn of(
        client: ProtocolVersion,
        server: ProtocolVersion,
        settings: Settings,
        build: impl Fn(&Step) -> Result<&'static Built, Error>,
    ) -> Result<Self, Error> {
        let path = find_path(client, server).ok_or(ErrorKind::NoPath)?;
        let mut steps = base::protocols(server);
        let base = steps.len();
        for step in &path {
            steps.push(build(step)?);
        }
        let own = steps.get(base..).unwrap_or_default();
        let clientbound = Folded::new(&own.iter().rev().copied().collect::<Vec<_>>(), Direction::Clientbound);
        let serverbound = Folded::new(own, Direction::Serverbound);
        Ok(Self { settings, client, server, base, clientbound, serverbound, steps })
    }

    pub fn client(&self) -> ProtocolVersion {
        self.client
    }

    pub fn server(&self) -> ProtocolVersion {
        self.server
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// How many steps a packet goes through, without the base protocols
    pub fn len(&self) -> usize {
        self.steps.len() - self.base
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub(crate) fn base(&self) -> usize {
        self.base
    }

    /// The step at a position on the way of a packet. The base protocols are first in both directions.
    pub(crate) fn at(&self, direction: Direction, position: usize) -> Option<(usize, &'static Built)> {
        let index = self.turn(direction, position)?;
        self.steps.get(index).map(|it| (index, *it))
    }

    /// From an index in `steps` to the position in a direction, and back
    pub(crate) fn turn(&self, direction: Direction, index: usize) -> Option<usize> {
        match direction {
            Direction::Clientbound if index >= self.base => (self.steps.len() + self.base).checked_sub(index + 1),
            _ => Some(index),
        }
    }

    /// From `position` on, the next position with a handler for the packet, and the id that it has there. After the last step the
    /// position is the end.
    pub(crate) fn next(&self, direction: Direction, state: State, position: usize, id: i32) -> (usize, i32) {
        let folded = match direction {
            Direction::Clientbound => &self.clientbound,
            Direction::Serverbound => &self.serverbound,
        };
        let (step, id) = folded.next(state, position.saturating_sub(self.base), id);
        (self.base + step, id)
    }

    /// The entities of a step, by its name and theirs in Java
    pub(crate) fn entity_type(&self, step: &str, name: &str) -> Option<(usize, EntityType)> {
        let index = self.steps.iter().position(|it| it.name == step)?;
        self.steps.get(index)?.registry.entity_types?.named(name).map(|it| (index, it))
    }

    /// What the client calls a packet that it gets, `None` without a step
    pub(crate) fn packet_to_client(&self, state: State, name: &str) -> Option<PacketType> {
        let sets = self.steps.get(self.base)?.registry.clientbound_to();
        sets.iter().find(|it| it.state == state)?.by_name(name)
    }

    /// The rules of the steps from the client to the server
    pub(crate) fn rules(&self) -> impl Iterator<Item = Rules> {
        self.steps.iter().filter_map(|it| it.registry.rules)
    }

    /// Mistakes in the registrations of the steps
    #[doc(hidden)]
    pub fn problems(&self) -> impl Iterator<Item = (&'static str, &String)> {
        self.steps.iter().flat_map(|it| it.registry.problems.iter().map(|problem| (it.name, problem)))
    }

    /// What each step does with each packet, to compare it with Java
    #[doc(hidden)]
    pub fn mappings(&self) -> Vec<(&'static str, Direction, State, i32, MappedTo, bool)> {
        let mut all = Vec::new();
        for step in &self.steps {
            for direction in [Direction::Clientbound, Direction::Serverbound] {
                let mappings = step.registry.mappings(direction);
                for state in State::ALL {
                    for id in 0..mappings.len(state) as i32 {
                        if let Some(mapping) = mappings.get(state, id) {
                            all.push((step.name, direction, state, id, mapping.to, !mapping.handlers.is_empty()));
                        }
                    }
                }
            }
        }
        all
    }
}

/// For each step and each id, which step has the next handler and which id the packet has there. So the steps between are not
/// looked at: of 50 steps about 40 have no handler for a packet.
struct Folded {
    tables: [Vec<Next>; State::ALL.len()],
    /// How many steps there are
    len: usize,
    /// Those that want to see each packet
    curious: Vec<usize>,
}

#[derive(Clone, Copy)]
struct Next {
    step: u8,
    id: u8,
}

impl Folded {
    fn new(steps: &[&Built], direction: Direction) -> Self {
        let tables = State::ALL.map(|state| {
            let width = steps.iter().map(|it| it.registry.mappings(direction).len(state)).max().unwrap_or(0);
            let ids = || (0..width).map(|id| id as u8);
            // From the last step back to the first
            let mut rows = vec![ids().map(|id| Next { step: steps.len() as u8, id }).collect::<Vec<_>>()];
            for (index, step) in steps.iter().enumerate().rev() {
                let after = rows.last().cloned().unwrap_or_default();
                let is_curious = step.registry.transform.is_some();
                let row = ids().map(|id| {
                    if is_curious {
                        return Next { step: index as u8, id };
                    }
                    let mapping = step.registry.mappings(direction).get(state, id.into());
                    let new = match mapping {
                        Some(it) if !it.handlers.is_empty() => return Next { step: index as u8, id },
                        Some(crate::protocol::Mapping { to: MappedTo::Packet(to), .. }) => to.id,
                        _ => id,
                    };
                    after.get(usize::from(new)).copied().unwrap_or(Next { step: steps.len() as u8, id: new })
                });
                rows.push(row.collect());
            }
            rows.into_iter().rev().flatten().collect()
        });
        let curious = (0..steps.len()).filter(|it| steps.get(*it).is_some_and(|it| it.registry.transform.is_some())).collect();
        Self { tables, len: steps.len(), curious }
    }

    fn next(&self, state: State, step: usize, id: i32) -> (usize, i32) {
        self.known(state, step, id).unwrap_or_else(|| (self.curious.iter().copied().find(|it| *it >= step).unwrap_or(self.len), id))
    }

    /// `None` for an id that no step knows
    fn known(&self, state: State, step: usize, id: i32) -> Option<(usize, i32)> {
        let table = self.tables.get(state as usize)?;
        let width = table.len() / (self.len + 1);
        let id = usize::try_from(id).ok().filter(|&it| it < width)?;
        table.get(step * width + id).map(|it| (it.step.into(), it.id.into()))
    }
}
