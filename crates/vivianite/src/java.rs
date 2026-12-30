//! What generated code needs of the libraries of Java, and names for what it uses of ours.
//!
//! `tools/transpiler` writes calls to these functions. Where Java throws, they give back an error.
#![allow(dead_code)] // Steps that aren't generated yet ask for the rest
#![allow(clippy::borrowed_box)] // A tag that is changed keeps its box

use crate::data::Mapped;
use crate::entity_data::{Data, EntityData};
use crate::nbt::{Compound, List, Tag, TagKind, Text};
use crate::types::{AsType, Holder, HolderSet, Type};
use crate::{Context, Error, ErrorKind, Wrapper};

/// What all generated files begin with
#[allow(unused_imports)] // Whatever a step needs
pub(crate) mod prelude {
    pub(crate) use super::{Event, NULL, Tags, entity_type, equals};
    pub(crate) use crate::chunk::{BlockEntity, Chunk, Palette, Section, ceil_log2};
    pub(crate) use crate::data::{EntityType, EntityTypes, Mapped, StepData, TextMap, tables};
    pub(crate) use crate::entity_data::EntityData;
    pub(crate) use crate::item::components::*;
    pub(crate) use crate::item::hashed::HashedItem;
    pub(crate) use crate::item::{Component, Entries, Item};
    pub(crate) use crate::key::{KeyMappings, strip_minecraft_namespace};
    pub(crate) use crate::nbt::{Compound, List, Tag, TagKind, Text as NbtText};
    pub(crate) use crate::particle::{Argument, Particle};
    pub(crate) use crate::protocol::{PacketSets, Protocol, Registry};
    pub(crate) use crate::rewriter::{Rewriters, Rules};
    pub(crate) use crate::types::*;
    pub(crate) use crate::version_types::*;
    pub(crate) use crate::{Context, Error, ErrorKind, Input, Options, Output, PacketType, ProtocolVersion, State, Wrapper};
    pub(crate) use crate::{java, math, packets, rewriter};
}

/// Where Java fails because something is null
pub(crate) const NULL: ErrorKind = ErrorKind::Malformed("something that isn't there");

/// For a `throw`
pub(crate) fn thrown() -> Error {
    ErrorKind::Malformed("something that a step refuses").into()
}

/// The constant of an enum `EntityTypes..`, found when this is compiled
macro_rules! entity_type {
    ($types:ident, $name:literal) => {
        const {
            match crate::data::tables::$types.constant($name) {
                Some(it) => it,
                None => panic!("there is no such entity"),
            }
        }
    };
}
pub(crate) use entity_type;

/// `Objects.equals`
pub(crate) fn equals<T: PartialEq + ?Sized>(a: Option<&T>, b: Option<&T>) -> bool {
    a == b
}

// Numbers

/// What a number is divided by, which must not be 0
pub(crate) fn divisor<T: Default + PartialEq>(by: T) -> Result<T, Error> {
    if by == T::default() { Err(ErrorKind::Malformed("a division by zero").into()) } else { Ok(by) }
}

pub(crate) fn index(index: i32) -> Result<usize, Error> {
    usize::try_from(index).map_err(|_| ErrorKind::Malformed("a negative index").into())
}

pub(crate) fn at<T>(list: &[T], place: i32) -> Result<&T, Error> {
    list.get(index(place)?).ok_or_else(|| ErrorKind::Malformed("an index beyond the end").into())
}

pub(crate) fn at_mut<T>(list: &mut [T], place: i32) -> Result<&mut T, Error> {
    list.get_mut(index(place)?).ok_or_else(|| ErrorKind::Malformed("an index beyond the end").into())
}

/// No array of a packet is longer
const LONGEST: usize = 1 << 21;

pub(crate) fn array<T: Clone>(value: T, length: i32) -> Result<Vec<T>, Error> {
    let length = index(length)?;
    if length > LONGEST { Err(ErrorKind::Limit("an array").into()) } else { Ok(vec![value; length]) }
}

/// What a number has of its order in Java
pub(crate) trait Number: Copy {
    fn max(self, other: Self) -> Self;
    fn min(self, other: Self) -> Self;
}

