use crate::types::VarInt;
use crate::{Direction, Error, Input, Route, State, Wrapper};
use std::sync::Arc;

/// A player's connection to a server of another version.
///
/// It sits on the side of the client, between the client and a server that knows nothing of it. That is how ViaProxy uses
/// ViaVersion, `UserConnection.isClientSide()`.
// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/connection/UserConnectionImpl.java
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/connection/ProtocolInfoImpl.java
pub struct Connection {
    route: Arc<Route>,
    /// What the client sends in, and the server
    pub(crate) client_state: State,
    pub(crate) server_state: State,
    /// Since the handshake all steps take part, not only the one that reads the handshake
    pub(crate) established: bool,
    /// Without it packets pass as they are
    pub(crate) active: bool,
    pub(crate) uuid: Option<u128>,
    pub(crate) username: Option<String>,
    pub(crate) compression_enabled: bool,
    output: Vec<Output>,
    /// Where the next changed packet is written
    spare: Vec<u8>,
    /// Asks each step for each packet, as Java does
    plain: bool,
}

/// A packet that a step sends in addition: its id and its body
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Output {
    ToClient(Vec<u8>),
    ToServer(Vec<u8>),
}

/// What became of a packet
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Send it on, it may have changed
    Pass,
    /// Don't send it
    Cancel,
}

impl Connection {
    pub fn new(route: Arc<Route>) -> Self {
        Self {
            route,
            client_state: State::Handshake,
            server_state: State::Handshake,
            established: false,
            active: true,
            uuid: None,
            username: None,
            compression_enabled: false,
            output: Vec::new(),
            spare: Vec::new(),
            plain: false,
        }
    }

    /// The same without folded steps, to compare both
    #[doc(hidden)]
    pub fn plain(route: Arc<Route>) -> Self {
        Self { plain: true, ..Self::new(route) }
    }

    pub fn route(&self) -> &Route {
        &self.route
    }

    /// The state of the packets that come from this side
    pub fn state(&self, direction: Direction) -> State {
        match direction {
            Direction::Clientbound => self.server_state,
            Direction::Serverbound => self.client_state,
        }
    }

    /// Translates a packet of the server: its id and its body, without length and compression.
    ///
    /// Packets in `output` have to be sent before this one. After an error the connection has to be closed, as the steps may
    /// have different ideas of it now.
    pub fn clientbound(&mut self, packet: &mut Vec<u8>, output: &mut Vec<Output>) -> Result<Verdict, Error> {
        self.translate(Direction::Clientbound, packet, output)
    }

    /// Translates a packet of the client, in the same way
    pub fn serverbound(&mut self, packet: &mut Vec<u8>, output: &mut Vec<Output>) -> Result<Verdict, Error> {
        self.translate(Direction::Serverbound, packet, output)
    }

    fn translate(&mut self, direction: Direction, packet: &mut Vec<u8>, output: &mut Vec<Output>) -> Result<Verdict, Error> {
        if !self.active || packet.is_empty() {
            return Ok(Verdict::Pass);
        }
        let mut changed = std::mem::take(&mut self.spare);
        let result = self.transform(direction, packet, &mut changed);
        output.append(&mut self.output);
        if let Ok(Some(true)) = result {
            std::mem::swap(packet, &mut changed);
        }
        changed.clear();
        self.spare = changed;
        Ok(if result?.is_some() { Verdict::Pass } else { Verdict::Cancel })
    }

    /// Whether the packet has changed, `None` if it is cancelled
    fn transform(&mut self, direction: Direction, packet: &[u8], changed: &mut Vec<u8>) -> Result<Option<bool>, Error> {
        let max_depth = match direction {
            Direction::Clientbound => Input::CLIENTBOUND_DEPTH,
            Direction::Serverbound => Input::SERVERBOUND_DEPTH,
        };
        let mut head = Input::new(packet, max_depth);
        let id = VarInt::get(&mut head)?;
        let mut wrapper = Wrapper::from_input(id, Input::new(head.rest(), max_depth));
        if !self.run(direction, self.state(direction), &mut wrapper, 0)? {
            return Ok(None);
        }
        if wrapper.id() == id && wrapper.is_untouched() {
            return Ok(Some(false));
        }
        changed.reserve(wrapper.input().remaining() + 16);
        wrapper.write_to(changed)?;
        Ok(Some(true))
    }

