//! The client asks for a command block when a player opens it, but the server of 1.8 has sent it with the world
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_8to1_9/provider/CommandBlockProvider.java
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_8to1_9/storage/CommandBlockStorage.java

use crate::java::{self, Map, NULL};
use crate::nbt::{Compound, Tag};
use crate::packets::clientbound_play_1_9::ENTITY_EVENT;
use crate::types::{BYTE, BlockPosition, INT};
use crate::{Context, Error, Wrapper};

// Instead of: CommandBlockStorage #d699e863
#[derive(Debug, Clone, Default)]
pub(crate) struct CommandBlockStorage {
    blocks: Map<BlockPosition, Compound>,
    /// Whether the client thinks that the player is an operator
    has_permission: bool,
}

/// The client only opens command blocks for operators
// Instead of: CommandBlockProvider.sendPermission/1 #fbc90975
pub(crate) fn send_permission(context: &mut Context<'_>) -> Result<(), Error> {
    let mut packet = Wrapper::new(ENTITY_EVENT);
    packet.write(INT, context.world().client_entity.ok_or(NULL)?);
    packet.write(BYTE, 28);
    context.send_later(packet);
    context.storage::<CommandBlockStorage>()?.has_permission = true;
    Ok(())
}

/// `checkPermission` and `getStorage`
fn known<'a>(context: &'a mut Context<'_>) -> Result<&'a mut CommandBlockStorage, Error> {
    if !context.storage::<CommandBlockStorage>()?.has_permission {
        send_permission(context)?;
    }
    context.storage::<CommandBlockStorage>()
}

// Instead of: CommandBlockProvider.addOrUpdateBlock/3 #be30ef75
pub(crate) fn update(context: &mut Context<'_>, place: BlockPosition, tag: Option<&Compound>) -> Result<(), Error> {
    let blocks = &mut known(context)?.blocks;
    match tag {
        Some(tag) => drop(blocks.put(place, tag.clone())?),
        // Java remembers that there was nothing, which nobody can tell from what it never heard of
        None => drop(blocks.remove(&place)),
    }
    Ok(())
}

// Instead of: CommandBlockProvider.get/2 #010b2ec2
pub(crate) fn get(context: &mut Context<'_>, place: BlockPosition) -> Result<Option<Compound>, Error> {
    let mut tag = known(context)?.blocks.get(&place).cloned();
    if let Some(tag) = &mut tag {
        ["powered", "auto", "conditionMet"].into_iter().for_each(|it| drop(tag.put(it, Tag::Byte(0))));
    }
    Ok(tag)
}

// Instead of: CommandBlockProvider.unloadChunk/3 #312fafca
pub(crate) fn unload(context: &mut Context<'_>, x: i32, z: i32) -> Result<(), Error> {
    java::remove_from_map(&mut known(context)?.blocks, |it, _| Ok(it.x >> 4 == x && it.z >> 4 == z)).map(|_| ())
}

// Instead of: CommandBlockProvider.unloadChunks/1 #fd35fa5d
pub(crate) fn unload_all(context: &mut Context<'_>) -> Result<(), Error> {
    context.storage::<CommandBlockStorage>()?.blocks.clear();
    Ok(())
}
