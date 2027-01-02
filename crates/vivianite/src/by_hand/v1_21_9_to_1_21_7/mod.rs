//! Mannequins, which are players for older clients, and the texts that show a picture

pub(crate) mod teams;

use crate::entity_data::EntityData;
use crate::generated::v1_21_9_to_1_21_7::RULES;
use crate::generated::v1_21_9_to_1_21_7::mannequin_data::MannequinData;
use crate::nbt::{Compound, Tag};
use crate::packets::clientbound_play_1_21_6 as packets;
use crate::rewriter;
use crate::types::{BYTE, STRING, UUID_ARRAY};
use crate::{Context, Error, Wrapper};

/// A picture in a text is replaced by what 26.1 and newer say for that, or by nothing
// Instead of: ComponentRewriter1_21_9.processCompoundTag/2 #0152fe75
pub(crate) fn process_compound_tag(context: &mut Context<'_>, tag: &mut Compound) -> Result<(), Error> {
    rewriter::text::process_compound(RULES, context, tag)?;
    let is_object = tag.get("type").and_then(Tag::as_text).is_some_and(|it| it.as_bytes() == b"object");
    // Without a picture nobody needs a copy of the other text
    let fallback = |tag: &Compound| tag.get("fallback").cloned().unwrap_or_else(|| Tag::String("".into()));
    if is_object {
        tag.put("text", fallback(tag));
        tag.remove("type");
    }
    for name in ["sprite", "player"] {
        if tag.remove(name).is_some() {
            tag.put("text", fallback(tag));
        }
    }
    tag.remove("atlas");
    Ok(())
}

/// The server sends only what has changed, but a mannequin is made again now and then
// Instead of: EntityPacketRewriter1_21_9.handleEntityData/3 #9ad92a94
pub(crate) fn handle_entity_data(context: &mut Context<'_>, entity: i32, all: &mut Vec<EntityData>) -> Result<(), Error> {
    rewriter::entity_data::handle(RULES, context, entity, all)?;
    if let Some(mannequin) = context.note::<MannequinData>(entity) {
        mannequin.entity_data.retain(|it| !all.iter().any(|new| new.index == it.index));
        mannequin.entity_data.extend_from_slice(all);
    }
    Ok(())
}

// Instead of: EntityTracker1_21_9.removeEntity/1 #c19773a3
pub(crate) fn before_remove(context: &mut Context<'_>, entity: i32) -> Result<(), Error> {
    let Some(mannequin) = context.note::<MannequinData>(entity) else { return Ok(()) };
    let (uuid, name) = (mannequin.uuid, mannequin.name.clone());
    teams::storage(context)?.remove_mannequin(uuid, &name);
    let mut player = Wrapper::new(packets::PLAYER_INFO_REMOVE);
    player.write(UUID_ARRAY, vec![uuid]);
    let mut team = Wrapper::new(packets::SET_PLAYER_TEAM);
    team.write(STRING, name);
    team.write(BYTE, 1); // It is removed
    context.send(player)?;
    context.send(team)
}
