//! Which packets are handled in which versions

use super::{Group, Shared};
use crate::packet::{Direction, State};
use crate::protocol::Registry;
use crate::rewriter::{
    attribute, block, command, entity, entity_data, item_packets as items, particle, recipe, registry, sound, statistics, tag,
    text_packets as texts,
};
use crate::{Context, Error, ProtocolVersion, Wrapper};
use Direction::{Clientbound, Serverbound};
use State::{Configuration, Login, Play};

/// Sorted by their beginning. Ranges that end before 26.3 come with the steps that need them.
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocol/shared_registration/VersionedTemplateGroup.java
// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocol/shared_registration/def/DefaultRegistrations.java
pub(super) static GROUPS: &[Group] = &[
    since(ProtocolVersion::V1_13, statistics),
    since(ProtocolVersion::V1_14, stop_sound),
    range(ProtocolVersion::V1_19_4, ProtocolVersion::V26_4, commands_1_19_4),
    since(ProtocolVersion::V1_19_3, sounds_1_19_3),
    since(ProtocolVersion::V1_20_2, tags_1_20_2),
    since(ProtocolVersion::V1_20_2, |shared| {
        if shared.has_added() {
            configuration_state_switching(shared.registry);
        }
    }),
    since(ProtocolVersion::V1_21, blocks_1_21),
    since(ProtocolVersion::V1_21, registry_data_1_21),
    since(ProtocolVersion::V1_21, attributes_1_21),
    since(ProtocolVersion::V1_21_2, recipes_1_21_2),
    range(ProtocolVersion::V26_3, ProtocolVersion::V26_4, entities_26_3),
    since(ProtocolVersion::V26_3, items_26_3),
    range(ProtocolVersion::V26_3, ProtocolVersion::V26_4, particles_26_3),
    since(ProtocolVersion::V26_3, texts_26_3),
    since(ProtocolVersion::V26_4, entities_26_4),
    since(ProtocolVersion::V26_4, particles_26_4),
    since(ProtocolVersion::V26_4, commands_26_4),
];

