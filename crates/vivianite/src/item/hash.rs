//! Hashes of components. Since 1.21.5 a client sends only these for the items in an inventory.

use super::shape::{self, Field, Nbt, Registry, Shape, When};
use super::{Components, Data, Item, Items, components};
use crate::data::{Mapped, StepData};
use crate::key::Key;
use crate::types::{Text, Type, VarInt};
use crate::{Error, ErrorKind, Input};
use vivianite_nbt::{Compound, Tag};

/// The CRC of what stands for a value
pub(crate) type Digest = u32;

const TABLE: [u32; 256] = {
    let mut table = [0; 256];
    let mut index = 0;
    while index < 256 {
        let mut crc = index as u32;
        let mut bit = 0;
        while bit < 8 {
            crc = if crc & 1 == 1 { crc >> 1 ^ 0x82F6_3B78 } else { crc >> 1 };
            bit += 1;
        }
        #[allow(clippy::indexing_slicing)] // While compiling
        {
            table[index] = crc;
        }
        index += 1;
    }
    table
};

/// CRC-32C
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/codec/hash/HashFunction.java
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/codec/hash/HashBuilder.java
struct Crc(u32);

impl Crc {
    fn new(tag: u8) -> Self {
        Self(!0).add(&[tag])
    }

    fn add(self, bytes: &[u8]) -> Self {
        Self(bytes.iter().fold(self.0, |crc, &byte| {
            // An index of 8 bits always is in the table
            crc >> 8 ^ TABLE.get(usize::from(crc as u8 ^ byte)).copied().unwrap_or_default()
        }))
    }

    fn digest(self) -> Digest {
        !self.0
    }
}

/// What nothing at all hashes to: what Java can't write leaves its hash empty
const EMPTY: Digest = 0;

/// From hashing a random number, for components that Java can't hash
pub(crate) const UNKNOWN: Digest = 399_825_415;

fn byte(value: i8) -> Digest {
    Crc::new(6).add(&value.to_le_bytes()).digest()
}

fn short(value: i16) -> Digest {
    Crc::new(7).add(&value.to_le_bytes()).digest()
}

pub(crate) fn int(value: i32) -> Digest {
    Crc::new(8).add(&value.to_le_bytes()).digest()
}

fn long(value: i64) -> Digest {
    Crc::new(9).add(&value.to_le_bytes()).digest()
}

fn float(value: f32) -> Digest {
    // `Float.floatToIntBits` has only one NaN
    let bits = if value.is_nan() { 0x7FC0_0000 } else { value.to_bits() };
    Crc::new(10).add(&bits.to_le_bytes()).digest()
}

fn double(value: f64) -> Digest {
    let bits = if value.is_nan() { 0x7FF8_0000_0000_0000 } else { value.to_bits() };
    Crc::new(11).add(&bits.to_le_bytes()).digest()
}

fn units(length: usize, units: impl Iterator<Item = u16>) -> Digest {
    let start = Crc::new(12).add(&(length as i32).to_le_bytes());
    units.fold(start, |crc, unit| crc.add(&unit.to_le_bytes())).digest()
}

/// One text in several parts
pub(crate) fn text(parts: &[&str]) -> Digest {
    let all = || parts.iter().flat_map(|it| it.encode_utf16());
    units(all().count(), all())
}

pub(crate) fn boolean(value: bool) -> Digest {
    Crc::new(13).add(&[value.into()]).digest()
}

fn ints(values: impl IntoIterator<Item = i32>) -> Digest {
    values.into_iter().fold(Crc::new(16), |crc, it| crc.add(&it.to_le_bytes())).add(&[17]).digest()
}

pub(crate) fn list(entries: impl IntoIterator<Item = Digest>) -> Digest {
    entries.into_iter().fold(Crc::new(4), |crc, it| crc.add(&it.to_le_bytes())).add(&[5]).digest()
}

pub(crate) type Entries = Vec<(Digest, Digest)>;

pub(crate) fn map(mut entries: Entries) -> Digest {
    entries.sort_unstable();
    let all = entries.into_iter().fold(Crc::new(2), |crc, (key, value)| crc.add(&key.to_le_bytes()).add(&value.to_le_bytes()));
    all.add(&[3]).digest()
}

fn key(identifier: &str) -> Result<Digest, Error> {
    Key::parse(identifier).map(|it| text(&[it.namespace, ":", it.path]))
}

