//! The server tells the client now what some enchantments do. An old server doesn't, so this step does for what the player wears.
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_20_5to1_21/storage/EfficiencyAttributeStorage.java

use crate::generated::api::enchantments::TYPE1_20_5;
use crate::generated::v1_20_5_to_1_21::RULES;
use crate::item::components::ENCHANTMENTS1_20_5;
use crate::packets::clientbound_play_1_21::UPDATE_ATTRIBUTES;
use crate::rewriter::item::{to_client, types};
use crate::types::{BYTE, DOUBLE, SHORT, STRING, VAR_INT};
use crate::{Context, Error, Wrapper};

/// `EnchantAttributeModifier`: its id, the attribute, the value without it, what a level adds and how
struct Modifier(&'static str, i32, f64, fn(f64) -> f64, i8);

const MODIFIERS: [Modifier; 5] = [
    Modifier("minecraft:enchantment.efficiency/mainhand", 19, 0.0, |level| level * level + 1.0, 0),
    Modifier("minecraft:enchantment.soul_speed", 21, 0.1, |level| 0.04 + (level - 1.0) * 0.01, 0),
    Modifier("minecraft:enchantment.swift_sneak", 25, 0.3, |level| level * 0.15, 0),
    Modifier("minecraft:enchantment.aqua_affinity", 28, 0.2, |level| level * 4.0, 2),
    Modifier("minecraft:enchantment.depth_strider", 30, 0.0, |level| level / 3.0, 0),
];
const SWIFT_SNEAK: usize = 2;
const AQUA_AFFINITY: usize = 3;
const DEPTH_STRIDER: usize = 4;

/// How strong an enchantment is, and was before its last change
#[derive(Clone, Copy, Default)]
struct Level {
    before: i32,
    now: i32,
}

struct EfficiencyAttributeStorage {
    player: i32,
    /// For each of the modifiers
    levels: [Level; 5],
    is_told: bool,
    is_logged_in: bool,
}

impl Default for EfficiencyAttributeStorage {
    fn default() -> Self {
        Self { player: -1, levels: Default::default(), is_told: true, is_logged_in: false }
    }
}

// Instead of: EfficiencyAttributeStorage.onLoginSent/2 #a6fb8941
pub(crate) fn on_login(context: &mut Context<'_>, player: i32) -> Result<(), Error> {
    let storage = context.storage::<EfficiencyAttributeStorage>()?;
    storage.player = player;
    storage.is_logged_in = true;
    send_attributes(context, false)
}

// Instead of: EfficiencyAttributeStorage.onRespawn/1 #5a51c85e
pub(crate) fn on_respawn(context: &mut Context<'_>) -> Result<(), Error> {
    send_attributes(context, true)
}

/// `sendAttributesPacket`
fn send_attributes(context: &mut Context<'_>, sends_all: bool) -> Result<(), Error> {
    let storage = context.storage::<EfficiencyAttributeStorage>()?;
    // Some servers send the world before the login
    if !sends_all && (!storage.is_logged_in || storage.is_told) {
        return Ok(());
    }
    storage.is_told = true;
    let changed = MODIFIERS.iter().zip(&storage.levels).filter(|(_, it)| sends_all || it.before != it.now);
    let mut attributes = Wrapper::new(UPDATE_ATTRIBUTES);
    attributes.write(VAR_INT, storage.player);
    attributes.write(VAR_INT, changed.clone().count() as i32);
    for (Modifier(id, attribute, base, value, operation), level) in changed {
        attributes.write(VAR_INT, *attribute);
        attributes.write(DOUBLE, *base);
        attributes.write(VAR_INT, i32::from(level.now > 0)); // Modifiers
        if level.now > 0 {
            attributes.write(STRING, (*id).to_owned());
            attributes.write(DOUBLE, value(f64::from(level.now)));
            attributes.write(BYTE, *operation);
        }
    }
    context.send_later(attributes);
    Ok(())
}

// Instead of: BlockItemPacketRewriter1_21.registerPackets/0 CONTAINER_SET_SLOT #d40fe8ca
pub(crate) fn set_slot(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let (before, after) = types(RULES)?;
    let container = *wrapper.passthrough(BYTE)?;
    wrapper.passthrough(VAR_INT)?; // State
    let slot = *wrapper.passthrough(SHORT)?;
    let mut item = wrapper.read(&before.item)?;
    to_client(RULES, context, &mut item, false)?;
    // What the player wears, with the enchantment that counts there
    let of_slot = match (container, slot) {
        (0, 5) => Some((AQUA_AFFINITY, 6)),
        (0, 7) => Some((SWIFT_SNEAK, 12)),
        (0, 8) => Some((DEPTH_STRIDER, 8)),
        _ => None,
    };
    let of_slot = match of_slot {
        None => None,
        Some((place, enchantment)) => {
            let all = item.components.value(&ENCHANTMENTS1_20_5, TYPE1_20_5)?;
            // -1 if there are others, which is another level than 0 for Java
            Some((place, all.map_or(0, |it| it.enchantments.get(&enchantment).copied().unwrap_or(-1))))
        }
    };
    wrapper.write(&after.item, item);
    let Some((place, now)) = of_slot else { return Ok(()) };
    let storage = context.storage::<EfficiencyAttributeStorage>()?;
    match storage.levels.get_mut(place) {
        Some(level) if level.now != now => *level = Level { before: level.now, now },
        _ => return Ok(()),
    }
    storage.is_told = false;
    send_attributes(context, false)
}
