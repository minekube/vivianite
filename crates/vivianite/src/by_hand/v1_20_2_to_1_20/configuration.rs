// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_20_2to1_20/storage/ConfigurationPacketStorage.java

use crate::java::NULL;
use crate::nbt::Compound;
use crate::packets::{clientbound_play_1_19_4, serverbound_configuration_1_20_2, serverbound_play_1_19_4};
use crate::protocol::Turn;
use crate::queued::{Packed, Queue, Queued};
use crate::{Context, Direction, Error, PacketType, State, Wrapper};

/// What the server says while it configures the client, which only learns it when it joins the game
// Instead of: ConfigurationPacketStorage #54107277
#[derive(Debug, Clone, Default)]
pub(crate) struct ConfigurationPacketStorage {
    /// They stay, as a server doesn't have to send them again before the client joins again
    packets: Queue,
    registry: Option<Packed>,
    pub(crate) enabled_features: Option<Vec<String>>,
    pub(crate) finished: bool,
    resource_pack: Option<Queued>,
}

fn kept<'a>(context: &'a mut Context<'_>) -> Result<&'a mut ConfigurationPacketStorage, Error> {
    context.storage::<Option<ConfigurationPacketStorage>>()?.as_mut().ok_or_else(|| NULL.into())
}

// Instead of: ConfigurationPacketStorage.setResourcePack/1 #f5f9be87
pub(crate) fn set_resource_pack(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    kept(context)?.resource_pack = Some(Queued::as_type(wrapper, clientbound_play_1_19_4::RESOURCE_PACK)?);
    Ok(())
}

// Instead of: ConfigurationPacketStorage.registry/0 #d2d7936e
pub(crate) fn registry(context: &mut Context<'_>) -> Result<Compound, Error> {
    kept(context)?.registry.as_ref().ok_or(NULL)?.tag()
}

// Instead of: ConfigurationPacketStorage.setRegistry/1 #a11db290
pub(crate) fn set_registry(context: &mut Context<'_>, registry: Option<&Compound>) -> Result<(), Error> {
    kept(context)?.registry = registry.map(|it| Packed::new(it.clone())).transpose()?;
    Ok(())
}

// Instead of: ConfigurationPacketStorage.enabledFeatures/0 #dd65d58a
pub(crate) fn enabled_features(context: &mut Context<'_>) -> Result<Option<Vec<String>>, Error> {
    Ok(kept(context)?.enabled_features.clone())
}

// Instead of: ConfigurationPacketStorage.addRawPacket/2 #f7cdbca1
pub(crate) fn add_raw_packet(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>, of: PacketType) -> Result<(), Error> {
    kept(context)?.packets.add(Queued::as_type(wrapper, of)?)
}

/// The resource pack comes last, and only once
// Instead of: ConfigurationPacketStorage.sendQueuedPackets/1 #90c2151c
pub(crate) fn send_queued(context: &mut Context<'_>) -> Result<(), Error> {
    let storage = kept(context)?;
    let packets = std::mem::take(&mut storage.packets);
    let resource_pack = storage.resource_pack.take();
    packets.packets().iter().chain(&resource_pack).try_for_each(|it| it.send(context))?;
    kept(context)?.packets = packets;
    Ok(())
}

/// The client thinks that it plays already
// Instead of: Protocol1_20_2To1_20.transform/3 #26695db7
pub(crate) fn transform(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>, direction: Direction, now: State) -> Result<Turn, Error> {
    if context.known_storage::<Option<ConfigurationPacketStorage>>().and_then(|it| it.as_ref()).is_none_or(|it| it.finished) {
        return Ok(Turn::Handle(now));
    }
    if direction == Direction::Clientbound {
        return Ok(Turn::Handle(State::Configuration));
    }
    let id = wrapper.id();
    let is = |packet: PacketType| i32::from(packet.id) == id;
    let to = match id {
        _ if is(serverbound_play_1_19_4::CLIENT_INFORMATION) => serverbound_configuration_1_20_2::CLIENT_INFORMATION,
        _ if is(serverbound_play_1_19_4::CUSTOM_PAYLOAD) => serverbound_configuration_1_20_2::CUSTOM_PAYLOAD,
        _ if is(serverbound_play_1_19_4::KEEP_ALIVE) => serverbound_configuration_1_20_2::KEEP_ALIVE,
        _ if is(serverbound_play_1_19_4::PONG) => serverbound_configuration_1_20_2::PONG,
        _ if is(serverbound_play_1_19_4::RESOURCE_PACK) => serverbound_configuration_1_20_2::RESOURCE_PACK,
        _ => return Ok(Turn::Cancel),
    };
    wrapper.set_packet_type(to);
    Ok(Turn::Pass)
}