/// The name of a tag
fn tag_key(identifier: &str) -> Result<Digest, Error> {
    Key::parse(identifier).map(|it| text(&["#", it.namespace, ":", it.path]))
}

/// Where the names of ids come from
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/codec/CodecContext.java
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/codec/RegistryAccessImpl.java
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/codec/CodecRegistryContext.java
pub(crate) struct Hashing<'a> {
    pub(crate) data: &'a StepData,
    /// Uses the names and ids after the step
    pub(crate) is_mapped: bool,
    pub(crate) components: &'a Components,
    pub(crate) synced: &'a dyn SyncedNames,
}

/// The names in the registries that the server has sent
pub trait SyncedNames {
    /// The name of an id, without the namespace of Minecraft. The outer `None` is a registry that was not sent.
    fn name(&self, registry: &str, id: i32) -> Option<Option<&str>>;
}

impl Hashing<'_> {
    fn registry(&self, registry: Registry) -> Result<&Mapped, Error> {
        let mapped = match registry {
            Registry::Items => &self.data.items,
            Registry::Blocks => &self.data.blocks,
            Registry::Entities => &self.data.entities,
            Registry::Sounds => &self.data.sounds,
            Registry::BlockEntities => &self.data.block_entities,
            Registry::Attributes => &self.data.attributes,
            Registry::DataComponents => &self.data.data_components,
            Registry::Synced(_) | Registry::MobEffects => &None,
        };
        mapped.as_ref().ok_or_else(|| ErrorKind::Malformed("a registry without names").into())
    }

    pub(crate) fn name(&self, registry: Registry, id: i32) -> Result<Digest, Error> {
        let name = match registry {
            Registry::MobEffects => return components::MOB_EFFECTS.name(id).map(|it| text(&["minecraft:", it])),
            Registry::Synced(name) => self.synced.name(name, id).ok_or(ErrorKind::Malformed("a registry that was not sent"))?,
            _ => {
                let mapped = self.registry(registry)?;
                if self.is_mapped { mapped.mapped_name(id) } else { mapped.name(id) }
            }
        };
        name.map_or_else(|| Ok(text(&["viaversion:unknown/", &id.to_string()])), key)
    }

    fn sound(&self, name: &str) -> Option<i32> {
        let sounds = self.data.sounds.as_ref()?;
        if self.is_mapped { sounds.mapped_id(name) } else { sounds.id(name) }
    }
}

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/misc/TextComponentTagType.java
fn tag(tag: &Tag, is_text: bool) -> Digest {
    match tag {
        Tag::Byte(it) => byte(*it),
        Tag::Short(it) => short(*it),
        Tag::Int(it) => int(*it),
        Tag::Long(it) => long(*it),
        Tag::Float(it) => float(*it),
        Tag::Double(it) => double(*it),
        Tag::String(it) => units(it.utf16_len(), it.units()),
        Tag::ByteArray(it) => Crc::new(14).add(it).add(&[15]).digest(),
        Tag::IntArray(it) => ints(it.iter().copied()),
        Tag::LongArray(it) => it.iter().fold(Crc::new(18), |crc, it| crc.add(&it.to_le_bytes())).add(&[19]).digest(),
        Tag::List(it) => list(it.tags().iter().map(|it| self::tag(it, is_text))),
        Tag::Compound(it) => map(compound(it, is_text).collect()),
    }
}

fn compound(compound: &Compound, is_text: bool) -> impl Iterator<Item = (Digest, Digest)> + '_ {
    let is_boolean =
        move |it: &str| matches!(it, "bold" | "italic" | "underlined" | "strikethrough" | "obfuscated" | "interpret") && is_text;
    compound.iter().map(move |(name, value)| {
        let value = match value {
            Tag::Byte(it) if name.as_str().is_some_and(is_boolean) => boolean(*it != 0),
            it => tag(it, is_text),
        };
        (units(name.utf16_len(), name.units()), value)
    })
}

/// What Java throws when it hashes a value that isn't there
fn nothing_there() -> Error {
    ErrorKind::Malformed("a value that is not there").into()
}