macro_rules! numbers {
    ($($type:ty)*) => {$(impl Number for $type {
        fn max(self, other: Self) -> Self {
            Ord::max(self, other)
        }
        fn min(self, other: Self) -> Self {
            Ord::min(self, other)
        }
    })*};
}
numbers!(i32 i64);

/// Java gives NaN if one of them is NaN, and 0 is more than -0
macro_rules! fractions {
    ($($type:ty)*) => {$(impl Number for $type {
        fn max(self, other: Self) -> Self {
            match self.partial_cmp(&other) {
                None => <$type>::NAN,
                Some(std::cmp::Ordering::Less) => other,
                Some(std::cmp::Ordering::Equal) if self.is_sign_negative() => other,
                Some(_) => self,
            }
        }
        fn min(self, other: Self) -> Self {
            match self.partial_cmp(&other) {
                None => <$type>::NAN,
                Some(std::cmp::Ordering::Greater) => other,
                Some(std::cmp::Ordering::Equal) if other.is_sign_negative() => other,
                Some(_) => self,
            }
        }
    })*};
}
fractions!(f32 f64);

pub(crate) fn max<T: Number>(a: T, b: T) -> T {
    a.max(b)
}

pub(crate) fn min<T: Number>(a: T, b: T) -> T {
    a.min(b)
}

/// `MathUtil.clamp`
pub(crate) fn clamp<T: PartialOrd>(value: T, min: T, max: T) -> T {
    if value < min {
        min
    } else if value > max {
        max
    } else {
        value
    }
}

/// `Math.round(float)`
pub(crate) fn round_f32(value: f32) -> i32 {
    crate::math::round(value.into()).clamp(i32::MIN.into(), i32::MAX.into()) as i32
}

/// `Math.toRadians`
pub(crate) fn to_radians(degrees: f64) -> f64 {
    degrees * 0.017_453_292_519_943_295
}

/// `Float.floatToIntBits`
pub(crate) fn float_bits(value: f32) -> i32 {
    if value.is_nan() { 0x7fc0_0000 } else { value.to_bits() as i32 }
}

/// `Math.floorMod`
pub(crate) fn floor_mod(a: i32, b: i32) -> Result<i32, Error> {
    let rest = a.wrapping_rem(divisor(b)?);
    Ok(if rest != 0 && (rest < 0) != (b < 0) { rest.wrapping_add(b) } else { rest })
}

// Text

pub(crate) fn character(unit: u16) -> char {
    char::from_u32(unit.into()).unwrap_or('?')
}

/// As `UUID.toString`
pub(crate) fn uuid(uuid: u128) -> String {
    let all = format!("{uuid:032x}");
    let part = |from, to| all.get(from..to).unwrap_or_default();
    [part(0, 8), part(8, 12), part(12, 16), part(16, 20), part(20, 32)].join("-")
}

pub(crate) fn length(text: &str) -> i32 {
    text.encode_utf16().count() as i32
}

/// The byte where a character begins, by its place in Java. `None` in the middle of a pair.
fn place(text: &str, unit: i32) -> Option<usize> {
    let wanted = usize::try_from(unit).ok()?;
    let mut units = 0;
    for (place, it) in text.char_indices() {
        if units >= wanted {
            return (units == wanted).then_some(place);
        }
        units += it.len_utf16();
    }
    (units == wanted).then_some(text.len())
}

pub(crate) fn substring(text: &str, from: i32, to: Option<i32>) -> Result<String, Error> {
    let end = to.map_or(Some(text.len()), |it| place(text, it));
    let part = place(text, from).zip(end).and_then(|(from, to)| text.get(from..to));
    part.map(String::from).ok_or_else(|| ErrorKind::Malformed("a part of a text that isn't there").into())
}

/// `String.indexOf`, -1 if it isn't there
pub(crate) fn index_of(text: &str, part: &str) -> i32 {
    text.find(part).and_then(|it| text.get(..it)).map_or(-1, length)
}

pub(crate) fn last_index_of(text: &str, part: &str) -> i32 {
    text.rfind(part).and_then(|it| text.get(..it)).map_or(-1, length)
}

