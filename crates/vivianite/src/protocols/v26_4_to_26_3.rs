//! Server 26.4, client 26.3

mod blocks;
mod items;

use super::v26_3_to_26_4::{CANCEL_USE_ITEM, FROSTBITE, SERVERBOUND};
use crate::chunk::Chunk;
use crate::data::{EntityType, EntityTypes, StepData, TextMap, tables};
use crate::entity_data::EntityData;
use crate::item::Item;
use crate::nbt::Compound;
use crate::packets::{
    clientbound_configuration_26_3, clientbound_configuration_26_4 as configuration, clientbound_login as login, clientbound_play_26_3,
    clientbound_play_26_4 as play, serverbound_configuration_1_21_9, serverbound_login, serverbound_play_26_3,
};
use crate::particle::{Argument, Particle};
use crate::protocol::{PacketSets, Protocol, Registry};
use crate::rewriter::command::{self, Commands};
use crate::rewriter::tag::RegistryType;
use crate::rewriter::{Rewriters, Rules, block, entity, entity_data, particle, text};
use crate::types::{
    BLOCK_POSITION1_14, BOOLEAN, BYTE, BYTE_ARRAY_PRIMITIVE, DOUBLE, FLOAT, Holder, INT, KEY_SIGNATURE_BYTES, LONG, LOW_PRECISION_VECTOR,
    OPTIONAL_SOUND_EVENT, OPTIONAL_VAR_INT, PROFILE_PROPERTY_ARRAY, SOUND_EVENT, STRING, STRING_ARRAY, SoundEvent, TRUSTED_OPTIONAL_TAG,
    UUID, VAR_INT, VAR_INT_ARRAY_PRIMITIVE,
};
use crate::version_types::{TYPES_26_3, TYPES_26_4, VersionTypes};
use crate::{Context, Error, ErrorKind, KeyRequest, Options, Output, Wrapper};

static PACKETS: PacketSets = PacketSets {
    clientbound_from: &[play::ALL, configuration::ALL, login::ALL],
    clientbound_to: &[clientbound_play_26_3::ALL, clientbound_configuration_26_3::ALL, login::ALL],
    serverbound_from: SERVERBOUND,
    serverbound_to: SERVERBOUND,
};

const ENTITY_PATHS: i32 = 5;
/// The type of a screen that 26.4 has added
const JUKEBOX: i32 = 8;

// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v26_4to26_3/storage/ProtocolStorables26_4.java
struct Storage {
    compression_threshold: i32,
    /// What goes to the server is compressed after the next packet
    is_compression_pending: bool,
    is_mod_list_sent: bool,
    username: Option<String>,
    jukebox: i32,
}

impl Default for Storage {
    fn default() -> Self {
        Self { compression_threshold: -1, is_compression_pending: false, is_mod_list_sent: false, username: None, jukebox: -1 }
    }
}

struct Rewriters26_4;

