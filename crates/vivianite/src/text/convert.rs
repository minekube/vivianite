//! What Via does with whole texts from one version to another
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/util/ComponentUtil.java

use super::SerializerVersion::{self, *};
use super::component::{Argument, Component, Content, Hover};
use super::{Fault, codec, json};
use crate::json::{Json, Object};
use crate::nbt::{Compound, Tag, Text};
use crate::{Error, java};
use std::sync::Arc;

const ERROR: &str = "<error>";
/// How many bytes a string in NBT can have
const MAX_STRING: usize = 65_535;

/// What Java catches there is this text instead
fn or_error<T>(result: Result<T, Fault>, error: impl FnOnce() -> T) -> Result<T, Error> {
    match result {
        Err(Fault::Limit) => Err(Fault::Limit.into()),
        result => Ok(result.unwrap_or_else(|_| error())),
    }
}

/// `plainToJson`
pub fn plain_to_json(text: &str) -> Json {
    Json::Object(Object::of(vec![("text".into(), Json::Text(text.into()))]))
}

/// `emptyJsonComponent`
pub fn empty_json() -> Json {
    plain_to_json("")
}

/// `tagToJson`, from 1.20.3 to 1.19.4
pub fn tag_to_json(tag: &Tag) -> Result<Json, Error> {
    let json = codec::read(tag, V1_20_3).and_then(|it| json::write(&it, V1_19_4));
    or_error(json, || plain_to_json(ERROR))
}

/// `jsonToTag`, from 1.19.4 to 1.20.3. A null is no text.
pub fn json_to_tag(json: &Json) -> Result<Option<Tag>, Error> {
    if *json == Json::Null {
        return Ok(None);
    }
    let tag = json::read(json, V1_19_4).and_then(|it| codec::write(&it.ok_or(Fault::Thrown)?, V1_20_3));
    or_error(tag.map(trim_strings), || Tag::String(ERROR.into())).map(Some)
}

/// `trimStrings`: strings that are too long to be written, like all of what is in a box, are `{}` instead
pub fn trim_strings(mut tag: Tag) -> Tag {
    fn trim(tag: &mut Tag) {
        match tag {
            Tag::String(it) if it.as_bytes().len() > MAX_STRING && it.to_utf8().len() > MAX_STRING => *it = "{}".into(),
            Tag::Compound(it) => it.iter_mut().for_each(|it| trim(it.1)),
            Tag::List(it) => it.iter_mut().for_each(trim),
            _ => {}
        }
    }
    trim(&mut tag);
    tag
}

/// `tagToJsonString`, from 1.20.5 to 1.20.3
pub fn tag_to_json_text(tag: &Tag) -> Result<Text, Error> {
    let json = codec::read(tag, V1_20_5).and_then(|it| codec::write::<Json>(&it, V1_20_3));
    Ok(or_error(json, || plain_to_json(ERROR))?.to_text_without_nulls())
}

/// `jsonStringToTag`, from 1.20.3 to 1.20.5 if nothing else is said
pub fn json_text_to_tag(json: &Text, from: SerializerVersion, to: SerializerVersion) -> Result<Tag, Error> {
    let component = from.read_text_leniently(json)?.ok_or(Fault::Thrown)?;
    to.to_tag(&component)
}

/// `convertJson` of JSON
pub fn convert_json(json: &Json, from: SerializerVersion, to: SerializerVersion) -> Result<Json, Error> {
    convert(from.read_json(json)?, from, to)
}

/// `convertJson` of a string
pub fn convert_json_text(json: &Text, from: SerializerVersion, to: SerializerVersion) -> Result<Json, Error> {
    convert(from.read_text(json)?, from, to)
}

/// `convertJsonOrEmpty`, which doesn't convert what appears over a text
pub fn convert_json_or_empty(json: &Text, from: SerializerVersion, to: SerializerVersion) -> Result<Json, Error> {
    from.read_text(json)?.map_or_else(|| Ok(empty_json()), |it| to.to_json(&it))
}

fn convert(component: Option<Component>, from: SerializerVersion, to: SerializerVersion) -> Result<Json, Error> {
    let to_old = from >= V1_16 && to < V1_16;
    let Some(mut component) = component else {
        return if to_old { Err(Fault::Thrown.into()) } else { Ok(Json::Null) };
    };
    if to_old {
        all_hovers_to_old(&mut component, to)?;
    }
    to.to_json(&component)
}

