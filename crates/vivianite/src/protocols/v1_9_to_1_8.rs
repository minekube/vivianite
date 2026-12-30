//! Server 1.9, client 1.8. In progress: only how entities move.

use crate::data::{EntityTypes, tables};
use crate::math::round;
use crate::packets::{clientbound_play_1_8, clientbound_play_1_9 as play, serverbound_play_1_8, serverbound_play_1_9};
use crate::protocol::{PacketSets, Protocol, Registry};
use crate::state::MAX_ENTITIES;
use crate::types::{BOOLEAN, BYTE, DOUBLE, INT, SHORT, VAR_INT};
use crate::{Context, Error, ErrorKind, Wrapper};
use std::collections::HashMap;

static PACKETS: PacketSets = PacketSets {
    clientbound_from: &[play::ALL],
    clientbound_to: &[clientbound_play_1_8::ALL],
    serverbound_from: &[serverbound_play_1_8::ALL],
    serverbound_to: &[serverbound_play_1_9::ALL],
};

/// How boats are turned
const QUARTER: i8 = 64;

// Partly from: ViaRewind/common/src/main/java/com/viaversion/viarewind/protocol/v1_9to1_8/storage/EntityTracker1_9.java
#[derive(Default)]
struct Storage {
    /// What the bytes of 1.8 couldn't say of the way of an entity. It is added to the next move.
    offsets: HashMap<i32, [i32; 3]>,
}

// Partly from: ViaRewind/common/src/main/java/com/viaversion/viarewind/protocol/v1_9to1_8/Protocol1_9To1_8.java
pub(crate) struct Protocol1_9To1_8;

// Partly from: ViaRewind/common/src/main/java/com/viaversion/viarewind/protocol/v1_9to1_8/rewriter/EntityPacketRewriter1_9.java
impl Protocol for Protocol1_9To1_8 {
    fn name(&self) -> &'static str {
        "Protocol1_9To1_8"
    }

    fn packets(&self) -> &'static PacketSets {
        &PACKETS
    }

    fn entity_types(&self) -> Option<&'static EntityTypes> {
        Some(&tables::ENTITY_TYPES_1_9)
    }

    #[allow(private_interfaces)]
    fn register(&self, registry: &mut Registry) {
        crate::shared::apply(registry);
        let boat = tables::ENTITY_TYPES_1_9.named("BOAT");
        let is_boat = move |context: &Context<'_>, entity| boat.is_some() && context.entity(entity) == boat;

        registry.register(play::MOVE_ENTITY_POS, |wrapper, context| {
            let entity = *wrapper.passthrough(VAR_INT)?;
            let rest = handle_move(wrapper, context, entity)?;
            let is_on_ground = *wrapper.passthrough(BOOLEAN)?;
            if let Some(rest) = rest {
                let mut second = Wrapper::new(clientbound_play_1_8::MOVE_ENTITY_POS);
                second.write(VAR_INT, entity);
                rest.into_iter().for_each(|it| second.write(BYTE, it));
                second.write(BOOLEAN, is_on_ground);
                context.send_later(second);
            }
            Ok(())
        });
        registry.register(play::MOVE_ENTITY_POS_ROT, move |wrapper, context| {
            let entity = *wrapper.passthrough(VAR_INT)?;
            let rest = handle_move(wrapper, context, entity)?;
            let yaw = wrapper.passthrough(BYTE)?;
            if is_boat(context, entity) {
                *yaw = yaw.wrapping_sub(QUARTER);
            }
            let yaw = *yaw;
            let pitch = *wrapper.passthrough(BYTE)?;
            let is_on_ground = *wrapper.passthrough(BOOLEAN)?;
            if let Some(rest) = rest {
                let mut second = Wrapper::new(clientbound_play_1_8::MOVE_ENTITY_POS_ROT);
                second.write(VAR_INT, entity);
                rest.into_iter().chain([yaw, pitch]).for_each(|it| second.write(BYTE, it));
                second.write(BOOLEAN, is_on_ground);
                context.send_later(second);
            }
            Ok(())
        });
        registry.register(play::MOVE_ENTITY_ROT, move |wrapper, context| {
            let entity = *wrapper.passthrough(VAR_INT)?;
            if is_boat(context, entity) {
                let yaw = wrapper.passthrough(BYTE)?;
                *yaw = yaw.wrapping_sub(QUARTER);
            }
            Ok(())
        });
        // A potion waits for its data before the client gets it
        let potion = tables::ENTITY_TYPES_1_9.named("POTION");
        let refuse_potion = move |context: &Context<'_>, entity| match context.entity(entity) {
            Some(it) if Some(it) == potion => Err(Error::from(ErrorKind::NotPorted("potions that wait for their data"))),
            _ => Ok(()),
        };
        registry.register(play::SET_ENTITY_MOTION, move |wrapper, context| {
            let entity = *wrapper.passthrough(VAR_INT)?;
            refuse_potion(context, entity)
        });
        registry.register(play::TELEPORT_ENTITY, move |wrapper, context| {
            let entity = *wrapper.passthrough(VAR_INT)?;
            for _ in 0..3 {
                let position = wrapper.read(DOUBLE)?;
                wrapper.write(INT, round(position * 32.0) as i32);
            }
            let yaw = wrapper.passthrough(BYTE)?;
            if is_boat(context, entity) {
                *yaw = yaw.wrapping_sub(QUARTER);
                let y = wrapper.get_mut(INT, 1)?;
                *y = y.wrapping_add(6);
            }
            wrapper.passthrough(BYTE)?; // Pitch
            wrapper.passthrough(BOOLEAN)?; // On the ground
            refuse_potion(context, entity)?;
            context.storage::<Storage>()?.offsets.remove(&entity);
            Ok(())
        });
    }
}