impl Rewriters for Rewriters26_4 {
    fn data(&self) -> &'static StepData {
        &tables::V26_4_TO_26_3
    }

    fn is_backwards(&self) -> bool {
        true
    }

    fn entity_types(&self) -> &'static EntityTypes {
        &tables::ENTITY_TYPES_26_4
    }

    /// Fluids are one now, where the source and the flowing one were two
    fn handle_tags(&self, wrapper: &mut Wrapper<'_>, of: RegistryType) -> Result<bool, Error> {
        if of != RegistryType::Fluid {
            return Ok(false);
        }
        for _ in 0..*wrapper.passthrough(VAR_INT)? {
            wrapper.passthrough(STRING)?;
            let ids = wrapper.passthrough(VAR_INT_ARRAY_PRIMITIVE)?;
            *ids = ids
                .iter()
                .flat_map(|&id| match id {
                    0 => [Some(0), None],
                    1 | 2 => [Some(id * 2 - 1), Some(id * 2)],
                    _ => [None, None],
                })
                .flatten()
                .collect();
        }
        Ok(true)
    }

    fn handle_chunk(&self, context: &mut Context<'_>, chunk: &mut Chunk) -> Result<(), Error> {
        blocks::handle_chunk(context, chunk)
    }

    fn handle_block_entity(&self, rules: Rules, _: &mut Context<'_>, of_type: i32, tag: &mut Compound) -> Result<(), Error> {
        block::handle_block_entity_1_21_5(rules, of_type, tag)
    }

    fn removed_registries(&self) -> &'static [&'static str] {
        &["block_sound_set", "dispense_behavior"]
    }

    fn translations(&self) -> Option<&'static TextMap> {
        Some(&tables::TRANSLATIONS_26_4)
    }

    // Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v26_4to26_3/rewriter/ComponentRewriter26_4.java
    fn handle_show_item(&self, _: &str, components: &mut Compound) {
        text::remove_component(components, "dispense_behavior");
    }

    fn version_types(&self) -> Option<(&'static VersionTypes, &'static VersionTypes)> {
        Some((&TYPES_26_4, &TYPES_26_3))
    }

    fn backup_name(&self) -> &'static str {
        "VB|Protocol26_4To26_3"
    }

    fn server_version(&self) -> &'static str {
        "26.4"
    }

    fn hashes_items(&self) -> bool {
        true
    }

    fn back_up_item(&self, item: &Item, backup: &mut Compound) -> Result<(), Error> {
        items::back_up(item, backup)
    }

    // Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v26_4to26_3/rewriter/ParticleRewriter26_4.java
    fn rewrite_particle(&self, rules: Rules, context: &mut Context<'_>, particle: &mut Particle) -> Result<(), Error> {
        particle::rewrite(rules, context, particle)?;
        match self.data().particles.as_ref().and_then(|it| it.mapped_name(particle.id)) {
            Some("current_down" | "bubble_column_up") => particle.remove_float(), // Radius, chance to pop
            _ => Ok(()),
        }
    }

    fn handle_entity_data(
        &self,
        rules: Rules,
        context: &mut Context<'_>,
        of_type: Option<EntityType>,
        data: &mut EntityData,
    ) -> Result<bool, Error> {
        entity_data::change(rules, context, data)?;
        Ok(entity_data::remove_index(rules, of_type, "ZOMBIE", data, FROSTBITE))
    }

    fn restore_item(&self, rules: Rules, item: &mut Item, custom: &mut Compound) -> Result<(), Error> {
        items::restore(rules, item, custom)
    }

    fn item_to_client(&self, rules: Rules, item: &mut Item) -> Result<(), Error> {
        items::to_client(rules, item)
    }

    fn item_to_server(&self, rules: Rules, item: &mut Item) -> Result<(), Error> {
        items::to_server(rules, item)
    }
}

// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v26_4to26_3/Protocol26_4To26_3.java
pub(crate) struct Protocol26_4To26_3;

impl Protocol for Protocol26_4To26_3 {
    fn name(&self) -> &'static str {
        "Protocol26_4To26_3"
    }

    fn packets(&self) -> &'static PacketSets {
        &PACKETS
    }

    #[allow(private_interfaces)]
    fn rewriters(&self) -> Option<Rules> {
        Some(&Rewriters26_4)
    }

    #[allow(private_interfaces)]
    fn register(&self, registry: &mut Registry) {
        register_entities(registry);
        registry.replace(play::OPEN_SCREEN, |wrapper, context| {
            let container = *wrapper.passthrough(VAR_INT)?;
            let kind = wrapper.read(VAR_INT)?;
            context.storage::<Storage>()?.jukebox = if kind == JUKEBOX { container } else { -1 };
            let menus = tables::V26_4_TO_26_3.menus.as_ref();
            wrapper.write(VAR_INT, menus.and_then(|it| it.ids.get(kind)).unwrap_or(-1));
            text::passthrough(&Rewriters26_4, wrapper)
        });
        registry.register(play::CONTAINER_SET_DATA, |wrapper, context| {
            // Jukeboxes had no screen
            if *wrapper.passthrough(VAR_INT)? == context.storage::<Storage>()?.jukebox {
                wrapper.cancel();
            }
            Ok(())
        });
        for transfer in [play::TRANSFER, configuration::TRANSFER] {
            registry.register(transfer, |wrapper, _| {
                wrapper.passthrough(STRING)?; // Host
                wrapper.passthrough(VAR_INT)?; // Port
                for _ in 0..wrapper.read(VAR_INT)? {
                    wrapper.read(STRING)?; // Name of a property
                    wrapper.read(STRING)?; // Its value
                }
                Ok(())
            });
        }
        registry.register(play::CHUNKS_BIOMES, blocks::handle_chunks_biomes);
        registry.append(play::EXPLODE, handle_explosion);
        registry.register_to(play::ADD_ENTITY_MOTION, clientbound_play_26_3::EXPLODE, handle_motion);
        registry.replace(play::COMMANDS, |wrapper, _| command::handle(&Rewriters26_4, wrapper, &COMMANDS));
        registry.cancel(configuration::COMMANDS);
        registry.append(serverbound_configuration_1_21_9::FINISH_CONFIGURATION, |_, context| {
            if std::mem::replace(&mut context.storage::<Storage>()?.is_mod_list_sent, true) {
                return Ok(());
            }
            let mut mods = Wrapper::new(serverbound_configuration_1_21_9::CUSTOM_PAYLOAD);
            mods.write(STRING, "minecraft:mod_list".into());
            mods.write(VAR_INT, 0);
            context.send_to_server(mods)
        });
        register_login(registry);
    }
}

