/// The state of the protocol. Client and server change it at different times.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum State {
    Handshake,
    Status,
    Login,
    Configuration,
    Play,
}

impl State {
    pub const ALL: [Self; 5] = [Self::Handshake, Self::Status, Self::Login, Self::Configuration, Self::Play];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    /// From the server to the client
    Clientbound,
    /// From the client to the server
    Serverbound,
}

/// A kind of packet in one version
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PacketType {
    /// The same kind has the same name in all versions
    pub name: &'static str,
    pub id: u8,
    pub state: State,
    pub direction: Direction,
}

/// All kinds of packets that a version has in a state and a direction. The place of each is its id.
#[derive(Debug)]
pub struct PacketSet {
    pub name: &'static str,
    pub direction: Direction,
    pub state: State,
    pub types: &'static [PacketType],
}

impl PacketSet {
    pub fn by_name(&self, name: &str) -> Option<PacketType> {
        self.types.iter().find(|it| it.name == name).copied()
    }
}
