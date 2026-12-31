//! A server of 1.8 counts the packets about where the player is, one for each tick. Newer clients only send one when something changes.
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_8to1_9/provider/MovementTransmitterProvider.java
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_8to1_9/task/IdlePacketTask.java

use crate::generated::v1_8_to_1_9::movement_tracker::{self, MovementTracker};
use crate::packets::serverbound_play_1_8::MOVE_PLAYER_STATUS_ONLY;
use crate::types::BOOLEAN;
use crate::{Context, Error, ProtocolVersion, State, Wrapper};

// Needs: MovementTracker.countMovement/0
// Needs: MovementTracker.incrementIdlePacket/0
// Needs: MovementTracker.endClientTick/0

fn send_player(context: &mut Context<'_>) -> Result<(), Error> {
    let is_on_ground = context.storage::<MovementTracker>()?.ground;
    let mut packet = Wrapper::new(MOVE_PLAYER_STATUS_ONLY);
    packet.write(BOOLEAN, is_on_ground);
    context.send_to_server(packet)
}

// Instead of: IdlePacketTask.run/0 #28efbeac
pub(crate) fn tick(context: &mut Context<'_>) -> Result<(), Error> {
    // They say when a tick ends
    if context.route().client() >= ProtocolVersion::V1_21_2 {
        return Ok(());
    }
    let now = context.now();
    if context.storage::<MovementTracker>()?.next_idle_packet > now || !movement_tracker::count_movement(context)? {
        return Ok(());
    }
    if context.connection.client_state != State::Play || context.world().client_entity.is_none() {
        return Ok(());
    }
    movement_tracker::increment_idle_packet(context)?;
    send_player(context)
}

/// What a client of 1.21.2 or newer says at the end of each tick. `is_known` is whether the step that hears it knows the player.
pub(crate) fn end_tick(context: &mut Context<'_>, is_known: bool) -> Result<(), Error> {
    if movement_tracker::end_client_tick(context)? || !is_known || !movement_tracker::count_movement(context)? {
        return Ok(());
    }
    send_player(context)
}
