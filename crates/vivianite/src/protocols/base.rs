//! What happens in every connection, whatever its versions are: handshake, status and login, which hardly ever change

use crate::json::{Json, Object};
use crate::packets::{clientbound_login, clientbound_status, serverbound_handshake, serverbound_login, serverbound_status};
use crate::protocol::{PacketSets, Protocol, Registry};
use crate::route::Built;
use crate::types::{STRING, UNSIGNED_SHORT, UUID, VAR_INT};
use crate::{Context, Error, ErrorKind, ProtocolVersion, State, Wrapper};
use std::sync::LazyLock;

// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/base/packet/BasePacketTypesProvider.java
static PACKETS: PacketSets = PacketSets {
    clientbound_from: &[clientbound_status::ALL, clientbound_login::ALL],
    clientbound_to: &[clientbound_status::ALL, clientbound_login::ALL],
    serverbound_from: &[serverbound_status::ALL, serverbound_handshake::ALL, serverbound_login::ALL],
    serverbound_to: &[serverbound_status::ALL, serverbound_handshake::ALL, serverbound_login::ALL],
};

/// `ProtocolManagerImpl.getBaseProtocols` with the initial one in front of them
pub(crate) fn protocols(server: ProtocolVersion) -> Vec<&'static Built> {
    static INITIAL: LazyLock<Built> = LazyLock::new(|| Built::new(&InitialBaseProtocol, None));
    static SERVERBOUND: LazyLock<Built> = LazyLock::new(|| Built::new(&ServerboundBaseProtocol1_7, None));
    static CLIENTBOUND_1_7: LazyLock<Built> = LazyLock::new(|| Built::new(&ClientboundBaseProtocol1_7, None));
    static CLIENTBOUND_1_16: LazyLock<Built> = LazyLock::new(|| Built::new(&ClientboundBaseProtocol1_16, None));
    let clientbound = if server < ProtocolVersion::V1_16 { &CLIENTBOUND_1_7 } else { &CLIENTBOUND_1_16 };
    vec![&INITIAL, &SERVERBOUND, clientbound]
}

macro_rules! base_protocol {
    ($name:ident, $register:expr) => {
        pub(crate) struct $name;

        impl Protocol for $name {
            fn name(&self) -> &'static str {
                stringify!($name)
            }

            fn packets(&self) -> &'static PacketSets {
                &PACKETS
            }

            #[allow(private_interfaces)]
            fn register(&self, registry: &mut Registry) {
                $register(registry);
            }
        }
    };
}

const STATUS_INTENT: i32 = 1;
const LOGIN_INTENT: i32 = 2;
const TRANSFER_INTENT: i32 = 3;

// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/base/InitialBaseProtocol.java
base_protocol!(InitialBaseProtocol, |registry: &mut Registry| {
    registry.register(serverbound_handshake::CLIENT_INTENTION, |wrapper, context| {
        wrapper.passthrough(VAR_INT)?; // Protocol version, the owner of the connection has read it for the route
        wrapper.passthrough(STRING)?; // Server address
        wrapper.passthrough(UNSIGNED_SHORT)?; // Server port
        let intent = *wrapper.passthrough(VAR_INT)?;

        let server = context.route().server();
        if !context.route().is_empty() {
            wrapper.set(VAR_INT, 0, server.number())?;
        }
        if intent == TRANSFER_INTENT && server < ProtocolVersion::V1_20_5 {
            wrapper.set(VAR_INT, 1, LOGIN_INTENT)?;
        }
        if !context.establish(wrapper)? {
            wrapper.cancel();
        }
        match intent {
            STATUS_INTENT => set_state(context, State::Status),
            LOGIN_INTENT | TRANSFER_INTENT => set_state(context, State::Login),
            // Unknown, don't take further packets for handshakes
            _ => context.connection.active = false,
        }
        Ok(())
    });
});

// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/base/v1_7/ServerboundBaseProtocol1_7.java
base_protocol!(ServerboundBaseProtocol1_7, |registry: &mut Registry| {
    registry.register(serverbound_login::LOGIN_ACKNOWLEDGED, |_, context| {
        if context.connection.uuid.is_some() {
            set_state(context, State::Configuration);
        }
        Ok(())
    });
    // Java closes the connection here if the version of the client is blocked in the configuration. Our owner knows the version
    // before there is a route, so it can do that itself.
    registry.register(serverbound_login::HELLO, |_, _| Ok(()));
});

fn register_clientbound(registry: &mut Registry, passthrough_uuid: fn(&mut Wrapper<'_>) -> Result<u128, Error>) {
    registry.register(clientbound_status::STATUS_RESPONSE, handle_status);
    registry.register(clientbound_login::SETUP_COMPRESSION, |wrapper, context| {
        context.connection.compression_enabled = *wrapper.passthrough(VAR_INT)? >= 0;
        Ok(())
    });
    registry.register(clientbound_login::LOGIN_FINISHED, move |wrapper, context| {
        context.connection.uuid = Some(passthrough_uuid(wrapper)?);
        context.connection.username = Some(wrapper.passthrough(STRING)?.clone());
        // Since 1.20.2 the client confirms the login first
        if context.route().client() < ProtocolVersion::V1_20_2 {
            set_state(context, State::Play);
        }
        if context.route().is_empty() {
            context.connection.active = false;
        }
        Ok(())
    });
}

/// Shows the server as one of the version that the client has. What isn't JSON stays as it is.
///
/// Java can say in addition which versions a server supports, and that a version is blocked. Both come from its configuration, and
/// whoever owns the connection can do it as well.
fn handle_status(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    const NO_OBJECT: ErrorKind = ErrorKind::Malformed("the version in a status");
    let Ok(status) = Json::parse_all(wrapper.passthrough(STRING)?) else { return Ok(()) };
    let mut status = match status.ok_or(ErrorKind::Malformed("a status without anything"))? {
        Json::Object(status) => status,
        _ => Object::default(),
    };
    if status.get_mut("version").is_none() {
        status.put("version", Json::Object(Object::default()));
    }
    let Some(Json::Object(version)) = status.get_mut("version") else { return Err(NO_OBJECT.into()) };
    let protocol = match version.get_mut("protocol") {
        Some(it) => it.as_i64().ok_or(NO_OBJECT)? as i32,
        None => 0,
    };
    if context.route().is_empty() {
        context.connection.active = false;
    } else if protocol == context.route().server().number() || protocol == 0 {
        version.put("protocol", Json::Number(context.route().client().number().to_string().into()));
    }
    let mut text = String::new();
    Json::Object(status).write_for_html(&mut text);
    wrapper.set(STRING, 0, text)
}

// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/base/v1_7/ClientboundBaseProtocol1_7.java
base_protocol!(ClientboundBaseProtocol1_7, |registry| {
    register_clientbound(registry, |wrapper| parse_uuid(wrapper.passthrough(STRING)?));
});

// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/base/v1_16/ClientboundBaseProtocol1_16.java
base_protocol!(ClientboundBaseProtocol1_16, |registry| {
    register_clientbound(registry, |wrapper| wrapper.passthrough(UUID).copied());
});

fn set_state(context: &mut Context<'_>, state: State) {
    context.connection.client_state = state;
    context.connection.server_state = state;
}

/// `UUID.fromString`, which also takes parts that are too short or too long, and 32 digits without dashes
fn parse_uuid(text: &str) -> Result<u128, Error> {
    let malformed = || Error::from(ErrorKind::Malformed("a UUID"));
    if text.len() == 32 && text.is_ascii() {
        return u128::from_str_radix(text, 16).map_err(|_| malformed());
    }
    let parts = text.split('-').collect::<Vec<_>>();
    if text.len() > 36 || parts.len() != 5 {
        return Err(malformed());
    }
    let mut uuid = 0;
    for (part, digits) in parts.into_iter().zip([8, 4, 4, 4, 12]) {
        let value = i64::from_str_radix(part, 16).map_err(|_| malformed())?;
        uuid = uuid << (digits * 4) | (value as u128 & ((1 << (digits * 4)) - 1));
    }
    Ok(uuid)
}
