// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/rewriter/SoundRewriter.java

use super::{Rules, changes, full_name};
use crate::protocol::Registry;
use crate::types::{BYTE, Holder, SOUND_EVENT, STRING, SoundEvent, VAR_INT};
use crate::{Error, PacketType, Wrapper};

pub(crate) fn register_stop_sound(registry: &mut Registry, rules: Rules, packet: PacketType) {
    if !changes(&rules.data().sounds) {
        return;
    }
    registry.register(packet, move |wrapper, _| {
        let flags = *wrapper.passthrough(BYTE)?;
        if flags & 1 != 0 {
            wrapper.passthrough(VAR_INT)?; // Source
        }
        if flags & 2 != 0 {
            let sound = wrapper.read(STRING)?;
            let new = rules.data().sounds.as_ref().and_then(|it| it.new_name(&sound));
            wrapper.write(STRING, new.map_or(sound, full_name));
        }
        Ok(())
    });
}

pub(crate) fn register_sound_1_19_3(registry: &mut Registry, rules: Rules, packet: PacketType) {
    if changes(&rules.data().sounds) {
        registry.register(packet, move |wrapper, _| handle_sound(rules, wrapper));
    }
}

/// `handleSoundHolder`
pub(crate) fn handle_sound(rules: Rules, wrapper: &mut Wrapper<'_>) -> Result<(), Error> {
    let sounds = rules.data().sounds.as_ref();
    match wrapper.passthrough(SOUND_EVENT)? {
        Holder::Direct(sound) => {
            if let Some(new) = sounds.and_then(|it| it.new_name(&sound.identifier)) {
                sound.identifier = full_name(new);
            }
        }
        Holder::Id(id) => match sounds.and_then(|it| it.ids.get(*id)) {
            Some(new) => *id = new,
            None => wrapper.cancel(),
        },
    }
    Ok(())
}

/// `rewriteOptionalSoundEvent`: `None` if the client doesn't have the sound
#[expect(dead_code, reason = "for explosions, which come with the particles")]
pub(crate) fn rewrite_optional(rules: Rules, sound: Holder<SoundEvent>) -> Option<Holder<SoundEvent>> {
    let Some(sounds) = &rules.data().sounds else { return Some(sound) };
    match sound {
        Holder::Direct(sound) if sounds.id(&sound.identifier).is_none() => Some(Holder::Direct(sound)), // From a resource pack
        Holder::Direct(sound) => {
            let identifier = full_name(sounds.new_name(&sound.identifier)?);
            Some(Holder::Direct(SoundEvent { identifier, ..sound }))
        }
        Holder::Id(id) => sounds.ids.get(id).map(Holder::Id),
    }
}
