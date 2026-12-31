// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_20to1_20_2/storage/ConfigurationState.java

use crate::generated::v1_20_to_1_20_2::configuration_state::{ConfigurationStateBridgePhase as Phase, ConfigurationStateClientInformation};
use crate::generated::v1_20_to_1_20_2::protocol_storables1_20_2::ProtocolStorables1_20_2;
use crate::generated::v1_20_to_1_20_2::{RULES, last_tags};
use crate::nbt::Compound;
use crate::packets::{clientbound_configuration_1_20_2, clientbound_play_1_19_4, serverbound_play_1_19_4};
use crate::protocol::Turn;
use crate::queued::{Packed, Queue, Queued};
use crate::types::*;
use crate::{Context, Direction, Error, State, Wrapper};

const MAX_SERVERBOUND_PACKETS: usize = 1000;
const MAX_SERVERBOUND_BYTES: usize = 1 << 20;

// Instead of: ConfigurationState #4cea68ea
#[derive(Debug, Clone)]
pub(crate) struct ConfigurationState {
    pub(crate) bridge_phase: Phase,
    packets: Queue,
    join_game: Option<Queued>,
    pub(crate) queued_join_game: bool,
    /// Kept to see whether another world has another one
    registry: Option<Packed>,
    pub(crate) client_information: Option<ConfigurationStateClientInformation>,
    brand: Option<String>,
    is_brand_queued: bool,
    serverbound_bytes: usize,
    serverbound_packets: usize,
}

impl Default for ConfigurationState {
    fn default() -> Self {
        Self {
            bridge_phase: Phase::NONE,
            packets: Queue::default(),
            join_game: None,
            queued_join_game: false,
            registry: None,
            client_information: None,
            brand: None,
            is_brand_queued: false,
            serverbound_bytes: 0,
            serverbound_packets: 0,
        }
    }
}

fn state<'a>(context: &'a mut Context<'_>) -> Result<&'a mut ConfigurationState, Error> {
    Ok(&mut context.storage::<ProtocolStorables1_20_2>()?.configuration_state)
}

// Instead of: ConfigurationState.lastDimensionRegistry/0 #38e58d15
pub(crate) fn last_dimension_registry(context: &mut Context<'_>) -> Result<Option<Compound>, Error> {
    state(context)?.registry.as_ref().map(Packed::tag).transpose()
}

/// Whether it is another one than before
// Instead of: ConfigurationState.setLastDimensionRegistry/1 #f2e7d819
pub(crate) fn set_last_dimension_registry(context: &mut Context<'_>, registry: &Compound) -> Result<bool, Error> {
    let registry = Packed::new(registry.clone())?;
    let is_same = match &state(context)?.registry {
        Some(it) => it.is_same(&registry)?,
        None => false,
    };
    state(context)?.registry = Some(registry);
    Ok(!is_same)
}

// Instead of: ConfigurationState.setQueuedBrand/1 #9e630518
pub(crate) fn set_queued_brand(context: &mut Context<'_>, brand: Option<&str>) -> Result<(), Error> {
    let state = state(context)?;
    state.brand = brand.map(str::to_owned);
    state.is_brand_queued = true;
    Ok(())
}

// Instead of: ConfigurationState.addServerboundPacketToQueue/1 #9fd8b8bd
pub(crate) fn add_serverbound(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let packet = Queued::new(wrapper, Direction::Serverbound, false)?;
    let state = state(context)?;
    let bytes = state.serverbound_bytes + packet.body.len();
    if state.serverbound_packets >= MAX_SERVERBOUND_PACKETS || bytes > MAX_SERVERBOUND_BYTES {
        context.disconnect("Sent too many packets during config phase");
        return Ok(());
    }
    state.serverbound_packets += 1;
    state.serverbound_bytes = bytes;
    state.packets.add(packet)
}

// Instead of: ConfigurationState.setJoinGamePacket/1 #31b96e60
pub(crate) fn set_join_game(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let packet = Queued::new(wrapper, Direction::Clientbound, true)?;
    let state = state(context)?;
    state.join_game = Some(packet);
    state.queued_join_game = true;
    Ok(())
}

/// The packet to join first, then what the client has said about itself, then all others in their order
// Instead of: ConfigurationState.sendQueuedPackets/1 #b02c98d5
pub(crate) fn send_queued(context: &mut Context<'_>) -> Result<(), Error> {
    let mut own = Vec::new();
    own.extend(state(context)?.join_game.take());
    if !state(context)?.is_brand_queued
        && let Some(brand) = brand(context)?
    {
        own.push(Queued::new(&brand, Direction::Serverbound, true)?);
    }
    if let Some(information) = client_information(context)? {
        own.push(Queued::new(&information, Direction::Serverbound, true)?);
    }
    let others = std::mem::take(&mut state(context)?.packets);
    own.iter().chain(others.packets()).try_for_each(|it| it.send(context))
}

