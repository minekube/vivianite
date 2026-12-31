//! Texts as Via changes them between versions that write them differently: MCStructs, the library that it uses.
//!
//! All versions read into the same [Component] and write from it. Since 1.20.3 a text is described by a codec, for JSON and NBT, before
//! it was JSON only.

mod change;
mod codec;
mod component;
pub mod convert;
mod data;
mod json;
mod legacy;
mod old_snbt;
mod snbt;
pub(crate) mod uri;

// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/util/SerializerVersion.java

use crate::json::Json;
use crate::nbt::{Compound, Tag, Text};
use crate::{Error, ErrorKind};
pub use component::Component;
pub(crate) use component::{Argument, Color, Content};
use snbt::Dialect;

/// Why a text can't be read or written, as far as Java makes a difference
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fault {
    /// `Result.error`: something else can be tried
    Refused,
    /// `SNbtDeserializeException` and `SNbtSerializeException`
    Snbt,
    /// `JsonSyntaxException`, and what Gson makes one of
    Syntax,
    /// Any other `JsonParseException`
    Json,
    /// Any other exception
    Thrown,
    /// More than we want to do, or where the stack of Java overflows. Nothing else is tried then.
    Limit,
}

/// What is a `JsonSyntaxException`, which some callers catch
pub(crate) const WRONG_SYNTAX: ErrorKind = ErrorKind::Malformed("the JSON of a text");

/// A `JsonParseException` that is no `JsonSyntaxException`
pub(crate) const NO_TEXT: ErrorKind = ErrorKind::Malformed("JSON that is no text");

pub(crate) type Part<T> = Result<T, Fault>;

impl From<Fault> for Error {
    fn from(fault: Fault) -> Self {
        match fault {
            Fault::Limit => ErrorKind::Limit("a text").into(),
            Fault::Syntax => WRONG_SYNTAX.into(),
            Fault::Json => NO_TEXT.into(),
            _ => ErrorKind::Malformed("a text").into(),
        }
    }
}

/// How many texts can be in each other. NBT and JSON have hardly room for more, and it has to fit into a stack of 2 MiB.
const MAX_DEPTH: usize = 256;

/// How a version writes texts
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[allow(non_camel_case_types)]
pub enum SerializerVersion {
    V1_6,
    V1_7,
    V1_8,
    V1_9,
    V1_12,
    V1_13,
    V1_14,
    V1_15,
    V1_16,
    V1_17,
    V1_18,
    V1_19_4,
    V1_20_3,
    V1_20_5,
    V1_21_4,
    V1_21_6,
}

/// By the names in Java
impl std::str::FromStr for SerializerVersion {
    type Err = Error;

    fn from_str(name: &str) -> Result<Self, Error> {
        use SerializerVersion::*;
        let all = [V1_6, V1_7, V1_8, V1_9, V1_12, V1_13, V1_14, V1_15, V1_16, V1_17, V1_18, V1_19_4, V1_20_3, V1_20_5, V1_21_4, V1_21_6];
        all.into_iter().find(|it| format!("{it:?}") == name).ok_or_else(|| ErrorKind::Malformed("a version").into())
    }
}

impl SerializerVersion {
    fn has_codec(self) -> Result<(), Error> {
        if self >= Self::V1_20_3 { Ok(()) } else { Err(ErrorKind::Malformed("a text as NBT before 1.20.3").into()) }
    }

    fn snbt(self) -> Result<Dialect, Error> {
        Ok(match self {
            Self::V1_7 => Dialect::V1_7,
            Self::V1_8 | Self::V1_9 => Dialect::V1_8,
            Self::V1_12 | Self::V1_13 => Dialect::V1_12,
            Self::V1_6 | Self::V1_21_6 => return Err(ErrorKind::Malformed("SNBT").into()),
            _ => Dialect::V1_14,
        })
    }

    /// `toString`
    pub fn to_text(self, component: &Component) -> Result<Text, Error> {
        let json = self.to_json(component)?;
        Ok(if self < Self::V1_14 { json.to_html() } else { json.to_text_without_nulls() })
    }

    /// `toJson`
    pub fn to_json(self, component: &Component) -> Result<Json, Error> {
        Ok(if self >= Self::V1_20_3 { codec::write(component, self)? } else { json::write(component, self)? })
    }

    /// `toTag` of a component
    pub fn to_tag(self, component: &Component) -> Result<Tag, Error> {
        self.has_codec()?;
        Ok(codec::write(component, self)?)
    }

    /// `toComponent` of a string with JSON. Old versions make nothing of `null`.
    pub fn read_text(self, json: &Text) -> Result<Option<Component>, Error> {
        if self < Self::V1_20_3 {
            return Ok(json::read_text(json, self)?);
        }
        Ok(Some(codec::read(&Json::parse_text(json)?, self)?))
    }

    /// `jsonSerializer.deserialize` of a string, which takes a bit more than JSON in every version
    fn read_text_leniently(self, json: &Text) -> Result<Option<Component>, Error> {
        if self < Self::V1_20_3 {
            return Ok(json::read_text_leniently(json, self)?);
        }
        Ok(read_leniently(json, |it| codec::read(it, self).map(Some))?)
    }

    /// `toComponent` of JSON, which makes nothing of a null
    pub fn read_json(self, json: &Json) -> Result<Option<Component>, Error> {
        if self < Self::V1_20_3 {
            return Ok(json::read(json, self)?);
        }
        if *json == Json::Null { Ok(None) } else { Ok(Some(codec::read(json, self)?)) }
    }

