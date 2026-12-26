//! Server 26.3, client 26.4

pub(super) mod items;
mod max_damage;

use crate::data::{EntityTypes, StepData, tables};
use crate::item::components::{ITEMS_26_3, ITEMS_26_4};
use crate::item::hashed::HashedItem;
use crate::item::{Item, ItemTypes};
use crate::key::strip_minecraft_namespace;
use crate::nbt::{Compound, Tag};
use crate::packets::{
    clientbound_configuration_26_3 as configuration, clientbound_configuration_26_4, clientbound_login as login,
    clientbound_play_26_3 as play, clientbound_play_26_4, serverbound_configuration_1_21_9, serverbound_handshake, serverbound_login,
    serverbound_play_26_3,
};
use crate::protocol::{PacketSets, Protocol, Registry};
use crate::rewriter::nbt::{self, MISSING};
use crate::rewriter::{Rewriters, Rules, entity, registry};
use crate::state::Note;
use crate::types::{
    BLOCK_POSITION1_14, BOOLEAN, BYTE, DOUBLE, FLOAT, Holder, INT, LONG, OPTIONAL_VAR_INT, PROFILE_PROPERTY_ARRAY, RegistryEntry,
    SOUND_EVENT, STRING, UUID, VAR_INT,
};
use crate::{Context, Error, ErrorKind, Options, ProtocolVersion, Wrapper};
use max_damage::max_damage;

static PACKETS: PacketSets = PacketSets {
    clientbound_from: &[play::ALL, configuration::ALL, login::ALL],
    clientbound_to: &[clientbound_play_26_4::ALL, clientbound_configuration_26_4::ALL, login::ALL],
    serverbound_from: SERVERBOUND,
    serverbound_to: SERVERBOUND,
};

pub(super) static SERVERBOUND: &[&crate::PacketSet] =
    &[serverbound_play_26_3::ALL, serverbound_configuration_1_21_9::ALL, serverbound_login::ALL, serverbound_handshake::ALL];

const ENTITY_PATHS: i32 = 5;
pub(super) const CANCEL_USE_ITEM: i32 = 7;

// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v26_3to26_4/storage/ProtocolStorables26_4.java
#[derive(Default)]
struct Storage {
    biome_zoom_seed: i64,
}

struct Rewriters26_4;