const COMMANDS: Commands = Commands {
    argument: |wrapper, name| {
        match name {
            "time" => {
                let flags = wrapper.read(BYTE)?;
                let least = if flags & 1 != 0 { wrapper.read(INT)? } else { i32::MIN };
                if flags & 2 != 0 {
                    wrapper.read(INT)?;
                }
                wrapper.write(INT, least);
            }
            "vec2" | "vec3" => _ = wrapper.read(BOOLEAN)?, // To the middle of a block
            "loot_table" | "loot_predicate" | "loot_modifier" | "context_float_provider" | "context_int_provider" | "slot_source" => {
                wrapper.read(VAR_INT)?; // In which context
            }
            "pattern" => {
                wrapper.read(STRING)?;
                wrapper.read(TRUSTED_OPTIONAL_TAG)?; // What the client says if it doesn't fit
                wrapper.write(VAR_INT, 1);
            }
            "word" => wrapper.write(VAR_INT, 0),
            "quoted_string" => wrapper.write(VAR_INT, 1),
            "greedy_string" => wrapper.write(VAR_INT, 2),
            _ => return command::argument_26_4(wrapper, name),
        }
        Ok(())
    },
    suggestion: |wrapper| {
        let kind = wrapper.read(VAR_INT)?;
        if kind == 4 {
            wrapper.read(STRING_ARRAY)?;
        }
        let name = match kind {
            1 => "minecraft:available_sounds",
            2 => "minecraft:summonable_entities",
            3 => "minecraft:post_effects",
            _ => "minecraft:ask_server",
        };
        wrapper.write(STRING, name.into());
        Ok(())
    },
    quotable_string: command::quotable_string_1_19,
    ..command::COMMANDS_26_4
};

fn air_particle() -> Particle {
    let id = tables::V26_4_TO_26_3.particles.as_ref().and_then(|it| it.mapped_id("block")).unwrap_or(-1);
    Particle { id, argument: Argument::BlockState(0) }
}

fn empty_sound() -> Holder<SoundEvent> {
    Holder::Direct(SoundEvent { identifier: "intentionally_empty".into(), fixed_range: None })
}

fn handle_explosion(wrapper: &mut Wrapper<'_>, _: &mut Context<'_>) -> Result<(), Error> {
    wrapper.reset_reader();
    particle::explosion(wrapper)?;
    wrapper.write(BOOLEAN, false); // The player is moved by another packet
    if wrapper.read(BOOLEAN)? {
        wrapper.passthrough(&TYPES_26_3.particle)?;
    } else {
        wrapper.write(&TYPES_26_3.particle, air_particle());
    }
    let sound = wrapper.read(OPTIONAL_SOUND_EVENT)?;
    let has_sound = sound.is_some();
    wrapper.write(SOUND_EVENT, sound.unwrap_or_else(empty_sound));
    for _ in 0..*wrapper.passthrough(VAR_INT)? {
        wrapper.passthrough(&TYPES_26_3.particle)?;
        wrapper.passthrough(FLOAT)?; // Scale
        wrapper.passthrough(FLOAT)?; // Speed
        wrapper.passthrough(VAR_INT)?; // How often it is chosen
    }
    wrapper.write(BOOLEAN, has_sound);
    Ok(())
}