/// With `Locale.ROOT`
pub(crate) fn lower_case(text: &str) -> String {
    text.to_lowercase()
}

pub(crate) fn upper_case(text: &str) -> String {
    text.to_uppercase()
}

/// Java takes away everything up to the space
pub(crate) fn trim(text: &str) -> String {
    text.trim_matches(|it| it <= ' ').into()
}

pub(crate) fn equals_ignore_case(a: &str, b: &str) -> bool {
    let same = |it: char| it.to_uppercase().flat_map(char::to_lowercase).collect::<String>();
    a.chars().map(same).eq(b.chars().map(same))
}

/// `Integer.parseInt`
pub(crate) fn parse_int(text: &str) -> Result<i32, Error> {
    text.parse().map_err(|_| ErrorKind::Malformed("text that is no number").into())
}

/// `Key.stripNamespace`
pub(crate) fn strip_namespace(identifier: &str) -> &str {
    identifier.split_once(':').map_or(identifier, |it| it.1)
}

/// `Key.namespaced`
pub(crate) fn namespaced(identifier: &str) -> String {
    match identifier.find(':') {
        None => format!("minecraft:{identifier}"),
        Some(0) => format!("minecraft{identifier}"),
        Some(_) => identifier.into(),
    }
}

/// `Key.equals`
pub(crate) fn is_key(identifier: Option<&str>, key: &str) -> Result<bool, Error> {
    crate::rewriter::nbt::is_key(identifier, key)
}

// Chance

/// `Random.nextDouble`: from 0 on, below 1
pub(crate) fn random_f64(context: &mut Context<'_>) -> f64 {
    (context.random_i64() as u64 >> 11) as f64 / (1_u64 << 53) as f64
}

pub(crate) fn random_i32(context: &mut Context<'_>) -> i32 {
    (context.random_i64() >> 32) as i32
}

/// `getTypeFromId` of the types of one version
pub(crate) fn entity_type_of(types: &'static crate::data::EntityTypes, id: i32) -> Result<crate::data::EntityType, Error> {
    types.by_id(id).or_else(|| types.named("ENTITY")).ok_or_else(|| NULL.into())
}

/// `UUID.randomUUID`
pub(crate) fn random_uuid(context: &mut Context<'_>) -> u128 {
    let random = u128::from(context.random_i64() as u64) << 64 | u128::from(context.random_i64() as u64);
    random & !(0xf << 76) & !(0x3 << 62) | 0x4 << 76 | 0x2 << 62
}

/// `nextInt(from, to)`. Java throws away what would make some numbers a little more likely, which nobody can see.
pub(crate) fn random_between(context: &mut Context<'_>, from: i32, to: i32) -> Result<i32, Error> {
    let width = i64::from(to) - i64::from(from);
    if width <= 0 {
        return Err(ErrorKind::Malformed("chance between nothing").into());
    }
    let below = (context.random_i64() as u64 >> 1) as i64 % width;
    Ok((i64::from(from) + below) as i32)
}

/// `Random.nextGaussian`: around 0, with a deviation of 1
pub(crate) fn random_gaussian(context: &mut Context<'_>) -> f64 {
    // Never 0, which has no logarithm
    let first = 1.0 - random_f64(context);
    (-2.0 * first.ln()).sqrt() * (std::f64::consts::TAU * random_f64(context)).cos()
}

// Constants, buffers and checks

/// A set of constants, in order
pub(crate) fn is_one_of<T: Ord>(all: &[T], wanted: T) -> bool {
    all.binary_search(&wanted).is_ok()
}

/// A map of constants, in the order of the keys
pub(crate) fn find<K: Ord + Copy, V: Copy>(all: &[(K, V)], wanted: K) -> Option<V> {
    all.binary_search_by(|it| it.0.cmp(&wanted)).ok().and_then(|it| all.get(it)).map(|it| it.1)
}

/// `Limit.max`
pub(crate) fn limit(length: i32, max: i32) -> Result<i32, Error> {
    if length > max { Err(ErrorKind::Limit("a length").into()) } else { Ok(length) }
}

