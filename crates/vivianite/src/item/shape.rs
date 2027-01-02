//! What the values of components are made of.
//!
//! Java has a class with three methods for each of them: read, write, and write for a hash. Here each is described once, and the
//! same few functions read, change and hash all of them. A value stays the bytes that Java would write for it.

use super::rewrite::{Missing, Rewriting, Role};
use super::{Components, Content, ItemFormat, hash_map};
use crate::key::Key;
use crate::rewriter::{Rules, text};
use crate::types::{Text, Type, VarInt};
use crate::{Context, Error, ErrorKind, Input};
use std::cell::{RefCell, RefMut};
use vivianite_nbt::{Compound, Limiter, Tag};

/// What a step does with a component that is a tag
type ChangeCompound = fn(Option<Compound>, &Rewriting, &Copying<'_, '_>) -> Result<Option<Compound>, Error>;

pub(crate) enum Shape {
    /// Nothing at all. A map without entries when it is hashed.
    Nothing,
    Bool,
    Int,
    VarInt,
    /// A `VarInt` that is hashed as a byte
    UnsignedByte,
    Float,
    Double,
    Uuid,
    Text,
    /// An identifier, which has to be valid
    Key,
    /// Text that is only looked at as an identifier when it is hashed
    LateKey,
    /// The position of a block in a `Long`
    Position,
    /// A `VarInt` that is hashed as the name of a constant
    Enum(&'static Enum),
    /// The same, hashed as an identifier
    KeyEnum(&'static Enum),
    /// A boolean that is hashed as one of two words
    Words {
        no: &'static str,
        yes: &'static str,
    },
    /// A `VarInt` that is hashed as the name of something in a registry
    Id(Registry),
    Nbt(Nbt),
    /// Something that can contain itself
    Nested(&'static Shape),
    Optional(&'static Shape),
    List {
        of: &'static Shape,
        max: usize,
    },
    Array {
        of: &'static Shape,
        length: usize,
    },
    /// Ids without duplicates
    Set {
        of: &'static Shape,
        max: usize,
    },
    /// Pairs of ids and numbers without duplicates
    Levels(Registry),
    /// Pairs of texts without duplicates, in the order of a `HashMap`
    TextMap,
    /// The same with numbers as keys, which Java makes texts of
    NumberMap,
    /// An item as a part of something else, which a step doesn't change
    Item(ItemFormat),
    Record(&'static [Field]),
    /// An id, or 0 and the value itself
    Holder {
        of: &'static Shape,
        registry: Registry,
    },
    /// The name of a tag, or ids
    HolderSet(Registry),
    /// The first one after `true`, the second one after `false`
    Either(&'static Shape, &'static Shape),
    /// A `VarInt` that says which one follows. Hashed as a map of its name and the entries of the value.
    Choice {
        names: &'static Enum,
        shapes: &'static [&'static Shape],
    },
    /// A `VarInt`, and a value after it if it is this one
    If {
        id: i32,
        of: &'static Shape,
    },
    /// Other components inside of one, by the ids of the same version
    Components,
    /// Is read as the first one and hashed as the second one, which has to skip the same bytes
    Hashed(&'static Shape, HashFn),
    /// Has something that a step changes
    Rewritten(Rewrite, &'static Shape),
}

pub(crate) type HashFn = fn(&mut Input<'_>, &super::hash::Hashing<'_>) -> Result<super::hash::Digest, Error>;

pub(crate) struct Field {
    /// The name in the codec, `None` if it isn't hashed
    pub(crate) name: Option<&'static str>,
    pub(crate) shape: &'static Shape,
    pub(crate) when: When,
}

/// Whether a field is part of the hash
pub(crate) enum When {
    Always,
    /// Its [Shape::Optional] has a value
    Present,
    /// It isn't equal to these bytes
    Not(&'static [u8]),
    /// It isn't 0 as a `short`
    NotZero,
    /// It isn't the sound of this name
    NotSound(&'static str),
    /// Its entries belong to the map around it
    Inlined,
}

pub(crate) const fn always(name: &'static str, shape: &'static Shape) -> Field {
    Field { name: Some(name), shape, when: When::Always }
}

pub(crate) const fn present(name: &'static str, shape: &'static Shape) -> Field {
    Field { name: Some(name), shape, when: When::Present }
}

pub(crate) const fn not(name: &'static str, shape: &'static Shape, default: &'static [u8]) -> Field {
    Field { name: Some(name), shape, when: When::Not(default) }
}

pub(crate) const fn inlined(shape: &'static Shape) -> Field {
    Field { name: None, shape, when: When::Inlined }
}

pub(crate) const fn unhashed(shape: &'static Shape) -> Field {
    Field { name: None, shape, when: When::Always }
}

/// Names of constants
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/EnumType.java
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/FakeEnumType.java
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/misc/RegistryValueType.java
pub(crate) struct Enum {
    pub(crate) names: &'static [&'static str],
    pub(crate) otherwise: Otherwise,
}

/// What stands for a number without a name
pub(crate) enum Otherwise {
    First,
    Wrap,
    Clamp,
    /// This one has a name, and the first one stands for all others
    Extra(i32, &'static str),
    /// Java fails
    Fails,
}

impl Enum {
    pub(crate) fn name(&self, id: i32) -> Result<&'static str, Error> {
        let names = self.names;
        let last = i32::try_from(names.len()).unwrap_or(i32::MAX).saturating_sub(1);
        let index = match self.otherwise {
            _ if (0..=last).contains(&id) => id,
            Otherwise::Extra(extra, name) if extra == id => return Ok(name),
            Otherwise::First | Otherwise::Extra(..) => 0,
            Otherwise::Wrap => id.rem_euclid(last.saturating_add(1).max(1)),
            Otherwise::Clamp => id.clamp(0, last),
            Otherwise::Fails => return Err(ErrorKind::Malformed("a constant").into()),
        };
        usize::try_from(index).ok().and_then(|it| names.get(it)).copied().ok_or_else(|| ErrorKind::Malformed("a constant").into())
    }
}

/// Where the names of ids are
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Registry {
    Items,
    Blocks,
    Entities,
    Sounds,
    BlockEntities,
    Attributes,
    DataComponents,
    /// The server sends it to the client
    Synced(&'static str),
    /// Java has a list
    MobEffects,
}

pub(crate) enum Nbt {
    /// Limited in size
    Any,
    /// Hashes the numbers behind some names as booleans
    Text,
    TrustedText,
    Compound,
}

impl Nbt {
    pub(crate) fn read(&self, input: &mut Input<'_>) -> Result<Option<Tag>, Error> {
        let mut limiter = if matches!(self, Nbt::TrustedText) { Limiter::new(i32::MAX) } else { Limiter::default() };
        Ok(match self {
            Nbt::Compound => Compound::read_root(input, &mut limiter, false)?.map(Tag::Compound),
            _ => Tag::read(input, &mut limiter)?,
        })
    }
}

pub(crate) fn write_tag(output: &mut Vec<u8>, tag: Option<&Tag>) -> Result<(), Error> {
    match tag {
        Some(tag) => tag.write(output)?,
        None => output.push(0),
    }
    Ok(())
}

/// What a step changes in a value
pub(crate) enum Rewrite {
    /// An id
    Id(Role),
    /// [Shape::Optional] of an id, which is nothing if there is no new one
    OptionalId(Role),
    /// [Shape::Holder] of a sound, or an optional one
    Sound(Missing),
    /// The ids of a [Shape::HolderSet]
    Ids(Role),
    /// Each entry of a [Shape::List] begins with an id, and those without a new one are left out
    Entries(Role),
    /// The ids of components in a [Shape::Set]
    HiddenComponents,
    /// The name of an item
    ItemName,
    /// [Shape::Optional] of it
    OptionalItemName,
    /// The first field is a set of blocks. With ids in it Java forgets the last field.
    BlockPredicate,
    /// The function gets nothing for an end tag
    Compound(ChangeCompound),
    /// The texts in it, for the client
    Texts,
    /// A [Shape::Nbt] in such a value that Java fails without, as it copies it first
    GivenText,
}

/// What is known when values are copied
pub(crate) struct Copying<'a, 'b> {
    pub(crate) components: &'a Components,
    /// Nothing changes without it
    pub(crate) rewriting: Option<&'a Rewriting>,
    /// Changes the texts too
    pub(crate) texts: Option<Rules>,
    /// The connection, which texts need
    pub(crate) context: Option<&'a RefCell<&'a mut Context<'b>>>,
}

impl<'b> Copying<'_, 'b> {
    pub(crate) fn connection(&self) -> Result<RefMut<'_, Context<'b>>, Error> {
        let context = self.context.and_then(|it| it.try_borrow_mut().ok());
        Ok(RefMut::map(context.ok_or(ErrorKind::Malformed("a text without a connection"))?, |it| &mut **it))
    }
}

impl Shape {
    /// Reads a value and writes it as Java would, with new ids if they are wanted
    pub(crate) fn copy(&self, input: &mut Input<'_>, output: &mut Vec<u8>, copying: &Copying<'_, '_>) -> Result<(), Error> {
        match self {
            Shape::Nothing => {}
            Shape::Bool | Shape::Words { .. } => output.push((input.i8()? != 0).into()),
            Shape::Int | Shape::Float => output.extend_from_slice(input.take(4)?),
            Shape::Double | Shape::Position => output.extend_from_slice(input.take(8)?),
            Shape::Uuid => output.extend_from_slice(input.take(16)?),
            Shape::VarInt | Shape::UnsignedByte | Shape::Enum(_) | Shape::KeyEnum(_) | Shape::Id(_) => {
                VarInt::put(output, VarInt::get(input)?);
            }
            Shape::Text | Shape::LateKey => copy_text(input, output)?,
            Shape::Key => {
                let text = Text::MAX.read(input)?;
                Key::parse(&text)?;
                Text::MAX.write(output, &text)?;
            }
            Shape::Nbt(kind) => {
                let mut tag = kind.read(input)?;
                if let Some(rules) = copying.texts
                    && matches!(kind, Nbt::Text | Nbt::TrustedText)
                {
                    text::process(rules, &mut *copying.connection()?, tag.as_mut())?;
                }
                write_tag(output, tag.as_ref())?;
            }
            Shape::Nested(of) => input.nested(|input| of.copy(input, output, copying))?,
            Shape::Optional(of) => {
                let is_present = input.i8()? != 0;
                let start = output.len();
                output.push(is_present.into());
                if is_present {
                    of.copy(input, output, copying)?;
                    // Java can't tell an end tag from nothing
                    if matches!(of, Shape::Nbt(_)) && output.get(start + 1..) == Some(&[0]) {
                        output.truncate(start);
                        output.push(0);
                    }
                }
            }
            Shape::List { of, max } => {
                let length = copy_length(input, output, *max)?;
                for _ in 0..length {
                    of.copy(input, output, copying)?;
                }
            }
            Shape::Array { of, length } => {
                for _ in 0..*length {
                    of.copy(input, output, copying)?;
                }
            }
            Shape::Set { max, .. } => write_ids(output, &read_set(input, *max)?)?,
            Shape::Levels(_) => {
                let levels = read_levels(input)?;
                VarInt::put_length(output, levels.len())?;
                for (id, level) in levels {
                    VarInt::put(output, id);
                    VarInt::put(output, level);
                }
            }
            Shape::TextMap => {
                let entries = hash_map::in_order(read_text_map(input)?);
                VarInt::put_length(output, entries.len())?;
                for (key, value) in entries {
                    Text::MAX.write(output, &key)?;
                    Text::MAX.write(output, &value)?;
                }
            }
            Shape::NumberMap => {
                let length = read_length(input, usize::MAX)?;
                let mut entries = Vec::new();
                for _ in 0..length {
                    entries.push((VarInt::get(input)?.to_string(), Text::MAX.read(input)?));
                }
                let entries = hash_map::in_order(entries);
                VarInt::put_length(output, entries.len())?;
                for (key, value) in entries {
                    VarInt::put(output, key.parse().map_err(|_| ErrorKind::Malformed("a number"))?);
                    Text::MAX.write(output, &value)?;
                }
            }
            Shape::Item(format) => {
                let item = input.nested(|input| format.read(input, copying.components))?;
                format.write(output, item.as_ref(), copying.components)?;
            }
            Shape::Record(fields) => {
                for field in *fields {
                    field.shape.copy(input, output, copying)?;
                }
            }
            Shape::Holder { of, .. } => {
                let id = VarInt::get(input)?;
                // One less than it, which the smallest number has too
                if id.wrapping_sub(1) < -1 {
                    return Err(ErrorKind::Malformed("an id").into());
                }
                VarInt::put(output, id);
                if id == 0 {
                    of.copy(input, output, copying)?;
                }
            }
            Shape::HolderSet(_) => {
                // One more than the number of ids, and 0 for the name of a tag
                let length = copy_length(input, output, usize::MAX)?;
                if length == 0 {
                    copy_text(input, output)?;
                }
                for _ in 1..length {
                    VarInt::put(output, VarInt::get(input)?);
                }
            }
            Shape::Either(left, right) => {
                let is_left = input.i8()? != 0;
                output.push(is_left.into());
                if is_left { left } else { right }.copy(input, output, copying)?;
            }
            Shape::Choice { shapes, .. } => {
                let index = VarInt::get(input)?;
                VarInt::put(output, index);
                choose(shapes, index)?.copy(input, output, copying)?;
            }
            Shape::If { id, of } => {
                let found = VarInt::get(input)?;
                VarInt::put(output, found);
                if found == *id {
                    of.copy(input, output, copying)?;
                }
            }
            Shape::Components => {
                // Only predicates have them, and Java doesn't look into those when it changes an item
                let copying = &Copying { rewriting: None, texts: None, ..*copying };
                let length = copy_length(input, output, usize::MAX)?;
                for _ in 0..length {
                    let id = VarInt::get(input)?;
                    VarInt::put(output, id);
                    let kind = copying.components.get(id)?;
                    input.nested(|input| match &kind.content {
                        Content::Value(shape) => shape.copy(input, output, copying),
                        Content::Items(items) => items.write(output, &items.read(input, copying.components)?, copying.components),
                    })?;
                }
            }
            Shape::Hashed(shape, _) => shape.copy(input, output, copying)?,
            Shape::Rewritten(rewrite, shape) => match copying.rewriting {
                Some(rewriting) => rewrite.apply(shape, input, output, copying, rewriting)?,
                None => shape.copy(input, output, copying)?,
            },
        }
        Ok(())
    }
}

/// A part of a value with the name of its field
type Part<'a> = (Option<&'static str>, &'a [u8]);

/// The bytes of each field of a [Shape::Record]
pub(crate) fn fields<'a>(shape: &Shape, bytes: &'a [u8], components: &Components) -> Result<Vec<Part<'a>>, Error> {
    let Shape::Record(fields) = shape else { return Err(ErrorKind::Malformed("the description of a component").into()) };
    let mut input = Input::new(bytes, Input::CLIENTBOUND_DEPTH);
    let mut all = Vec::with_capacity(fields.len());
    for field in *fields {
        let start = input.clone();
        field.shape.copy(&mut input, &mut Vec::new(), &Copying { components, rewriting: None, texts: None, context: None })?;
        all.push((field.name, start.rest().get(..start.remaining() - input.remaining()).unwrap_or_default()));
    }
    Ok(all)
}

pub(crate) fn choose(shapes: &'static [&'static Shape], index: i32) -> Result<&'static Shape, Error> {
    let shape = usize::try_from(index).ok().and_then(|it| shapes.get(it));
    shape.copied().ok_or_else(|| ErrorKind::Malformed("the kind of a value").into())
}

fn copy_text(input: &mut Input<'_>, output: &mut Vec<u8>) -> Result<(), Error> {
    Text::MAX.write(output, &Text::MAX.read(input)?)
}

pub(crate) fn read_length(input: &mut Input<'_>, max: usize) -> Result<usize, Error> {
    let length = VarInt::get_length(input)?;
    if length > max { Err(ErrorKind::Limit("a list").into()) } else { Ok(length) }
}

fn copy_length(input: &mut Input<'_>, output: &mut Vec<u8>, max: usize) -> Result<usize, Error> {
    let length = read_length(input, max)?;
    VarInt::put_length(output, length)?;
    Ok(length)
}

/// Each id takes a byte at least, so this reserves nothing that isn't there
fn read_ids(input: &mut Input<'_>, length: usize) -> Result<Vec<i32>, Error> {
    if length > input.remaining() {
        return Err(vivianite_nbt::Error::End.into());
    }
    (0..length).map(|_| VarInt::get(input)).collect()
}

fn write_ids(output: &mut Vec<u8>, ids: &[i32]) -> Result<(), Error> {
    VarInt::put_length(output, ids.len())?;
    ids.iter().for_each(|&it| VarInt::put(output, it));
    Ok(())
}

pub(crate) fn read_set(input: &mut Input<'_>, max: usize) -> Result<Vec<i32>, Error> {
    let length = read_length(input, max)?;
    let mut ids = Vec::new();
    for _ in 0..length {
        let id = VarInt::get(input)?;
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    Ok(ids)
}

// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/Enchantments.java
pub(crate) fn read_levels(input: &mut Input<'_>) -> Result<Vec<(i32, i32)>, Error> {
    let length = read_length(input, 256)?;
    let mut levels = Vec::<(i32, i32)>::new();
    for _ in 0..length {
        let (id, level) = (VarInt::get(input)?, VarInt::get(input)?);
        match levels.iter_mut().find(|it| it.0 == id) {
            Some(entry) => entry.1 = level,
            None => levels.push((id, level)),
        }
    }
    Ok(levels)
}

/// With duplicates
pub(crate) fn read_text_map(input: &mut Input<'_>) -> Result<Vec<(String, String)>, Error> {
    let length = read_length(input, usize::MAX)?;
    let mut entries = Vec::new();
    for _ in 0..length {
        entries.push((Text::MAX.read(input)?, Text::MAX.read(input)?));
    }
    Ok(entries)
}

impl Rewrite {
    fn apply(
        &self,
        shape: &'static Shape,
        input: &mut Input<'_>,
        output: &mut Vec<u8>,
        copying: &Copying<'_, '_>,
        rewriting: &Rewriting,
    ) -> Result<(), Error> {
        match self {
            Rewrite::Id(role) => VarInt::put(output, rewriting.id(*role, VarInt::get(input)?).unwrap_or(-1)),
            Rewrite::OptionalId(role) => {
                let id = if input.i8()? != 0 { rewriting.id(*role, VarInt::get(input)?) } else { None };
                output.push(id.is_some().into());
                if let Some(id) = id {
                    VarInt::put(output, id);
                }
            }
            Rewrite::Sound(missing) => {
                let of = match shape {
                    Shape::Optional(of) => {
                        if input.i8()? == 0 {
                            output.push(0);
                            return Ok(());
                        }
                        output.push(1);
                        *of
                    }
                    of => of,
                };
                match VarInt::get(&mut input.clone())? {
                    0 => of.copy(input, output, copying)?,
                    _ => {
                        let id = VarInt::get(input)?.wrapping_sub(1);
                        match (rewriting.id(Role::Sound, id), missing) {
                            (Some(new), _) => VarInt::put(output, new.wrapping_add(1)),
                            (None, Missing::Unknown) => output.extend_from_slice(super::rewrite::UNKNOWN_SOUND),
                            (None, Missing::Nothing) => {
                                output.pop();
                                output.push(0);
                            }
                        }
                    }
                }
            }
            Rewrite::Ids(role) => {
                let length = read_length(input, usize::MAX)?;
                if length == 0 {
                    output.push(0);
                    return copy_text(input, output);
                }
                let ids = read_ids(input, length - 1)?;
                let ids = ids.into_iter().filter_map(|it| rewriting.id(*role, it)).collect::<Vec<_>>();
                VarInt::put_length(output, ids.len() + 1)?;
                ids.iter().for_each(|&it| VarInt::put(output, it));
            }
            Rewrite::Entries(role) => {
                let Shape::List { of: Shape::Record([_, rest @ ..]), max } = shape else {
                    return Err(ErrorKind::Malformed("the description of a component").into());
                };
                let length = read_length(input, *max)?;
                let mut entries = Vec::new();
                let mut kept = 0;
                for _ in 0..length {
                    let start = entries.len();
                    let id = rewriting.id(*role, VarInt::get(input)?);
                    VarInt::put(&mut entries, id.unwrap_or_default());
                    // Nobody looks at the texts of one that is left out
                    let copying = &Copying { texts: copying.texts.filter(|_| id.is_some()), ..*copying };
                    for field in rest {
                        field.shape.copy(input, &mut entries, copying)?;
                    }
                    if id.is_some() { kept += 1 } else { entries.truncate(start) }
                }
                VarInt::put_length(output, kept)?;
                output.extend_from_slice(&entries);
            }
            Rewrite::HiddenComponents => {
                let mut ids = Vec::new();
                for id in read_set(input, usize::MAX)?.into_iter().filter_map(|it| rewriting.id(Role::DataComponent, it)) {
                    if !ids.contains(&id) {
                        ids.push(id);
                    }
                }
                write_ids(output, &ids)?;
            }
            Rewrite::ItemName => {
                let name = Text::MAX.read(input)?;
                let new = rewriting.item_name(&name).flatten().map(|it| format!("minecraft:{it}"));
                let new = new.filter(|it| !Key::parse(&name).is_ok_and(|name| name.is(it)));
                Text::MAX.write(output, new.as_ref().unwrap_or(&name))?;
            }
            Rewrite::OptionalItemName => {
                let name = if input.i8()? != 0 { Some(Text::MAX.read(input)?) } else { None };
                let new = match name {
                    Some(name) => rewriting.item_name(&name).map_or(Some(name), |it| it.map(|it| format!("minecraft:{it}"))),
                    None => None,
                };
                output.push(new.is_some().into());
                if let Some(new) = new {
                    Text::MAX.write(output, &new)?;
                }
            }
            Rewrite::BlockPredicate => {
                let mut ahead = input.clone();
                let has_ids = ahead.i8()? != 0 && VarInt::get(&mut ahead)? != 0;
                let Shape::Record([fields @ .., matchers]) = shape else {
                    return Err(ErrorKind::Malformed("the description of a component").into());
                };
                for field in fields {
                    field.shape.copy(input, output, copying)?;
                }
                let start = output.len();
                matchers.shape.copy(input, output, copying)?;
                if has_ids {
                    output.truncate(start);
                    output.extend_from_slice(&[0, 0]);
                }
            }
            Rewrite::Compound(change) => match change(Compound::read_root(input, &mut Limiter::default(), false)?, rewriting, copying)? {
                Some(tag) => tag.write_root(output, false)?,
                None => output.push(0),
            },
            Rewrite::Texts => {
                let texts = Some(rewriting.rules).filter(|it| rewriting.to_client && it.has_texts());
                shape.copy(input, output, &Copying { texts, ..*copying })?;
            }
            Rewrite::GivenText => {
                let start = output.len();
                shape.copy(input, output, copying)?;
                if copying.texts.is_some() && output.get(start..) == Some(&[0]) {
                    return Err(ErrorKind::Malformed("a text that isn't there").into());
                }
            }
        }
        Ok(())
    }
}
