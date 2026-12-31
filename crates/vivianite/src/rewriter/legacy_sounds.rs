//! Sounds with numbers that an old client doesn't know, up to 1.12
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/api/rewriters/LegacySoundRewriter.java

use super::Rules;

/// `SoundData`
#[derive(Debug, Clone, Copy)]
pub(crate) struct Sound {
    pub id: i32,
    /// Another one, or -1
    pub new: i32,
    /// Whether the client doesn't have it, or the server
    pub is_added: bool,
    pub pitch: Option<f32>,
}

fn find(rules: Rules, id: i32) -> Option<&'static Sound> {
    rules.legacy_sounds().iter().find(|it| it.id == id)
}

/// `handleSounds`
pub(crate) fn new_id(rules: Rules, id: i32) -> i32 {
    if let Some(it) = find(rules, id) {
        return it.new;
    }
    let below = rules.legacy_sounds().iter().filter(|it| id > it.id);
    below.fold(id, |id, it| if it.is_added { id.wrapping_sub(1) } else { id.wrapping_add(1) })
}

/// `hasPitch`
pub(crate) fn has_pitch(rules: Rules, id: i32) -> bool {
    find(rules, id).is_some_and(|it| it.pitch.is_some())
}

/// `handlePitch`
pub(crate) fn pitch(rules: Rules, id: i32) -> f32 {
    find(rules, id).map_or(1.0, |it| it.pitch.unwrap_or(-1.0))
}
