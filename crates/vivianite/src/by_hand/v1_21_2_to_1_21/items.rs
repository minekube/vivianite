use crate::by_hand::v1_21_to_1_21_2::items::handle_remainder;
use crate::generated::v1_21_2_to_1_21::RULES;
use crate::item::Entries;
use crate::java::{NULL, Tags};
use crate::nbt::{Compound, List, Tag, TagKind};
use crate::rewriter;
use crate::types::effects::{ApplyStatusEffects, ConsumeEffect, ConsumeValue, PotionEffect, PotionEffectData};
use crate::version_types::{TYPES_1_21, TYPES_1_21_2};
use crate::{Context, Error};

// Instead of: BlockItemPacketRewriter1_21_2.handleItemDataComponentsToServer/3 food #2103f6b4
pub(crate) fn remainder_to_server(components: &mut Entries, context: &mut Context<'_>) -> Result<(), Error> {
    handle_remainder(components, (&TYPES_1_21.optional_item, &TYPES_1_21_2.optional_item), |it| {
        rewriter::item::to_server(RULES, context, it)
    })
}

// Instead of: BlockItemPacketRewriter1_21_2.convertConsumableEffect/2 #7e77e3a3
pub(crate) fn effect_to_tag(tag: &mut Compound, effect: &ConsumeEffect) -> Result<(), Error> {
    tag.put("id", Tag::Int(effect.id));
    match &effect.value {
        ConsumeValue::Apply(ApplyStatusEffects { effects, probability }) => {
            tag.put("type", Tag::String("apply_effects".into()));
            let mut list = List::of(TagKind::Compound);
            for PotionEffect { effect, effect_data } in effects {
                let mut tag = Compound::new();
                tag.put("effect", Tag::Int(*effect));
                data_to_tag(&mut tag, effect_data);
                crate::java::add(&mut list, Tag::Compound(tag))?;
            }
            tag.put("effects", Tag::List(list));
            tag.put("probability", Tag::Float(*probability));
        }
        ConsumeValue::ClearAll => {
            tag.put("type", Tag::String("clear_all_effects".into()));
        }
        // Java asks for types that are never the ones of these, so it forgets them
        ConsumeValue::Remove(_) | ConsumeValue::TeleportRandomly(_) | ConsumeValue::PlaySound(_) => {}
    }
    Ok(())
}

/// `convertPotionEffectData`, from the outside to the inside
fn data_to_tag(tag: &mut Compound, data: &PotionEffectData) {
    tag.put("amplifier", Tag::Int(data.amplifier));
    tag.put("duration", Tag::Int(data.duration));
    for (name, value) in [("ambient", data.ambient), ("show_particles", data.show_particles), ("show_icon", data.show_icon)] {
        tag.put(name, Tag::Byte(value.into()));
    }
    // Its depth is that of a packet
    if let Some(hidden) = &data.hidden_effect {
        let mut inner = Compound::new();
        data_to_tag(&mut inner, hidden);
        tag.put("hidden_effect", Tag::Compound(inner));
    }
}

/// Java can also make effects whose id is one of another kind. The server wouldn't be able to read them, and only somebody who has
/// changed the tag gets them.
// Instead of: BlockItemPacketRewriter1_21_2.convertConsumableEffect/1 #f69149e4
pub(crate) fn effect_of_tag(tag: &mut Compound) -> Result<Option<ConsumeEffect>, Error> {
    let value = match tag.text("type").as_deref() {
        Some("apply_effects") => {
            let effects = tag.get("effects").and_then(Tag::as_list).filter(|it| matches!(it.kind(), None | Some(TagKind::Compound))).ok_or(NULL)?;
            let effect = |it: &Tag| {
                let tag = it.as_compound().ok_or(NULL)?;
                Ok(PotionEffect { effect: tag.int("effect"), effect_data: data_of_tag(tag)? })
            };
            let effects = effects.tags().iter().map(effect).collect::<Result<_, Error>>()?;
            ConsumeValue::Apply(ApplyStatusEffects { effects, probability: tag.float("probability") })
        }
        Some("remove_effects") => {
            ConsumeValue::Remove(crate::generated::v1_21_2_to_1_21::block_item_packet_rewriter1_21_2::restore_holder_set_of_backwards_structured_item_rewriter(tag, "remove_effects")?)
        }
        Some("clear_all_effects") => ConsumeValue::ClearAll,
        Some("teleport_randomly") => ConsumeValue::TeleportRandomly(tag.float("probability")),
        Some("play_sound") => ConsumeValue::PlaySound(crate::generated::v1_21_2_to_1_21::block_item_packet_rewriter1_21_2::restore_sound_event_holder_of_backwards_structured_item_rewriter(tag)?),
        _ => return Ok(None),
    };
    Ok(Some(ConsumeEffect { id: tag.int("id"), value }))
}

fn data_of_tag(tag: &Compound) -> Result<PotionEffectData, Error> {
    let hidden_effect = tag.get("hidden_effect").and_then(Tag::as_compound);
    Ok(PotionEffectData {
        amplifier: tag.int("amplifier"),
        duration: tag.int("duration"),
        ambient: tag.boolean("ambient"),
        show_particles: tag.boolean("show_particles"),
        show_icon: tag.boolean("show_icon"),
        hidden_effect: hidden_effect.map(|it| data_of_tag(it).map(Box::new)).transpose()?,
    })
}
