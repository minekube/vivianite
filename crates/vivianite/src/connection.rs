use crate::data::EntityType;
use crate::item::hashed::OriginalItems;
use crate::json::{Json, Object};
use crate::packets::{clientbound_login, serverbound_login};
use crate::protocol::Turn;
use crate::rewriter::Rules;
use crate::state::{Entities, Registries, StepState, World};
use crate::types::{STRING, TRUSTED_TAG, Type as _, VarInt};
use crate::wrapper::Buffers;
use crate::{Direction, Error, ErrorKind, Input, MappedTo, ProtocolVersion, Route, State, Wrapper};
use std::sync::Arc;
use vivianite_nbt::Tag;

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
    /// What steps send after the packet that is handled right now, and whether they leave it as it is themselves
    later: Vec<(usize, Later)>,
    /// The step that waits for keys, and how it writes them
    key_exchange: Option<(usize, WriteKeys)>,
    /// The steps that wait for time to pass
    ticks: Vec<Task>,
    /// Where the next changed packet is written
    spare: Vec<u8>,
    buffers: Buffers,
    /// Asks each step for each packet, as Java does
    plain: bool,
    entities: Entities,
    pub(crate) original_items: OriginalItems,
    /// How many texts the one that is changed right now is in, each of them as JSON
    texts: u8,
    /// What the packet that is handled right now may still cost, see [Context::spend]
    left: usize,
    /// For each step, the base protocols too
    steps: Box<[StepState]>,
    random: Random,
    clock: Clock,
}

/// A connection doesn't keep the memory of a chunk for its next packet, most are far smaller
const KEPT_BYTES: usize = 4096;

/// Somebody can look at an item in a chest, on whose text an item is shown that has a text
const MAX_TEXTS: u8 = 8;

/// So many bytes can come out of one packet in addition to what stands in it. A client refuses a packet with more than 8 MiB, so no server that
/// somebody can play on reaches it with a single one.
const MAX_SPENT: usize = 8 << 20;

/// What a packet that a step sends in addition costs, without what is in it
pub(crate) const EXTRA_PACKET: usize = 256;