impl Shape {
    // Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/codec/Ops.java
    // Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/codec/hash/Hasher.java
    // Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/codec/hash/HashOps.java
    pub(crate) fn digest(&self, input: &mut Input<'_>, hashing: &Hashing<'_>) -> Result<Digest, Error> {
        Ok(match self {
            Shape::Bool => boolean(input.i8()? != 0),
            Shape::Int => int(input.i32()?),
            Shape::VarInt => int(VarInt::get(input)?),
            Shape::UnsignedByte => byte(VarInt::get(input)? as i8),
            Shape::Float => float(input.f32()?),
            Shape::Double => double(input.f64()?),
            Shape::Uuid => {
                let parts = input.u128()?.to_be_bytes();
                ints(parts.chunks(4).filter_map(|it| it.first_chunk().map(|it| i32::from_be_bytes(*it))))
            }
            Shape::Text => text(&[&Text::MAX.read(input)?]),
            Shape::Key | Shape::LateKey => key(&Text::MAX.read(input)?)?,
            Shape::Position => {
                let position = input.i64()?;
                ints([position >> 38, position << 52 >> 52, position << 26 >> 38].map(|it| it as i32))
            }
            Shape::Enum(of) => text(&[of.name(VarInt::get(input)?)?]),
            Shape::KeyEnum(of) => text(&["minecraft:", of.name(VarInt::get(input)?)?]),
            Shape::Words { no, yes } => text(&[if input.i8()? != 0 { yes } else { no }]),
            Shape::Id(registry) => hashing.name(*registry, VarInt::get(input)?)?,
            Shape::Nbt(kind) => {
                let value = kind.read(input)?.ok_or_else(nothing_there)?;
                tag(&value, matches!(kind, Nbt::Text | Nbt::TrustedText))
            }
            Shape::Nested(of) => of.digest(input, hashing)?,
            Shape::Optional(of) => {
                if input.i8()? == 0 {
                    return Err(nothing_there());
                }
                of.digest(input, hashing)?
            }
            Shape::List { of, max } => {
                let length = shape::read_length(input, *max)?;
                digests(length, of, input, hashing)?
            }
            Shape::Array { of, length } => digests(*length, of, input, hashing)?,
            Shape::Set { of, max } => {
                let ids = shape::read_set(input, *max)?;
                let mut bytes = Vec::new();
                ids.iter().for_each(|&it| VarInt::put(&mut bytes, it));
                digests(ids.len(), of, &mut Input::new(&bytes, 1), hashing)?
            }
            Shape::Levels(registry) => {
                let levels = shape::read_levels(input)?;
                map(levels.into_iter().map(|(id, level)| Ok((hashing.name(*registry, id)?, int(level)))).collect::<Result<_, Error>>()?)
            }
            Shape::TextMap => {
                let entries = super::hash_map::in_order(shape::read_text_map(input)?);
                map(entries.iter().map(|(key, value)| (text(&[key]), text(&[value]))).collect())
            }
            Shape::Holder { of, registry } => match VarInt::get(input)? {
                0 => of.digest(input, hashing)?,
                id => hashing.name(*registry, id.wrapping_sub(1))?,
            },
            Shape::HolderSet(registry) => match shape::read_length(input, usize::MAX)? {
                0 => tag_key(&Text::MAX.read(input)?)?,
                2 => hashing.name(*registry, VarInt::get(input)?)?,
                more => {
                    let mut names = Vec::new();
                    for _ in 1..more {
                        names.push(hashing.name(*registry, VarInt::get(input)?)?);
                    }
                    list(names)
                }
            },
            Shape::Either(left, right) => if input.i8()? != 0 { left } else { right }.digest(input, hashing)?,
            Shape::Nothing | Shape::Record(_) | Shape::Choice { .. } => {
                let mut entries = Vec::new();
                self.entries(input, hashing, &mut entries)?;
                map(entries)
            }
            Shape::Components | Shape::If { .. } | Shape::NumberMap | Shape::Item(_) => {
                return Err(ErrorKind::Malformed("a component that can't be hashed").into());
            }
            Shape::Hashed(_, digest) => digest(input, hashing)?,
            Shape::Rewritten(_, of) => of.digest(input, hashing)?,
        })
    }