/// `Preconditions.checkArgument`
pub(crate) fn check(is_true: bool) -> Result<(), Error> {
    if is_true { Ok(()) } else { Err(thrown()) }
}

/// `passthroughAndMap` of a value that can be missing in only one of the two types
pub(crate) fn write_same<T: AsType<Type: Type<Value: Clone>>>(
    wrapper: &mut Wrapper<'_>,
    to: T,
    value: <T::Type as Type>::Value,
) -> <T::Type as Type>::Value {
    wrapper.write(to, value.clone());
    value
}

/// `BitSet.valueOf`, as the bytes that [crate::types::BitSet] has
pub(crate) fn bits_of(longs: &[i64]) -> Vec<u8> {
    let mut bytes = longs.iter().flat_map(|it| it.to_le_bytes()).collect::<Vec<_>>();
    bytes.truncate(bytes.iter().rposition(|it| *it != 0).map_or(0, |it| it + 1));
    bytes
}

/// `BitSet.toLongArray`
pub(crate) fn longs_of(bits: &[u8]) -> Vec<i64> {
    let end = bits.iter().rposition(|it| *it != 0).map_or(0, |it| it + 1);
    let used = bits.get(..end).unwrap_or_default();
    used.chunks(8).map(|part| part.iter().rev().fold(0, |all, it| all << 8 | i64::from(*it))).collect()
}

pub(crate) fn tag_key(set: &HolderSet) -> Result<&str, Error> {
    if let HolderSet::Tag(it) = set { Ok(it) } else { Err(NULL.into()) }
}

pub(crate) fn set_ids(set: &HolderSet) -> Result<&Vec<i32>, Error> {
    if let HolderSet::Ids(it) = set { Ok(it) } else { Err(NULL.into()) }
}

// Tags

macro_rules! kinds {
    ($($kind:ident $value:ty: $get:ident $change:ident $from:ident;)*) => {$(
        pub(crate) fn $get(tag: &Tag) -> Result<&$value, Error> {
            if let Tag::$kind(it) = tag { Ok(it) } else { Err(NO_SUCH_TAG.into()) }
        }

        pub(crate) fn $change(tag: &mut Tag) -> Result<&mut $value, Error> {
            if let Tag::$kind(it) = tag { Ok(it) } else { Err(NO_SUCH_TAG.into()) }
        }

        pub(crate) fn $from(tag: Tag) -> Result<$value, Error> {
            if let Tag::$kind(it) = tag { Ok(it) } else { Err(NO_SUCH_TAG.into()) }
        }
    )*};
}

/// Where a cast fails
const NO_SUCH_TAG: ErrorKind = ErrorKind::Malformed("a tag of another kind");

kinds! {
    Compound Compound: compound_tag compound_tag_mut compound_from;
    List List: list_tag list_tag_mut list_from;
    String Text: string_tag string_tag_mut string_from;
    IntArray Box<[i32]>: int_array_tag int_array_tag_mut int_array_from;
    ByteArray Box<[u8]>: byte_array_tag byte_array_tag_mut byte_array_from;
    LongArray Box<[i64]>: long_array_tag long_array_tag_mut long_array_from;
}

macro_rules! number_tags {
    ($($kind:ident $value:ty: $get:ident $to:ident;)*) => {$(
        pub(crate) fn $get(tag: &Tag) -> Result<$value, Error> {
            if let Tag::$kind(it) = tag { Ok(*it) } else { Err(NO_SUCH_TAG.into()) }
        }

        /// `NumberTag.as..`, 0 for what is no number
        pub(crate) fn $to(tag: &Tag) -> $value {
            match *tag {
                Tag::Byte(it) => it as $value,
                Tag::Short(it) => it as $value,
                Tag::Int(it) => it as $value,
                Tag::Long(it) => it as $value,
                Tag::Float(it) => it as $value,
                Tag::Double(it) => it as $value,
                _ => 0 as $value,
            }
        }
    )*};
}

number_tags! {
    Int i32: int_tag tag_to_int;
    Long i64: long_tag tag_to_long;
    Float f32: float_tag tag_to_float;
    Double f64: double_tag tag_to_double;
}