/// The number of packets of the client stays, as in Java
// Instead of: ConfigurationState.clear/0 #57c5711e
pub(crate) fn clear(context: &mut Context<'_>) -> Result<(), Error> {
    let state = state(context)?;
    state.packets = Queue::default();
    state.bridge_phase = Phase::NONE;
    state.queued_join_game = false;
    state.is_brand_queued = false;
    state.serverbound_bytes = 0;
    Ok(())
}

// Instead of: ConfigurationState.clientInformationPacket/1 #239e7290
pub(crate) fn client_information(context: &mut Context<'_>) -> Result<Option<Wrapper<'static>>, Error> {
    let Some(it) = &state(context)?.client_information else { return Ok(None) };
    let mut packet = Wrapper::new(serverbound_play_1_19_4::CLIENT_INFORMATION);
    packet.write(STRING, it.language.clone());
    packet.write(BYTE, it.view_distance);
    packet.write(VAR_INT, it.chat_visibility);
    packet.write(BOOLEAN, it.show_chat_colors);
    packet.write(UNSIGNED_BYTE, it.model_customization);
    packet.write(VAR_INT, it.main_hand);
    packet.write(BOOLEAN, it.text_filtering);
    packet.write(BOOLEAN, it.allow_listing);
    Ok(Some(packet))
}

// Instead of: ConfigurationState.brandPacket/1 #3f9d0322
pub(crate) fn brand(context: &mut Context<'_>) -> Result<Option<Wrapper<'static>>, Error> {
    let Some(brand) = &state(context)?.brand else { return Ok(None) };
    let mut packet = Wrapper::new(serverbound_play_1_19_4::CUSTOM_PAYLOAD);
    packet.write(STRING, "minecraft:brand".to_owned());
    packet.write(STRING, brand.clone());
    Ok(Some(packet))
}

/// These tags are there already when the client is configured
// Instead of: Protocol1_20To1_20_2.handleConfigTags/1 #1c3bb1ca
pub(crate) fn handle_config_tags(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    crate::rewriter::tag::handle_generic(RULES, wrapper, context)?;
    wrapper.reset_reader();
    let mut tags = last_tags::new(wrapper)?;
    tags.sent_during_config_phase = true;
    context.storage::<ProtocolStorables1_20_2>()?.last_tags = Some(tags);
    Ok(())
}

/// While the client is configured the packets of the server wait, or become those of the configuration
// Instead of: Protocol1_20To1_20_2.transform/3 #f4419c81
pub(crate) fn transform(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>, direction: Direction, now: State) -> Result<Turn, Error> {
    if direction == Direction::Serverbound {
        return Ok(Turn::Handle(now));
    }
    if !context.connection.active {
        return Ok(Turn::Pass);
    }
    let phase = state(context)?.bridge_phase;
    let id = wrapper.id();
    let is = |packet: crate::PacketType| i32::from(packet.id) == id;
    match phase {
        Phase::NONE => return Ok(Turn::Handle(now)),
        Phase::PROFILE_SENT | Phase::REENTERING_CONFIGURATION => {
            if is(clientbound_play_1_19_4::UPDATE_TAGS) {
                // Others are coming
                context.storage::<ProtocolStorables1_20_2>()?.last_tags = None;
            }
            return wait(wrapper, context);
        }
        Phase::CONFIGURATION => {}
    }
    if wrapper.packet_type().is_some_and(|it| it.state == State::Configuration) {
        return Ok(Turn::Handle(State::Configuration));
    }
    if is(clientbound_play_1_19_4::LOGIN) {
        return Ok(Turn::Handle(State::Play));
    }
    if state(context)?.queued_join_game {
        return wait(wrapper, context);
    }
    let to = match id {
        _ if is(clientbound_play_1_19_4::CUSTOM_PAYLOAD) => clientbound_configuration_1_20_2::CUSTOM_PAYLOAD,
        _ if is(clientbound_play_1_19_4::DISCONNECT) => clientbound_configuration_1_20_2::DISCONNECT,
        _ if is(clientbound_play_1_19_4::KEEP_ALIVE) => clientbound_configuration_1_20_2::KEEP_ALIVE,
        _ if is(clientbound_play_1_19_4::PING) => clientbound_configuration_1_20_2::PING,
        _ if is(clientbound_play_1_19_4::UPDATE_ENABLED_FEATURES) => clientbound_configuration_1_20_2::UPDATE_ENABLED_FEATURES,
        _ if is(clientbound_play_1_19_4::UPDATE_TAGS) => {
            handle_config_tags(wrapper, context)?;
            clientbound_configuration_1_20_2::UPDATE_TAGS
        }
        // Also a pack of resources, so that it isn't there sooner than the server expects
        _ => return wait(wrapper, context),
    };
    wrapper.set_packet_type(to);
    Ok(Turn::Pass)
}

/// `addClientboundPacketToQueue`
fn wait(wrapper: &Wrapper<'_>, context: &mut Context<'_>) -> Result<Turn, Error> {
    let packet = Queued::new(wrapper, Direction::Clientbound, false)?;
    state(context)?.packets.add(packet)?;
    Ok(Turn::Cancel)
}
