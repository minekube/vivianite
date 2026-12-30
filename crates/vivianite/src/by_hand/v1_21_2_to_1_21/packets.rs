use crate::ProtocolVersion;
use crate::by_hand::v1_21_to_1_21_2::items::convert_attributes;
use crate::chunk::BLOCKS_PER_SECTION;
use crate::generated::v1_21_2_to_1_21::RULES;
use crate::generated::v1_21_2_to_1_21::backwards_storables1_21_2::BackwardsStorables1_21_2;
use crate::nbt::{Compound, Tag};
use crate::packet::State;
use crate::packets::serverbound_play_1_21_2 as to_server;
use crate::rewriter;
use crate::types::BlockPosition;
use crate::{Context, Error, Wrapper};

/// What a hint in a text says about an item
// Instead of: ComponentRewriter1_21_2.handleShowItem/3 #56f8ff21
pub(crate) fn handle_show_item(context: &mut Context<'_>, item: &mut Compound, components: Option<&mut Compound>) -> Result<(), Error> {
    let Some(components) = components else { return rewriter::text::show_item(RULES, context, item, None) };
    rewriter::text::show_item(RULES, context, item, Some(components))?;
    convert_attributes(components, RULES.data().attributes.as_ref())?;
    if let Some(instrument) = rewriter::nbt::find_compound(components, "instrument") {
        instrument.remove("description");
    }
    let remainder = rewriter::nbt::find_compound(components, "use_remainder").cloned();
    if let Some(food) = rewriter::nbt::find_compound(components, "food") {
        if let Some(remainder) = remainder {
            food.put("using_converts_to", Tag::Compound(remainder));
        }
        food.put("eat_seconds", Tag::Float(1.6));
    }
    for component in &crate::generated::v1_21_to_1_21_2::block_item_packet_rewriter1_21_2::NEW_DATA_TO_REMOVE {
        rewriter::text::remove_component(components, component.name);
    }
    rewriter::text::remove_component(components, "damage_resistant");
    rewriter::text::remove_component(components, "lock");
    Ok(())
}

fn is_sign(state: i32) -> bool {
    matches!(state, 4302..=4589 | 4762..=5625 | 19276..=19355)
}

/// 1.21 clients write on signs that they know, so this remembers where these are
// Instead of: BlockItemPacketRewriter1_21_2.registerPackets/0 LEVEL_CHUNK_WITH_LIGHT #8445c623
pub(crate) fn level_chunk(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let chunk = rewriter::block::handle_chunk_1_18(RULES, wrapper, context)?;
    rewriter::block::handle_block_entities(RULES, context, chunk)?;
    if context.route().client() != ProtocolVersion::V1_21 {
        return Ok(());
    }
    let min_y = context.world().min_y;
    let signs = &mut context.storage::<BackwardsStorables1_21_2>()?.sign_storage.signs;
    crate::java::remove_from_set(signs, |it| Ok(it.x >> 4 == chunk.x && it.z >> 4 == chunk.z))?;
    for (section, bottom) in chunk.sections.iter().zip((0_i32..).step_by(16)) {
        if section.filled == 0 {
            continue;
        }
        for place in section.blocks.places_of(BLOCKS_PER_SECTION, is_sign) {
            let place = place as i32;
            signs.add(BlockPosition {
                x: (place & 15).wrapping_add(chunk.x << 4),
                y: (place >> 8 & 15).wrapping_add(min_y).wrapping_add(bottom),
                z: (place >> 4 & 15).wrapping_add(chunk.z << 4),
            })?;
        }
    }
    Ok(())
}

/// Older clients say neither which keys are pressed nor when a tick is over
// Instead of: PlayerPacketsTickTask.run/2 #f139ddf7
// Needs: PlayerStorage.tick/1
// Needs: PlayerStorage.endTick/0
pub(crate) fn tick(context: &mut Context<'_>) -> Result<(), Error> {
    if (context.connection.client_state, context.connection.server_state) != (State::Play, State::Play)
        || context.world().client_entity.is_none()
    {
        return Ok(());
    }
    if context.storage::<BackwardsStorables1_21_2>()?.client_vehicle_storage.is_none() {
        crate::generated::v1_21_2_to_1_21::player_storage::tick(context)?;
    }
    if crate::generated::v1_21_2_to_1_21::player_storage::end_tick(context)? {
        context.send_to_server(Wrapper::new(to_server::CLIENT_TICK_END))?;
    }
    Ok(())
}
