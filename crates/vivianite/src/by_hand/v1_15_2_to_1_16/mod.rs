//! Height maps whose numbers don't go over the end of a long anymore, and what is JSON or bytes inside a packet

use crate::chunk::old::{OldChunk, with_padding};
use crate::generated::v1_15_2_to_1_16::RULES;
use crate::generated::v1_15_2_to_1_16::world_packet_rewriter1_16::handle_block_entity;
use crate::java::{self, NULL};
use crate::json::{Json, Object};
use crate::nbt::Tag;
use crate::rewriter::text::{WRONG_JSON, as_array, as_object, as_primitive, text_of};
use crate::types::{SERVERBOUND_CUSTOM_PAYLOAD_DATA, STRING};
use crate::{Context, Error, Wrapper};

// Instead of: WorldPacketRewriter1_16.register/1 LEVEL_CHUNK #bcf7c12f
pub(crate) fn chunk(context: &mut Context<'_>, chunk: &mut OldChunk) -> Result<(), Error> {
    chunk.ignores_old_light = chunk.biomes.is_some();
    for (_, map) in chunk.height_tag.as_mut().ok_or(NULL)?.iter_mut() {
        let Tag::LongArray(cells) = map else { return Err(WRONG_JSON.into()) };
        *cells = with_padding(cells).ok_or(NULL)?;
    }
    for it in &mut chunk.block_entities {
        handle_block_entity(context, RULES, it.as_mut().ok_or(NULL)?)?;
    }
    Ok(())
}

/// The value of a score isn't in it anymore
// Instead of: ComponentRewriter1_16.processText/2 #3787f0a0
pub(crate) fn text(object: &mut Object) -> Result<(), Error> {
    let Some(score) = object.get("score") else { return Ok(()) };
    let score = as_object(score)?;
    if object.get("text").is_some() {
        return Ok(());
    }
    if let Some(value) = score.get("value") {
        let value = as_primitive(value)?.clone();
        object.remove("score");
        object.put("text", value);
    }
    Ok(())
}

/// The name of a player that is shown can't have more than one line anymore
// Instead of: Protocol1_15_2To1_16.registerPackets/0 STATUS_RESPONSE #8c2e75fa
pub(crate) fn status(wrapper: &mut Wrapper<'_>, _: &mut Context<'_>) -> Result<(), Error> {
    let mut status = Json::parse_all(wrapper.passthrough(STRING)?)?.ok_or(NULL)?;
    let Json::Object(object) = &mut status else { return Err(WRONG_JSON.into()) };
    let players = match object.get_mut("players") {
        None => return Ok(()),
        Some(Json::Object(it)) => it,
        Some(_) => return Err(WRONG_JSON.into()),
    };
    let Some(sample) = players.get("sample") else { return Ok(()) };
    let sample = as_array(sample)?;
    let mut all = Vec::with_capacity(sample.len());
    for player in sample {
        let info = as_object(player)?;
        let name = text_of(as_primitive(info.get("name").ok_or(NULL)?)?)?;
        if !name.contains('\n') {
            all.push(player.clone());
            continue;
        }
        let id = text_of(as_primitive(info.get("id").ok_or(NULL)?)?)?;
        let of_line = |it: String| {
            Json::Object(Object::of(vec![("name".into(), Json::Text(it.into())), ("id".into(), Json::Text(id.as_ref().into()))]))
        };
        all.extend(java::split(&name, "\n").into_iter().map(of_line));
    }
    if all.len() != sample.len() {
        players.put("sample", Json::Array(all));
        wrapper.set(STRING, 0, status.to_text().to_utf8().into_owned())?;
    }
    Ok(())
}

/// Until 1.15.2 the name of a channel has at most 32 characters
// Instead of: Protocol1_15_2To1_16.registerPackets/0 CUSTOM_PAYLOAD #1d51ee5a
pub(crate) fn custom_payload(wrapper: &mut Wrapper<'_>, _: &mut Context<'_>) -> Result<(), Error> {
    const MAX: i32 = 32;
    let channel = wrapper.passthrough(STRING)?;
    if java::length(channel) > MAX {
        wrapper.cancel();
        return Ok(());
    }
    if !matches!(java::namespaced(channel).as_str(), "minecraft:register" | "minecraft:unregister") {
        return Ok(());
    }
    let data = wrapper.read(SERVERBOUND_CUSTOM_PAYLOAD_DATA)?;
    let mut channels = java::split(&String::from_utf8_lossy(&data), "\0");
    channels.retain(|it| java::length(it) <= MAX);
    if channels.is_empty() {
        wrapper.cancel();
    } else {
        wrapper.write(SERVERBOUND_CUSTOM_PAYLOAD_DATA, channels.join("\0").into_bytes());
    }
    Ok(())
}