    /// `writeInlinedMap`: the entries of a value that is a map
    pub(crate) fn entries(&self, input: &mut Input<'_>, hashing: &Hashing<'_>, entries: &mut Entries) -> Result<(), Error> {
        match self {
            Shape::Nothing => {}
            Shape::Record(fields) => {
                for field in *fields {
                    field.entry(input, hashing, entries)?;
                }
            }
            Shape::Choice { names, shapes } => {
                let index = VarInt::get(input)?;
                entries.push((text(&["type"]), text(&["minecraft:", names.name(index)?])));
                shape::choose(shapes, index)?.entries(input, hashing, entries)?;
            }
            Shape::Either(left, right) => if input.i8()? != 0 { left } else { right }.entries(input, hashing, entries)?,
            Shape::Nbt(kind) => match kind.read(input)?.ok_or_else(nothing_there)? {
                Tag::Compound(it) => entries.extend(compound(&it, matches!(kind, Nbt::Text | Nbt::TrustedText))),
                _ => return Err(ErrorKind::Malformed("a value that has to be a map").into()),
            },
            Shape::Rewritten(_, of) => of.entries(input, hashing, entries)?,
            _ => return Err(ErrorKind::Malformed("a value that has to be a map").into()),
        }
        Ok(())
    }
}

fn digests(length: usize, of: &Shape, input: &mut Input<'_>, hashing: &Hashing<'_>) -> Result<Digest, Error> {
    let mut entries = Vec::new();
    for _ in 0..length {
        entries.push(of.digest(input, hashing)?);
    }
    Ok(list(entries))
}

impl Field {
    fn entry(&self, input: &mut Input<'_>, hashing: &Hashing<'_>, entries: &mut Entries) -> Result<(), Error> {
        if matches!(self.when, When::Inlined) {
            return self.shape.entries(input, hashing, entries);
        }
        if matches!(self.when, When::Present) && input.clone().i8()? == 0 {
            input.i8()?;
            return Ok(());
        }
        let Some(name) = self.name else {
            let copying = shape::Copying { components: hashing.components, rewriting: None, texts: None, context: None };
            return self.shape.copy(input, &mut Vec::new(), &copying);
        };
        // `writeOptional` with another value for nothing also leaves out a tag that isn't there
        if matches!((&self.when, self.shape), (When::Not(_), Shape::Nbt(_))) && input.clone().i8()? == 0 {
            input.i8()?;
            return Ok(());
        }
        let start = input.clone();
        let digest = self.shape.digest(input, hashing)?;
        let value = start.rest().get(..start.remaining() - input.remaining()).unwrap_or_default();
        let is_default = match self.when {
            When::Not(default) => value == default,
            When::NotZero => VarInt::get(&mut start.clone())? as i16 == 0,
            When::NotSound(sound) => {
                hashing.sound(sound).is_some_and(|it| VarInt::get(&mut start.clone()).is_ok_and(|id| id == it.wrapping_add(1)))
            }
            _ => false,
        };
        if !is_default {
            entries.push((text(&[name]), digest));
        }
        Ok(())
    }
}

/// An item, which has to be one
pub(crate) fn item(item: &Item, is_template: bool, hashing: &Hashing<'_>) -> Result<Digest, Error> {
    let mut entries = vec![(text(&["id"]), hashing.name(Registry::Items, item.id)?)];
    if !is_template || item.amount != 1 {
        entries.push((text(&["count"]), int(item.amount)));
    }
    if !item.components.is_empty() {
        let mut components = Vec::new();
        for component in item.components.iter() {
            let name = component.kind.name;
            components.push(match &component.data {
                Data::Removed => (text(&["!minecraft:", name]), EMPTY),
                _ if !component.kind.is_hashable => (text(&["minecraft:", name]), EMPTY),
                data => (text(&["minecraft:", name]), data.digest(component.kind, hashing)?),
            });
        }
        entries.push((text(&["components"]), map(components)));
    }
    Ok(map(entries))
}

impl Items {
    fn digest(&self, items: &[Option<Item>], hashing: &Hashing<'_>) -> Result<Digest, Error> {
        let hash = |it: &Option<Item>| item(it.as_ref().ok_or_else(nothing_there)?, self.has_templates(), hashing);
        let slots = items.iter().enumerate();
        Ok(match self {
            Items::One(_) => hash(items.first().ok_or_else(nothing_there)?)?,
            Items::List { .. } => list(items.iter().map(hash).collect::<Result<Vec<_>, _>>()?),
            Items::Slots { .. } => {
                let slots = slots.filter(|(_, it)| it.as_ref().is_some_and(|it| !it.is_empty()));
                let slots = slots.map(|(slot, it)| Ok(map(vec![(text(&["slot"]), int(slot as i32)), (text(&["item"]), hash(it)?)])));
                list(slots.collect::<Result<Vec<_>, Error>>()?)
            }
            Items::Sides(names) => {
                let sides = names.iter().zip(items).filter(|(_, it)| it.is_some());
                map(sides.map(|(name, it)| Ok((text(&[name]), hash(it)?))).collect::<Result<_, Error>>()?)
            }
        })
    }
}

