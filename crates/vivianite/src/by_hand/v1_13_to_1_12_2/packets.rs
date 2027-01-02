//! What the client asks for in another way, or not at all

use crate::generated::v1_12_2_to_1_13::named_sound_mappings1_13::OLD_TO_NEW;
use crate::generated::v1_12_2_to_1_13::statistic_mappings1_13::CUSTOM_STATS;
use crate::generated::v1_13_to_1_12_2::backwards_mapping_data::get_mapped_named_sound;
use crate::generated::v1_13_to_1_12_2::named_sound_mappings1_12_2::get_old_id;
use crate::java;
use crate::packets::serverbound_login::CUSTOM_QUERY_ANSWER;
use crate::types::{BOOLEAN, BYTE, STRING, VAR_INT};
use crate::{Context, Error, Wrapper};

/// The client doesn't know that the server can ask it
// Instead of: PlayerPacketRewriter1_13.registerPackets/0 CUSTOM_QUERY #e7f94702
pub(crate) fn query(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    wrapper.cancel();
    let mut answer = Wrapper::new(CUSTOM_QUERY_ANSWER);
    answer.write(VAR_INT, wrapper.read(VAR_INT)?);
    answer.write(BOOLEAN, false);
    context.send_to_server(answer)
}

/// Only those of a kind of their own are left, the client counts items, blocks and entities by other names
// Instead of: PlayerPacketRewriter1_13.registerPackets/0 AWARD_STATS #19eb5262
pub(crate) fn statistics(wrapper: &mut Wrapper<'_>, _: &mut Context<'_>) -> Result<(), Error> {
    let count = *wrapper.passthrough(VAR_INT)?;
    let mut left = count;
    for _ in 0..count {
        let (category, statistic) = (wrapper.read(VAR_INT)?, wrapper.read(VAR_INT)?);
        let name = match category {
            0..=7 => None,
            // Those that are gone have this one all, and Java finds the last of them
            8 if statistic == -1 => Some("achievement.potion"),
            8 => java::key_of(&CUSTOM_STATS, statistic),
            _ => Some(""),
        };
        if let Some(name) = name {
            wrapper.write(STRING, name.into());
            wrapper.passthrough(VAR_INT)?;
        } else {
            wrapper.read(VAR_INT)?;
            left -= 1;
        }
    }
    wrapper.set(VAR_INT, 0, left)
}

/// No two of them became the same one
// Instead of: NamedSoundMappings1_12_2.SOUNDS/0 #10245ca0
pub(crate) fn old_sound(new: &str) -> Option<String> {
    OLD_TO_NEW.iter().find(|it| it.1 == new).map(|it| it.0.into())
}

const PAINTINGS: [&str; 26] = [
    "Kebab",
    "Aztec",
    "Alban",
    "Aztec2",
    "Bomb",
    "Plant",
    "Wasteland",
    "Pool",
    "Courbet",
    "Sea",
    "Sunset",
    "Creebet",
    "Wanderer",
    "Graham",
    "Match",
    "Bust",
    "Stage",
    "Void",
    "SkullAndRoses",
    "Wither",
    "Fighters",
    "Pointer",
    "Pigscene",
    "BurningSkull",
    "Skeleton",
    "DonkeyKong",
];

// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_13to1_12_2/data/PaintingNames1_13.java
// Instead of: PaintingNames1_13.getStringId/1 #22fa7af6
pub(crate) fn painting(id: i32) -> Result<String, Error> {
    Ok((*java::at(&PAINTINGS, id).unwrap_or(&"Kebab")).into())
}

const SOUND_SOURCES: [&str; 10] = ["master", "music", "record", "weather", "block", "hostile", "neutral", "player", "ambient", "voice"];

/// A sound of somebody's own stays, as one without a name would stop all of its source
// Instead of: SoundPacketRewriter1_13.registerPackets/0 STOP_SOUND #4ada69af
// Needs: NamedSoundMappings1_12_2.getOldId/1
// Needs: BackwardsMappingData.getMappedNamedSound/1
pub(crate) fn stop_sound(wrapper: &mut Wrapper<'_>, _: &mut Context<'_>) -> Result<(), Error> {
    wrapper.write(STRING, "MC|StopSound".into());
    let flags = wrapper.read(BYTE)?;
    let source = if flags & 1 != 0 { (*java::at(&SOUND_SOURCES, wrapper.read(VAR_INT)?)?).to_owned() } else { String::new() };
    let sound = if flags & 2 != 0 {
        let name = wrapper.read(STRING)?;
        let old = match get_old_id(&name)? {
            Some(old) => Some(old.to_owned()),
            None => get_mapped_named_sound(&name)?.map(|it| it.as_str().to_owned()),
        };
        old.unwrap_or(name)
    } else {
        String::new()
    };
    wrapper.write(STRING, source);
    wrapper.write(STRING, sound);
    Ok(())
}