fn all_hovers_to_old(component: &mut Component, to: SerializerVersion) -> Result<(), Error> {
    hover_to_old(component, to)?;
    component.siblings.iter_mut().try_for_each(|it| all_hovers_to_old(it, to))
}

/// `convertHoverToLegacy`, which forgets the siblings of arguments
fn hover_to_old(component: &mut Component, to: SerializerVersion) -> Result<(), Error> {
    if let Content::Translation(it) = &mut component.content {
        for argument in &mut it.arguments {
            if let Argument::Component(it) = argument {
                hover_to_old(it, to)?;
            }
        }
    }
    let snbt = |entries: Vec<(Text, Tag)>| to.to_snbt(&Tag::Compound(entries.into_iter().collect::<Compound>()));
    let string = |it: &str| Tag::String(it.into());
    let old = match component.style.hover.as_deref() {
        Some(Hover::Entity(it)) => {
            let name = it.name.as_ref().map_or_else(|| to.to_text(&Component::default()), |it| to.to_text(it))?;
            let entries = vec![
                ("type".into(), string(it.kind.as_str())),
                ("id".into(), string(&java::uuid(it.id))),
                ("name".into(), Tag::String(name)),
            ];
            Hover::LegacyEntity(snbt(entries)?.into())
        }
        Some(Hover::Item(it)) => {
            let mut entries = vec![("id".into(), string(it.id.as_str())), ("Count".into(), Tag::Byte(it.count as i8))];
            entries.extend(it.tag.clone().map(|it| ("tag".into(), Tag::Compound(it))));
            Hover::LegacyItem(snbt(entries)?)
        }
        _ => return Ok(()),
    };
    component.style.hover = Some(Arc::new(old));
    Ok(())
}

/// `legacyToJson`
pub fn legacy_to_json(message: &Text) -> Result<Json, Error> {
    V1_12.to_json(&Component::of_legacy(message))
}

/// `legacyToJsonString`. A text of an item would be italic if nothing is said.
pub fn legacy_to_json_text(message: &Text, is_of_item: bool) -> Result<Text, Error> {
    let mut component = Component::of_legacy(message);
    if is_of_item {
        for part in std::iter::once(&mut component.style).chain(component.siblings.iter_mut().map(|it| &mut it.style)) {
            if !part.is_empty() {
                part.italic = part.italic.or(Some(false));
            }
        }
    }
    V1_12.to_text(&component)
}

/// `ChatUtil.legacyToJsonString` with a text behind it that the client translates, for an item
pub fn legacy_to_json_with(message: &Text, translation: &str) -> Result<Text, Error> {
    let mut component = Component::of_legacy(message);
    component.siblings.push(Content::Text(" ".into()).into());
    component.siblings.push(Content::translation(translation.into(), Vec::new()).into());
    component.style.italic = component.style.italic.or(Some(false));
    V1_12.to_text(&component)
}

/// `jsonToLegacy` of a string
pub fn json_text_to_legacy(json: &Text) -> Result<Text, Error> {
    V1_12.read_text(json)?.ok_or(Fault::Thrown)?.to_legacy(&|_| None)
}

/// `jsonToLegacy` of JSON
pub fn json_to_legacy(json: &Json) -> Result<Text, Error> {
    V1_12.read_json(json)?.ok_or(Fault::Thrown)?.to_legacy(&|_| None)
}

/// `deserializeLegacyShowItem`: the SNBT that is the text of JSON
pub fn read_old_item(json: &Json, version: SerializerVersion) -> Result<Compound, Error> {
    read_item(&version.read_json(json)?.ok_or(Fault::Thrown)?, version)
}

/// `deserializeShowItem`: the SNBT that is the text of a tag
pub fn read_shown_item(tag: &Tag, version: SerializerVersion) -> Result<Compound, Error> {
    read_item(&version.read_tag(tag)?, version)
}

fn read_item(component: &Component, version: SerializerVersion) -> Result<Compound, Error> {
    Ok(super::compound(version.read_snbt(&component.plain_text(None)?)?)?)
}