pub(crate) fn byte_tag(tag: &Tag) -> Result<i8, Error> {
    if let Tag::Byte(it) = tag { Ok(*it) } else { Err(NO_SUCH_TAG.into()) }
}

pub(crate) fn short_tag(tag: &Tag) -> Result<i16, Error> {
    if let Tag::Short(it) = tag { Ok(*it) } else { Err(NO_SUCH_TAG.into()) }
}

/// ViaNBT rounds down what has a fraction
pub(crate) fn tag_to_byte(tag: &Tag) -> i8 {
    whole(tag) as i8
}

pub(crate) fn tag_to_short(tag: &Tag) -> i16 {
    whole(tag) as i16
}

fn whole(tag: &Tag) -> i64 {
    match *tag {
        Tag::Float(it) => i64::from(it as i32),
        Tag::Double(it) => i64::from(it as i32),
        _ => tag_to_long(tag),
    }
}

pub(crate) fn is_number(tag: &Tag) -> bool {
    tag.as_i32().is_some()
}

pub(crate) fn tag_at(list: &List, place: i32) -> Result<&Tag, Error> {
    at(list.tags(), place)
}

pub(crate) fn tag_at_mut(list: &mut List, place: i32) -> Result<&mut Tag, Error> {
    list.iter_mut().nth(index(place)?).ok_or_else(|| ErrorKind::Malformed("an index beyond the end").into())
}

pub(crate) fn last_mut(list: &mut List) -> Result<&mut Tag, Error> {
    list.iter_mut().last().ok_or_else(|| NULL.into())
}

pub(crate) fn add(list: &mut List, tag: Tag) -> Result<(), Error> {
    list.push(tag).map_err(|_| NO_SUCH_TAG.into())
}

/// The compounds of a list that has nothing else
pub(crate) fn compounds(list: &List) -> impl Iterator<Item = &Compound> {
    list.tags().iter().filter_map(Tag::as_compound)
}

pub(crate) fn compounds_mut(list: &mut List) -> impl Iterator<Item = &mut Compound> {
    list.iter_mut().filter_map(Tag::as_compound_mut)
}

pub(crate) fn strings(list: &List) -> impl Iterator<Item = &Text> {
    list.tags().iter().filter_map(Tag::as_text)
}

macro_rules! getters {
    ($($name:ident $or:ident $value:ty: $to:ident;)*) => {$(
        /// Also of a number of another kind, 0 if there is none
        fn $name(&self, name: &str) -> $value {
            self.$or(name, <$value>::default())
        }

        fn $or(&self, name: &str, otherwise: $value) -> $value {
            self.number_tag(name).map_or(otherwise, $to)
        }
    )*};
}

/// The getters of `CompoundTag`
pub(crate) trait Tags {
    fn number_tag(&self, name: &str) -> Option<&Tag>;
    fn compound(&self, name: &str) -> Option<&Compound>;
    fn compound_mut(&mut self, name: &str) -> Option<&mut Compound>;
    fn list(&self, name: &str) -> Option<&List>;
    fn list_mut(&mut self, name: &str) -> Option<&mut List>;
    fn list_of(&self, name: &str, kind: TagKind) -> Option<&List>;
    fn list_of_mut(&mut self, name: &str, kind: TagKind) -> Option<&mut List>;
    fn text_tag(&self, name: &str) -> Option<&Text>;
    fn text_tag_mut(&mut self, name: &str) -> Option<&mut Text>;
    fn int_array(&self, name: &str) -> Option<&Box<[i32]>>;
    fn int_array_mut(&mut self, name: &str) -> Option<&mut Box<[i32]>>;
    fn byte_array(&self, name: &str) -> Option<&Box<[u8]>>;
    fn byte_array_mut(&mut self, name: &str) -> Option<&mut Box<[u8]>>;

    fn text(&self, name: &str) -> Option<String> {
        self.text_tag(name).map(|it| it.to_utf8().into_owned())
    }

    fn text_or(&self, name: &str, otherwise: &str) -> String {
        self.text(name).unwrap_or_else(|| otherwise.into())
    }

    fn int_tag(&self, name: &str) -> Option<i32>;

