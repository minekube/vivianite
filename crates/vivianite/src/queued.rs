//! Packets that wait until one of the sides is ready for them

use crate::nbt::Compound;
use crate::squeezed::Squeezed;
use crate::types::{COMPOUND_TAG, TRUSTED_COMPOUND_TAG, Type};
use crate::{Context, Direction, Error, ErrorKind, Input, PacketType, Wrapper};

/// With what it takes to keep them. Java has no limit for those of the server, which could fill the memory with them.
const MAX_BYTES: usize = 64 << 20;

/// `ConfigurationState.QueuedPacket` and `ConfigurationPacketStorage.QueuedPacket`: a packet without its id
#[derive(Debug, Clone)]
pub(crate) struct Queued {
    body: Squeezed,
    /// How long it is as a packet
    pub(crate) length: usize,
    direction: Direction,
    id: i32,
    packet_type: Option<PacketType>,
    /// Whether the step that keeps it has done its part
    skips: bool,
}

impl Queued {
    pub(crate) fn new(wrapper: &Wrapper<'_>, direction: Direction, skips: bool) -> Result<Self, Error> {
        let mut body = Vec::new();
        wrapper.write_body(&mut body)?;
        Ok(Self { body: Squeezed::new(&body), length: body.len(), direction, id: wrapper.id(), packet_type: wrapper.packet_type(), skips })
    }

    /// For the client, as another kind of packet
    pub(crate) fn as_type(wrapper: &Wrapper<'_>, packet_type: PacketType) -> Result<Self, Error> {
        Ok(Self { id: packet_type.id.into(), packet_type: Some(packet_type), ..Self::new(wrapper, Direction::Clientbound, true)? })
    }

    pub(crate) fn send(&self, context: &mut Context<'_>) -> Result<(), Error> {
        let depth = match self.direction {
            Direction::Clientbound => Input::CLIENTBOUND_DEPTH,
            Direction::Serverbound => Input::SERVERBOUND_DEPTH,
        };
        context.begin_packet();
        let body = self.body.bytes()?;
        let mut wrapper = Wrapper::from_input(self.id, Input::new(&body, depth));
        if let Some(it) = self.packet_type {
            wrapper.set_packet_type(it);
        }
        context.send_kept(self.direction, wrapper, self.skips)
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Queue {
    packets: Vec<Queued>,
    bytes: usize,
}

impl Queue {
    pub(crate) fn add(&mut self, packet: Queued) -> Result<(), Error> {
        // As they are when they leave. Packed, some bytes of a server could stand for gigabytes.
        self.bytes += packet.length + size_of::<Queued>();
        if self.bytes > MAX_BYTES {
            return Err(ErrorKind::Limit("packets that wait").into());
        }
        self.packets.push(packet);
        Ok(())
    }

    pub(crate) fn packets(&self) -> &[Queued] {
        &self.packets
    }
}

/// A big tag that is seldom looked at. As bytes it needs a fraction of the memory.
#[derive(Debug, Clone)]
pub(crate) struct Packed(Box<[u8]>);

impl Packed {
    pub(crate) fn new(tag: Compound) -> Result<Self, Error> {
        let mut bytes = Vec::new();
        COMPOUND_TAG.write(&mut bytes, &Some(tag))?;
        Ok(Self(bytes.into()))
    }

    pub(crate) fn tag(&self) -> Result<Compound, Error> {
        let tag = TRUSTED_COMPOUND_TAG.read(&mut Input::new(&self.0, Input::CLIENTBOUND_DEPTH))?;
        tag.ok_or_else(|| ErrorKind::Malformed("something that isn't there").into())
    }

    /// Whether both have the same in them, in any order
    pub(crate) fn is_same(&self, other: &Self) -> Result<bool, Error> {
        Ok(self.0 == other.0 || self.tag()? == other.tag()?)
    }
}