    /// Takes a packet through all base protocols and then through the steps from `start` on. `false` if it is cancelled.
    // Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocol/ProtocolPipelineImpl.java
    fn run(&mut self, direction: Direction, mut state: State, wrapper: &mut Wrapper<'_>, start: usize) -> Result<bool, Error> {
        let route = Arc::clone(&self.route);
        let base = if self.established { route.base() } else { 1 };
        for position in 0..base {
            if !self.visit(direction, &mut state, wrapper, position)? {
                return Ok(false);
            }
        }
        if !self.established {
            return Ok(true);
        }
        self.run_steps(direction, state, wrapper, start.max(base))
    }

    /// The steps after the base protocols
    fn run_steps(&mut self, direction: Direction, mut state: State, wrapper: &mut Wrapper<'_>, mut position: usize) -> Result<bool, Error> {
        let route = Arc::clone(&self.route);
        let end = route.base() + route.len();
        while position < end {
            if !self.plain {
                let (next, id) = route.next(direction, state, position, wrapper.id());
                if id != wrapper.id() {
                    wrapper.set_id(id);
                }
                position = next;
            }
            if position < end && !self.visit(direction, &mut state, wrapper, position)? {
                return Ok(false);
            }
            position += 1;
        }
        Ok(true)
    }

    /// `AbstractProtocol.transform` and what follows it for each step
    fn visit(&mut self, direction: Direction, state: &mut State, wrapper: &mut Wrapper<'_>, position: usize) -> Result<bool, Error> {
        let Some((step, built)) = self.route.at(direction, position) else { return Ok(true) };
        let id = wrapper.id();
        if let Some(mapping) = built.registry.mappings(direction).get(*state, id) {
            if let crate::MappedTo::Packet(packet_type) = mapping.to {
                wrapper.set_packet_type(packet_type);
            }
            for handler in &mapping.handlers {
                let mut context = Context { connection: self, step };
                handler(wrapper, &mut context).map_err(|it| it.in_step(built.name, *state, id))?;
            }
            if !mapping.handlers.is_empty() && wrapper.is_cancelled() {
                return Ok(false);
            }
        }
        wrapper.reset_reader();
        if let Some(packet_type) = wrapper.packet_type() {
            *state = packet_type.state;
        }
        Ok(true)
    }
}

/// What a handler has in addition to its packet
pub struct Context<'a> {
    pub(crate) connection: &'a mut Connection,
    /// The index of its step in the route
    step: usize,
}

impl Context<'_> {
    pub(crate) fn route(&self) -> &Route {
        &self.connection.route
    }

    /// Takes a packet of the handshake through all steps, which only now take part. `false` if one of them cancels it.
    pub(crate) fn establish(&mut self, wrapper: &mut Wrapper<'_>) -> Result<bool, Error> {
        self.connection.established = true;
        wrapper.reset_reader();
        let mut state = State::Handshake;
        for position in 1..self.route().base() {
            if !self.connection.visit(Direction::Serverbound, &mut state, wrapper, position)? {
                return Ok(false);
            }
        }
        self.connection.run_steps(Direction::Serverbound, state, wrapper, self.connection.route.base())
    }

    /// Sends another packet to the client, through the steps that come after this one. It arrives before the packet that is
    /// handled right now.
    #[allow(dead_code)] // The step from 26.3 to 26.4 is the first that needs it
    pub(crate) fn send(&mut self, wrapper: Wrapper<'_>) -> Result<(), Error> {
        self.send_from(Direction::Clientbound, wrapper).map(|packet| {
            self.connection.output.extend(packet.map(Output::ToClient));
        })
    }

    /// Sends another packet to the server
    #[allow(dead_code)]
    pub(crate) fn send_to_server(&mut self, wrapper: Wrapper<'_>) -> Result<(), Error> {
        self.send_from(Direction::Serverbound, wrapper).map(|packet| {
            self.connection.output.extend(packet.map(Output::ToServer));
        })
    }

    fn send_from(&mut self, direction: Direction, mut wrapper: Wrapper<'_>) -> Result<Option<Vec<u8>>, Error> {
        if wrapper.is_cancelled() {
            return Ok(None);
        }
        wrapper.reset_reader();
        let state = wrapper.packet_type().map_or(self.connection.state(direction), |it| it.state);
        let start = self.route().turn(direction, self.step).map_or(0, |it| it + 1);
        if !self.connection.run(direction, state, &mut wrapper, start)? {
            return Ok(None);
        }
        let mut packet = Vec::new();
        wrapper.write_to(&mut packet)?;
        Ok(Some(packet))
    }
}