/// Only an explosion can move the player of 26.3 in addition, so there is one far away that nobody hears or sees
fn handle_motion(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let entity = wrapper.read(VAR_INT)?;
    let motion = wrapper.read(LOW_PRECISION_VECTOR)?;
    if context.world().client_entity != Some(entity) {
        wrapper.cancel();
        return Ok(());
    }
    for coordinate in [0.0, 20_000.0, 0.0] {
        wrapper.write(DOUBLE, coordinate);
    }
    wrapper.write(FLOAT, 0.0); // Power
    wrapper.write(INT, 0); // Number of blocks
    wrapper.write(BOOLEAN, true);
    for part in [motion.x, motion.y, motion.z] {
        wrapper.write(DOUBLE, part);
    }
    wrapper.write(&TYPES_26_3.particle, air_particle());
    wrapper.write(SOUND_EVENT, empty_sound());
    wrapper.write(VAR_INT, 0); // Particles of blocks
    wrapper.write(BOOLEAN, false); // Sound
    Ok(())
}

fn options(context: &mut Context<'_>, bits: i8) -> Result<Options, Error> {
    Ok(Options { bits, compression_threshold: context.storage::<Storage>()?.compression_threshold })
}

fn register_login(registry: &mut Registry) {
    registry.register(login::SETUP_COMPRESSION, |wrapper, context| {
        wrapper.cancel();
        context.storage::<Storage>()?.compression_threshold = wrapper.read(VAR_INT)?;
        Ok(())
    });
    registry.register(login::LOGIN_FINISHED, |wrapper, context| {
        wrapper.passthrough(UUID)?;
        wrapper.passthrough(STRING)?; // Name
        wrapper.passthrough(PROFILE_PROPERTY_ARRAY)?;
        wrapper.passthrough(UUID)?; // Session
        let applied = wrapper.read(BYTE)?;
        let options = options(context, Options::COMPRESSION)?;
        if applied & Options::COMPRESSION != 0 && options.compression_threshold != -1 {
            context.output(Output::ReadFromServer(options));
            context.storage::<Storage>()?.is_compression_pending = true;
        }
        Ok(())
    });
    registry.register(serverbound_login::HELLO, |wrapper, context| {
        let username = wrapper.passthrough(STRING)?.clone();
        context.storage::<Storage>()?.username = Some(username);
        Ok(())
    });
    // Our side has made the packet itself, so it is already the one of the server
    registry.register(serverbound_login::ENCRYPTION_KEY, |_, _| Ok(()));
    registry.register(login::KEY, |wrapper, context| {
        let (salt, server_id) = (wrapper.read(LONG)?, wrapper.read(STRING)?);
        let (server_key, should_authenticate) = (wrapper.read(BYTE_ARRAY_PRIMITIVE)?, wrapper.read(BOOLEAN)?);
        wrapper.cancel();
        let username = context.storage::<Storage>()?.username.clone().ok_or(ErrorKind::Malformed("a login without a name"))?;
        let protocol = context.route().server();
        context.exchange_keys(
            KeyRequest::X25519 { salt, server_id, server_key, username, protocol, should_authenticate },
            |wrapper, key, proof| {
                wrapper.write(BYTE_ARRAY_PRIMITIVE, key);
                wrapper.write(KEY_SIGNATURE_BYTES, proof);
            },
        );
        Ok(())
    });
    registry.register(serverbound_login::LOGIN_ACKNOWLEDGED, |wrapper, context| {
        if std::mem::take(&mut context.storage::<Storage>()?.is_compression_pending) {
            context.send_now(wrapper)?;
            let options = options(context, Options::COMPRESSION)?;
            context.output(Output::WriteToServer(options));
        }
        Ok(())
    });
    registry.register(login::APPLY_OPTIONS, |wrapper, context| {
        wrapper.cancel();
        let bits = wrapper.read(BYTE)?;
        let options = options(context, bits)?;
        context.output(Output::ReadFromServer(options));
        context.send_to_server(Wrapper::new(serverbound_login::OPTIONS_APPLIED))?;
        context.output(Output::WriteToServer(options));
        Ok(())
    });
}

// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v26_4to26_3/rewriter/EntityPacketRewriter26_4.java
fn register_entities(registry: &mut Registry) {
    registry.append(play::RESPAWN, |wrapper, _| {
        wrapper.reset_reader();
        wrapper.passthrough(VAR_INT)?; // Dimension
        wrapper.passthrough(STRING)?; // World
        write_seed(wrapper)
    });
    registry.append(play::LOGIN, |wrapper, _| {
        wrapper.reset_reader();
        wrapper.passthrough(INT)?; // Entity
        entity::passthrough_login(wrapper)?;
        wrapper.passthrough(VAR_INT)?; // Dimension
        wrapper.passthrough(STRING)?; // World
        write_seed(wrapper)
    });
    registry.register(serverbound_play_26_3::PLAYER_ACTION, |wrapper, _| {
        let action = wrapper.passthrough(VAR_INT)?;
        if *action >= CANCEL_USE_ITEM {
            *action = action.wrapping_add(1);
        }
        Ok(())
    });
    for packet in [play::MOVE_ENTITY_POS, play::MOVE_ENTITY_POS_ROT] {
        registry.register(packet, |wrapper, _| {
            wrapper.passthrough(VAR_INT)?; // Entity
            if *wrapper.passthrough(VAR_INT)? >> 1 != 0 {
                wrapper.read(BOOLEAN)?; // Start immediately
            }
            Ok(())
        });
    }
    registry.register(play::ENTITY_POSITION_SYNC, |wrapper, context| {
        let entity = *wrapper.passthrough(VAR_INT)?;
        if *wrapper.passthrough(VAR_INT)? == 1 {
            for _ in 0..*wrapper.passthrough(VAR_INT)? {
                passthrough_position(wrapper)?;
                wrapper.passthrough(VAR_INT)?; // Ticks
            }
            wrapper.read(BOOLEAN)?; // Start immediately
        } else {
            passthrough_position(wrapper)?;
        }
        wrapper.passthrough(FLOAT)?; // Yaw
        wrapper.passthrough(FLOAT)?; // Pitch
        let head = wrapper.read(FLOAT)?;
        wrapper.passthrough(BOOLEAN)?; // On the ground
        let mut rotate = Wrapper::new(clientbound_play_26_3::ROTATE_HEAD);
        rotate.write(VAR_INT, entity);
        rotate.write(BYTE, f64::from(head * 256.0 / 360.0).floor() as i32 as i8);
        context.send(rotate)
    });
    registry.register(play::DEBUG_ENTITY_VALUE, |wrapper, _| {
        wrapper.passthrough(VAR_INT)?; // Entity
        let subscription = *wrapper.passthrough(VAR_INT)?;
        if !*wrapper.passthrough(BOOLEAN)? || subscription != ENTITY_PATHS {
            return Ok(());
        }
        wrapper.passthrough(BOOLEAN)?; // Reached
        wrapper.passthrough(INT)?; // The next node
        wrapper.passthrough(BLOCK_POSITION1_14)?; // Target
        for _ in 0..4 {
            passthrough_nodes(wrapper)?;
        }
        wrapper.passthrough(FLOAT)?; // How far apart nodes can be
        wrapper.read(VAR_INT)?; // How long the entity has been stuck
        Ok(())
    });
}

fn passthrough_position(wrapper: &mut Wrapper<'_>) -> Result<(), Error> {
    for _ in 0..3 {
        wrapper.passthrough(DOUBLE)?;
    }
    Ok(())
}

fn passthrough_nodes(wrapper: &mut Wrapper<'_>) -> Result<(), Error> {
    for _ in 0..*wrapper.passthrough(VAR_INT)? {
        for _ in 0..3 {
            wrapper.passthrough(INT)?; // Position
        }
        wrapper.passthrough(FLOAT)?; // Walked distance
        wrapper.passthrough(FLOAT)?; // How bad it is
        wrapper.passthrough(BOOLEAN)?; // Closed
        wrapper.passthrough(VAR_INT)?; // Type
        wrapper.passthrough(FLOAT)?; // Cost
    }
    Ok(())
}

/// The client gets no seed, and no world is the debug world
fn write_seed(wrapper: &mut Wrapper<'_>) -> Result<(), Error> {
    wrapper.write(LONG, 0);
    wrapper.passthrough(VAR_INT)?; // Gamemode
    wrapper.passthrough(OPTIONAL_VAR_INT)?; // The one before
    wrapper.write(BOOLEAN, false); // Debug
    Ok(())
}
