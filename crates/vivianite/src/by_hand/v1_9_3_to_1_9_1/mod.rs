//! Block entities aren't in the chunk before 1.9.3, and signs have a packet of their own
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_9_3to1_9_1/data/BlockEntity1_9_1.java

use crate::chunk::old::{chunk_1_9_1, chunk_1_9_3};
use crate::java::{NULL, Tags as _, tag_to_int, tag_to_short};
use crate::packets::clientbound_play_1_9::UPDATE_SIGN;
use crate::packets::clientbound_play_1_9_3::BLOCK_ENTITY_DATA;
use crate::types::{BLOCK_POSITION1_8, BlockPosition, NAMED_COMPOUND_TAG, STRING, UNSIGNED_BYTE};
use crate::{Context, Error, ProtocolVersion, Wrapper};

// Instead of: Protocol1_9_3To1_9_1.registerPackets/0 BLOCK_ENTITY_DATA #1f98acba
pub(crate) fn block_entity(wrapper: &mut Wrapper<'_>, _: &mut Context<'_>) -> Result<(), Error> {
    let position = *wrapper.passthrough(BLOCK_POSITION1_8)?;
    let action = *wrapper.passthrough(UNSIGNED_BYTE)?;
    let tag = wrapper.passthrough(NAMED_COMPOUND_TAG)?.take();
    if action != 9 {
        return wrapper.set(NAMED_COMPOUND_TAG, 0, tag);
    }
    wrapper.clear();
    wrapper.set_packet_type(UPDATE_SIGN);
    wrapper.write(BLOCK_POSITION1_8, position);
    let tag = tag.ok_or(NULL)?;
    for line in ["Text1", "Text2", "Text3", "Text4"] {
        wrapper.write(STRING, tag.text_or(line, ""));
    }
    Ok(())
}

// Instead of: Protocol1_9_3To1_9_1.registerPackets/0 LEVEL_CHUNK #92790dec
// Instead of: BlockEntity1_9_1.handle/2 #7a5441f4
pub(crate) fn chunk(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let environment = context.world().environment;
    let mut chunk = wrapper.read(chunk_1_9_3(environment))?;
    // The step to 1.8 looks at all of them again, though they aren't written
    let is_asked_again = context.route().client() < ProtocolVersion::V1_9;
    let entities = if is_asked_again { chunk.block_entities.clone() } else { std::mem::take(&mut chunk.block_entities) };
    wrapper.write(chunk_1_9_1(environment), chunk);
    for tag in entities {
        let tag = tag.ok_or(NULL)?;
        let action = match tag.text("id").as_deref() {
            Some("MobSpawner") => 1,
            Some("Control") => 2,
            Some("Beacon") => 3,
            Some("Skull") => 4,
            Some("FlowerPot") => 5,
            Some("Banner") => 6,
            Some("UNKNOWN") => 7,
            Some("EndGateway") => 8,
            Some("Sign") => 9,
            _ => continue,
        };
        let number = |name| tag.number_tag(name).ok_or(NULL);
        let position = BlockPosition { x: tag_to_int(number("x")?), y: tag_to_short(number("y")?).into(), z: tag_to_int(number("z")?) };
        let mut packet = Wrapper::new(BLOCK_ENTITY_DATA);
        packet.write(BLOCK_POSITION1_8, position);
        packet.write(UNSIGNED_BYTE, action);
        packet.write(NAMED_COMPOUND_TAG, Some(tag));
        context.send_through_later(packet);
    }
    Ok(())
}