    getters! {
        byte byte_or i8: tag_to_byte;
        short short_or i16: tag_to_short;
        int int_or i32: tag_to_int;
        long long_or i64: tag_to_long;
        float float_or f32: tag_to_float;
        double double_or f64: tag_to_double;
    }

    fn boolean(&self, name: &str) -> bool {
        self.boolean_or(name, false)
    }

    fn boolean_or(&self, name: &str, otherwise: bool) -> bool {
        self.number_tag(name).map_or(otherwise, |it| tag_to_byte(it) != 0)
    }
}

fn is_list_of(list: &List, kind: TagKind) -> bool {
    list.kind() == Some(kind) || list.kind().is_none() && !list.is_mixed()
}

impl Tags for Compound {
    fn number_tag(&self, name: &str) -> Option<&Tag> {
        self.get(name).filter(|it| is_number(it))
    }

    fn compound(&self, name: &str) -> Option<&Compound> {
        self.get(name)?.as_compound()
    }

    fn compound_mut(&mut self, name: &str) -> Option<&mut Compound> {
        self.get_mut(name)?.as_compound_mut()
    }

    fn list(&self, name: &str) -> Option<&List> {
        self.get(name)?.as_list()
    }

    fn list_mut(&mut self, name: &str) -> Option<&mut List> {
        self.get_mut(name)?.as_list_mut()
    }

    fn list_of(&self, name: &str, kind: TagKind) -> Option<&List> {
        self.list(name).filter(|it| is_list_of(it, kind))
    }

    fn list_of_mut(&mut self, name: &str, kind: TagKind) -> Option<&mut List> {
        self.list_mut(name).filter(|it| is_list_of(it, kind))
    }

    fn text_tag(&self, name: &str) -> Option<&Text> {
        self.get(name)?.as_text()
    }

    fn text_tag_mut(&mut self, name: &str) -> Option<&mut Text> {
        string_tag_mut(self.get_mut(name)?).ok()
    }

    fn int_array(&self, name: &str) -> Option<&Box<[i32]>> {
        int_array_tag(self.get(name)?).ok()
    }

    fn int_array_mut(&mut self, name: &str) -> Option<&mut Box<[i32]>> {
        int_array_tag_mut(self.get_mut(name)?).ok()
    }

    fn byte_array(&self, name: &str) -> Option<&Box<[u8]>> {
        byte_array_tag(self.get(name)?).ok()
    }

    fn byte_array_mut(&mut self, name: &str) -> Option<&mut Box<[u8]>> {
        byte_array_tag_mut(self.get_mut(name)?).ok()
    }

    fn int_tag(&self, name: &str) -> Option<i32> {
        int_tag(self.get(name)?).ok()
    }
}

// The data of a step

type Mappings = Option<&'static Mapped>;

fn mapped(mappings: Mappings) -> Result<&'static Mapped, Error> {
    mappings.ok_or_else(|| NULL.into())
}

/// `Mappings.getNewId`, -1 if there is none
pub(crate) fn new_id(mappings: Mappings, id: i32) -> Result<i32, Error> {
    Ok(mapped(mappings)?.ids.get(id).unwrap_or(-1))
}

pub(crate) fn id_of(mappings: Mappings, name: &str) -> Result<i32, Error> {
    Ok(mapped(mappings)?.id(strip_minecraft(name)).unwrap_or(-1))
}

pub(crate) fn mapped_id_of(mappings: Mappings, name: &str) -> Result<i32, Error> {
    Ok(mapped(mappings)?.mapped_id(strip_minecraft(name)).unwrap_or(-1))
}

/// Our tables have the names without the namespace, Java has them with it
fn strip_minecraft(name: &str) -> &str {
    crate::key::strip_minecraft_namespace(name)
}

pub(crate) fn name_of(mappings: Mappings, id: i32) -> Result<Option<String>, Error> {
    Ok(mapped(mappings)?.name(id).map(crate::rewriter::full_name))
}

pub(crate) fn mapped_name_of(mappings: Mappings, id: i32) -> Result<Option<String>, Error> {
    Ok(mapped(mappings)?.mapped_name(id).map(crate::rewriter::full_name))
}

