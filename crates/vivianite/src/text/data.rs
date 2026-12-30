//! What texts are written as since 1.20.3: JSON or NBT
// Ported from MCStructs: converter.impl.v1_20_3.JsonConverter_v1_20_3, converter.impl.v1_20_3.NbtConverter_v1_20_3,
// converter.impl.v1_20_3.JavaConverter_v1_20_3, converter.impl.v1_20_5.JsonConverter_v1_20_5,
// converter.impl.v1_21_5.NbtConverter_v1_21_5, converter.DataConverter

use super::component::Argument;
use super::{Fault, Part, SerializerVersion};
use crate::item::hash_map::in_order;
use crate::java;
use crate::json::{Json, Object, scaled};
use crate::nbt::{Compound, List, Tag, TagKind, Text};
use std::borrow::Cow;

/// How values are read and written
#[derive(Clone, Copy)]
pub(super) struct Mode {
    pub(super) version: SerializerVersion,
    /// Whether JSON has numbers for booleans and booleans for numbers
    pub(super) is_lenient: bool,
}

/// `DataConverter`
pub(super) trait Data: Clone {
    fn is_map(&self) -> bool;
    fn get(&self, name: &str) -> Option<&Self>;
    fn as_text(&self) -> Part<&Text>;
    fn as_bool(&self, mode: Mode) -> Part<bool>;
    fn as_int(&self, mode: Mode) -> Part<i32>;
    fn as_float(&self, mode: Mode) -> Part<f32>;
    fn as_list(&self) -> Part<Vec<Cow<'_, Self>>>;
    fn as_int_array(&self) -> Part<Vec<i32>>;
    /// `JavaConverter`: only what isn't made of other values
    fn as_argument(&self) -> Part<Argument>;
    /// `NbtConverter.toCodec`. With `is_copied` it is made anew even if it is a tag already, which can change the order.
    fn to_compound(&self, mode: Mode, is_copied: bool) -> Part<Compound>;

    fn of_text(text: Text) -> Self;
    fn of_bool(value: bool) -> Self;
    fn of_int(value: i32) -> Self;
    fn of_list(values: Vec<Self>, version: SerializerVersion) -> Self;
    fn of_uuid(uuid: u128) -> Self;
    fn of_number(number: &Tag) -> Part<Self>;
    fn of_compound(compound: &Compound) -> Part<Self>;
    /// The entries come out as a `HashMap` has them
    fn of_map(entries: Vec<(Text, Self)>) -> Self;
}

fn uuid_ints(uuid: u128) -> [i32; 4] {
    [96, 64, 32, 0].map(|shift| (uuid >> shift) as i32)
}

impl Data for Json {
    fn is_map(&self) -> bool {
        matches!(self, Self::Object(_))
    }

    fn get(&self, name: &str) -> Option<&Self> {
        if let Self::Object(it) = self { it.get(name) } else { None }
    }

    fn as_text(&self) -> Part<&Text> {
        if let Self::Text(it) = self { Ok(it) } else { Err(Fault::Refused) }
    }

    fn as_bool(&self, mode: Mode) -> Part<bool> {
        match self {
            Self::Bool(it) => Ok(*it),
            Self::Number(_) if mode.is_lenient => Ok(self.as_i64().ok_or(Fault::Thrown)? as i8 != 0),
            _ => Err(Fault::Refused),
        }
    }

    fn as_int(&self, mode: Mode) -> Part<i32> {
        match self {
            Self::Number(_) => Ok(self.as_i64().ok_or(Fault::Thrown)? as i32),
            Self::Bool(it) if mode.is_lenient => Ok((*it).into()),
            _ => Err(Fault::Refused),
        }
    }

    fn as_float(&self, mode: Mode) -> Part<f32> {
        match self {
            Self::Number(it) => it.parse().map_err(|_| Fault::Thrown),
            Self::Bool(it) if mode.is_lenient => Ok((*it).into()),
            _ => Err(Fault::Refused),
        }
    }

