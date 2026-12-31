//! Items that are shown in a text, and texts that the client translates
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_12_2to1_13/rewriter/ComponentRewriter1_13.java

use crate::data::tables::{ITEMS_1_13, LANGUAGE_1_12};
use crate::generated::v1_12_2_to_1_13::item_ids1_12_2::IDS;
use crate::item::Item;
use crate::java::{self, NULL, namespaced};
use crate::json::{Json, Object};
use crate::key::strip_minecraft_namespace;
use crate::nbt::{Compound, Tag, Text};
use crate::rewriter::text::{as_primitive, text_of};
use crate::text::SerializerVersion;
use crate::text::convert::read_old_item;
use crate::{Context, Error};

// Instead of: ComponentRewriter1_13.handleHoverEvent/2 #2745354e
// Needs: ItemIds1_12_2.IDS
pub(crate) fn hover_event(_: &mut Context<'_>, event: &mut Object) -> Result<(), Error> {
    if text_of(as_primitive(event.get("action").ok_or(NULL)?)?)? != "show_item" {
        return Ok(());
    }
    let Some(value) = event.get("value") else { return Ok(()) };
    let mut tag = match read_old_item(value, SerializerVersion::V1_12) {
        // Java leaves what it can't read as it is
        Err(error) if java::is_caught(&error, true) => return Ok(()),
        result => result?,
    };
    convert(&mut tag)?;
    match SerializerVersion::V1_13.to_snbt(&Tag::Compound(tag)) {
        Ok(text) => event.put("value", Json::Array(vec![Json::Object(Object::of(vec![("text".into(), Json::Text(text))]))])),
        Err(error) if java::is_caught(&error, true) => {}
        Err(error) => return Err(error),
    }
    Ok(())
}

/// `ItemIds1_12_2.getId`: a name, or the number of an item that has one
fn number_of(name: &str) -> i32 {
    let number = || java::parse_int(Some(name)).ok().filter(|it| java::key_of(&IDS, *it).is_some());
    java::find(&IDS, strip_minecraft_namespace(name)).or_else(number).unwrap_or(1)
}

fn convert(tag: &mut Compound) -> Result<(), Error> {
    let name = match tag.get("id") {
        Some(Tag::String(it)) => it.to_utf8().into_owned(),
        _ => String::new(),
    };
    let old = match tag.get("tag") {
        Some(Tag::Compound(it)) => Some(it.clone()),
        _ => None,
    };
    let id = number_of(&name);
    let damage = tag.get("Damage").filter(|it| java::is_number(it)).map_or(0, java::tag_to_short);
    let was_empty = old.as_ref().is_some_and(Compound::is_empty);
    let mut item = Item { data: damage, tag: old.clone(), ..Item::new(id, 1) };
    crate::generated::v1_12_2_to_1_13::item_packet_rewriter1_13::handle_item_to_client(&mut item)?;
    if id != item.id {
        tag.put("id", Tag::String(namespaced(ITEMS_1_13.get(item.id).ok_or(NULL)?).into()));
    }
    if damage != item.data {
        tag.put("Damage", Tag::Short(item.data));
    }
    if old.is_some() {
        // An item with nothing in its tag gets another one for its old id, and Java shows the first one
        let new = item.tag.filter(|it| !was_empty || it.get("Damage").is_some() || it.get("map").is_some());
        tag.put("tag", Tag::Compound(new.unwrap_or_default()));
    }
    Ok(())
}

/// A text that isn't there anymore becomes the one that it was in English
// Instead of: ComponentRewriter1_13.handleTranslate/2 #635a068f
pub(crate) fn translate(object: &mut Object, key: &str) -> Result<(), Error> {
    if let Some(new) = LANGUAGE_1_12.new_name(key).filter(|it| *it != key) {
        object.put("translate", Json::Text(Text::from(new)));
    }
    Ok(())
}