impl Rewriters for Rewriters26_4 {
    fn data(&self) -> &'static StepData {
        &tables::V26_3_TO_26_4
    }

    fn is_backwards(&self) -> bool {
        false
    }

    fn entity_types(&self) -> &'static EntityTypes {
        &tables::ENTITY_TYPES_26_4
    }

    fn added_entries(&self) -> &'static [(&'static str, fn() -> Vec<RegistryEntry>)] {
        &[("jukebox_song", || vec![jukebox_song("flurry")])]
    }

    fn handle_registry_entry(&self, registry: &str, entry: &mut Tag) -> Result<(), Error> {
        if registry != "dimension_type" {
            return Ok(());
        }
        let entry = entry.as_compound_mut().ok_or(MISSING)?;
        if nbt::text(entry, "skybox").is_some_and(|it| it != "overworld") {
            return Ok(());
        }
        if nbt::compound(entry, "attributes").is_none() {
            entry.put("attributes", Tag::Compound(Compound::new()));
        }
        if let Some(attributes) = nbt::compound(entry, "attributes")
            && !nbt::contains(attributes, "visual/has_sky_occluder")
        {
            attributes.put("minecraft:visual/has_sky_occluder", Tag::Byte(1));
        }
        Ok(())
    }

    // Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v26_3to26_4/rewriter/RegistryDataRewriter26_4.java
    fn handle_dialog_body(&self, body: &mut Compound) -> Result<(), Error> {
        if !nbt::is_key(nbt::text(body, "type").as_deref(), "item")? {
            return Ok(());
        }
        let Some(components) = nbt::compound(body, "item").and_then(|it| nbt::compound(it, "components")) else { return Ok(()) };
        if nbt::find_compound(components, "tooltip_display").is_none() {
            components.put("minecraft:tooltip_display", Tag::Compound(Compound::new()));
        }
        if let Some(display) = nbt::find_compound(components, "tooltip_display") {
            display.put("split_lines", Tag::Byte(0));
        }
        Ok(())
    }

    // Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v26_3to26_4/rewriter/ComponentRewriter26_4.java
    fn handle_show_item(&self, id: &str, components: &mut Compound) {
        let Some(damage) = nbt::find_number(components, "damage") else { return };
        if nbt::contains(components, "unbreakable") {
            return;
        }
        let max_damage = nbt::find_number(components, "max_damage").unwrap_or_else(|| {
            let id = self.data().items.as_ref().and_then(|it| it.mapped_id(id));
            max_damage(id.unwrap_or(-1))
        });
        if max_damage > 0 && damage >= max_damage {
            let is_full = components.contains("minecraft:damage");
            components.put(if is_full { "minecraft:damage" } else { "damage" }, Tag::Int(max_damage - 1));
        }
    }

    fn item_types(&self) -> Option<(&'static ItemTypes, &'static ItemTypes)> {
        Some((&ITEMS_26_3, &ITEMS_26_4))
    }

    fn backup_name(&self) -> &'static str {
        "VV|Protocol26_3To26_4"
    }

    fn hashes_items(&self) -> bool {
        true
    }

    fn restore_item(&self, rules: Rules, item: &mut Item, custom: &mut Compound) -> Result<(), Error> {
        items::restore(rules, item, custom);
        Ok(())
    }

    fn handle_hashed_item(&self, item: &mut HashedItem) {
        items::handle_hashed(self.data(), item);
    }

    fn item_to_client(&self, rules: Rules, item: &mut Item) -> Result<(), Error> {
        items::to_client(rules, item)
    }

    fn item_to_server(&self, rules: Rules, item: &mut Item) -> Result<(), Error> {
        items::to_server(rules, item)
    }
}

/// `createJukeboxPlayableEntry`
fn jukebox_song(name: &str) -> RegistryEntry {
    let mut description = Compound::new();
    description.put("translate", Tag::String(format!("jukebox_song.minecraft.{name}").into()));
    let mut song = Compound::new();
    song.put("description", Tag::Compound(description));
    song.put("sound_event", Tag::String(format!("music_disc.{name}").into()));
    song.put("length_in_seconds", Tag::Float(175.0));
    song.put("comparator_output", Tag::Int(10));
    RegistryEntry { key: name.into(), tag: Some(Tag::Compound(song)) }
}

// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v26_3to26_4/Protocol26_3To26_4.java
pub(crate) struct Protocol26_3To26_4;

impl Protocol for Protocol26_3To26_4 {
    fn name(&self) -> &'static str {
        "Protocol26_3To26_4"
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
        registry.append(play::LEVEL_EVENT, handle_level_event);
        for transfer in [play::TRANSFER, configuration::TRANSFER] {
            registry.register(transfer, |wrapper, _| {
                wrapper.passthrough(STRING)?; // Host
                wrapper.passthrough(VAR_INT)?; // Port
                wrapper.write(VAR_INT, 0); // Properties
                Ok(())
            });
        }
        registry.not_ported(play::CHUNKS_BIOMES, "chunks");
        registry.replace(play::COMMANDS, |_, _| Err(ErrorKind::NotPorted("the commands").into()));
        registry.replace(play::EXPLODE, |_, _| Err(ErrorKind::NotPorted("particles").into()));
        registry.append(configuration::FINISH_CONFIGURATION, |_, context| {
            for (name, file) in
                [("block_sound_set", tables::BLOCK_SOUND_SET_REGISTRY_26_4), ("dispense_behavior", tables::DISPENSE_BEHAVIOR_REGISTRY_26_4)]
            {
                registry::send(context, configuration::REGISTRY_DATA, name, registry::entries_from_file(file)?)?;
            }
            Ok(())
        });
        registry.register(serverbound_configuration_1_21_9::CUSTOM_PAYLOAD, |wrapper, _| {
            // Clients send it during the configuration, older ones never did
            if strip_minecraft_namespace(wrapper.passthrough(STRING)?) == "mod_list" {
                wrapper.cancel();
            }
            Ok(())
        });
        register_login(registry);
    }
}