/// What a step does in each tick of the game
type Tick = fn(&mut Context<'_>) -> Result<(), Error>;

/// Whose step it is: ViaVersion, ViaBackwards or ViaRewind. In this order they start what they do in each tick, so it runs in this one
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Of {
    Version,
    Backwards,
    Rewind,
}

#[derive(Clone, Copy)]
struct Task {
    of: Of,
    /// The oldest one comes first
    step: usize,
    tick: Tick,
    /// It runs in the first of so many ticks
    period: i32,
    count: i32,
}

type WriteKeys = fn(&mut Wrapper<'_>, Vec<u8>, Vec<u8>);

/// Where a connection takes random numbers from, for sounds. They are no secrets.
pub type Random = Box<dyn FnMut() -> i64 + Send>;

/// What time it is, in milliseconds since 1970, for messages that say when they were written
pub type Clock = fn() -> i64;

/// A packet that a step sends in addition: its id and its body
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Output {
    ToClient(Vec<u8>),
    ToServer(Vec<u8>),
    /// From here on what comes from the server has other options, see [Options]
    ReadFromServer(Options),
    /// From here on what goes to the server has other options
    WriteToServer(Options),
    /// The server wants an encryption that the client doesn't know. Answer it with [Connection::answer_keys].
    ExchangeKeys(Box<KeyRequest>),
    /// A step ends the connection. The client should be told this reason, a text with the old colours, in the way of its version.
    Disconnect(String),
    /// The server sends the player to another server, which clients before 1.20.5 can't do on their own
    // Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_20_5to1_20_3/provider/TransferProvider.java
    // Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_20_5to1_20_3/provider/NoopTransferProvider.java
    Transfer {
        host: String,
        port: i32,
    },
}

/// What waits until the packet that is handled right now is through
enum Later {
    Send { wrapper: Wrapper<'static>, skips: bool },
    Run { task: fn(&mut Context<'_>, i32) -> Result<(), Error>, entity: i32 },
}

impl Output {
    fn of(direction: Direction, packet: Vec<u8>) -> Self {
        match direction {
            Direction::Clientbound => Self::ToClient(packet),
            Direction::Serverbound => Self::ToServer(packet),
        }
    }
}

/// What a server asks for that wants to encrypt the connection. The client can't answer it, as another version does it in another
/// way, so the owner of the connection has to: it makes the keys, joins the session server if the server wants that, answers, and
/// encrypts what goes to the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyRequest {
    /// Before 26.4, with RSA. The answer is the secret and then the challenge, both encrypted with the key of the server, and
    /// the encryption begins right after it.
    // Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v26_3to26_4/provider/LegacyKeyExchangeProvider.java
    Rsa { server_id: String, server_key: Vec<u8>, challenge: Vec<u8>, should_authenticate: bool },
    /// Since 26.4, with X25519. The answer is a public key and the 32 bytes that prove it, and the encryption begins with
    /// [Output::ReadFromServer] and [Output::WriteToServer].
    // Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v26_3to26_4/provider/KeyExchangeProvider.java
    X25519 { salt: i64, server_id: String, server_key: Vec<u8>, username: String, protocol: ProtocolVersion, should_authenticate: bool },
}

/// Encryption and compression, which since 26.4 begin when both sides have said so
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v26_3to26_4/provider/ConnectionOptionsProvider.java
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    pub bits: i8,
    /// For [Self::COMPRESSION], -1 if the server hasn't said it
    pub compression_threshold: i32,
}

impl Options {
    pub const ENCRYPTION: i8 = 1;
    pub const COMPRESSION: i8 = 2;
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
    pub fn new(route: Arc<Route>, random: Random, clock: Clock) -> Self {
        let steps = route.base() + route.len();
        Self {
            entities: Entities::new(steps),
            original_items: OriginalItems::default(),
            texts: 0,
            left: MAX_SPENT,
            steps: (0..steps).map(|_| StepState::default()).collect(),
            random,
            clock,
            route,
            client_state: State::Handshake,
            server_state: State::Handshake,
            established: false,
            active: true,
            uuid: None,
            username: None,
            compression_enabled: false,
            output: Vec::new(),
            later: Vec::new(),
            key_exchange: None,
            ticks: Vec::new(),
            spare: Vec::new(),
            buffers: Buffers::default(),
            plain: false,
        }
    }

    /// The same without folded steps, to compare both
    #[doc(hidden)]
    pub fn plain(route: Arc<Route>, random: Random, clock: Clock) -> Self {
        Self { plain: true, ..Self::new(route, random, clock) }
    }

    /// As if login and configuration were over, to test steps that can't do these yet
    #[doc(hidden)]
    pub fn play_at_once(&mut self) -> Result<(), Error> {
        self.start_steps()?;
        (self.client_state, self.server_state) = (State::Play, State::Play);
        Ok(())
    }

    /// From now on all steps take part, not only the first base protocol
    fn start_steps(&mut self) -> Result<(), Error> {
        self.established = true;
        let route = Arc::clone(&self.route);
        for position in 0..route.base() + route.len() {
            if let Some((step, built)) = route.at(Direction::Serverbound, position)
                && let Some(start) = built.registry.start
            {
                start(&mut Context { connection: self, step })?;
            }
        }
        Ok(())
    }

    /// Lets a step know an entity, by the names of both in Java
    #[doc(hidden)]
    pub fn track(&mut self, step: &str, entity: i32, of_type: &str) -> Result<(), Error> {
        let Some((step, of_type)) = self.route.entity_type(step, of_type) else { return Ok(()) };
        self.entities.add(step, entity, of_type)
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

    /// The answer to [Output::ExchangeKeys]: gives the packet for the server, through the steps after the one that has asked
    pub fn answer_keys(&mut self, key: Vec<u8>, proof: Vec<u8>, output: &mut Vec<Output>) -> Result<(), Error> {
        let (step, write) = self.key_exchange.take().ok_or(ErrorKind::Malformed("an answer that nobody waits for"))?;
        let mut wrapper = Wrapper::new(serverbound_login::ENCRYPTION_KEY);
        write(&mut wrapper, key, proof);
        let result = Context { connection: self, step }.send_to_server(wrapper);
        output.append(&mut self.output);
        result
    }

    /// The packet that ends the connection of the client with a reason, a text that can have the old colours. `None` where there is no
    /// such packet: in the handshake and the status, and if both sides have the same version, as then nothing here knows the packets.
    pub fn disconnect(&self, reason: &str) -> Option<Vec<u8>> {
        const LONGEST: usize = 1000;
        let reason: String = reason.chars().take(LONGEST).collect();
        let state = self.server_state;
        let mut packet = Vec::new();
        if state == State::Login {
            packet.push(clientbound_login::LOGIN_DISCONNECT.id);
        } else {
            packet.push(self.route.packet_to_client(state, "DISCONNECT")?.id);
        }
        if state != State::Login && self.route.client() >= ProtocolVersion::V1_20_3 {
            TRUSTED_TAG.write(&mut packet, &Some(Tag::String(reason.as_str().into()))).ok()?;
        } else {
            let mut text = Object::default();
            text.put("text", Json::Text(reason.as_str().into()));
            STRING.write(&mut packet, &Json::Object(text).to_text().to_utf8().into_owned()).ok()?;
        }
        Some(packet)
    }

    /// Whether [`Self::tick`] does anything right now
    pub fn has_ticks(&self) -> bool {
        self.active && !self.ticks.is_empty()
    }

    /// Has to be called once for each tick of the game, every 50 ms, as this library has no clock. It gives packets to send, and
    /// does nothing for most connections: only a dialog that waits for the server counts for a client that doesn't know dialogs, and
    /// servers since 1.21.2 want to know the keys of players.
    pub fn tick(&mut self, output: &mut Vec<Output>) -> Result<(), Error> {
        if self.ticks.is_empty() || !self.active {
            return Ok(());
        }
        self.left = MAX_SPENT;
        let mut now = Vec::new();
        for task in &mut self.ticks {
            if task.count == 0 {
                now.push(*task);
            }
            task.count = (task.count + 1) % task.period.max(1);
        }
        let result = now.into_iter().try_for_each(|it| (it.tick)(&mut Context { connection: self, step: it.step }));
        output.append(&mut self.output);
        result?;
        self.send_all_later(output)
    }

    /// They can have others behind them
    fn send_all_later(&mut self, output: &mut Vec<Output>) -> Result<(), Error> {
        while !self.later.is_empty() {
            for (step, later) in std::mem::take(&mut self.later) {
                let mut context = Context { connection: self, step };
                match later {
                    Later::Send { wrapper, skips } => {
                        let direction = wrapper.packet_type().map_or(Direction::Clientbound, |it| it.direction);
                        context.send_kept(direction, wrapper, skips)?;
                    }
                    Later::Run { task, entity } => task(&mut context, entity)?,
                }
                output.append(&mut self.output);
            }
        }
        Ok(())
    }

    fn translate(&mut self, direction: Direction, packet: &mut Vec<u8>, output: &mut Vec<Output>) -> Result<Verdict, Error> {
        if !self.active || packet.is_empty() {
            return Ok(Verdict::Pass);
        }
        self.left = MAX_SPENT;
        let mut changed = std::mem::take(&mut self.spare);
        let result = self.transform(direction, packet, &mut changed);
        output.append(&mut self.output);
        if let Ok(Some(true)) = result {
            std::mem::swap(packet, &mut changed);
        }
        changed.clear();
        if changed.capacity() <= KEPT_BYTES {
            self.spare = changed;
        }
        let passes = result?.is_some();
        if self.later.is_empty() {
            return Ok(if passes { Verdict::Pass } else { Verdict::Cancel });
        }
        // The packet itself has to be in front of them
        let before = output.len();
        if passes {
            let packet = std::mem::take(packet);
            output.push(Output::of(direction, packet));
        }
        self.send_all_later(output)?;
        // Nothing came of them on the way
        if passes
            && output.len() == before + 1
            && let Some(Output::ToClient(it) | Output::ToServer(it)) =
                output.pop_if(|it| matches!(it, Output::ToClient(_) | Output::ToServer(_)))
        {
            *packet = it;
            return Ok(Verdict::Pass);
        }
        Ok(Verdict::Cancel)
    }

    /// Whether the packet has changed, `None` if it is cancelled
    fn transform(&mut self, direction: Direction, packet: &[u8], changed: &mut Vec<u8>) -> Result<Option<bool>, Error> {
        let max_depth = match direction {
            Direction::Clientbound => Input::CLIENTBOUND_DEPTH,
            Direction::Serverbound => Input::SERVERBOUND_DEPTH,
        };
        let mut head = Input::new(packet, max_depth);
        let id = VarInt::get(&mut head)?;
        let mut wrapper = Wrapper::with_buffers(id, Input::new(head.rest(), max_depth), std::mem::take(&mut self.buffers));
        let passes = self.run(direction, self.state(direction), &mut wrapper, 0)?;
        let result = if !passes {
            self.send_followers(&mut wrapper)?;
            None
        } else if wrapper.has_followers() {
            // The owner would send the packet behind everything in `output`, so it stands there itself
            let mut packet = Vec::with_capacity(wrapper.input().remaining() + 16);
            wrapper.write_to(&mut packet)?;
            self.output.push(Output::of(direction, packet));
            self.send_followers(&mut wrapper)?;
            None
        } else if wrapper.id() == id && wrapper.is_untouched() {
            Some(false)
        } else {
            changed.reserve(wrapper.input().remaining() + 16);
            wrapper.write_to(changed)?;
            Some(true)
        };
        self.buffers = wrapper.into_buffers();
        Ok(result)
    }

    /// Sends what steps want to have right behind a packet, which was sent or cancelled. Each one only goes through later steps than the
    /// one that made it, so this ends.
    fn send_followers(&mut self, wrapper: &mut Wrapper<'_>) -> Result<(), Error> {
        for (step, follower) in wrapper.take_followers() {
            let direction = follower.packet_type().map_or(Direction::Clientbound, |it| it.direction);
            Context { connection: self, step }.send_kept(direction, follower, true)?;
        }
        Ok(())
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
        let turn = match built.registry.transform {
            Some(transform) => {
                let mut context = Context { connection: self, step };
                transform(wrapper, &mut context, direction, *state).map_err(|it| it.in_step(built.name, *state, id))?
            }
            None => Turn::Handle(*state),
        };
        let mapping = match turn {
            Turn::Handle(state) => built.registry.mappings(direction).get(state, id),
            Turn::Pass => None,
            Turn::Cancel => return Ok(false),
        };
        if let Some(mapping) = mapping {
            match mapping.to {
                MappedTo::Packet(packet_type) => wrapper.set_packet_type(packet_type),
                MappedTo::Same => {
                    wrapper.set_id(id);
                    wrapper.came_in(*state);
                }
                MappedTo::Nothing => {}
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
    pub(crate) step: usize,
}

impl Context<'_> {
    pub(crate) fn route(&self) -> &Route {
        &self.connection.route
    }

    /// Takes a packet of the handshake through all steps, which only now take part. `false` if one of them cancels it.
    pub(crate) fn establish(&mut self, wrapper: &mut Wrapper<'_>) -> Result<bool, Error> {
        self.connection.start_steps()?;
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
    pub(crate) fn send(&mut self, wrapper: Wrapper<'_>) -> Result<(), Error> {
        self.send_after(wrapper, true)
    }

    /// The same, but this step changes it too
    pub(crate) fn send_through(&mut self, wrapper: Wrapper<'_>) -> Result<(), Error> {
        self.send_after(wrapper, false)
    }

    fn send_after(&mut self, wrapper: Wrapper<'_>, skips: bool) -> Result<(), Error> {
        self.send_kept(Direction::Clientbound, wrapper, skips)
    }

    /// `UserConnection.disconnect`
    pub(crate) fn disconnect(&mut self, reason: &str) {
        self.output(Output::Disconnect(crate::java::with_colors(reason)));
    }

    pub(crate) fn transfer(&mut self, host: &str, port: i32) {
        self.output(Output::Transfer { host: host.to_owned(), port });
    }

    /// Sends another packet that arrives after the one that is handled right now, `scheduleSend` and `scheduleSendToServer`
    pub(crate) fn send_later(&mut self, wrapper: Wrapper<'static>) {
        self.connection.later.push((self.step, Later::Send { wrapper, skips: true }));
    }

    /// The same, but this step changes it too
    pub(crate) fn send_through_later(&mut self, wrapper: Wrapper<'static>) {
        self.connection.later.push((self.step, Later::Send { wrapper, skips: false }));
    }

    /// `eventLoop().execute`: what is done for an entity when all packets before it are sent
    pub(crate) fn run_later(&mut self, entity: i32, task: fn(&mut Context<'_>, i32) -> Result<(), Error>) {
        self.connection.later.push((self.step, Later::Run { task, entity }));
    }

    /// Sends another packet to the server
    pub(crate) fn send_to_server(&mut self, wrapper: Wrapper<'_>) -> Result<(), Error> {
        self.send_kept(Direction::Serverbound, wrapper, true)
    }

    /// Sends a packet, one that has waited too. If this step hasn't seen it yet, it does now.
    pub(crate) fn send_kept(&mut self, direction: Direction, mut wrapper: Wrapper<'_>, skips: bool) -> Result<(), Error> {
        if wrapper.is_cancelled() {
            return Ok(());
        }
        wrapper.reset_reader();
        let state = wrapper.state().unwrap_or(self.connection.state(direction));
        let start = self.route().turn(direction, self.step).map_or(0, |it| if skips { it + 1 } else { it });
        if self.connection.run(direction, state, &mut wrapper, start)? {
            let mut packet = Vec::new();
            wrapper.write_to(&mut packet)?;
            self.connection.output.push(Output::of(direction, packet));
        }
        self.connection.send_followers(&mut wrapper)
    }

    /// Sends the packet itself, before everything that the handler sends after it
    pub(crate) fn send_now(&mut self, wrapper: &mut Wrapper<'_>, direction: Direction) -> Result<(), Error> {
        let mut cancelled = Wrapper::from_input(wrapper.id(), Input::new(&[], Input::CLIENTBOUND_DEPTH));
        cancelled.cancel();
        let packet = std::mem::replace(wrapper, cancelled);
        match direction {
            Direction::Serverbound => self.send_to_server(packet),
            Direction::Clientbound => self.send(packet),
        }
    }

    /// Lets the owner answer the server
    pub(crate) fn exchange_keys(&mut self, request: KeyRequest, write: WriteKeys) {
        self.connection.key_exchange = Some((self.step, write));
        self.output(Output::ExchangeKeys(Box::new(request)));
    }

    /// From now on this step does something in the ticks of the game, in the next one and then in the first of so many
    pub(crate) fn start_ticks(&mut self, of: Of, tick: Tick, period: i32) {
        let ticks = &mut self.connection.ticks;
        if !ticks.iter().any(|it| it.step == self.step && std::ptr::fn_addr_eq(it.tick, tick)) {
            let place = ticks.partition_point(|it| (it.of, it.step) <= (of, self.step));
            ticks.insert(place, Task { of, step: self.step, tick, period, count: 0 });
        }
    }

    pub(crate) fn stop_ticks(&mut self) {
        self.connection.ticks.retain(|it| it.step != self.step);
    }

    pub(crate) fn output(&mut self, output: Output) {
        self.connection.output.push(output);
    }

    /// For a text that stands as JSON in another one. Java has no limit but its stack.
    pub(crate) fn in_text(&mut self, run: impl FnOnce(&mut Self) -> Result<(), Error>) -> Result<(), Error> {
        if self.connection.texts >= MAX_TEXTS {
            return Err(ErrorKind::Limit("texts in texts").into());
        }
        self.connection.texts += 1;
        let result = run(self);
        self.connection.texts -= 1;
        result
    }

    /// Before something is copied out of what a step remembers, or looked for in all of it, as often as a packet asks for that. Otherwise some bytes
    /// of it could become gigabytes, or keep the program busy for minutes. `bytes` is about what it costs.
    pub(crate) fn spend(&mut self, bytes: usize) -> Result<(), Error> {
        self.connection.left = self.connection.left.checked_sub(bytes).ok_or(ErrorKind::Limit("what one packet asks for"))?;
        Ok(())
    }

    /// Another packet of the server comes now, one that has waited
    pub(crate) fn begin_packet(&mut self) {
        self.connection.left = MAX_SPENT;
    }

    /// The step that has this name in the backups of items, if it works with hashes
    pub(crate) fn hashing_step(&self, backup_name: &str) -> Option<Rules> {
        self.route().rules().find(|it| it.hashes_items() && it.backup_name() == backup_name)
    }

    /// Whether no other step that works with hashes is between this one and the client
    pub(crate) fn is_nearest_hashing(&self, rules: Rules) -> bool {
        rules.is_first_serverbound()
            || self.route().rules().find(|it| it.hashes_items()).is_some_and(|it| it.backup_name() == rules.backup_name())
    }

    pub(crate) fn now(&self) -> i64 {
        (self.connection.clock)()
    }

    pub(crate) fn random_i64(&mut self) -> i64 {
        (self.connection.random)()
    }

    /// `Random.nextFloat`: from 0 on, below 1
    pub(crate) fn random_f32(&mut self) -> f32 {
        (self.random_i64() as u64 >> 40) as f32 / (1 << 24) as f32
    }

    fn state(&mut self) -> &mut StepState {
        // There is one for each step, and handlers only run for steps
        #[allow(clippy::indexing_slicing)]
        &mut self.connection.steps[self.step]
    }

    pub(crate) fn world(&mut self) -> &mut World {
        &mut self.state().world
    }

    /// Remembers the names in a registry
    pub(crate) fn add_registry<'a>(&mut self, registry: &str, names: impl Iterator<Item = &'a str>) -> Result<(), Error> {
        let lines = Registries::lines(names)?;
        let mut others = self.connection.steps.iter().filter_map(|it| it.world.registries.get(registry));
        let lines = others.find(|it| ***it == *lines).map_or_else(|| lines.as_str().into(), Arc::clone);
        self.world().registries.put(registry, lines);
        Ok(())
    }

    /// `registryKeys`: the names in a registry, each in a line
    pub(crate) fn registry(&mut self, name: &str) -> Result<&str, Error> {
        self.world()
            .registries
            .get(crate::key::strip_minecraft_namespace(name))
            .map(|it| &**it)
            .ok_or_else(|| ErrorKind::Malformed("a registry that nobody has sent").into())
    }

    /// What this step keeps for itself, one thing of each type
    pub(crate) fn storage<T: Default + Send + 'static>(&mut self) -> Result<&mut T, Error> {
        self.state().storage()
    }

    /// The same without making it, for packets that say nothing to most connections
    pub(crate) fn known_storage<T: 'static>(&mut self) -> Option<&mut T> {
        self.state().known_storage()
    }

    /// Whether the connection goes through a step, by the name of its class in Java
    pub(crate) fn takes_part(&self, step: &str) -> bool {
        self.route().place_of(step).is_some()
    }

    /// What another step of the way keeps for itself, by the name of its class in Java
    pub(crate) fn storage_of<T: Default + Send + 'static>(&mut self, step: &str) -> Result<&mut T, Error> {
        let place = self.route().place_of(step);
        let state = place.and_then(|it| self.connection.steps.get_mut(it));
        state.ok_or(ErrorKind::Malformed("a step that doesn't take part"))?.storage()
    }

    /// Does something as another step of the way, by the name of its class in Java. Nothing if it doesn't take part.
    pub(crate) fn as_step(&mut self, step: &str, run: impl FnOnce(&mut Context<'_>) -> Result<(), Error>) -> Result<(), Error> {
        let Some(step) = self.route().place_of(step) else { return Ok(()) };
        run(&mut Context { connection: self.connection, step })
    }

    pub(crate) fn add_entity(&mut self, id: i32, of_type: EntityType) -> Result<(), Error> {
        self.connection.entities.add(self.step, id, of_type)
    }

    /// The same entity with another id, if there is one
    pub(crate) fn rename_entity(&mut self, from: i32, to: i32) -> Result<bool, Error> {
        self.connection.entities.rename(self.step, from, to)
    }

    /// The type of an entity as this step knows it
    pub(crate) fn entity(&self, id: i32) -> Option<EntityType> {
        self.connection.entities.get(self.step, id)
    }

    pub(crate) fn remove_entity(&mut self, id: i32) {
        self.connection.entities.remove(self.step, id);
    }

    /// `hasSentEntityData`
    pub(crate) fn has_sent(&self, entity: i32) -> bool {
        self.connection.entities.has_sent(self.step, entity)
    }

    /// `hasSentEntityData` and then `sentEntityData(true)`
    pub(crate) fn mark_sent(&mut self, entity: i32) -> bool {
        self.connection.entities.mark_sent(self.step, entity)
    }

    /// `sentEntityData(false)`: the next data are the first ones
    pub(crate) fn forget_sent(&mut self, entity: i32) {
        self.connection.entities.forget_sent(self.step, entity);
    }

    pub(crate) fn entities(&self) -> Vec<i32> {
        self.connection.entities.all(self.step)
    }

    pub(crate) fn clear_entities(&mut self) {
        self.connection.entities.clear(self.step);
    }

    /// What this step has remembered of an entity
    pub(crate) fn note<T: Send + 'static>(&mut self, entity: i32) -> Option<&mut T> {
        self.connection.entities.note(self.step, entity)
    }

    /// The same of an entity that has to be there
    pub(crate) fn note_of<T: Send + 'static>(&mut self, entity: i32) -> Result<Option<&mut T>, Error> {
        self.entity(entity).ok_or(ErrorKind::Malformed("an entity that nobody knows"))?;
        Ok(self.note(entity))
    }

    pub(crate) fn set_note<T: Send + 'static>(&mut self, entity: i32, note: T) {
        self.connection.entities.set_note(self.step, entity, note);
    }
}
