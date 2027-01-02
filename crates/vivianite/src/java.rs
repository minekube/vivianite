//! What generated code needs of the libraries of Java, and names for what it uses of ours.
//!
//! `tools/transpiler` writes calls to these functions. Where Java throws, they give back an error.
#![allow(dead_code)] // Steps that aren't generated yet ask for the rest
#![allow(clippy::borrowed_box)] // A tag that is changed keeps its box

use crate::data::Mapped;
use crate::entity_data::{Data, EntityData, Kind};
use crate::item::components::{COMPOUND, WOLF1_21};
use crate::item::shape::{Nbt, Shape};
use crate::nbt::{Compound, List, Tag, TagKind, Text};
use crate::types::{AsType, Holder, HolderSet, Type};
use crate::{Context, Error, ErrorKind, Wrapper};

/// What all generated files begin with
#[allow(unused_imports)] // Whatever a step needs
pub(crate) mod prelude {
    pub(crate) use super::{EMPTY, Event, NULL, Tags, entity_type, equals, object_type};
    pub(crate) use crate::chunk::{BlockEntity, Chunk, Palette, Section, ceil_log2};
    pub(crate) use crate::data::{EntityType, EntityTypes, Mapped, StepData, TextMap, tables};
    pub(crate) use crate::entity_data::EntityData;
    pub(crate) use crate::item::adventure::{ADVENTURE1_20_5, ADVENTURE1_21_5, AdventureModePredicate, BlockPredicate};
    pub(crate) use crate::item::components::*;
    pub(crate) use crate::item::hashed::{HASHED_ITEM, HashedItem};
    pub(crate) use crate::item::{self, Component, Entries, Item};
    pub(crate) use crate::json::Json;
    pub(crate) use crate::key::{KeyMappings, strip_minecraft_namespace};
    pub(crate) use crate::nbt::{Compound, List, Tag, TagKind, Text as NbtText};
    pub(crate) use crate::particle::{Argument, Particle};
    pub(crate) use crate::protocol::{PacketSets, Protocol, Registry};
    pub(crate) use crate::rewriter::{Rewriters, Rules};
    pub(crate) use crate::text::{self, SerializerVersion};
    pub(crate) use crate::types::*;
    pub(crate) use crate::types::{effects, filterable};
    pub(crate) use crate::version_types::*;
    pub(crate) use crate::{Context, Error, ErrorKind, Input, Options, Output, PacketType, ProtocolVersion, State, Wrapper};
    pub(crate) use crate::{Direction, java, math, packets, rewriter};
}

/// Where Java fails because something is null
pub(crate) const NULL: ErrorKind = ErrorKind::Malformed("something that isn't there");

/// For a `throw`
pub(crate) fn thrown() -> Error {
    ErrorKind::Malformed("something that a step refuses").into()
}

/// Whether a `catch` gets it. Not everything is an `IllegalArgumentException`: with `null` Java fails in another way.
pub(crate) fn is_caught(error: &Error, all: bool) -> bool {
    matches!(error.kind(), ErrorKind::Malformed(_) | ErrorKind::Nbt(_)) && (all || *error.kind() != NULL)
}

/// `SerializerVersion.toComponent`, which makes nothing of nothing
pub(crate) fn component_of(version: crate::text::SerializerVersion, tag: Option<&Tag>) -> Result<Option<crate::text::Component>, Error> {
    tag.map(|it| version.read_tag(it)).transpose()
}

/// `SerializerVersion.toString`
pub(crate) fn text_of(version: crate::text::SerializerVersion, component: Option<&crate::text::Component>) -> Result<String, Error> {
    component.map_or_else(|| Ok("null".to_owned()), |it| Ok(version.to_text(it)?.to_utf8().into_owned()))
}

/// What is known of a link
pub(crate) struct Uri {
    pub(crate) scheme: Option<String>,
}

impl Uri {
    /// `new URI(text)`
    pub(crate) fn parse(text: &str) -> Result<Self, Error> {
        let scheme = crate::text::uri::parse(text).ok_or(ErrorKind::Malformed("a link"))?;
        Ok(Self { scheme: scheme.map(str::to_owned) })
    }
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

/// The constant of an enum `ObjectType` in one of them
macro_rules! object_type {
    ($types:ident, $name:literal) => {
        const {
            match crate::data::tables::$types.constant($name) {
                Some(it) => it,
                None => panic!("there is no such object"),
            }
        }
    };
}
pub(crate) use object_type;

/// `Base64.getEncoder().encodeToString`
pub(crate) fn to_base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for part in bytes.chunks(3) {
        let bits = (0..3).fold(0_usize, |bits, it| bits << 8 | usize::from(part.get(it).copied().unwrap_or(0)));
        let letters = [18, 12, 6, 0].map(|it| LETTERS.get(bits >> it & 63).map_or('=', |it| char::from(*it)));
        text.extend(letters.into_iter().take(part.len() + 1));
        (part.len()..3).for_each(|_| text.push('='));
    }
    text
}

/// `Base64.getDecoder().decode`, which can do without the signs at the end, but doesn't take a wrong number of them
pub(crate) fn from_base64(text: &str) -> Result<Vec<u8>, Error> {
    const WRONG: ErrorKind = ErrorKind::Malformed("a text that isn't Base64");
    let letters = text.trim_end_matches('=');
    let is_padded = letters.len() < text.len();
    check(letters.len() % 4 != 1 && (!is_padded || (text.len().is_multiple_of(4) && text.len() - letters.len() < 3)))?;
    let mut bytes = Vec::with_capacity(letters.len() / 4 * 3 + 2);
    for part in letters.as_bytes().chunks(4) {
        let mut bits = 0_u32;
        for place in 0..4 {
            let value = match part.get(place).copied() {
                None => 0,
                Some(it @ b'A'..=b'Z') => it - b'A',
                Some(it @ b'a'..=b'z') => it - b'a' + 26,
                Some(it @ b'0'..=b'9') => it - b'0' + 52,
                Some(b'+') => 62,
                Some(b'/') => 63,
                Some(_) => return Err(WRONG.into()),
            };
            bits = bits << 6 | u32::from(value);
        }
        bytes.extend(bits.to_be_bytes().into_iter().skip(1).take(part.len() - 1));
    }
    Ok(bytes)
}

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

/// `List.remove(int)`
pub(crate) fn remove_from<T>(list: &mut Vec<T>, place: i32) -> Result<T, Error> {
    let place = index(place)?;
    if place >= list.len() {
        return Err(ErrorKind::Malformed("an index beyond the end").into());
    }
    Ok(list.remove(place))
}

/// `List.subList(...).clear()`
/// `List.remove` of a text, which only takes the first one away
pub(crate) fn remove_first_of(list: &mut Vec<String>, text: &str) -> bool {
    let place = list.iter().position(|it| it == text);
    place.is_some_and(|it| !list.remove(it).is_empty() || text.is_empty())
}

pub(crate) fn remove_part<T>(list: &mut Vec<T>, places: std::ops::Range<i32>) -> Result<(), Error> {
    let places = index(places.start)?..index(places.end)?;
    if places.start > places.end || places.end > list.len() {
        return Err(ErrorKind::Malformed("an index beyond the end").into());
    }
    list.drain(places);
    Ok(())
}

/// `List.add(int, ...)`
pub(crate) fn insert_at<T>(list: &mut Vec<T>, place: i32, new: T) -> Result<(), Error> {
    let place = index(place)?;
    if place > list.len() {
        return Err(ErrorKind::Malformed("an index beyond the end").into());
    }
    list.insert(place, new);
    Ok(())
}

/// `ArrayUtil.add`
pub(crate) fn with<T>(mut list: Vec<T>, last: T) -> Vec<T> {
    list.push(last);
    list
}