    /// `toComponent` of a tag
    pub fn read_tag(self, tag: &Tag) -> Result<Component, Error> {
        self.has_codec()?;
        Ok(codec::read(tag, self)?)
    }

    /// `toTag` of a string with SNBT, which only in 1.7 can be something else than a compound
    pub fn read_snbt(self, snbt: &Text) -> Result<Tag, Error> {
        Ok(self.snbt()?.read(snbt)?)
    }

    /// `toSNBT`
    pub fn to_snbt(self, tag: &Tag) -> Result<Text, Error> {
        Ok(self.snbt()?.write(tag)?)
    }
}

/// `toString` of a tag of ViaNBT
pub(crate) fn tag_text(tag: &Compound) -> Result<Text, Error> {
    Ok(Dialect::Via.write(&Tag::Compound(tag.clone()))?)
}

/// `Gson.fromJson` of a string. It only looks at what comes after the JSON if there is a text in it.
fn read_leniently(json: &Text, read: impl FnOnce(&Json) -> Part<Option<Component>>) -> Part<Option<Component>> {
    let Some((json, is_all)) = Json::parse_first(json.as_bytes()).map_err(|_| Fault::Syntax)? else { return Ok(None) };
    let component = if json == Json::Null { None } else { read(&json)? };
    if component.is_some() && !is_all { Err(Fault::Syntax) } else { Ok(component) }
}

fn compound(tag: Tag) -> Part<Compound> {
    if let Tag::Compound(it) = tag { Ok(it) } else { Err(Fault::Thrown) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use SerializerVersion::*;

    fn in_small_stack(run: impl FnOnce() + Send + 'static) {
        std::thread::Builder::new().stack_size(2 << 20).spawn(run).unwrap().join().unwrap();
    }

    /// Reads, writes and drops texts in texts, as many as there can be
    #[test]
    fn hostile_depth() {
        fn nest(around: impl Fn(Tag) -> Tag, version: SerializerVersion) {
            let mut tag = Tag::String("a".into());
            for depth in 1..=MAX_DEPTH + 1 {
                if depth == MAX_DEPTH {
                    let text = version.read_tag(&tag).unwrap();
                    version.to_tag(&text).unwrap();
                    version.to_text(&text).unwrap();
                }
                tag = around(tag);
            }
            assert_eq!(version.read_tag(&tag), Err(Fault::Limit.into()));
        }
        fn map(entries: impl IntoIterator<Item = (&'static str, Tag)>) -> Tag {
            Tag::Compound(entries.into_iter().collect())
        }
        in_small_stack(|| {
            nest(|tag| Tag::List(crate::nbt::List::from_tags(vec![tag])), V1_21_4);
            nest(|tag| map([("selector", Tag::String("a".into())), ("separator", tag)]), V1_21_4);
            let hover = |tag, contents| map([("action", Tag::String("show_text".into())), (contents, tag)]);
            nest(move |tag| map([("text", Tag::String("a".into())), ("hoverEvent", hover(tag, "contents"))]), V1_21_4);
            nest(move |tag| map([("text", Tag::String("a".into())), ("hoverEvent", hover(tag, "value"))]), V1_20_3);
            nest(move |tag| map([("text", Tag::String("a".into())), ("hover_event", hover(tag, "value"))]), V1_21_6);
        });
    }

    /// As many texts in each other as there can be, in JSON of old versions
    #[test]
    fn hostile_depth_of_old_json() {
        in_small_stack(|| {
            for (version, before, after) in [
                (V1_8, "[", "]"),
                (V1_6, r#"{"text":["#, "]}"),
                (V1_6, r#"{"translate":"%s","using":["#, "]}"),
                (V1_19_4, r#"{"text":"","extra":["#, "]}"),
                (V1_12, r#"{"translate":"%s","with":["#, "]}"),
                (V1_12, r#"{"text":"","hoverEvent":{"action":"show_text","value":"#, "}}"),
                (V1_19_4, r#"{"text":"","hoverEvent":{"action":"show_text","contents":"#, "}}"),
                (V1_19_4, r#"{"selector":"a","separator":"#, "}"),
            ] {
                let read = |depth: usize| {
                    let json = format!("{}{{\"text\":\"a\"}}{}", before.repeat(depth), after.repeat(depth));
                    version.read_text(&json.as_str().into())
                };
                // JSON has a limit too
                let deepest = (1..MAX_DEPTH).rev().find_map(|it| read(it).ok()).flatten().unwrap();
                version.to_text(&deepest).unwrap();
                let _ = deepest.to_legacy(&|_| None);
                let _ = deepest.to_plain();
                deepest.split("a").unwrap();
                assert!(read(MAX_DEPTH * 4).is_err());
            }
        });
    }

    /// Old SNBT is looked through again for each part and level
    #[test]
    fn hostile_snbt() {
        in_small_stack(|| {
            for version in [V1_7, V1_8, V1_12, V1_14] {
                for (before, after) in [("{a:", "}"), ("[", "]"), ("[a:", "]"), ("[", ""), ("{\"a", ""), ("\\\"", "")] {
                    for count in [100, 400, 20_000] {
                        let snbt = format!("{{a:{}1{}}}", before.repeat(count), after.repeat(count));
                        if let Ok(tag) = version.read_snbt(&snbt.as_str().into()) {
                            let _ = version.to_snbt(&tag);
                        }
                    }
                }
                for part in ["1,", ",", "a:1,", "\"", "\\", "{},", "[],", "{a:1},"] {
                    let _ = version.read_snbt(&format!("{{a:[{}]}}", part.repeat(20_000)).as_str().into());
                }
            }
        });
    }
}
