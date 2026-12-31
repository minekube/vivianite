use crate::ProtocolVersion;
use crate::by_hand::v1_8_to_1_9::movement;
use crate::entity_data::EntityData;
use crate::generated::v1_21_to_1_21_2::RULES;
use crate::generated::v1_21_to_1_21_2::chunk_load_tracker::ChunkLoadTracker;
use crate::generated::v1_21_to_1_21_2::entity_tracker1_21_2::EntityTracker1_21_2BoatEntity;
use crate::generated::v1_21_to_1_21_2::protocol_storables1_21_2::ProtocolStorables1_21_2;
use crate::item::hash_map;
use crate::java::{NULL, entity_type};
use crate::packet::Direction;
use crate::packets::clientbound_play_1_21_2 as to_client;
use crate::rewriter;
use crate::types::{BYTE, CHUNK_POSITION, DOUBLE, STRING, VAR_INT};
use crate::{Context, Error, Wrapper};

const MAX_HEALTH: i32 = 18;

/// A boat is made again when the server names its wood, with all that was said about it
// Instead of: EntityPacketRewriter1_21_2.handleEntityData/3 #d33b51fd
pub(crate) fn handle_entity_data(context: &mut Context<'_>, entity: i32, all: &mut Vec<EntityData>) -> Result<(), Error> {
    rewriter::entity_data::handle(RULES, context, entity, all)?;
    let boats = entity_type!(ENTITY_TYPES_1_21_2, "ABSTRACT_BOAT");
    if !context.entity(entity).is_some_and(|it| RULES.entity_types().is_or_has_parent(it, boats)) {
        return Ok(());
    }
    let boat = context.note::<EntityTracker1_21_2BoatEntity>(entity).ok_or(NULL)?;
    boat.entity_data.retain(|it| !all.iter().any(|new| new.index == it.index));
    boat.entity_data.extend_from_slice(all);
    Ok(())
}

// Instead of: Protocol1_21To1_21_2.registerPackets/0 CLIENT_TICK_END #b98ea5cb
pub(crate) fn client_tick_end(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    wrapper.cancel();
    if context.route().server() <= ProtocolVersion::V1_8 {
        let is_known = context.world().client_entity.is_some();
        return context.as_step("Protocol1_8To1_9", |it| movement::end_tick(it, is_known));
    }
    Ok(())
}

/// The health that the player can have at most, which newer clients don't calculate in the same way
// Instead of: Protocol1_21To1_21_2.registerPackets/0 UPDATE_ATTRIBUTES #cea49fd6
pub(crate) fn update_attributes(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    wrapper.reset_reader();
    let entity = *wrapper.passthrough(VAR_INT)?;
    if context.world().client_entity.ok_or(NULL)? != entity {
        return Ok(());
    }
    for _ in 0..*wrapper.passthrough(VAR_INT)? {
        let is_health = *wrapper.passthrough(VAR_INT)? == MAX_HEALTH;
        let base = *wrapper.passthrough(DOUBLE)?;
        let mut modifiers: [Vec<(String, f64)>; 3] = Default::default();
        for _ in 0..*wrapper.passthrough(VAR_INT)? {
            let name = is_health.then(|| wrapper.passthrough(STRING).cloned()).transpose()?;
            if name.is_none() {
                wrapper.passthrough(STRING)?;
            }
            let amount = *wrapper.passthrough(DOUBLE)?;
            let operation = *wrapper.passthrough(BYTE)?;
            if let (Some(name), Some(all)) = (name, usize::try_from(operation).ok().and_then(|it| modifiers.get_mut(it))) {
                all.push((name, amount));
            }
        }
        if is_health {
            // They are added in the order of the map in Java, as the last bits depend on it
            let [added, of_base, of_total] = modifiers.map(|it| hash_map::in_order(it).into_iter().map(|it| it.1));
            let base = added.fold(base, |sum, it| sum + it);
            let sum = of_base.fold(base, |sum, it| sum + base * it);
            let total = of_total.fold(sum, |sum, it| sum * (1.0 + it));
            crate::generated::v1_21_to_1_21_2::entity_tracker1_21_2::set_player_max_health_attribute_value(
                context,
                total.clamp(1.0, 1024.0),
            )?;
        }
    }
    Ok(())
}

/// A 1.21.2 client doesn't show a chunk well that comes again, unless it forgets the old one before
// Instead of: BlockItemPacketRewriter1_21_2.registerPackets/0 LEVEL_CHUNK_WITH_LIGHT #5f755062
pub(crate) fn level_chunk(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let chunk = rewriter::block::handle_chunk_1_18(RULES, wrapper, context)?;
    if let Some(mappings) = &RULES.data().block_entities {
        for entity in &mut chunk.block_entities {
            entity.of_type = mappings.ids.get(entity.of_type).unwrap_or(entity.of_type);
        }
    }
    let key = crate::generated::api::chunk_position::chunk_key_2(chunk.x, chunk.z)?;
    let storage = context.storage::<ProtocolStorables1_21_2>()?;
    let is_bundling = storage.bundle_state_tracker.bundling;
    let Some(ChunkLoadTracker { loaded_chunks }) = &mut storage.chunk_load_tracker else { return Ok(()) };
    if loaded_chunks.add(key)? {
        return Ok(());
    }
    // In a bundle, so that the player doesn't fall through the world meanwhile
    if !is_bundling {
        context.send(Wrapper::new(to_client::BUNDLE_DELIMITER))?;
    }
    let mut forget = Wrapper::new(to_client::FORGET_LEVEL_CHUNK);
    forget.write(CHUNK_POSITION, crate::types::ChunkPosition(key));
    context.send(forget)?;
    context.send_now(wrapper, Direction::Clientbound)?;
    if !is_bundling {
        context.send(Wrapper::new(to_client::BUNDLE_DELIMITER))?;
    }
    Ok(())
}