pub(crate) fn text_at(list: &[&'static str], place: i32) -> Result<&'static str, Error> {
    at(list, place).copied()
}

pub(crate) fn at_mut<T>(list: &mut [T], place: i32) -> Result<&mut T, Error> {
    list.get_mut(index(place)?).ok_or_else(|| ErrorKind::Malformed("an index beyond the end").into())
}

/// An array of one or two values, which needs no memory of its own
#[derive(Debug, Clone, Copy)]
pub(crate) enum Few<T> {
    One([T; 1]),
    Two([T; 2]),
}

impl<T> From<[T; 1]> for Few<T> {
    fn from(all: [T; 1]) -> Self {
        Self::One(all)
    }
}

impl<T> From<[T; 2]> for Few<T> {
    fn from(all: [T; 2]) -> Self {
        Self::Two(all)
    }
}

impl<T> std::ops::Deref for Few<T> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        match self {
            Self::One(all) => all,
            Self::Two(all) => all,
        }
    }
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

/// Java gives the one that is NaN with all of its bits, and 0 is more than -0
macro_rules! fractions {
    ($($type:ty)*) => {$(impl Number for $type {
        fn max(self, other: Self) -> Self {
            match self.partial_cmp(&other) {
                None => if self.is_nan() { self } else { other },
                Some(std::cmp::Ordering::Less) => other,
                Some(std::cmp::Ordering::Equal) if self.is_sign_negative() => other,
                Some(_) => self,
            }
        }
        fn min(self, other: Self) -> Self {
            match self.partial_cmp(&other) {
                None => if self.is_nan() { self } else { other },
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

/// `Math.sin`. With the bits of `StrictMath`, on all computers.
pub(crate) fn sin(value: f64) -> f64 {
    crate::sine::sin(value)
}

pub(crate) use crate::arc::{asin, atan2};

/// `Math.cos`
pub(crate) fn cos(value: f64) -> f64 {
    crate::sine::cos(value)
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

/// `String.charAt`
pub(crate) fn char_at(text: &str, index: i32) -> Result<u16, Error> {
    let unit = usize::try_from(index).ok().and_then(|it| text.encode_utf16().nth(it));
    unit.ok_or_else(|| NULL.into())
}

/// `ChatColorUtil.translateAlternateColorCodes`
// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/util/ChatColorUtil.java
pub(crate) fn with_colors(text: &str) -> String {
    let mut all = String::with_capacity(text.len());
    let mut rest = text.chars().peekable();
    while let Some(it) = rest.next() {
        match rest.next_if(|next| it == '&' && matches!(next.to_ascii_lowercase(), '0'..='9' | 'a'..='f' | 'k'..='o' | 'r' | 'x')) {
            Some(code) => all.extend(['\u{a7}', code.to_ascii_lowercase()]),
            None => all.push(it),
        }
    }
    all
}

/// As `UUID.toString`
pub(crate) fn uuid(uuid: u128) -> String {
    let all = format!("{uuid:032x}");
    let part = |from, to| all.get(from..to).unwrap_or_default();
    [part(0, 8), part(8, 12), part(12, 16), part(16, 20), part(20, 32)].join("-")
}

/// `UUID.fromString`, which also takes parts that are too short or too long
pub(crate) fn parse_uuid(text: &str) -> Result<u128, Error> {
    let malformed = || Error::from(ErrorKind::Malformed("a UUID"));
    let parts = text.split('-').collect::<Vec<_>>();
    if text.len() > 36 || parts.len() != 5 {
        return Err(malformed());
    }
    let mut uuid = 0;
    for (part, digits) in parts.into_iter().zip([8, 4, 4, 4, 12]) {
        let value = i64::from_str_radix(part, 16).map_err(|_| malformed())?;
        uuid = uuid << (digits * 4) | (value as u128 & ((1 << (digits * 4)) - 1));
    }
    Ok(uuid)
}

/// `new UUID(most, least)`
pub(crate) fn uuid_of_halves(most: i64, least: i64) -> u128 {
    u128::from(most as u64) << 64 | u128::from(least as u64)
}

/// `PacketHandlers.softFailing`: what goes wrong only costs the packet
pub(crate) fn or_cancel(wrapper: &mut Wrapper<'_>, result: Result<(), Error>) -> Result<(), Error> {
    match result {
        Err(error) if matches!(error.kind(), ErrorKind::NotPorted(_)) => Err(error),
        Err(_) => {
            wrapper.cancel();
            Ok(())
        }
        Ok(()) => Ok(()),
    }
}

/// `UUIDUtil.parseUUID`
pub(crate) fn uuid_of(text: &str) -> Option<u128> {
    let is_one = text.len() == 36
        && text.bytes().enumerate().all(|(place, it)| match place {
            8 | 13 | 18 | 23 => it == b'-',
            _ => it.is_ascii_hexdigit(),
        });
    if is_one { parse_uuid(text).ok() } else { None }
}

/// `UUID.nameUUIDFromBytes` of a text
pub(crate) fn uuid_of_name(name: &str) -> u128 {
    let hash = u128::from_be_bytes(crate::md5::hash(name.as_bytes()));
    hash & !(0xF000_u128 << 64) & !(0xC000_u128 << 48) | 0x3000 << 64 | 0x8000 << 48
}

pub(crate) fn uuid_to_ints(uuid: u128) -> Vec<i32> {
    [96, 64, 32, 0].iter().map(|by| (uuid >> by) as i32).collect()
}

/// `UUIDUtil.fromIntArray`: 0 if there aren't 4
pub(crate) fn uuid_of_ints(ints: &[i32]) -> u128 {
    if ints.len() == 4 { ints.iter().fold(0, |all, it| all << 32 | u128::from(it.cast_unsigned())) } else { 0 }
}

/// `List.indexOf`
pub(crate) fn place_in(all: &[&str], one: &str) -> i32 {
    all.iter().position(|it| *it == one).map_or(-1, |it| it as i32)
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

/// The same from some place on
pub(crate) fn index_from(text: &str, part: &str, from: i32) -> i32 {
    let skipped = place(text, Ord::max(from, 0)).and_then(|it| text.split_at_checked(it));
    let found = skipped.and_then(|(before, rest)| Some(length(before) + length(rest.get(..rest.find(part)?)?)));
    found.unwrap_or(-1)
}

/// `String.split` by one character, without the empty parts at the end. A text without it is its only part.
pub(crate) fn split(text: &str, by: &str) -> Vec<String> {
    if !text.contains(by) {
        return vec![text.into()];
    }
    let text = text.trim_end_matches(by);
    if text.is_empty() { Vec::new() } else { text.split(by).map(String::from).collect() }
}

pub(crate) fn last_index_of(text: &str, part: &str) -> i32 {
    text.rfind(part).and_then(|it| text.get(..it)).map_or(-1, length)
}

/// With `Locale.ROOT`
pub(crate) fn lower_case(text: &str) -> String {
    text.to_lowercase()
}

/// `Character.toUpperCase`: what would be several letters stays as it is
pub(crate) fn upper_unit(unit: u16) -> u16 {
    let mut upper = char::from_u32(unit.into()).into_iter().flat_map(char::to_uppercase);
    match (upper.next().map(|it| u16::try_from(u32::from(it))), upper.next()) {
        (Some(Ok(upper)), None) => upper,
        _ => unit,
    }
}

pub(crate) fn upper_case(text: &str) -> String {
    text.to_uppercase()
}

/// Java takes away everything up to the space
pub(crate) fn trim(text: &str) -> String {
    text.trim_matches(|it| it <= ' ').into()
}

pub(crate) fn equals_ignore_case(a: &str, b: Option<&str>) -> bool {
    let Some(b) = b else { return false };
    let same = |it: char| it.to_uppercase().flat_map(char::to_lowercase).collect::<String>();
    a.chars().map(same).eq(b.chars().map(same))
}

/// `Short.valueOf`
pub(crate) fn parse_short(text: Option<&str>) -> Result<i16, Error> {
    i16::try_from(parse_int(text)?).map_err(|_| ErrorKind::Malformed("text that is no number").into())
}

/// `Integer.parseInt`, for which nothing is a text that is no number too
pub(crate) fn parse_int(text: Option<&str>) -> Result<i32, Error> {
    let wrong = || Error::from(ErrorKind::Malformed("text that is no number"));
    let text = text.unwrap_or_default();
    if text.is_ascii() {
        return text.parse().map_err(|_| wrong());
    }
    let digits = text.chars().map(|it| if it.is_ascii() { Some(it) } else { digit(it).and_then(|it| char::from_digit(it, 10)) });
    digits.collect::<Option<String>>().and_then(|it| it.parse().ok()).ok_or_else(wrong)
}

/// `Ints.tryParse` of Guava, which wants the digits of ASCII and no plus
pub(crate) fn try_parse(text: &str) -> Option<i32> {
    let digits = text.strip_prefix('-').unwrap_or(text);
    if digits.bytes().all(|it| it.is_ascii_digit()) { text.parse().ok() } else { None }
}

/// The zeros of all scripts in the first plane, which are those that Java takes for one
const ZEROS: [u32; 37] = [
    0x0030, 0x0660, 0x06f0, 0x07c0, 0x0966, 0x09e6, 0x0a66, 0x0ae6, 0x0b66, 0x0be6, 0x0c66, 0x0ce6, 0x0d66, 0x0de6, 0x0e50, 0x0ed0, 0x0f20,
    0x1040, 0x1090, 0x17e0, 0x1810, 0x1946, 0x19d0, 0x1a80, 0x1a90, 0x1b50, 0x1bb0, 0x1c40, 0x1c50, 0xa620, 0xa8d0, 0xa900, 0xa9d0, 0xa9f0,
    0xaa50, 0xabf0, 0xff10,
];

/// `Character.digit` with ten of them
fn digit(of: char) -> Option<u32> {
    ZEROS.iter().find_map(|zero| u32::from(of).checked_sub(*zero).filter(|it| *it < 10))
}

/// `Character.isDigit`
pub(crate) fn is_digit(of: u16) -> bool {
    char::from_u32(of.into()).is_some_and(|it| digit(it).is_some())
}

/// `Key`, an identifier that is valid, as somebody wrote it
#[derive(Debug, Clone)]
pub(crate) struct Key(String);

crate::value::boxed!(Key);

impl Key {
    pub(crate) fn of(identifier: &str) -> Result<Self, Error> {
        crate::key::Key::parse(identifier)?;
        Ok(Self(identifier.into()))
    }

    pub(crate) fn original(&self) -> &str {
        &self.0
    }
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

/// `BiMap.inverse().get`
/// `BiMap.inverse().get` with a number
pub(crate) fn key_of(all: &[(&'static str, i32)], wanted: i32) -> Option<&'static str> {
    all.iter().find(|it| it.1 == wanted).map(|it| it.0)
}

pub(crate) fn find_key(all: &[(&'static str, &'static str)], wanted: &str) -> Option<&'static str> {
    all.iter().find(|it| it.1 == wanted).map(|it| it.0)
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

/// More bits than any set in a packet has
const MAX_BITS: usize = 1 << 16;

/// `BitSet.valueOf`, as the bytes that [crate::types::BitSet] has
pub(crate) fn bits_of(longs: &[i64]) -> Vec<u8> {
    let mut bytes = longs.iter().flat_map(|it| it.to_le_bytes()).collect::<Vec<_>>();
    bytes.truncate(bytes.iter().rposition(|it| *it != 0).map_or(0, |it| it + 1));
    bytes
}

/// `BitSet.set`
pub(crate) fn set_bit(bits: &mut Vec<u8>, index: i32) -> Result<(), Error> {
    let index = usize::try_from(index).ok().filter(|it| *it < MAX_BITS).ok_or(ErrorKind::Limit("a set of bits"))?;
    if bits.len() <= index / 8 {
        bits.resize(index / 8 + 1, 0);
    }
    if let Some(byte) = bits.get_mut(index / 8) {
        *byte |= 1 << (index % 8);
    }
    Ok(())
}

/// `BitSet.get`
pub(crate) fn has_bit(bits: &[u8], index: i32) -> bool {
    usize::try_from(index).ok().and_then(|it| Some(bits.get(it / 8)? >> (it % 8) & 1 == 1)).unwrap_or(false)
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

/// `(NumberTag) tag`
pub(crate) fn number_tag(tag: &Tag) -> Result<&Tag, Error> {
    if is_number(tag) { Ok(tag) } else { Err(NO_SUCH_TAG.into()) }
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

/// `keySet` for a loop that changes what stands under the names
pub(crate) fn names(tag: &Compound) -> Vec<Text> {
    tag.iter().map(|(name, _)| name.clone()).collect()
}

/// The compounds of a list that has nothing else
pub(crate) fn compounds(list: &List) -> impl Iterator<Item = &Compound> {
    list.tags().iter().filter_map(Tag::as_compound)
}

pub(crate) fn compounds_mut(list: &mut List) -> impl Iterator<Item = &mut Compound> {
    list.iter_mut().filter_map(Tag::as_compound_mut)
}

pub(crate) fn strings_mut(list: &mut List) -> impl Iterator<Item = &mut Text> {
    list.iter_mut().filter_map(|it| if let Tag::String(it) = it { Some(it) } else { None })
}

pub(crate) fn strings(list: &List) -> impl Iterator<Item = &Text> {
    list.tags().iter().filter_map(Tag::as_text)
}

/// `list.getValue().removeIf(..)`
pub(crate) fn remove_strings(list: &mut List, is_removed: impl Fn(&Text) -> Result<bool, Error>) -> Result<(), Error> {
    let mut result = Ok(());
    list.retain_mut(|tag| {
        let is_removed = tag.as_text().map_or(Ok(false), &is_removed);
        is_removed.map_err(|it| result = Err(it)) != Ok(true)
    });
    result
}

/// The same of a list of compounds
pub(crate) fn remove_compounds(list: &mut List, is_removed: impl Fn(&Compound) -> Result<bool, Error>) -> Result<(), Error> {
    let mut result = Ok(());
    list.retain_mut(|tag| {
        let is_removed = tag.as_compound().map_or(Ok(false), &is_removed);
        is_removed.map_err(|it| result = Err(it)) != Ok(true)
    });
    result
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
    fn byte_tag(&self, name: &str) -> Option<i8>;
    fn float_tag(&self, name: &str) -> Option<f32>;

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

    fn byte_tag(&self, name: &str) -> Option<i8> {
        byte_tag(self.get(name)?).ok()
    }

    fn float_tag(&self, name: &str) -> Option<f32> {
        float_tag(self.get(name)?).ok()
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

/// `MappingDataBase.getOldItemId`, which only ViaVersion asks: a stone if there is none
pub(crate) fn old_item_id(mappings: Mappings, id: i32) -> Result<i32, Error> {
    Ok(mapped(mappings)?.back.as_ref().and_then(|it| it.get(id)).unwrap_or(1))
}

/// `inverse().getNewId`, -1 if there is none
pub(crate) fn back_id(mappings: Mappings, id: i32) -> Result<i32, Error> {
    Ok(mapped(mappings)?.back.as_ref().and_then(|it| it.get(id)).unwrap_or(-1))
}

/// `getNewIdOrDefault`
pub(crate) fn new_id_or(mappings: Mappings, id: i32, otherwise: i32) -> Result<i32, Error> {
    Ok(match new_id(mappings, id)? {
        -1 => otherwise,
        new => new,
    })
}

/// `MappingDataBase.checkValidity` with it, as in `getNewBlockStateId`: 0 if there is none
pub(crate) fn valid_new_id(mappings: Mappings, id: i32) -> Result<i32, Error> {
    Ok(mapped(mappings)?.ids.get(id).unwrap_or(0))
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

/// `Holder.of(int)`
pub(crate) fn holder_of<T>(id: i32) -> Result<Holder<T>, Error> {
    if id < 0 { Err(ErrorKind::Malformed("a negative id").into()) } else { Ok(Holder::Id(id)) }
}

pub(crate) fn holder_id<T>(holder: &Holder<T>) -> Result<i32, Error> {
    if let Holder::Id(it) = holder { Ok(*it) } else { Err(NULL.into()) }
}

pub(crate) fn holder_value_mut<T>(holder: &mut Holder<T>) -> Result<&mut T, Error> {
    match holder {
        Holder::Id(_) => Err(ErrorKind::Malformed("a value of an id").into()),
        Holder::Direct(value) => Ok(value),
    }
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

impl<L: Send + 'static, R: Send + 'static> crate::value::Stored for Either<L, R> {
    fn into_value(self) -> crate::Value {
        crate::Value::Boxed(Box::new(self))
    }

    fn from_value(value: crate::Value) -> Option<Self> {
        if let crate::Value::Boxed(it) = value { it.downcast().ok().map(|it| *it) } else { None }
    }

    fn as_ref(value: &crate::Value) -> Option<&Self> {
        if let crate::Value::Boxed(it) = value { it.downcast_ref() } else { None }
    }

    fn as_mut(value: &mut crate::Value) -> Option<&mut Self> {
        if let crate::Value::Boxed(it) = value { it.downcast_mut() } else { None }
    }
}

/// How the change of an attribute is shown, with a text of its own if it has one
// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/AttributeModifiers1_21.java
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Display {
    pub(crate) id: i32,
    pub(crate) text: Option<Tag>,
}

impl Display {
    pub(crate) const DEFAULT: Self = Self { id: 0, text: None };

    pub(crate) fn write(&self, output: &mut Vec<u8>) -> Result<(), Error> {
        crate::types::VAR_INT.write(output, &self.id)?;
        if self.text.is_some() { crate::types::TAG.write(output, &self.text) } else { Ok(()) }
    }
}

/// `ListTag.remove(index)`
pub(crate) fn remove_at(list: &mut List, index: i32) -> Result<Tag, Error> {
    let index = usize::try_from(index).map_err(|_| ErrorKind::Malformed("a place in a list"))?;
    list.remove(index).ok_or_else(|| ErrorKind::Malformed("a place in a list").into())
}

/// One of two types, after a boolean that is true for the first
// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/misc/EitherType.java
#[derive(Debug, Clone, Copy)]
pub(crate) struct EitherOf<L, R>(pub(crate) L, pub(crate) R);

impl<L: Type, R: Type> Type for EitherOf<L, R> {
    type Value = Either<L::Value, R::Value>;

    fn read(&self, input: &mut crate::Input<'_>) -> Result<Self::Value, Error> {
        Ok(if input.i8()? != 0 { Either::Left(self.0.read(input)?) } else { Either::Right(self.1.read(input)?) })
    }

    fn write(&self, output: &mut Vec<u8>, value: &Self::Value) -> Result<(), Error> {
        output.push(matches!(value, Either::Left(_)).into());
        match value {
            Either::Left(it) => self.0.write(output, it),
            Either::Right(it) => self.1.write(output, it),
        }
    }
}

/// `Types.EMPTY`
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/EmptyType.java
#[derive(Debug, Clone, Copy)]
pub(crate) struct Empty;

crate::value::boxed!(());

pub(crate) const EMPTY: &crate::types::Named<Empty> = {
    static IT: crate::types::Named<Empty> = crate::types::Named::new("Types.EMPTY", Empty);
    &IT
};

impl Type for Empty {
    type Value = ();

    fn read(&self, _: &mut crate::Input<'_>) -> Result<(), Error> {
        Ok(())
    }

    fn write(&self, _: &mut Vec<u8>, (): &()) -> Result<(), Error> {
        Ok(())
    }
}

/// The name of a value that is somewhere else, which is only looked at when it is written
// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/misc/ResolvableIntType.java
// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/misc/ResolvableFloatType.java
#[derive(Debug, Clone, Copy)]
pub(crate) struct LateKey;

impl Type for LateKey {
    type Value = String;

    fn read(&self, input: &mut crate::Input<'_>) -> Result<String, Error> {
        crate::types::STRING.read(input)
    }

    fn write(&self, output: &mut Vec<u8>, value: &String) -> Result<(), Error> {
        Key::of(value)?;
        crate::types::STRING.write(output, value)
    }
}

/// `translatablesFor(protocol).get(key)`
pub(crate) fn translation(rules: crate::rewriter::Rules, key: &str) -> Option<String> {
    rules.translations()?.get(key).map(String::from)
}

/// `String.valueOf(tag.getValue())` of what is a text or a whole number
pub(crate) fn value_text(tag: &Tag) -> Result<String, Error> {
    Ok(match tag {
        Tag::String(it) => it.to_utf8().into_owned(),
        Tag::Byte(it) => it.to_string(),
        Tag::Short(it) => it.to_string(),
        Tag::Int(it) => it.to_string(),
        Tag::Long(it) => it.to_string(),
        Tag::Float(it) => decimal_text(f64::from(*it), &format!("{it:e}"), &format!("{it:.1e}")),
        Tag::Double(it) => decimal_text(*it, &format!("{it:e}"), &format!("{it:.1e}")),
        _ => return Err(ErrorKind::NotPorted("the text of a value").into()),
    })
}

/// `Double.toString`: as few digits as it needs, but at least two, and an exponent from 10^7 on and below 10^-3
fn decimal_text(number: f64, shortest: &str, with_two: &str) -> String {
    if number.is_nan() {
        return "NaN".into();
    }
    if number.is_infinite() {
        return if number > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    if number == 0.0 || (1e-3..1e7).contains(&number.abs()) {
        let plain = number_of(shortest).to_string();
        return if plain.contains('.') { plain } else { plain + ".0" };
    }
    // The two digits nearest to the number can be others than its only one: 4.9E-324
    let digits = if shortest.contains('.') { shortest } else { with_two };
    digits.replace('e', "E")
}

/// What these digits say, which is not what a `f32` with them is as an `f64`
fn number_of(digits: &str) -> f64 {
    digits.parse().unwrap_or_default()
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
    pub(crate) others: Others<'a>,
    /// What the client is told in addition
    pub(crate) extra: &'a mut Vec<EntityData>,
    pub(crate) is_cancelled: bool,
    /// Whether the type is still one of the version before, although the others have been changed. Java compares the types themselves,
    /// so the number alone doesn't say which one it is.
    pub(crate) keeps_type: bool,
}

/// All data of the entity but the one that is handled
pub(crate) struct Others<'a> {
    pub(crate) all: &'a mut [EntityData],
    /// How many were made before, which stand behind the others. A handler doesn't see its own yet.
    pub(crate) extra_before: usize,
}

/// An entity has at most some dozens. Without an end each of them could look through all.
const MAX_SEARCHED: usize = 1024;

impl Others<'_> {
    /// `dataAtIndex`
    pub(crate) fn at<'a>(&'a mut self, index: i32, extra: &'a mut [EntityData]) -> Result<Option<&'a mut EntityData>, Error> {
        if self.all.len() > MAX_SEARCHED {
            return Err(ErrorKind::Limit("the data of an entity").into());
        }
        Ok(self.all.iter_mut().chain(extra.iter_mut().take(self.extra_before)).find(|it| it.index == index))
    }
}

// Partly from: ViaVersion/common/src/main/java/com/viaversion/viaversion/rewriter/entitydata/EntityDataFilter.java
impl Event<'_, '_> {
    /// `hasExtraData`: whether this handler or one before it has made more data
    pub(crate) fn has_extra(&self) -> bool {
        self.extra.len() > self.others.extra_before
    }

    /// `dataAtIndex(index) != null`
    pub(crate) fn has_at(&mut self, index: i32) -> Result<bool, Error> {
        Ok(self.data.index == index || self.others.at(index, self.extra)?.is_some())
    }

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
    ($($value:ty: $type:expr, $kind:pat => $made:expr;)*) => {$(impl DataValue for $value {
        fn of(data: &Data) -> Option<Self> {
            use crate::types::Type;
            let Data::Bytes($kind, bytes) = data else { return None };
            $type.read(&mut crate::Input::new(bytes, crate::Input::CLIENTBOUND_DEPTH)).ok()
        }

        fn into_data(self) -> Data {
            use crate::types::Type;
            let mut bytes = Vec::new();
            // Numbers always have a place
            let _ = $type.write(&mut bytes, &self);
            Data::Bytes($made, bytes)
        }
    })*};
}

data_values! {
    i8: crate::types::Byte, Kind::Fixed(1) => Kind::Fixed(1);
    i16: crate::types::Short, Kind::Fixed(2) => Kind::Fixed(2);
    i32: crate::types::VarInt, Kind::VarInt => Kind::VarInt;
    f32: crate::types::Float, Kind::Fixed(4) => Kind::Fixed(4);
    bool: crate::types::Boolean, Kind::Boolean => Kind::Boolean;
    i64: crate::types::VarLong, Kind::VarLong => Kind::VarLong;
    String: crate::types::STRING, Kind::String => Kind::String;
}

impl DataValue for crate::generated::api::quaternion::Quaternion {
    fn of(data: &Data) -> Option<Self> {
        let Data::Bytes(Kind::Fixed(16), bytes) = data else { return None };
        let mut numbers = bytes.as_chunks::<4>().0.iter().map(|it| f32::from_be_bytes(*it));
        Some(Self { x: numbers.next()?, y: numbers.next()?, z: numbers.next()?, w: numbers.next()? })
    }

    fn into_data(self) -> Data {
        Data::Bytes(Kind::Fixed(16), [self.x, self.y, self.z, self.w].into_iter().flat_map(f32::to_be_bytes).collect())
    }
}

impl DataValue for crate::generated::api::villager_data::VillagerData {
    fn of(data: &Data) -> Option<Self> {
        let Data::Bytes(Kind::VarInts(3), bytes) = data else { return None };
        let input = &mut crate::Input::new(bytes, 0);
        let mut next = || crate::types::VarInt::get(input).ok();
        Some(Self { type_: next()?, profession: next()?, level: next()? })
    }

    fn into_data(self) -> Data {
        let mut bytes = Vec::new();
        [self.type_, self.profession, self.level].into_iter().for_each(|it| crate::types::VarInt::put(&mut bytes, it));
        Data::Bytes(Kind::VarInts(3), bytes)
    }
}

/// The variant of a wolf or a painting by its number, which is all that steps ask for or make of one
impl DataValue for crate::types::Holder<()> {
    fn of(data: &Data) -> Option<Self> {
        let bytes = match data {
            Data::Bytes(Kind::Shape(shape), bytes) if std::ptr::eq(*shape, &WOLF1_21) => bytes,
            Data::Bytes(Kind::Painting | Kind::Painting1_21, bytes) => bytes,
            _ => return None,
        };
        let id = crate::types::VarInt::get(&mut crate::Input::new(bytes, 0)).ok()?;
        Some(if id == 0 { Self::Direct(()) } else { Self::Id(id.wrapping_sub(1)) })
    }

    fn into_data(self) -> Data {
        let mut bytes = Vec::new();
        let _ = self.write(&mut bytes, |_, ()| Ok(()));
        Data::Bytes(Kind::Shape(&WOLF1_21), bytes)
    }
}

/// A place that can be nothing, as it is kept since 1.14
impl DataValue for Option<crate::types::BlockPosition> {
    fn of(data: &Data) -> Option<Self> {
        use crate::types::{BLOCK_POSITION1_14, Type};
        if is_nothing(data) {
            return Some(None);
        }
        let Data::Bytes(Kind::Fixed(8) | Kind::Optional(8), bytes) = data else { return None };
        BLOCK_POSITION1_14.read(&mut crate::Input::new(bytes.last_chunk::<8>()?, 0)).ok().map(Some)
    }

    fn into_data(self) -> Data {
        use crate::types::{BLOCK_POSITION1_14, Type};
        let mut bytes = vec![u8::from(self.is_some())];
        if let Some(it) = self {
            // It always has a place
            let _ = BLOCK_POSITION1_14.write(&mut bytes, &it);
        }
        Data::Bytes(Kind::Optional(8), bytes)
    }
}

/// `((Number) data.getValue()).floatValue()`
pub(crate) fn float_of(data: &Data) -> Result<f32, Error> {
    if let Ok(it) = self::data::<f32>(data) {
        return Ok(it);
    }
    if let Ok(it) = self::data::<i8>(data) {
        return Ok(it.into());
    }
    if let Ok(it) = self::data::<i64>(data) {
        return Ok(it as f32);
    }
    Ok(data_number(data)?.ok_or(NULL)? as f32)
}

/// `((Number) data.getValue()).byteValue()`
pub(crate) fn byte_of(data: &Data) -> Result<i8, Error> {
    if let Ok(it) = self::data::<i8>(data) {
        return Ok(it);
    }
    if let Ok(it) = self::data::<f32>(data) {
        return Ok(it as i32 as i8);
    }
    if let Ok(it) = self::data::<i64>(data) {
        return Ok(it as i8);
    }
    Ok(data_number(data)?.ok_or(NULL)? as i8)
}

/// `data.getValue() instanceof Item`
pub(crate) fn is_item(data: &Data) -> bool {
    matches!(data, Data::Item(it) if !it.is_hole())
}

/// `((Number) data.getValue()).intValue()`
pub(crate) fn int_of(data: &Data) -> Result<i32, Error> {
    if let Ok(it) = self::data::<i8>(data) {
        return Ok(it.into());
    }
    if let Ok(it) = self::data::<f32>(data) {
        return Ok(it as i32);
    }
    if let Ok(it) = self::data::<i64>(data) {
        return Ok(it as i32);
    }
    data_number(data)?.ok_or(NULL.into())
}

/// `data.getValue().equals(number)` with an `int`, which nothing else than an `Integer` is
pub(crate) fn is_int(data: &Data, number: i32) -> Result<bool, Error> {
    if is_nothing(data) {
        return Err(NULL.into());
    }
    Ok(data_number(data).is_ok_and(|it| it == Some(number)))
}

/// `setValue(null)`, which not every type can write
pub(crate) fn set_null(data: &mut EntityData) -> Result<(), Error> {
    match &mut data.value {
        Data::OptionalVarInt(it) | Data::OptionalBlockState(it) => *it = 0,
        Data::Text(it) => *it = None,
        Data::Json(it) => *it = None,
        Data::Bytes(Kind::Optional(_), bytes) => *bytes = vec![0],
        // Written only where the type can be nothing
        it @ (Data::Bytes(Kind::VarInt, _) | Data::BlockState(_)) => *it = Data::OptionalVarInt(0),
        _ => return Err(NULL.into()),
    }
    Ok(())
}

/// The object of a `JsonObject`
pub(crate) fn json_object_mut(json: &mut crate::json::Json) -> Result<&mut crate::json::Object, Error> {
    if let crate::json::Json::Object(it) = json { Ok(it) } else { Err(ErrorKind::Malformed("JSON that isn't an object").into()) }
}

/// `getAsJsonPrimitive(name).getAsString()`
pub(crate) fn json_text(object: &crate::json::Object, name: &str) -> Result<String, Error> {
    let text = object.get(name).ok_or(NULL)?.as_text().ok_or(ErrorKind::Malformed("JSON that isn't a text"))?;
    Ok(text.into_owned())
}

/// Whether the value is `null`, which every type can be asked for
pub(crate) fn is_nothing(data: &Data) -> bool {
    match data {
        Data::OptionalVarInt(0) | Data::Text(None) | Data::Json(None) => true,
        Data::Bytes(Kind::Optional(_) | Kind::OptionalGlobalPosition | Kind::Shape(Shape::Nbt(_)), bytes) => bytes.first() == Some(&0),
        _ => false,
    }
}

/// `EntityData.value == null` before 1.20.5, where no item is `null` as well
pub(crate) fn is_null(data: &Data) -> bool {
    matches!(data, Data::Item(item) if item.is_hole()) || is_nothing(data)
}

/// `EntityData.value` for a `CompoundTag`
pub(crate) fn data_compound(data: &Data) -> Result<Option<Compound>, Error> {
    use crate::types::Type;
    match data {
        it if is_null(it) => Ok(None),
        Data::Bytes(Kind::Shape(Shape::Nbt(Nbt::Compound)), bytes) => crate::types::CompoundTag { is_trusted: true, has_name: false }
            .read(&mut crate::Input::new(bytes, crate::Input::CLIENTBOUND_DEPTH)),
        Data::Text(Some(Tag::Compound(it))) => Ok(Some(it.clone())),
        _ => Err(ErrorKind::Malformed("a value of another type").into()),
    }
}

/// `EntityData.setValue` with such a tag
pub(crate) fn set_compound(data: &mut EntityData, value: Option<Compound>) -> Result<(), Error> {
    use crate::types::Type;
    let mut bytes = Vec::new();
    crate::types::CompoundTag { is_trusted: true, has_name: false }.write(&mut bytes, &value)?;
    let value = Data::Bytes(Kind::Shape(&COMPOUND), bytes);
    check(data.value.has_class_of(&value))?;
    data.value = value;
    Ok(())
}

macro_rules! parts_of_data {
    ($($name:ident, $name_mut:ident, $kind:ident: $value:ty;)*) => {$(
        pub(crate) fn $name(data: &Data) -> Result<&$value, Error> {
            if let Data::$kind(it) = data { Ok(it) } else { Err(ErrorKind::Malformed("a value of another type").into()) }
        }

        pub(crate) fn $name_mut(data: &mut Data) -> Result<&mut $value, Error> {
            if let Data::$kind(it) = data { Ok(it) } else { Err(ErrorKind::Malformed("a value of another type").into()) }
        }

        impl DataValue for $value {
            fn of(data: &Data) -> Option<Self> {
                $name(data).ok().cloned()
            }

            fn into_data(self) -> Data {
                Data::$kind(self)
            }
        }
    )*};
}

// `EntityData.value` as the object that is kept there
parts_of_data! {
    item_in, data_item_mut, Item: crate::item::Item;
    data_particle, data_particle_mut, Particle: crate::particle::Particle;
    data_particles, data_particles_mut, Particles: Vec<crate::particle::Particle>;
}

pub(crate) fn data_item(data: &Data) -> Result<Option<&crate::item::Item>, Error> {
    if is_nothing(data) { Ok(None) } else { item_in(data).map(Some) }
}

impl DataValue for crate::json::Json {
    fn of(data: &Data) -> Option<Self> {
        data_json(data).ok().flatten()
    }

    fn into_data(self) -> Data {
        Data::Json(Some(self))
    }
}

/// `EntityData.value`
pub(crate) fn data<T: DataValue>(data: &Data) -> Result<T, Error> {
    T::of(data).ok_or_else(|| ErrorKind::Malformed("a value of another type").into())
}

/// `EntityData.value` for any tag
pub(crate) fn data_tag(data: &Data) -> Result<Option<Tag>, Error> {
    match data {
        it if is_null(it) => Ok(None),
        Data::Text(it) => Ok(it.clone()),
        it => Ok(data_compound(it)?.map(Tag::Compound)),
    }
}

/// `EntityData.value` for a `JsonElement`
pub(crate) fn data_json(data: &Data) -> Result<Option<crate::json::Json>, Error> {
    match data {
        it if is_null(it) => Ok(None),
        Data::Json(it) => Ok(it.clone()),
        _ => Err(ErrorKind::Malformed("a value of another type").into()),
    }
}

pub(crate) fn data_json_mut(data: &mut Data) -> Result<Option<&mut crate::json::Json>, Error> {
    match data {
        it if is_null(it) => Ok(None),
        Data::Json(it) => Ok(it.as_mut()),
        _ => Err(ErrorKind::Malformed("a value of another type").into()),
    }
}

/// `EntityData.value` for something that only this type can be
pub(crate) fn data_as<T: crate::types::Type>(
    data: &Data,
    shape: &'static Shape,
    of: &crate::types::Named<T>,
) -> Result<Option<T::Value>, Error> {
    match data {
        it if is_null(it) => Ok(None),
        Data::Bytes(Kind::Shape(it), bytes) if std::ptr::eq(*it, shape) => {
            of.read(&mut crate::Input::new(bytes, crate::Input::CLIENTBOUND_DEPTH)).map(Some)
        }
        _ => Err(ErrorKind::Malformed("a value of another type").into()),
    }
}

/// `EntityData.value` for an `Integer`, which can be nothing
pub(crate) fn data_number(data: &Data) -> Result<Option<i32>, Error> {
    match data {
        it if is_null(it) => Ok(None),
        Data::OptionalVarInt(it) => Ok(Some(it.wrapping_sub(1))),
        Data::BlockState(it) | Data::OptionalBlockState(it) => Ok(Some(*it)),
        it => self::data(it).map(Some),
    }
}

/// `EntityData.setValue` with such a number, which is written as what the data are
pub(crate) fn set_number(data: &mut EntityData, value: Option<i32>) -> Result<(), Error> {
    match &mut data.value {
        Data::OptionalVarInt(_) => set_optional_number(data, value),
        Data::BlockState(it) | Data::OptionalBlockState(it) => *it = value.ok_or(NULL)?,
        _ => return set_data(data, value.ok_or(NULL)?),
    }
    Ok(())
}

/// The same for an `optionalVarIntType`, whatever there was before
pub(crate) fn set_optional_number(data: &mut EntityData, value: Option<i32>) {
    data.value = Data::OptionalVarInt(value.map_or(0, |it| it.wrapping_add(1)));
}

/// What all types of entities that can be nothing write for it
pub(crate) fn set_nothing(data: &mut EntityData) {
    data.value = Data::Bytes(Kind::Optional(0), vec![0]);
}

/// `EntityData.setValue`, which refuses a value of another class than the type has. The value before was of that class.
pub(crate) fn set_data<T: DataValue>(data: &mut EntityData, value: T) -> Result<(), Error> {
    let value = value.into_data();
    check(data.value.has_class_of(&value))?;
    data.value = value;
    Ok(())
}

/// `EntityData.setTypeAndValue` with a value that the type surely has
pub(crate) fn put_data<T: DataValue>(data: &mut EntityData, value: T) {
    data.value = value.into_data();
}

/// The new name of something, or the old one if it has none
pub(crate) fn new_name_of_entity(rules: crate::rewriter::Rules, name: &str) -> Result<String, Error> {
    let entities = &rules.data().entities;
    let new = if crate::rewriter::changes(entities) { new_name_of_any(entities.as_ref(), name)? } else { None };
    Ok(new.unwrap_or_else(|| name.to_owned()))
}

fn new_name_of_any(mappings: Mappings, name: &str) -> Result<Option<String>, Error> {
    if mappings.is_none() { Ok(None) } else { new_name_of(mappings, name) }
}

/// `EntityData` that a step makes itself
pub(crate) fn entity_data<T: DataValue>(index: i32, kind: i32, value: T) -> EntityData {
    EntityData { index, kind, of: None, value: value.into_data() }
}

/// The type of a data that is not the one that is handled, to compare it with one of the version after. Java has other objects for the types
/// of the version before, so none of them is the same.
pub(crate) fn new_kind(data: &EntityData) -> i32 {
    if data.of.is_none() { data.kind } else { -1 }
}

/// `Collection.removeIf` of the values of a tag
pub(crate) fn remove_if(from: &mut Compound, mut is: impl FnMut(&Tag) -> Result<bool, Error>) -> Result<(), Error> {
    let mut result = Ok(());
    from.retain(|_, value| match is(value) {
        Ok(is) => !is,
        Err(error) => {
            result = Err(error);
            true
        }
    });
    result
}

/// `Collection.removeIf` of a set
pub(crate) fn remove_from_set<T: Ord>(from: &mut Set<T>, mut is: impl FnMut(&T) -> Result<bool, Error>) -> Result<(), Error> {
    let mut result = Ok(());
    from.0.all.retain(|it, _| match is(it) {
        Ok(is) => !is,
        Err(error) => {
            result = Err(error);
            true
        }
    });
    result
}

/// `Collection.removeIf` of the entries of a map or of its values, which asks in their order
pub(crate) fn remove_from_map<K: Hash + Clone, V>(
    from: &mut Map<K, V>,
    mut is: impl FnMut(&K, &V) -> Result<bool, Error>,
) -> Result<bool, Error> {
    let mut removed = Vec::new();
    for (key, value) in from.entries()? {
        if is(key, value)? {
            removed.push(key.clone());
        }
    }
    removed.iter().for_each(|it| drop(from.remove(it)));
    Ok(!removed.is_empty())
}

/// `values().remove`: only the first entry with this value goes
pub(crate) fn remove_value<K: Hash + Clone>(from: &mut Map<K, String>, value: &str) -> Result<bool, Error> {
    let key = from.entries()?.into_iter().find(|it| it.1 == value).map(|it| it.0.clone());
    Ok(key.is_some_and(|it| from.remove(&it).is_some()))
}

/// `anyMatch`
pub(crate) fn any<T>(all: impl Iterator<Item = T>, mut is: impl FnMut(T) -> Result<bool, Error>) -> Result<bool, Error> {
    for it in all {
        if is(it)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// `loadNBTFromFile`
pub(crate) fn file(bytes: &[u8]) -> Result<Option<Compound>, Error> {
    Ok(Compound::read_root(&mut crate::nbt::Reader::new(bytes), &mut crate::nbt::Limiter::new(i32::MAX), true)?)
}

/// `KeyMappings.keyToId` of a registry whose names are lines
pub(crate) fn place_of(lines: &str, name: &str) -> i32 {
    let name = crate::key::strip_minecraft_namespace(name);
    // The last one of two with the same name counts
    let place = lines.lines().enumerate().filter(|it| it.1 == name).last();
    place.and_then(|it| i32::try_from(it.0).ok()).unwrap_or(-1)
}

/// `KeyMappings.idToKey` of such a registry
pub(crate) fn name_at(lines: &str, id: i32) -> Option<&str> {
    lines.lines().nth(usize::try_from(id).ok()?)
}

pub(crate) fn put_all(tag: &mut Compound, other: &Compound) {
    for (key, value) in other.iter() {
        tag.put(key.clone(), value.clone());
    }
}

/// How much a server or a client can make a step remember
pub(crate) const MAX_REMEMBERED: usize = 1 << 16;

const TOO_MUCH: ErrorKind = ErrorKind::Limit("what a step remembers");

/// In which order Java goes through the things in a map or a set
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Order {
    /// By their place in the table of a `HashMap`, and those that share one as they came
    Hash,
    /// As they came
    Came,
    /// Of another library. Nobody asks for it.
    Unknown,
}

/// What can be a key
pub(crate) trait Hash: Ord {
    /// `hashCode`
    fn hash(&self) -> u32;
}

fn hash_of_text(text: &str) -> u32 {
    text.encode_utf16().fold(0, |hash, unit| hash.wrapping_mul(31).wrapping_add(unit.into()))
}

impl Hash for String {
    fn hash(&self) -> u32 {
        hash_of_text(self)
    }
}

/// The places of texts in the order in which an `Object2ObjectOpenHashMap` gives them that got them one after the other
// Ported from fastutil: Object2ObjectOpenHashMap, HashCommon
pub(crate) fn fast_order<'a>(texts: impl Iterator<Item = &'a str>) -> Vec<usize> {
    let hash = |text: &str| {
        let mixed = hash_of_text(text).wrapping_mul(0x9E37_79B9);
        (mixed ^ mixed >> 16) as usize
    };
    fn put(table: &mut [Option<(usize, usize)>], hash: usize, index: usize) {
        let (before, from) = table.split_at_mut(hash & (table.len() - 1));
        if let Some(free) = from.iter_mut().chain(before).find(|it| it.is_none()) {
            *free = Some((hash, index));
        }
    }
    let mut table = vec![None; 32];
    for (index, text) in texts.enumerate() {
        put(&mut table, hash(text), index);
        if index >= table.len() / 4 * 3 {
            let mut larger = vec![None; ((index + 2) * 4).div_ceil(3).next_power_of_two()];
            table.iter().rev().flatten().for_each(|(hash, index)| put(&mut larger, *hash, *index));
            table = larger;
        }
    }
    table.into_iter().rev().flatten().map(|it| it.1).collect()
}

/// Of a `UUID`
impl Hash for u128 {
    fn hash(&self) -> u32 {
        [96, 64, 32, 0].into_iter().fold(0, |all, it| all ^ (*self >> it) as u32)
    }
}

impl Hash for i8 {
    fn hash(&self) -> u32 {
        i32::from(*self).cast_unsigned()
    }
}

impl Hash for i16 {
    fn hash(&self) -> u32 {
        i32::from(*self).cast_unsigned()
    }
}

impl Hash for i32 {
    fn hash(&self) -> u32 {
        self.cast_unsigned()
    }
}

impl Hash for i64 {
    fn hash(&self) -> u32 {
        (*self ^ self.cast_unsigned().wrapping_shr(32).cast_signed()) as u32
    }
}

impl Hash for crate::types::BlockPosition {
    fn hash(&self) -> u32 {
        [self.x, self.y, self.z].iter().fold(0_u32, |hash, it| hash.wrapping_mul(31).wrapping_add(it.cast_unsigned()))
    }
}

/// A map that has a limit
#[derive(Debug, Clone)]
pub(crate) struct Map<K, V> {
    /// With the order in which they came, below zero for those that go before all others in their place
    all: std::collections::BTreeMap<K, (i64, V)>,
    next: i64,
    /// So many it once had, which says how large the table in Java is
    most: usize,
    /// The places that it began with
    room: usize,
    order: Order,
}

impl<K, V> Default for Map<K, V> {
    fn default() -> Self {
        Self::with(Order::Hash)
    }
}

impl<K, V> Map<K, V> {
    fn with(order: Order) -> Self {
        Self { all: std::collections::BTreeMap::new(), next: 0, most: 0, room: 16, order }
    }

    /// `new HashMap<>(size)`, which can have another order
    pub(crate) fn of_size(size: usize) -> Self {
        // More than it can ever have
        Self { room: size.min(MAX_REMEMBERED * 2).next_power_of_two(), ..Self::default() }
    }

    /// The same with a number from somewhere
    pub(crate) fn with_room(size: i32) -> Result<Self, Error> {
        usize::try_from(size).map(Self::of_size).map_err(|_| thrown())
    }

    pub(crate) fn in_line() -> Self {
        Self::with(Order::Came)
    }

    pub(crate) fn without_order() -> Self {
        Self::with(Order::Unknown)
    }
}

impl<K: Hash, V> Map<K, V> {
    pub(crate) fn put(&mut self, key: K, value: V) -> Result<Option<V>, Error> {
        self.put_at(key, value, self.next)
    }

    fn put_at(&mut self, key: K, value: V, came: i64) -> Result<Option<V>, Error> {
        if let Some(known) = self.all.get_mut(&key) {
            return Ok(Some(std::mem::replace(&mut known.1, value)));
        }
        if self.all.len() >= MAX_REMEMBERED {
            return Err(TOO_MUCH.into());
        }
        self.all.insert(key, (came, value));
        self.next += 1;
        self.most = self.most.max(self.all.len());
        Ok(None)
    }

    /// `computeIfAbsent`. In a place of the table that several share, a `HashMap` puts it first, and `put` puts it last.
    pub(crate) fn or_put(&mut self, key: K, value: V) -> Result<&mut V, Error>
    where
        K: Clone,
    {
        if !self.all.contains_key(&key) {
            self.put_at(key.clone(), value, if matches!(self.order, Order::Hash) { -1 - self.next } else { self.next })?;
        }
        self.all.get_mut(&key).map(|it| &mut it.1).ok_or(NULL.into())
    }

    pub(crate) fn get<Q: Ord + ?Sized>(&self, key: &Q) -> Option<&V>
    where
        K: std::borrow::Borrow<Q>,
    {
        self.all.get(key).map(|it| &it.1)
    }

    pub(crate) fn get_mut<Q: Ord + ?Sized>(&mut self, key: &Q) -> Option<&mut V>
    where
        K: std::borrow::Borrow<Q>,
    {
        self.all.get_mut(key).map(|it| &mut it.1)
    }

    pub(crate) fn remove<Q: Ord + ?Sized>(&mut self, key: &Q) -> Option<V>
    where
        K: std::borrow::Borrow<Q>,
    {
        self.all.remove(key).map(|it| it.1)
    }

    /// The one that came first
    pub(crate) fn remove_first(&mut self) -> Result<V, Error>
    where
        K: Clone,
    {
        let first = self.all.iter().min_by_key(|(_, it)| it.0).map(|(key, _)| key.clone());
        first.and_then(|it| self.all.remove(&it)).map(|it| it.1).ok_or(NULL.into())
    }

    pub(crate) fn contains<Q: Ord + ?Sized>(&self, key: &Q) -> bool
    where
        K: std::borrow::Borrow<Q>,
    {
        self.all.contains_key(key)
    }

    pub(crate) fn len(&self) -> usize {
        self.all.len()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    pub(crate) fn clear(&mut self) {
        self.all.clear();
    }

    /// `values().removeIf`, for what is the same in every order
    pub(crate) fn retain(&mut self, mut keep: impl FnMut(&mut V) -> bool) {
        self.all.retain(|_, it| keep(&mut it.1));
    }

    /// For what is the same in every order
    pub(crate) fn values_mut(&mut self) -> impl Iterator<Item = &mut V> {
        self.all.values_mut().map(|it| &mut it.1)
    }

    /// Where a key is in the table of a `HashMap`
    fn place(&self) -> impl Fn(&K) -> usize + use<K, V> {
        let mut size = self.room;
        while self.most > size * 3 / 4 {
            size *= 2;
        }
        move |key| {
            let hash = key.hash();
            (hash ^ hash >> 16) as usize & (size - 1)
        }
    }

    /// The key of the first one in [Self::entries] of a `HashMap` that is so, without putting all of them in order
    pub(crate) fn first_with(&self, is_so: impl Fn(&V) -> bool) -> Option<&K> {
        let place = self.place();
        self.all.iter().filter(|it| is_so(&it.1.1)).min_by_key(|(key, (came, _))| (place(key), *came)).map(|it| it.0)
    }

    /// `entrySet`, in the order of Java
    pub(crate) fn entries(&self) -> Result<impl Iterator<Item = (&K, &V)>, Error> {
        let place = self.place();
        let mut all: Vec<_> = match self.order {
            Order::Hash => self.all.iter().map(|(key, (came, value))| (place(key), *came, key, value)).collect(),
            Order::Came => self.all.iter().map(|(key, (came, value))| (0, *came, key, value)).collect(),
            Order::Unknown => return Err(ErrorKind::NotPorted("the order of a map of another library").into()),
        };
        all.sort_unstable_by_key(|it| (it.0, it.1));
        Ok(all.into_iter().map(|it| (it.2, it.3)))
    }
}

/// `ConcurrentLinkedQueue`, with a limit
#[derive(Debug, Clone)]
pub(crate) struct Queue<T>(std::collections::VecDeque<T>);

impl<T> Default for Queue<T> {
    fn default() -> Self {
        Self(std::collections::VecDeque::new())
    }
}

impl<T> Queue<T> {
    pub(crate) fn add(&mut self, value: T) -> Result<(), Error> {
        if self.0.len() >= MAX_REMEMBERED {
            return Err(TOO_MUCH.into());
        }
        self.0.push_back(value);
        Ok(())
    }

    pub(crate) fn poll(&mut self) -> Option<T> {
        self.0.pop_front()
    }

    pub(crate) fn peek(&self) -> Option<&T> {
        self.0.front()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// A set that has a limit
#[derive(Debug, Clone)]
pub(crate) struct Set<T>(Map<T, ()>);

impl<T> Default for Set<T> {
    fn default() -> Self {
        Self(Map::default())
    }
}

impl<T> Set<T> {
    pub(crate) fn in_line() -> Self {
        Self(Map::in_line())
    }

    pub(crate) fn without_order() -> Self {
        Self(Map::without_order())
    }
}

impl<T: Hash> Set<T> {
    /// In the order in which they are given
    pub(crate) fn of_line(all: impl Iterator<Item = T>) -> Result<Self, Error> {
        let mut set = Self::in_line();
        for it in all {
            set.add(it)?;
        }
        Ok(set)
    }

    pub(crate) fn add(&mut self, value: T) -> Result<bool, Error> {
        self.0.put(value, ()).map(|it| it.is_none())
    }

    pub(crate) fn remove<Q: Ord + ?Sized>(&mut self, value: &Q) -> bool
    where
        T: std::borrow::Borrow<Q>,
    {
        self.0.remove(value).is_some()
    }

    pub(crate) fn contains<Q: Ord + ?Sized>(&self, value: &Q) -> bool
    where
        T: std::borrow::Borrow<Q>,
    {
        self.0.contains(value)
    }

    pub(crate) fn len(&self) -> usize {
        self.0.len()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(crate) fn clear(&mut self) {
        self.0.clear();
    }

    pub(crate) fn in_order(&self) -> Result<impl Iterator<Item = &T>, Error> {
        Ok(self.0.entries()?.map(|it| it.0))
    }
}

#[cfg(test)]
mod tests {
    use super::{Tag, from_base64, to_base64, value_text};

    /// What Java 27 says
    #[test]
    fn base64_is_the_one_of_java() {
        for (bytes, text) in [("", ""), ("a", "YQ=="), ("ab", "YWI="), ("abc", "YWJj"), ("abcd", "YWJjZA==")] {
            assert_eq!(to_base64(bytes.as_bytes()), text);
            assert_eq!(from_base64(text).unwrap(), bytes.as_bytes());
            assert_eq!(from_base64(text.trim_end_matches('=')).unwrap(), bytes.as_bytes());
        }
        assert!(["Y", "YQ=", "YWJj=", "YWJj====", "YQ===", "=", "Y Q=", "YWJjZ==="].iter().all(|it| from_base64(it).is_err()));
    }

    #[test]
    fn decimals_have_the_text_of_java() {
        let doubles = [0.5, -0.0, 100.0, 1e7, 9999999.5, 1.5e-4, 0.001, 5e-324, 2e-323, 1.0 / 3.0, 1e300, f64::NEG_INFINITY];
        let texts = [
            "0.5",
            "-0.0",
            "100.0",
            "1.0E7",
            "9999999.5",
            "1.5E-4",
            "0.001",
            "4.9E-324",
            "2.0E-323",
            "0.3333333333333333",
            "1.0E300",
            "-Infinity",
        ];
        assert_eq!(doubles.map(|it| value_text(&Tag::Double(it)).unwrap_or_default()), texts);
        let floats = [0.1, 1e10, f32::MIN_POSITIVE, f32::MAX, 1e-45, 16777216.0, 1e-4, f32::NAN];
        let texts = ["0.1", "1.0E10", "1.1754944E-38", "3.4028235E38", "1.4E-45", "1.6777216E7", "1.0E-4", "NaN"];
        assert_eq!(floats.map(|it| value_text(&Tag::Float(it)).unwrap_or_default()), texts);
    }
}