    fn as_list(&self) -> Part<Vec<Cow<'_, Self>>> {
        if let Self::Array(it) = self { Ok(it.iter().map(Cow::Borrowed).collect()) } else { Err(Fault::Refused) }
    }

    /// One number is enough for all others to be asked for theirs
    fn as_int_array(&self) -> Part<Vec<i32>> {
        fn as_int(json: &Json) -> Part<i32> {
            match json {
                Json::Number(_) => json.as_i64().map(|it| it as i32),
                Json::Text(it) => it.as_str().and_then(|it| java::parse_int(Some(it)).ok()),
                Json::Array(all) => return if let [only] = all.as_slice() { as_int(only) } else { Err(Fault::Thrown) },
                _ => None,
            }
            .ok_or(Fault::Thrown)
        }
        match self {
            Self::Array(all) if all.iter().any(|it| matches!(it, Self::Number(_))) => all.iter().map(as_int).collect(),
            _ => Err(Fault::Refused),
        }
    }

    fn as_argument(&self) -> Part<Argument> {
        Ok(match self {
            // Java asks for the class of it
            Self::Null => return Err(Fault::Thrown),
            Self::Bool(it) => Argument::Bool(*it),
            Self::Number(it) => Argument::Number(tag_of_number(it)?),
            Self::Text(it) => Argument::Text(it.clone()),
            Self::Array(_) | Self::Object(_) => return Err(Fault::Refused),
        })
    }

    fn to_compound(&self, mode: Mode, _: bool) -> Part<Compound> {
        match tag_of(self, mode.version)? {
            Some(Tag::Compound(it)) => Ok(it),
            _ => Err(Fault::Refused),
        }
    }

    fn of_text(text: Text) -> Self {
        Self::Text(text)
    }

    fn of_bool(value: bool) -> Self {
        Self::Bool(value)
    }

    fn of_int(value: i32) -> Self {
        Self::Number(value.to_string().into())
    }

    fn of_list(values: Vec<Self>, _: SerializerVersion) -> Self {
        Self::Array(values)
    }

    fn of_uuid(uuid: u128) -> Self {
        Self::Array(uuid_ints(uuid).map(Self::of_int).into())
    }

    fn of_number(number: &Tag) -> Part<Self> {
        Ok(Self::Number(java::value_text(number).map_err(|_| Fault::Thrown)?.into()))
    }

    fn of_compound(compound: &Compound) -> Part<Self> {
        let entries = in_order(compound.iter().map(|(name, tag)| Ok((name.clone(), json_of(tag)?))).collect::<Part<_>>()?);
        Ok(Self::of_map(entries))
    }

    fn of_map(entries: Vec<(Text, Self)>) -> Self {
        Self::Object(Object::of(in_order(entries)))
    }
}

fn json_of(tag: &Tag) -> Part<Json> {
    fn array<T: Into<i64> + Copy>(all: &[T]) -> Json {
        Json::Array(all.iter().map(|it| Json::Number((*it).into().to_string().into())).collect())
    }
    Ok(match tag {
        Tag::String(it) => Json::Text(it.clone()),
        Tag::Compound(it) => Json::of_compound(it)?,
        Tag::List(it) => Json::Array(unwrapped(it).map(json_of).collect::<Part<_>>()?),
        Tag::ByteArray(it) => array(&it.iter().map(|it| *it as i8).collect::<Vec<_>>()),
        Tag::IntArray(it) => array(it),
        Tag::LongArray(it) => array(it),
        number => Json::of_number(number)?,
    })
}

/// A null is nothing
fn tag_of(json: &Json, version: SerializerVersion) -> Part<Option<Tag>> {
    Ok(Some(match json {
        Json::Null => return Ok(None),
        Json::Bool(it) => Tag::Byte((*it).into()),
        Json::Number(it) => tag_of_number(it)?,
        Json::Text(it) => Tag::String(it.clone()),
        Json::Array(all) => {
            let tags = all.iter().map(|it| tag_of(it, version)).collect::<Part<Vec<_>>>()?;
            // Before 1.21.5 a list of nothing but nulls is empty
            if version < SerializerVersion::V1_21_6 && tags.iter().all(Option::is_none) {
                return Ok(Some(Tag::List(List::default())));
            }
            Tag::of_list(tags.into_iter().collect::<Option<_>>().ok_or(Fault::Refused)?, version)
        }
        Json::Object(all) => {
            let entries = all.iter().map(|(name, value)| Ok((name.clone(), tag_of(value, version)?.ok_or(Fault::Refused)?)));
            Tag::of_map(in_order(entries.collect::<Part<_>>()?))
        }
    }))
}

/// The smallest kind that has the number
fn tag_of_number(number: &str) -> Part<Tag> {
    let (digits, shift) = scaled(number).ok_or(Fault::Refused)?;
    if let Some(whole) = whole(digits, shift, number.starts_with('-')) {
        return Ok(match (i8::try_from(whole), i16::try_from(whole), i32::try_from(whole)) {
            (Ok(it), _, _) => Tag::Byte(it),
            (_, Ok(it), _) => Tag::Short(it),
            (_, _, Ok(it)) => Tag::Int(it),
            _ => Tag::Long(whole),
        });
    }
    let value = number.parse::<f64>().map_err(|_| Fault::Refused)?;
    let short = value as f32;
    Ok(if f64::from(short) == value { Tag::Float(short) } else { Tag::Double(value) })
}

/// `BigDecimal.longValueExact`
fn whole(digits: impl Iterator<Item = u8> + Clone, shift: i64, is_negative: bool) -> Option<i64> {
    if digits.clone().all(|it| it == b'0') {
        return Some(0);
    }
    let count = digits.clone().count().checked_sub(shift.min(0).unsigned_abs() as usize)?;
    if digits.clone().skip(count).any(|it| it != b'0') {
        return None;
    }
    let sign = if is_negative { -1 } else { 1 };
    let mut digits = digits.take(count).chain(std::iter::repeat_n(b'0', shift.max(0) as usize));
    digits.try_fold(0_i64, |value, digit| value.checked_mul(10)?.checked_add(sign * i64::from(digit - b'0')))
}

