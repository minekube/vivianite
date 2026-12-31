//! Turns the player to where the server says. The client only knows how to be turned to an angle, so somebody has to know where it stands.
// Partly from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/api/entities/storage/EntityPositionHandler.java

use crate::generated::v1_13_to_1_12_2::player_position_storage1_13::PlayerPositionStorage1_13;
use crate::generated::v1_13_to_1_12_2::protocol_storables1_13::ProtocolStorables1_13;
use crate::java;
use crate::packets::clientbound_play_1_12_1::PLAYER_POSITION;
use crate::types::{BYTE, DOUBLE, FLOAT, VAR_INT};
use crate::{Context, Error, Wrapper};

fn position<'a>(context: &'a mut Context<'_>) -> Result<&'a mut PlayerPositionStorage1_13, Error> {
    Ok(context.storage::<ProtocolStorables1_13>()?.player_position_storage.get_or_insert_default())
}

/// Each part of the place can be meant from where the player is
// Instead of: EntityPacketRewriter1_13.registerPackets/0 PLAYER_POSITION #a6aae3dc
pub(crate) fn placed(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let place = [*wrapper.passthrough(DOUBLE)?, *wrapper.passthrough(DOUBLE)?, *wrapper.passthrough(DOUBLE)?];
    (0..2).try_for_each(|_| wrapper.passthrough(FLOAT).map(drop))?;
    let is_relative = *wrapper.passthrough(BYTE)?;
    if !context.route().settings().fix_1_13_face_player {
        return Ok(());
    }
    let known = position(context)?;
    for (bit, (known, new)) in [&mut known.x, &mut known.y, &mut known.z].into_iter().zip(place).enumerate() {
        *known = if is_relative & 1 << bit != 0 { *known + new } else { new };
    }
    Ok(())
}

// Instead of: EntityPacketRewriter1_13.registerPackets/0 MOVE_PLAYER_POS #ee56e6c4
// Instead of: EntityPacketRewriter1_13.registerPackets/0 MOVE_PLAYER_POS_ROT #ee56e6c4
// Instead of: EntityPacketRewriter1_13.registerPackets/0 MOVE_VEHICLE #ee56e6c4
pub(crate) fn moved(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    if context.route().settings().fix_1_13_face_player {
        let [x, y, z] = [*wrapper.passthrough(DOUBLE)?, *wrapper.passthrough(DOUBLE)?, *wrapper.passthrough(DOUBLE)?];
        *position(context)? = PlayerPositionStorage1_13 { x, y, z };
    }
    Ok(())
}

// Instead of: EntityPacketRewriter1_13.registerPackets/0 PLAYER_LOOK_AT #62cd2980
pub(crate) fn look_at(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    const EYES: i32 = 1;
    /// Only the angles count, the place is meant from where the player is
    const TURN: i8 = 7;
    wrapper.cancel();
    if !context.route().settings().fix_1_13_face_player {
        return Ok(());
    }
    let anchor = wrapper.read(VAR_INT)?;
    let to = [wrapper.read(DOUBLE)?, wrapper.read(DOUBLE)?, wrapper.read(DOUBLE)?];
    let from = position(context)?;
    let (yaw, pitch) = angles([from.x, if anchor == EYES { from.y + 1.62 } else { from.y }, from.z], to);
    let mut packet = Wrapper::new(PLAYER_POSITION);
    (0..3).for_each(|_| packet.write(DOUBLE, 0.0));
    packet.write(FLOAT, yaw);
    packet.write(FLOAT, pitch);
    packet.write(BYTE, TURN);
    packet.write(VAR_INT, -1);
    context.send(packet)
}

/// `writeFacingDegrees`
fn angles(from: [f64; 3], to: [f64; 3]) -> (f32, f32) {
    use std::f64::consts::PI;
    let [x, y, z] = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
    let distance = (x * x + y * y + z * z).sqrt();
    let yaw = -java::atan2(x, z) / PI * 180.0;
    let pitch = -java::asin(y / distance) / PI * 180.0;
    (if yaw < 0.0 { 360.0 + yaw } else { yaw } as f32, pitch as f32)
}