/// Changes how far an entity moves. If that is too far for a packet of 1.8, the client gets this, half of the way, in a second one.
// Ported from: ViaRewind/common/src/main/java/com/viaversion/viarewind/api/minecraft/math/RelativeMoveUtil.java
fn handle_move(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>, entity: i32) -> Result<Option<[i8; 3]>, Error> {
    let by = [wrapper.read(SHORT)?, wrapper.read(SHORT)?, wrapper.read(SHORT)?];
    let offsets = &mut context.storage::<Storage>()?.offsets;
    if offsets.len() >= MAX_ENTITIES && !offsets.contains_key(&entity) {
        return Err(ErrorKind::Limit("the number of entities").into());
    }
    let offset = offsets.entry(entity).or_default();
    let mut wanted = [0; 3];
    for ((wanted, by), offset) in wanted.iter_mut().zip(by).zip(offset.iter()) {
        *wanted = i32::from(by) + offset;
    }
    let cut = wanted.map(|it| it.clamp(i16::MIN.into(), i16::MAX.into()));
    let is_far = cut.iter().any(|it| !(-128 * 128..=127 * 128).contains(it));
    let to_bytes = |it: i32| round(f64::from(it) / 128.0) as i32;
    let (first, second) = if is_far {
        let first = cut.map(|it| (it / 256) as i8);
        let mut second = [0; 3];
        for ((second, cut), first) in second.iter_mut().zip(cut).zip(first) {
            *second = to_bytes(cut - i32::from(first) * 128) as i8;
        }
        (first, Some(second))
    } else {
        (cut.map(|it| to_bytes(it) as i8), None)
    };
    let sent = first.into_iter().zip(second.unwrap_or_default()).map(|(first, second)| i32::from(first) + i32::from(second));
    for ((offset, wanted), sent) in offset.iter_mut().zip(wanted).zip(sent) {
        *offset = wanted - sent * 128;
    }
    first.into_iter().for_each(|it| wrapper.write(BYTE, it));
    Ok(second)
}