impl Data {
    pub(crate) fn digest(&self, kind: &super::Component, hashing: &Hashing<'_>) -> Result<Digest, Error> {
        match (self, &kind.content) {
            (Data::Bytes(bytes), super::Content::Value(shape)) => shape.digest(&mut Input::new(bytes, Input::CLIENTBOUND_DEPTH), hashing),
            (Data::Compound(it), super::Content::Value(shape)) => {
                Ok(map(compound(it, matches!(shape, Shape::Nbt(Nbt::Text | Nbt::TrustedText))).collect()))
            }
            (Data::Items(items), super::Content::Items(kind)) => kind.digest(items, hashing),
            _ => Err(nothing_there()),
        }
    }
}

/// Of the custom data of an item
pub(crate) fn custom_data(tag: &Compound) -> Digest {
    map(compound(tag, false).collect())
}

/// Whether Java can hash all of a component, and of those of the items in it
pub(crate) fn is_known(entry: &super::Entry) -> bool {
    let items = if let Data::Items(items) = &entry.data { items.as_slice() } else { &[] };
    entry.kind.is_hashable
        && items.iter().flatten().all(|it| it.components.iter().all(|one| matches!(one.data, Data::Removed) || is_known(one)))
}

/// The entry of a component of an inventory: Java can't hash some of them
pub(crate) fn component(entry: &super::Entry, hashing: &Hashing<'_>) -> Result<Digest, Error> {
    if entry.kind.is_hashable { entry.data.digest(entry.kind, hashing) } else { Ok(UNKNOWN) }
}

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/TropicalFishPattern.java
pub(super) fn fish_pattern(input: &mut Input<'_>, _: &Hashing<'_>) -> Result<Digest, Error> {
    const SMALL: [&str; 6] = ["kob", "sunstreak", "snooper", "dasher", "brinely", "spotty"];
    const LARGE: [&str; 6] = ["flopper", "stripey", "glitter", "blockfish", "betty", "clayfish"];
    let id = VarInt::get(input)?;
    let names = match id & 0xFF {
        0 => Some(&SMALL),
        1 => Some(&LARGE),
        _ => None,
    };
    let name = names.and_then(|it| it.get(usize::try_from(id >> 8).ok()?));
    Ok(text(&[name.unwrap_or(&"kob")]))
}

/// `TagKeyType`
pub(super) fn tag_name(input: &mut Input<'_>, _: &Hashing<'_>) -> Result<Digest, Error> {
    tag_key(&Text::MAX.read(input)?)
}

/// Other names for some materials of armor
pub(super) fn armor_materials(input: &mut Input<'_>, _: &Hashing<'_>) -> Result<Digest, Error> {
    let entries = super::hash_map::in_order(shape::read_text_map(input)?);
    entries.iter().map(|(name, value)| Ok((key(name)?, text(&[value])))).collect::<Result<_, Error>>().map(map)
}

/// All four sides of a pot, with bricks for those that aren't there
pub(super) fn pot_sides(input: &mut Input<'_>, hashing: &Hashing<'_>) -> Result<Digest, Error> {
    let length = shape::read_length(input, usize::MAX)?;
    let mut sides = Vec::with_capacity(4);
    for index in 0..length {
        let id = VarInt::get(input)?;
        if index < 4 {
            sides.push(hashing.name(Registry::Items, id)?);
        }
    }
    sides.resize_with(4, || text(&["minecraft:brick"]));
    Ok(list(sides))
}

/// How a modifier is shown, if it isn't the default
// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/AttributeModifiers1_21.java
pub(super) fn modifier_display(input: &mut Input<'_>, _: &Hashing<'_>) -> Result<Digest, Error> {
    let id = VarInt::get(input)?;
    let value = if id == 2 { Some(Nbt::Text.read(input)?.ok_or_else(nothing_there)?) } else { None };
    let mut display = vec![(text(&["type"]), text(&[components::DISPLAY_TYPES.name(id)?]))];
    display.extend(value.map(|it| (text(&["value"]), tag(&it, true))));
    Ok(map(display))
}
