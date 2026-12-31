//! Height maps whose numbers go over the end of a long, numbers of biomes of before 1.16, and texts without colours of their own

use crate::chunk::old::{OldChunk, without_padding};
use crate::generated::v1_15_2_to_1_16::attribute_mappings1_16::ATTRIBUTE_MAPPINGS;
use crate::generated::v1_16_2_to_1_16_1::protocol_storables1_16_2::ProtocolStorables1_16_2;
use crate::generated::v1_16_to_1_15_2::RULES;
use crate::generated::v1_16_to_1_15_2::block_item_packet_rewriter1_16::handle_block_entity;
use crate::java::NULL;
use crate::json::{Json, Object};
use crate::key::strip_minecraft_namespace;
use crate::nbt::Tag;
use crate::rewriter::text::{self, WRONG_JSON, as_object, as_primitive, text_of};
use crate::text::{SerializerVersion, convert};
use crate::types::STRING;
use crate::version::ProtocolVersion;
use crate::{Context, Error, ErrorKind, Wrapper};

// Instead of: BlockItemPacketRewriter1_16.registerPackets/0 LEVEL_CHUNK #5f2e0bfb
pub(crate) fn chunk(context: &mut Context<'_>, chunk: &mut OldChunk) -> Result<(), Error> {
    const PLAINS: i32 = 1;
    const NETHER: i32 = 8;
    for (_, map) in chunk.height_tag.as_mut().ok_or(NULL)?.iter_mut() {
        if let Tag::LongArray(cells) = map {
            *cells = without_padding(cells);
        }
    }
    if let Some(biomes) = &mut chunk.biomes {
        if context.route().server() >= ProtocolVersion::V1_16_2 {
            // What the step from 1.16.2 has noted when the client joined
            let known = &context.storage_of::<ProtocolStorables1_16_2>("Protocol1_16_2To1_16_1")?.biome_storage;
            for it in biomes {
                *it = Some(known.legacy(*it)).filter(|it| *it != -1).unwrap_or(PLAINS);
            }
        } else {
            biomes.iter_mut().filter(|it| matches!(it, 170..=173)).for_each(|it| *it = NETHER);
        }
    }
    chunk.block_entities.iter_mut().try_for_each(|it| handle_block_entity(it.as_mut().ok_or(NULL)?))
}

// Instead of: BackwardsMappingData1_16.mappedAttributeIdentifier/1 #d8618436
pub(crate) fn attribute(identifier: &str) -> Result<String, Error> {
    let found = ATTRIBUTE_MAPPINGS.iter().find(|it| strip_minecraft_namespace(it.1) == identifier);
    Ok(found.map_or(identifier, |it| it.0).into())
}

// Instead of: Protocol1_16To1_15_2.registerPackets/0 STATUS_RESPONSE #58effdcb
pub(crate) fn status(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let mut status = Json::parse_all(wrapper.passthrough(STRING)?)?.ok_or(NULL)?;
    let Json::Object(object) = &mut status else { return Err(WRONG_JSON.into()) };
    let Some(description) = object.get_mut("description") else { return Ok(()) };
    text::process_json(RULES, context, Some(description))?;
    wrapper.set(STRING, 0, status.to_text().to_utf8().into_owned())
}

/// Colours that have no name, copying, and what is shown at the cursor are written in another way before 1.16
// Instead of: TranslatableRewriter1_16.processText/2 #032f8a40
pub(crate) fn text(object: &mut Object) -> Result<(), Error> {
    if let Some(color) = object.get("color") {
        let name = text_of(as_primitive(color)?)?;
        if let Some(digits) = name.strip_prefix('#') {
            let color = i32::from_str_radix(digits, 16).map_err(|_| ErrorKind::Malformed("a color"))?;
            object.put("color", Json::Text(closest_color(color).into()));
        }
    }
    match object.get_mut("clickEvent") {
        None => {}
        Some(Json::Object(event)) => {
            if let Some(action) = event.get("action")
                && text_of(action)? == "copy_to_clipboard"
            {
                event.put("action", Json::Text("suggest_command".into()));
            }
        }
        Some(_) => return Err(WRONG_JSON.into()),
    }
    let Some(event) = object.get("hoverEvent") else { return Ok(()) };
    if as_object(event)?.get("contents").is_none() {
        return Ok(());
    }
    let converted = convert::convert_json(&Json::Object(object.clone()), SerializerVersion::V1_16, SerializerVersion::V1_15)?;
    let event = match as_object(&converted)?.get("hoverEvent") {
        Some(event) => Json::Object(as_object(event)?.clone()),
        None => Json::Null,
    };
    object.put("hoverEvent", event);
    Ok(())
}

const COLORS: [(&str, i32); 16] = [
    ("black", 0x000000),
    ("dark_blue", 0x0000aa),
    ("dark_green", 0x00aa00),
    ("dark_aqua", 0x00aaaa),
    ("dark_red", 0xaa0000),
    ("dark_purple", 0xaa00aa),
    ("gold", 0xffaa00),
    ("gray", 0xaaaaaa),
    ("dark_gray", 0x555555),
    ("blue", 0x5555ff),
    ("green", 0x55ff55),
    ("aqua", 0x55ffff),
    ("red", 0xff5555),
    ("light_purple", 0xff55ff),
    ("yellow", 0xffff55),
    ("white", 0xffffff),
];

/// The first one of those that are nearest, for an eye that sees green best
fn closest_color(color: i32) -> &'static str {
    let difference = |other: i32| {
        if other == color {
            return -1;
        }
        let part = |of: i32, by: i32| of >> by & 0xFF;
        let [red, green, blue] = [16, 8, 0].map(|by| part(other, by) - part(color, by));
        // Never more than 255, so that Java's `>> 8` of it is 0 and of what is left of 255 too
        2 * red * red + 4 * green * green + 2 * blue * blue
    };
    COLORS.iter().min_by_key(|it| difference(it.1)).map_or("white", |it| it.0)
}