/// The tags of a list. Of one with compounds those with a single entry without a name are what is in them.
fn unwrapped(list: &List) -> impl Iterator<Item = &Tag> {
    let has_compounds = list.kind() == Some(TagKind::Compound);
    list.tags().iter().map(move |tag| match tag {
        Tag::Compound(it) if has_compounds && it.len() == 1 => it.get("").unwrap_or(tag),
        _ => tag,
    })
}

impl Data for Tag {
    fn is_map(&self) -> bool {
        matches!(self, Self::Compound(_))
    }

    fn get(&self, name: &str) -> Option<&Self> {
        self.as_compound()?.get(name)
    }

    fn as_text(&self) -> Part<&Text> {
        self.as_text().ok_or(Fault::Refused)
    }

    fn as_bool(&self, mode: Mode) -> Part<bool> {
        Ok(self.as_int(mode)? as i8 != 0)
    }

    fn as_int(&self, _: Mode) -> Part<i32> {
        self.as_i32().ok_or(Fault::Refused)
    }

    fn as_float(&self, _: Mode) -> Part<f32> {
        Ok(match *self {
            Self::Float(it) => it,
            Self::Double(it) => it as f32,
            Self::Long(it) => it as f32,
            _ => self.as_i32().ok_or(Fault::Refused)? as f32,
        })
    }

    fn as_list(&self) -> Part<Vec<Cow<'_, Self>>> {
        Ok(match self {
            Self::List(it) => unwrapped(it).map(Cow::Borrowed).collect(),
            Self::ByteArray(it) => it.iter().map(|it| Cow::Owned(Self::Byte(*it as i8))).collect(),
            Self::IntArray(it) => it.iter().map(|it| Cow::Owned(Self::Int(*it))).collect(),
            Self::LongArray(it) => it.iter().map(|it| Cow::Owned(Self::Long(*it))).collect(),
            _ => return Err(Fault::Refused),
        })
    }

    fn as_int_array(&self) -> Part<Vec<i32>> {
        Data::as_list(self)?.iter().map(|it| it.as_i32().ok_or(Fault::Refused)).collect()
    }

    fn as_argument(&self) -> Part<Argument> {
        Ok(match self {
            Self::String(it) => Argument::Text(it.clone()),
            number if number.as_i32().is_some() => Argument::Number(number.clone()),
            _ => return Err(Fault::Refused),
        })
    }

    fn to_compound(&self, mode: Mode, is_copied: bool) -> Part<Compound> {
        match self {
            Self::Compound(it) if !is_copied => Ok(it.clone()),
            Self::Compound(it) => match copy_of(&Self::Compound(it.clone()), mode.version) {
                Self::Compound(it) => Ok(it),
                _ => Err(Fault::Refused),
            },
            _ => Err(Fault::Refused),
        }
    }

    fn of_text(text: Text) -> Self {
        Self::String(text)
    }

    fn of_bool(value: bool) -> Self {
        Self::Byte(value.into())
    }

    fn of_int(value: i32) -> Self {
        Self::Int(value)
    }

    /// `mergeList`
    fn of_list(values: Vec<Self>, version: SerializerVersion) -> Self {
        let is_new = version >= SerializerVersion::V1_21_6;
        let Some(first) = values.first() else { return Self::List(List::default()) };
        let are_equal = values.iter().skip(1).all(|it| it == first);
        if are_equal && !is_new {
            match first {
                Self::Byte(it) => return Self::ByteArray(vec![*it as u8; values.len()].into()),
                Self::Int(it) => return Self::IntArray(vec![*it; values.len()].into()),
                Self::Long(it) => return Self::LongArray(vec![*it; values.len()].into()),
                _ => {}
            }
        }
        // A mixed list is also what Java marks different tags with
        if are_equal && (is_new || !matches!(first, Self::List(it) if it.is_mixed())) {
            return Self::List(List::from_tags(values));
        }
        let wrapped = values.into_iter().map(|tag| match tag {
            Self::Compound(it) if !(it.len() == 1 && it.contains("")) => Self::Compound(it),
            tag => Self::Compound([("", tag)].into_iter().collect()),
        });
        Self::List(List::from_tags(wrapped.collect()))
    }

    fn of_uuid(uuid: u128) -> Self {
        Self::IntArray(uuid_ints(uuid).into())
    }

    fn of_number(number: &Tag) -> Part<Self> {
        Ok(number.clone())
    }

    fn of_compound(compound: &Compound) -> Part<Self> {
        Ok(Self::Compound(compound.clone()))
    }

    fn of_map(entries: Vec<(Text, Self)>) -> Self {
        Self::Compound(in_order(entries).into_iter().collect())
    }
}

/// `convertTo` another converter of the same kind
fn copy_of(tag: &Tag, version: SerializerVersion) -> Tag {
    match tag {
        Tag::Compound(it) => Tag::of_map(in_order(it.iter().map(|(name, tag)| (name.clone(), copy_of(tag, version))).collect())),
        Tag::List(it) => Tag::of_list(unwrapped(it).map(|it| copy_of(it, version)).collect(), version),
        _ => tag.clone(),
    }
}