/// `mappedIdentifier(String)`
pub(crate) fn new_name_of(mappings: Mappings, name: &str) -> Result<Option<String>, Error> {
    Ok(mapped(mappings)?.new_name(strip_minecraft(name)).map(crate::rewriter::full_name))
}

// Small things

pub(crate) fn holder_id<T>(holder: &Holder<T>) -> Result<i32, Error> {
    if let Holder::Id(it) = holder { Ok(*it) } else { Err(NULL.into()) }
}

pub(crate) fn holder_value<T>(holder: &Holder<T>) -> Result<&T, Error> {
    if let Holder::Direct(it) = holder { Ok(it) } else { Err(NULL.into()) }
}

// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/util/Either.java
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Either<L, R> {
    Left(L),
    Right(R),
}

impl<L, R> Either<L, R> {
    pub(crate) fn left(&self) -> Result<&L, Error> {
        if let Either::Left(it) = self { Ok(it) } else { Err(NULL.into()) }
    }

    pub(crate) fn right(&self) -> Result<&R, Error> {
        if let Either::Right(it) = self { Ok(it) } else { Err(NULL.into()) }
    }
}

// The data of entities

/// One of the data of an entity while a step changes it
// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/rewriter/entitydata/EntityDataHandlerEventImpl.java
pub(crate) struct Event<'a, 'b> {
    pub(crate) context: &'a mut Context<'b>,
    pub(crate) types: &'static crate::data::EntityTypes,
    pub(crate) entity: i32,
    pub(crate) of_type: Option<crate::data::EntityType>,
    pub(crate) data: &'a mut EntityData,
    /// What the client is told in addition
    pub(crate) extra: &'a mut Vec<EntityData>,
    pub(crate) is_cancelled: bool,
}

// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/rewriter/entitydata/EntityDataFilter.java
impl Event<'_, '_> {
    /// Whether it is of this type or one of its family
    pub(crate) fn is_a(&self, wanted: crate::data::EntityType) -> bool {
        self.of_type.is_some_and(|it| self.types.is_or_has_parent(it, wanted))
    }

    pub(crate) fn is_exactly(&self, wanted: crate::data::EntityType) -> bool {
        self.of_type == Some(wanted)
    }

    pub(crate) fn cancel(&mut self) {
        self.is_cancelled = true;
    }

    /// The new version has something at this place, so what was there is one further
    pub(crate) fn add_index(&mut self, index: i32) {
        if self.data.index >= index {
            self.data.index += 1;
        }
    }

    /// The new version has nothing at this place
    pub(crate) fn remove_index(&mut self, index: i32) {
        if self.data.index == index {
            self.cancel();
        } else if self.data.index > index {
            self.data.index -= 1;
        }
    }
}

/// What the value of a data of an entity can be asked for as
pub(crate) trait DataValue: Sized {
    fn of(data: &Data) -> Option<Self>;
    fn into_data(self) -> Data;
}

macro_rules! data_values {
    ($($value:ty: $type:expr;)*) => {$(impl DataValue for $value {
        fn of(data: &Data) -> Option<Self> {
            use crate::types::Type;
            let Data::Bytes(bytes) = data else { return None };
            $type.read(&mut crate::Input::new(bytes, crate::Input::CLIENTBOUND_DEPTH)).ok()
        }

        fn into_data(self) -> Data {
            use crate::types::Type;
            let mut bytes = Vec::new();
            // Numbers always have a place
            let _ = $type.write(&mut bytes, &self);
            Data::Bytes(bytes)
        }
    })*};
}

data_values! {
    i8: crate::types::Byte;
    i32: crate::types::VarInt;
    f32: crate::types::Float;
    bool: crate::types::Boolean;
    i64: crate::types::VarLong;
}

/// `EntityData.value`
pub(crate) fn data<T: DataValue>(data: &Data) -> Result<T, Error> {
    T::of(data).ok_or_else(|| ErrorKind::Malformed("a value of another type").into())
}

pub(crate) fn set_data<T: DataValue>(data: &mut EntityData, value: T) -> Result<(), Error> {
    data.value = value.into_data();
    Ok(())
}