fn register_login(registry: &mut Registry) {
    registry.register(serverbound_handshake::CLIENT_INTENTION, |wrapper, _| {
        wrapper.passthrough(VAR_INT)?; // Protocol version
        strip_query(wrapper.passthrough(STRING)?);
        Ok(())
    });
    registry.register(login::LOGIN_FINISHED, |wrapper, _| {
        wrapper.passthrough(UUID)?;
        wrapper.passthrough(STRING)?; // Name
        wrapper.passthrough(PROFILE_PROPERTY_ARRAY)?;
        wrapper.passthrough(UUID)?; // Session
        wrapper.write(BYTE, 0); // Options to apply
        Ok(())
    });
    registry.register(serverbound_login::HELLO, |wrapper, _| wrapper.passthrough(STRING).map(|_| ())); // Name
    registry.not_ported(login::KEY, "the exchange of keys");
    // Our side has made the packet itself, so it is already the one of the server
    registry.register(serverbound_login::ENCRYPTION_KEY, |_, _| Ok(()));
    registry.register(serverbound_login::OPTIONS_APPLIED, |wrapper, _| {
        wrapper.cancel();
        Ok(())
    });
    registry.register(login::SETUP_COMPRESSION, |wrapper, context| {
        context.send_now(wrapper)?;
        let mut apply = Wrapper::new(login::APPLY_OPTIONS);
        apply.write(BYTE, Options::COMPRESSION);
        context.send(apply)
    });
}

/// Clients of 26.4 may have parameters behind the address. What a proxy has put behind a zero stays.
fn strip_query(host: &mut String) {
    if host.encode_utf16().count() <= 255 && host.contains("///") {
        return;
    }
    let end = host.find('\0').unwrap_or(host.len());
    let start = host.get(..end).and_then(|it| it.find('?'));
    if let Some(start) = start {
        host.replace_range(start..end, "");
    }
}

// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v26_3to26_4/rewriter/EntityPacketRewriter26_4.java
fn register_entities(registry: &mut Registry) {
    registry.append(play::RESPAWN, |wrapper, context| {
        wrapper.reset_reader();
        wrapper.passthrough(VAR_INT)?; // Dimension
        wrapper.passthrough(STRING)?; // World
        store_seed(wrapper, context)
    });
    registry.append(play::LOGIN, |wrapper, context| {
        wrapper.reset_reader();
        wrapper.passthrough(INT)?; // Entity
        entity::passthrough_login(wrapper)?;
        wrapper.passthrough(VAR_INT)?; // Dimension
        wrapper.passthrough(STRING)?; // World
        store_seed(wrapper, context)
    });
    registry.register(serverbound_play_26_3::PLAYER_ACTION, |wrapper, _| {
        let action = wrapper.passthrough(VAR_INT)?;
        if *action >= CANCEL_USE_ITEM {
            *action -= 1; // To cancel is to release
        }
        Ok(())
    });
    for packet in [play::MOVE_ENTITY_POS, play::MOVE_ENTITY_POS_ROT] {
        registry.register(packet, |wrapper, context| {
            wrapper.passthrough(VAR_INT)?; // Entity
            if *wrapper.passthrough(VAR_INT)? >> 1 != 0 {
                wrapper.write(BOOLEAN, starts_immediately(context));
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
            wrapper.write(BOOLEAN, starts_immediately(context));
        } else {
            passthrough_position(wrapper)?;
        }
        let yaw = *wrapper.passthrough(FLOAT)?;
        wrapper.passthrough(FLOAT)?; // Pitch
        let Some(Note::HeadYaw(head)) = context.note(entity) else {
            wrapper.write(FLOAT, yaw);
            return Ok(());
        };
        wrapper.write(FLOAT, f32::from(head) * 360.0 / 256.0);
        Ok(())
    });
    registry.append(play::ADD_ENTITY, |wrapper, context| {
        context.set_note(*wrapper.get(VAR_INT, 0)?, Note::HeadYaw(*wrapper.get(BYTE, 2)?));
        Ok(())
    });
    registry.register(play::ROTATE_HEAD, |wrapper, context| {
        let entity = *wrapper.passthrough(VAR_INT)?;
        context.set_note(entity, Note::HeadYaw(*wrapper.passthrough(BYTE)?));
        Ok(())
    });
    registry.register(play::DEBUG_ENTITY_VALUE, |wrapper, _| {
        wrapper.passthrough(VAR_INT)?; // Entity
        let subscription = *wrapper.passthrough(VAR_INT)?;
        if *wrapper.passthrough(BOOLEAN)? && subscription == ENTITY_PATHS {
            wrapper.passthrough_all()?; // The path and how far apart its nodes can be
            wrapper.write(VAR_INT, 0); // How long the entity has been stuck
        }
        Ok(())
    });
}

fn passthrough_position(wrapper: &mut Wrapper<'_>) -> Result<(), Error> {
    for _ in 0..3 {
        wrapper.passthrough(DOUBLE)?;
    }
    Ok(())
}

/// `immediateSteppedInterpolation`
fn starts_immediately(context: &Context<'_>) -> bool {
    context.route().server() < ProtocolVersion::V26_3
}

/// Takes the seed and whether it is the debug world out of the packet. The client doesn't make the borders of biomes itself any more.
fn store_seed(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    context.storage::<Storage>()?.biome_zoom_seed = wrapper.read(LONG)?;
    wrapper.passthrough(VAR_INT)?; // Gamemode
    wrapper.passthrough(OPTIONAL_VAR_INT)?; // The one before
    wrapper.read(BOOLEAN)?; // Debug
    Ok(())
}

/// Some events were nothing but a sound. The client has none of them any more.
// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v26_3to26_4/rewriter/BlockItemPacketRewriter26_4.java
fn handle_level_event(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    const BLOCKS: i32 = 4;
    const NEUTRAL: i32 = 6;
    wrapper.reset_reader();
    let id = wrapper.read(INT)?;
    let (sound, source, volume, pitch) = match id {
        1002 => ("block.dispenser.launch", BLOCKS, 1.0, 1.2),
        1004 => ("entity.firework_rocket.shoot", NEUTRAL, 1.0, 1.2),
        1051 => ("entity.wind_charge.throw", BLOCKS, 0.5, 0.4 / (context.random_f32() * 0.4 + 0.8)),
        _ => {
            wrapper.write(INT, id);
            return Ok(());
        }
    };
    let position = wrapper.read(BLOCK_POSITION1_14)?;
    wrapper.read(INT)?; // Data
    wrapper.read(BOOLEAN)?; // Global
    let sounds = tables::V26_3_TO_26_4.sounds.as_ref();
    let sound = sounds.and_then(|it| it.mapped_id(sound)).ok_or(ErrorKind::Malformed("a sound"))?;
    wrapper.set_packet_type(clientbound_play_26_4::SOUND);
    wrapper.write(SOUND_EVENT, Holder::Id(sound));
    wrapper.write(VAR_INT, source);
    for coordinate in [position.x, position.y, position.z] {
        wrapper.write(INT, coordinate.wrapping_mul(8).wrapping_add(4));
    }
    wrapper.write(FLOAT, volume);
    wrapper.write(FLOAT, pitch);
    wrapper.write(LONG, context.random_i64());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parameters_are_no_part_of_an_address() {
        for (host, expected) in [
            ("localhost", "localhost"),
            ("localhost?a=b?c", "localhost"),
            ("localhost?a=b\x00127.0.0.1?x", "localhost\x00127.0.0.1?x"),
            ("floodgate///x?y", "floodgate///x?y"),
        ] {
            let mut host = host.to_owned();
            strip_query(&mut host);
            assert_eq!(host, expected);
        }
    }
}
