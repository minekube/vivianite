//! Server 26.4, client 26.4.1

use crate::key::KeyMappings;
use crate::packets::{clientbound_configuration_26_4, clientbound_play_26_4, serverbound_configuration_1_21_9, serverbound_play_26_3};
use crate::protocol::{PacketSets, Protocol, Registry};
use crate::types::{STRING, VAR_INT};

pub(crate) static PACKETS: PacketSets = PacketSets {
    clientbound_from: &[clientbound_play_26_4::ALL, clientbound_configuration_26_4::ALL],
    clientbound_to: &[clientbound_play_26_4::ALL, clientbound_configuration_26_4::ALL],
    serverbound_from: &[serverbound_play_26_3::ALL, serverbound_configuration_1_21_9::ALL],
    serverbound_to: &[serverbound_play_26_3::ALL, serverbound_configuration_1_21_9::ALL],
};

// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v26_4to26_4_1/Protocol26_4To26_4_1.java
pub(crate) struct Protocol26_4To26_4_1;

impl Protocol for Protocol26_4To26_4_1 {
    fn name(&self) -> &'static str {
        "Protocol26_4To26_4_1"
    }

    fn packets(&self) -> &'static PacketSets {
        &PACKETS
    }

    #[allow(private_interfaces)]
    fn register(&self, registry: &mut Registry) {
        registry.register(serverbound_play_26_3::SET_GAME_RULE, |wrapper, _| {
            let size = *wrapper.passthrough(VAR_INT)?;
            let mut mapped_size = 0;
            for _ in 0..size {
                match GAME_RULES.id_to_key(wrapper.read(VAR_INT)?) {
                    Some(game_rule) => {
                        wrapper.write(STRING, game_rule.into());
                        wrapper.passthrough(STRING)?; // Value
                        mapped_size += 1;
                    }
                    None => {
                        wrapper.read(STRING)?;
                    }
                }
            }
            if size != mapped_size {
                wrapper.set(VAR_INT, 0, mapped_size)?;
            }
            Ok(())
        });
    }
}

// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v26_4to26_4_1/data/GameRules26_4_1.java
pub(crate) static GAME_RULES: KeyMappings = KeyMappings(&[
    "advance_time",
    "advance_weather",
    "allow_entering_nether_using_portals",
    "block_drops",
    "block_explosion_drop_decay",
    "command_blocks_work",
    "command_block_output",
    "drowning_damage",
    "elytra_movement_check",
    "ender_pearls_vanish_on_death",
    "entity_drops",
    "fall_damage",
    "fire_damage",
    "fire_spread_radius_around_player",
    "forgive_dead_players",
    "freeze_damage",
    "global_sound_events",
    "immediate_respawn",
    "keep_inventory",
    "lava_source_conversion",
    "limited_crafting",
    "locator_bar",
    "log_admin_commands",
    "max_block_modifications",
    "max_command_forks",
    "max_command_sequence_length",
    "max_entity_cramming",
    "max_minecart_speed",
    "max_snow_accumulation_height",
    "mob_drops",
    "mob_explosion_drop_decay",
    "mob_griefing",
    "natural_health_regeneration",
    "player_movement_check",
    "players_nether_portal_creative_delay",
    "players_nether_portal_default_delay",
    "players_sleeping_percentage",
    "projectiles_can_break_blocks",
    "pvp",
    "raids",
    "random_tick_speed",
    "reduced_debug_info",
    "respawn_radius",
    "send_command_feedback",
    "show_advancement_messages",
    "show_death_messages",
    "spawner_blocks_work",
    "spawn_mobs",
    "spawn_monsters",
    "spawn_patrols",
    "spawn_phantoms",
    "spawn_wandering_traders",
    "spawn_wardens",
    "spectators_generate_chunks",
    "spread_vines",
    "tnt_explodes",
    "tnt_explosion_drop_decay",
    "universal_anger",
    "water_source_conversion",
]);
