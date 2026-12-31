//! 1.11.1 has no arrays of longs in its NBT, and no names of keys in its texts

use crate::chunk::old::chunk_1_9_3;
use crate::generated::v1_12_to_1_11_1::RULES;
use crate::generated::v1_12_to_1_11_1::block_item_packet_rewriter1_12::handle_sign_text;
use crate::java::{NULL, Tags as _};
use crate::json::{Json, Object};
use crate::key::strip_minecraft_namespace;
use crate::nbt::{Compound, List, Tag, TagKind};
use crate::rewriter::text::text_of;
use crate::{Context, Error, Wrapper, rewriter};

// Needs: BlockItemPacketRewriter1_12.handleSignText/2

// Instead of: BlockItemPacketRewriter1_12.registerPackets/0 LEVEL_CHUNK #1b9fd414
pub(crate) fn chunk(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let environment = context.world().environment;
    let chunk = wrapper.passthrough(chunk_1_9_3(environment))?;
    rewriter::legacy_items::chunk(RULES, chunk)?;
    for tag in &mut chunk.block_entities {
        let tag = tag.as_mut().ok_or(NULL)?;
        if tag.text("id").is_some_and(|it| strip_minecraft_namespace(&it) == "sign") {
            handle_sign_text(context, tag)?;
        }
    }
    Ok(())
}

// Instead of: ComponentRewriter1_12.processJsonObject/2 #2a13071f
pub(crate) fn own_json(object: &mut Object) -> Result<(), Error> {
    if let Some(key) = object.get("keybind") {
        let text = text_of(key)?.as_ref().into();
        object.remove("keybind");
        object.put("text", Json::Text(text));
    }
    Ok(())
}

/// Takes the arrays of longs out and gives them to `backup`. Returns whether there were some. A tag isn't nested deeper than it was read.
// Instead of: BlockItemPacketRewriter1_12.handleNbtToClient/2 #a2df7234
pub(crate) fn take_longs(tag: &mut Compound, backup: &mut Compound) -> Result<bool, Error> {
    Ok(without_longs(tag, backup))
}

fn without_longs(tag: &mut Compound, backup: &mut Compound) -> bool {
    let mut removed = Vec::new();
    let mut has_longs = false;
    for (name, tag) in tag.iter_mut() {
        match tag {
            Tag::Compound(tag) => {
                let mut inside = Compound::new();
                has_longs |= without_longs(tag, &mut inside);
                backup.put(name.clone(), Tag::Compound(inside));
            }
            Tag::LongArray(longs) => {
                backup.put(name.clone(), Tag::IntArray(halves(longs)));
                removed.push(name.clone());
            }
            Tag::List(list) if list.kind() == Some(TagKind::LongArray) => {
                let mut all = List::of(TagKind::IntArray);
                for longs in list.tags() {
                    if let Tag::LongArray(longs) = longs {
                        // It is of the kind of this list
                        let _ = all.push(Tag::IntArray(halves(longs)));
                    }
                }
                backup.put(name.clone(), Tag::List(all));
                removed.push(name.clone());
            }
            Tag::List(list) if list.kind() == Some(TagKind::Compound) => {
                let mut of_list = Compound::new();
                for (index, tag) in list.iter_mut().enumerate() {
                    let mut inside = Compound::new();
                    if let Tag::Compound(tag) = tag
                        && without_longs(tag, &mut inside)
                    {
                        of_list.put(index.to_string(), Tag::Compound(inside));
                    }
                }
                if !of_list.is_empty() {
                    backup.put(name.clone(), Tag::Compound(of_list));
                    has_longs = true;
                }
            }
            _ => {}
        }
    }
    let is_removed = |name: &crate::nbt::Text| removed.contains(name);
    tag.retain(|name, _| !is_removed(name));
    has_longs || !removed.is_empty()
}

fn halves(longs: &[i64]) -> Box<[i32]> {
    longs.iter().flat_map(|it| [(it >> 32) as i32, *it as i32]).collect()
}