const fn since(min: ProtocolVersion, register: fn(&mut Shared<'_>)) -> Group {
    Group { min, max: None, register }
}

const fn range(min: ProtocolVersion, max: ProtocolVersion, register: fn(&mut Shared<'_>)) -> Group {
    Group { min, max: Some(max), register }
}

// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocol/shared_registration/def/registry/RegistryRegistrations.java

fn statistics(shared: &mut Shared<'_>) {
    shared.clientbound(Play, &[("AWARD_STATS", statistics::register)]);
}

fn stop_sound(shared: &mut Shared<'_>) {
    shared.clientbound(Play, &[("STOP_SOUND", sound::register_stop_sound)]);
}

fn sounds_1_19_3(shared: &mut Shared<'_>) {
    shared.clientbound(Play, &[("SOUND", sound::register_sound_1_19_3), ("SOUND_ENTITY", sound::register_sound_1_19_3)]);
}

fn attributes_1_21(shared: &mut Shared<'_>) {
    shared.clientbound(Play, &[("UPDATE_ATTRIBUTES", attribute::register_1_21)]);
}

fn tags_1_20_2(shared: &mut Shared<'_>) {
    let register: super::Register = |registry, rules, packet| {
        registry.register(packet, move |wrapper, context| tag::handle_generic(rules, wrapper, context));
    };
    shared.clientbound(Play, &[("UPDATE_TAGS", register)]);
    if shared.has_added() {
        shared.clientbound(Configuration, &[("UPDATE_TAGS", register)]);
    }
}

fn commands_1_19_4(shared: &mut Shared<'_>) {
    shared.clientbound(Play, &[("COMMANDS", command::register_1_19_4)]);
}

fn commands_26_4(shared: &mut Shared<'_>) {
    shared.clientbound(Play, &[("COMMANDS", command::register_26_4)]);
    if shared.has_added() {
        shared.clientbound(Configuration, &[("COMMANDS", command::register_26_4)]);
    }
}

fn registry_data_1_21(shared: &mut Shared<'_>) {
    shared.clientbound(Configuration, &[("REGISTRY_DATA", registry::register)]);
}

fn recipes_1_21_2(shared: &mut Shared<'_>) {
    shared.clientbound(
        Play,
        &[("UPDATE_RECIPES", recipe::register_update_recipes), ("PLACE_GHOST_RECIPE", recipe::register_place_ghost_recipe)],
    );
    if shared.has_added() {
        shared.clientbound(Play, &[("RECIPE_BOOK_ADD", recipe::register_recipe_book_add)]);
    }
}

// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocol/shared_registration/def/block/BlockRegistrations.java
fn blocks_1_21(shared: &mut Shared<'_>) {
    shared.clientbound(
        Play,
        &[
            ("BLOCK_EVENT", block::register_block_event),
            ("BLOCK_UPDATE", block::register_block_update),
            ("BLOCK_ENTITY_DATA", block::register_block_entity_data_1_18),
            ("LEVEL_CHUNK_WITH_LIGHT", block::register_level_chunk_1_18),
            ("LEVEL_EVENT", block::register_level_event_1_21),
            ("SECTION_BLOCKS_UPDATE", block::register_section_blocks_update_1_20),
        ],
    );
}

// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocol/shared_registration/def/entity/EntityRegistrations.java

fn entities_26_3(shared: &mut Shared<'_>) {
    common_entities_26_3(shared);
    shared.clientbound(
        Play,
        &[
            ("LOGIN", |registry, rules, packet| entity::register_login(registry, rules, packet, true)),
            ("RESPAWN", |registry, rules, packet| entity::register_respawn(registry, rules, packet, true)),
        ],
    );
}

fn entities_26_4(shared: &mut Shared<'_>) {
    common_entities_26_3(shared);
    shared.clientbound(
        Play,
        &[
            ("LOGIN", |registry, rules, packet| entity::register_login(registry, rules, packet, false)),
            ("RESPAWN", |registry, rules, packet| entity::register_respawn(registry, rules, packet, false)),
        ],
    );
}

fn common_entities_26_3(shared: &mut Shared<'_>) {
    shared.clientbound(
        Play,
        &[
            ("SET_ENTITY_DATA", entity_data::register),
            ("REMOVE_ENTITIES", |registry, rules, packet| entity::register_remove_entities(registry, rules, packet)),
            ("GAME_EVENT", |registry, _, packet| entity::register_game_event(registry, packet)),
            ("PLAYER_ABILITIES", |registry, _, packet| entity::register_player_abilities(registry, packet)),
            ("ADD_ENTITY", entity::register_tracker_with_data_1_21_9),
            ("UPDATE_MOB_EFFECT", entity::register_mob_effect),
            ("REMOVE_MOB_EFFECT", entity::register_mob_effect),
        ],
    );
}

fn items_26_3(shared: &mut Shared<'_>) {
    shared.clientbound(
        Play,
        &[
            ("CONTAINER_SET_SLOT", items::register_set_slot_1_21_2),
            ("CONTAINER_SET_CONTENT", items::register_set_content_1_21_2),
            ("COOLDOWN", items::register_cooldown_1_21_2),
            ("SET_EQUIPMENT", items::register_set_equipment),
            ("OPEN_SCREEN", items::register_open_screen),
            ("MERCHANT_OFFERS", items::register_merchant_offers_1_20_5),
            ("SET_PLAYER_INVENTORY", items::register_set_player_inventory),
            ("SET_CURSOR_ITEM", items::register_set_cursor_item),
            ("SHOW_DIALOG", items::register_show_dialog),
            ("UPDATE_ADVANCEMENTS", |registry, rules, packet| items::register_advancements(registry, rules, packet, false)),
        ],
    );
    shared.clientbound(Configuration, &[("SHOW_DIALOG", items::register_show_dialog_direct)]);
    shared.register(
        Play,
        Serverbound,
        &[
            ("CONTAINER_CLICK", items::register_container_click_1_21_5),
            ("SET_CREATIVE_MODE_SLOT", items::register_set_creative_mode_slot_1_21_5),
        ],
    );
}

fn particles_26_3(shared: &mut Shared<'_>) {
    shared
        .clientbound(Play, &[("LEVEL_PARTICLES", particle::register_level_particles_26_3), ("EXPLODE", particle::register_explode_1_21_9)]);
}

fn particles_26_4(shared: &mut Shared<'_>) {
    shared.clientbound(Play, &[("LEVEL_PARTICLES", particle::register_level_particles_26_3), ("EXPLODE", particle::register_explode_26_4)]);
}

fn texts_26_3(shared: &mut Shared<'_>) {
    shared.clientbound(
        Play,
        &[
            ("DISCONNECT", texts::register_component),
            ("SET_ACTION_BAR_TEXT", texts::register_component),
            ("SET_TITLE_TEXT", texts::register_component),
            ("SET_SUBTITLE_TEXT", texts::register_component),
            ("BOSS_EVENT", texts::register_boss_event),
            ("TAB_LIST", texts::register_tab_list),
            ("SET_OBJECTIVE", texts::register_set_objective),
            ("SET_SCORE", texts::register_set_score_1_20_3),
            ("SYSTEM_CHAT", texts::register_component),
            ("PLAYER_COMBAT_KILL", texts::register_player_combat_kill_1_20),
            ("SERVER_DATA", texts::register_component),
            ("SET_PLAYER_TEAM", texts::register_set_player_team_26_2),
            ("DISGUISED_CHAT", texts::register_disguised_chat),
            ("PLAYER_INFO_UPDATE", texts::register_player_info_update_1_21_4),
            ("PLAYER_CHAT", texts::register_player_chat_26_3),
        ],
    );
    shared.clientbound(Configuration, &[("DISCONNECT", texts::register_component)]);
    shared.clientbound(Login, &[("LOGIN_DISCONNECT", texts::register_login_disconnect)]);
}

// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocol/shared_registration/def/base/ConfigurationRegistrations.java
pub(crate) fn configuration_state_switching(registry: &mut Registry) {
    let rules = registry.rules;
    let registry_data = registry.mapped("REGISTRY_DATA", Configuration);
    always(registry, Play, Serverbound, "CONFIGURATION_ACKNOWLEDGED", |_, context| {
        context.connection.client_state = Configuration;
        Ok(())
    });
    always(registry, Play, Clientbound, "START_CONFIGURATION", move |_, context| {
        context.connection.server_state = Configuration;
        rules.map_or(Ok(()), |it| crate::rewriter::entity::clear(it, context))?;
        context.clear_entities();
        context.world().client_entity = None;
        Ok(())
    });
    always(registry, Configuration, Serverbound, "FINISH_CONFIGURATION", |_, context| {
        context.connection.client_state = Play;
        Ok(())
    });
    always(registry, Configuration, Clientbound, "FINISH_CONFIGURATION", move |_, context| {
        if let (Some(rules), Some(registry_data)) = (rules.filter(|it| it.has_registries()), registry_data) {
            registry::send_missing(rules, context, registry_data)?;
        }
        context.connection.server_state = Play;
        Ok(())
    });
}

/// A handler that every step has
fn always<F>(registry: &mut Registry, state: State, direction: Direction, name: &'static str, handler: F)
where
    F: Fn(&mut Wrapper<'_>, &mut Context<'_>) -> Result<(), Error> + Send + Sync + 'static,
{
    if let Some(packet) = registry.find(name, state, direction) {
        registry.register(packet, handler);
    }
}
