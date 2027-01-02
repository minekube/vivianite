use crate::{Error, Limiter, Reader, Text};
use std::collections::HashMap;

/// The number is the id on the wire
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum TagKind {
    Byte = 1,
    Short,
    Int,
    Long,
    Float,
    Double,
    ByteArray,
    String,
    List,
    Compound,
    IntArray,
    LongArray,
}

// Ported from: ViaNBT/src/main/java/com/viaversion/nbt/io/TagRegistry.java
impl TagKind {
    pub fn from_id(id: i8) -> Option<Self> {
        Some(match id {
            1 => Self::Byte,
            2 => Self::Short,
            3 => Self::Int,
            4 => Self::Long,
            5 => Self::Float,
            6 => Self::Double,
            7 => Self::ByteArray,
            8 => Self::String,
            9 => Self::List,
            10 => Self::Compound,
            11 => Self::IntArray,
            12 => Self::LongArray,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Tag {
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    ByteArray(Box<[u8]>),
    String(Text),
    List(List),
    Compound(Compound),
    IntArray(Box<[i32]>),
    LongArray(Box<[i64]>),
}

/// What stays in the place of a tag that was taken out
impl Default for Tag {
    fn default() -> Self {
        Self::Byte(0)
    }
}

// Ported from: ViaNBT/src/main/java/com/viaversion/nbt/tag/Tag.java
// Ported from: ViaNBT/src/main/java/com/viaversion/nbt/tag/ByteTag.java
// Ported from: ViaNBT/src/main/java/com/viaversion/nbt/tag/ShortTag.java
// Ported from: ViaNBT/src/main/java/com/viaversion/nbt/tag/IntTag.java
// Ported from: ViaNBT/src/main/java/com/viaversion/nbt/tag/LongTag.java
// Ported from: ViaNBT/src/main/java/com/viaversion/nbt/tag/FloatTag.java
// Ported from: ViaNBT/src/main/java/com/viaversion/nbt/tag/DoubleTag.java
// Ported from: ViaNBT/src/main/java/com/viaversion/nbt/tag/NumberTag.java
// Ported from: ViaNBT/src/main/java/com/viaversion/nbt/tag/ByteArrayTag.java
// Ported from: ViaNBT/src/main/java/com/viaversion/nbt/tag/IntArrayTag.java
// Ported from: ViaNBT/src/main/java/com/viaversion/nbt/tag/LongArrayTag.java
// Ported from: ViaNBT/src/main/java/com/viaversion/nbt/tag/NumberArrayTag.java
// Ported from: ViaNBT/src/main/java/com/viaversion/nbt/tag/StringTag.java
impl Tag {
    pub fn kind(&self) -> TagKind {
        match self {
            Tag::Byte(_) => TagKind::Byte,
            Tag::Short(_) => TagKind::Short,
            Tag::Int(_) => TagKind::Int,
            Tag::Long(_) => TagKind::Long,
            Tag::Float(_) => TagKind::Float,
            Tag::Double(_) => TagKind::Double,
            Tag::ByteArray(_) => TagKind::ByteArray,
            Tag::String(_) => TagKind::String,
            Tag::List(_) => TagKind::List,
            Tag::Compound(_) => TagKind::Compound,
            Tag::IntArray(_) => TagKind::IntArray,
            Tag::LongArray(_) => TagKind::LongArray,
        }
    }

    /// Reads the id and then the tag. `None` is the id 0, which stands for no tag at all.
    pub fn read(input: &mut Reader<'_>, limiter: &mut Limiter) -> Result<Option<Self>, Error> {
        match input.i8()? {
            0 => Ok(None),
            id => Self::read_payload(id, input, limiter, 0).map(Some),
        }
    }

    /// Writes the id and then the tag
    pub fn write(&self, output: &mut Vec<u8>) -> Result<(), Error> {
        output.push(self.kind() as u8);
        self.write_payload(output)
    }

    fn read_payload(id: i8, input: &mut Reader<'_>, limiter: &mut Limiter, level: u32) -> Result<Self, Error> {
        let kind = TagKind::from_id(id).ok_or(Error::UnknownTag(id))?;
        limiter.count_tag()?;
        Ok(match kind {
            TagKind::Byte => {
                limiter.count_bytes(1)?;
                Tag::Byte(input.i8()?)
            }
            TagKind::Short => {
                limiter.count_bytes(2)?;
                Tag::Short(input.i16()?)
            }
            TagKind::Int => {
                limiter.count_bytes(4)?;
                Tag::Int(input.i32()?)
            }
            TagKind::Long => {
                limiter.count_bytes(8)?;
                Tag::Long(input.i64()?)
            }
            TagKind::Float => {
                limiter.count_bytes(4)?;
                Tag::Float(input.f32()?)
            }
            TagKind::Double => {
                limiter.count_bytes(8)?;
                Tag::Double(input.f64()?)
            }
            TagKind::ByteArray => Tag::ByteArray(read_array::<1>(input, limiter)?.as_flattened().into()),
            TagKind::String => {
                let text = Text::read_modified(input)?;
                limiter.count_bytes(2 * text.utf16_len() as i64)?;
                Tag::String(text)
            }
            TagKind::List => Tag::List(List::read(input, limiter, level)?),
            TagKind::Compound => Tag::Compound(Compound::read(input, limiter, level)?),
            TagKind::IntArray => Tag::IntArray(read_array(input, limiter)?.iter().map(|&it| i32::from_be_bytes(it)).collect()),
            TagKind::LongArray => Tag::LongArray(read_array(input, limiter)?.iter().map(|&it| i64::from_be_bytes(it)).collect()),
        })
    }

    fn write_payload(&self, output: &mut Vec<u8>) -> Result<(), Error> {
        match self {
            Tag::Byte(value) => output.push(*value as u8),
            Tag::Short(value) => output.extend_from_slice(&value.to_be_bytes()),
            Tag::Int(value) => output.extend_from_slice(&value.to_be_bytes()),
            Tag::Long(value) => output.extend_from_slice(&value.to_be_bytes()),
            // The stream that Java writes to knows only one NaN
            Tag::Float(value) => {
                output.extend_from_slice(&if value.is_nan() { 0x7FC0_0000_u32.to_be_bytes() } else { value.to_be_bytes() })
            }
            Tag::Double(value) => {
                output.extend_from_slice(&if value.is_nan() { (0x7FF8_u64 << 48).to_be_bytes() } else { value.to_be_bytes() })
            }
            Tag::ByteArray(value) => {
                write_length(value.len(), output)?;
                output.extend_from_slice(value);
            }
            Tag::String(value) => value.write_modified(output)?,
            Tag::List(value) => value.write(output)?,
            Tag::Compound(value) => value.write(output)?,
            Tag::IntArray(value) => {
                write_length(value.len(), output)?;
                value.iter().for_each(|it| output.extend_from_slice(&it.to_be_bytes()));
            }
            Tag::LongArray(value) => {
                write_length(value.len(), output)?;
                value.iter().for_each(|it| output.extend_from_slice(&it.to_be_bytes()));
            }
        }
        Ok(())
    }

    /// About how much memory it takes. It isn't nested deeper than it was read.
    pub fn size(&self) -> usize {
        32 + match self {
            Tag::ByteArray(it) => it.len(),
            Tag::String(it) => it.as_bytes().len(),
            Tag::List(it) => it.tags().iter().map(Tag::size).sum(),
            Tag::Compound(it) => it.size(),
            Tag::IntArray(it) => 4 * it.len(),
            Tag::LongArray(it) => 8 * it.len(),
            _ => 0,
        }
    }

    /// `NumberTag.asInt()`, `None` if it is no number
    pub fn as_i32(&self) -> Option<i32> {
        Some(match *self {
            Tag::Byte(value) => value.into(),
            Tag::Short(value) => value.into(),
            Tag::Int(value) => value,
            Tag::Long(value) => value as i32,
            Tag::Float(value) => value as i32,
            Tag::Double(value) => value as i32,
            _ => return None,
        })
    }

    pub fn as_text(&self) -> Option<&Text> {
        if let Tag::String(value) = self { Some(value) } else { None }
    }

    pub fn as_compound(&self) -> Option<&Compound> {
        if let Tag::Compound(value) = self { Some(value) } else { None }
    }

    pub fn as_compound_mut(&mut self) -> Option<&mut Compound> {
        if let Tag::Compound(value) = self { Some(value) } else { None }
    }

    pub fn as_list(&self) -> Option<&List> {
        if let Tag::List(value) = self { Some(value) } else { None }
    }

    pub fn as_list_mut(&mut self) -> Option<&mut List> {
        if let Tag::List(value) = self { Some(value) } else { None }
    }
}

/// Memory is only taken for what is really there
fn read_array<'a, const SIZE: usize>(input: &mut Reader<'a>, limiter: &mut Limiter) -> Result<&'a [[u8; SIZE]], Error> {
    limiter.count_bytes(4)?;
    let length = input.i32()?;
    limiter.count_bytes(SIZE as i64 * i64::from(length))?;
    let length = usize::try_from(length).map_err(|_| Error::NegativeLength)?;
    let bytes = input.take(length.checked_mul(SIZE).ok_or(Error::Limit)?)?;
    Ok(bytes.as_chunks().0)
}

fn write_length(length: usize, output: &mut Vec<u8>) -> Result<(), Error> {
    output.extend_from_slice(&i32::try_from(length).map_err(|_| Error::Limit)?.to_be_bytes());
    Ok(())
}

/// A list of tags of one kind, or of several since 1.21.5.
///
/// On the wire several kinds are compounds: each other tag is in one of its own with the empty name.
#[derive(Debug, PartialEq, Default)]
pub struct List {
    elements: Elements,
    tags: Vec<Tag>,
}

/// `copy()`, which adds the tags one by one and so learns the kind that [List::prepend_unchecked] didn't write down
impl Clone for List {
    fn clone(&self) -> Self {
        let elements = match (self.elements, self.tags.first()) {
            (Elements::Undecided, Some(first)) => Elements::Only(first.kind()),
            (elements, _) => elements,
        };
        Self { elements, tags: self.tags.clone() }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Elements {
    /// The first tag decides
    #[default]
    Undecided,
    Only(TagKind),
    /// `MixedListTag`
    Mixed,
}

// Ported from: ViaNBT/src/main/java/com/viaversion/nbt/tag/ListTag.java
// Ported from: ViaNBT/src/main/java/com/viaversion/nbt/tag/MixedListTag.java
impl List {
    /// `new ListTag<>(Class)`
    pub fn of(kind: TagKind) -> Self {
        Self { elements: Elements::Only(kind), tags: Vec::new() }
    }

    /// `new MixedListTag()`
    pub fn mixed() -> Self {
        Self { elements: Elements::Mixed, tags: Vec::new() }
    }

    /// `ListTag.of(List)`: mixed only if there really are several kinds
    pub fn from_tags(tags: Vec<Tag>) -> Self {
        let mut kinds = tags.iter().map(Tag::kind);
        let elements = match kinds.next() {
            None => Elements::Undecided,
            Some(first) if kinds.all(|it| it == first) => Elements::Only(first),
            Some(_) => Elements::Mixed,
        };
        Self { elements, tags }
    }

    /// `getElementType()`, `None` if it is not known or there are several
    pub fn kind(&self) -> Option<TagKind> {
        if let Elements::Only(kind) = self.elements { Some(kind) } else { None }
    }

    pub fn is_mixed(&self) -> bool {
        self.elements == Elements::Mixed
    }

    pub fn tags(&self) -> &[Tag] {
        &self.tags
    }

    /// To change tags in place. The kind of a tag has to stay, use [List::set] otherwise.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut Tag> {
        self.tags.iter_mut()
    }

    pub fn into_tags(self) -> Vec<Tag> {
        self.tags
    }

    /// Gives the tag back if the list is of another kind, where Java throws
    pub fn push(&mut self, tag: Tag) -> Result<(), Tag> {
        if !self.accept(tag.kind()) {
            return Err(tag);
        }
        self.tags.push(tag);
        Ok(())
    }

    /// `getValue().addAll(0, tags)`: past the list, which doesn't learn its kind from that and can't be written without one
    pub fn prepend_unchecked(&mut self, tags: impl IntoIterator<Item = Tag>) {
        self.tags.splice(..0, tags);
    }

    /// Gives the tag back if the list is of another kind or shorter, where Java throws
    pub fn set(&mut self, index: usize, tag: Tag) -> Result<(), Tag> {
        if !self.accept(tag.kind()) {
            return Err(tag);
        }
        match self.tags.get_mut(index) {
            Some(place) => {
                *place = tag;
                Ok(())
            }
            None => Err(tag),
        }
    }

    pub fn remove(&mut self, index: usize) -> Option<Tag> {
        (index < self.tags.len()).then(|| self.tags.remove(index))
    }

    /// Removes all tags for which this is false. The kind of a tag has to stay.
    pub fn retain_mut(&mut self, keep: impl FnMut(&mut Tag) -> bool) {
        self.tags.retain_mut(keep);
    }

    fn accept(&mut self, kind: TagKind) -> bool {
        match self.elements {
            Elements::Mixed => true,
            Elements::Only(only) => only == kind,
            Elements::Undecided => {
                self.elements = Elements::Only(kind);
                true
            }
        }
    }

    fn read(input: &mut Reader<'_>, limiter: &mut Limiter, level: u32) -> Result<Self, Error> {
        limiter.check_level(level)?;
        limiter.count_bytes(5)?;
        let id = input.i8()?;
        let mut elements = match TagKind::from_id(id) {
            Some(kind) => Elements::Only(kind),
            None if id == 0 => Elements::Undecided,
            None => return Err(Error::UnknownTag(id)),
        };
        let count = input.i32()?;
        limiter.count_bytes(4 * i64::from(count))?;
        let count = usize::try_from(count).map_err(|_| Error::NegativeLength)?;
        // No element is shorter than a byte
        let mut tags = Vec::with_capacity(count.min(input.remaining()).min(1024));
        for _ in 0..count {
            // Java counts the rest of a mixed list one level higher than its beginning
            let below = if elements == Elements::Mixed { level } else { level + 1 };
            let tag = Tag::read_payload(id, input, limiter, below)?;
            tags.push(match unwrap(tag) {
                Ok(inner) => {
                    elements = Elements::Mixed;
                    inner
                }
                Err(tag) => tag,
            });
        }
        Ok(Self { elements, tags })
    }

    fn write(&self, output: &mut Vec<u8>) -> Result<(), Error> {
        output.push(match self.elements {
            _ if self.tags.is_empty() => 0,
            Elements::Mixed => TagKind::Compound as u8,
            Elements::Only(kind) => kind as u8,
            Elements::Undecided => return Err(Error::UndecidedList),
        });
        write_length(self.tags.len(), output)?;
        for tag in &self.tags {
            if self.is_mixed() && tag.kind() != TagKind::Compound {
                // The compound around it: one entry with an empty name
                output.extend([tag.kind() as u8, 0, 0]);
                tag.write_payload(output)?;
                output.push(0);
            } else {
                tag.write_payload(output)?;
            }
        }
        Ok(())
    }
}

/// The tag in a compound that has only one, with an empty name. Otherwise the tag itself as an error.
fn unwrap(tag: Tag) -> Result<Tag, Tag> {
    match tag {
        Tag::Compound(mut compound) if matches!(compound.entries.as_slice(), [(name, _)] if name.is_empty()) => {
            compound.entries.pop().map(|(_, inner)| inner).ok_or(Tag::Compound(compound))
        }
        tag => Err(tag),
    }
}

/// Tags with names, in the order in which they were added.
///
/// Nearly all have fewer than ten entries, so they are searched from the beginning, and a table would only need memory.
#[derive(Debug, Clone, Default)]
pub struct Compound {
    entries: Vec<(Text, Tag)>,
}

// Ported from: ViaNBT/src/main/java/com/viaversion/nbt/tag/CompoundTag.java
impl Compound {
    /// From here on a table of names is made where every name is searched
    const MANY: usize = 32;

    pub fn new() -> Self {
        Self::default()
    }

    /// As [Tag::size] of everything in it
    pub fn size(&self) -> usize {
        self.iter().map(|(name, tag)| 16 + name.as_bytes().len() + tag.size()).sum()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&Text, &Tag)> {
        self.entries.iter().map(|(name, tag)| (name, tag))
    }

    pub fn into_entries(self) -> impl Iterator<Item = (Text, Tag)> {
        self.entries.into_iter()
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = (&Text, &mut Tag)> {
        self.entries.iter_mut().map(|(name, tag)| (&*name, tag))
    }

    pub fn get(&self, name: &str) -> Option<&Tag> {
        self.entries.iter().find(|(it, _)| it == name).map(|(_, tag)| tag)
    }

    pub fn get_mut(&mut self, name: &str) -> Option<&mut Tag> {
        self.entries.iter_mut().find(|(it, _)| it == name).map(|(_, tag)| tag)
    }

    pub fn contains(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    /// A name that is already there keeps its place. Gives back what it had.
    pub fn put(&mut self, name: impl Into<Text>, tag: Tag) -> Option<Tag> {
        let name = name.into();
        match self.entries.iter_mut().find(|(it, _)| *it == name) {
            Some((_, old)) => Some(std::mem::replace(old, tag)),
            None => {
                self.entries.push((name, tag));
                None
            }
        }
    }

    pub fn remove(&mut self, name: &str) -> Option<Tag> {
        let index = self.entries.iter().position(|(it, _)| it == name)?;
        Some(self.entries.remove(index).1)
    }

    /// Removes all entries for which this is false, and keeps the order of the others
    pub fn retain(&mut self, mut keep: impl FnMut(&Text, &Tag) -> bool) {
        self.entries.retain(|(name, tag)| keep(name, tag));
    }

    /// Reads as [Tag::read] does, but only accepts a compound. With `named` it skips the name of old versions.
    pub fn read_root(input: &mut Reader<'_>, limiter: &mut Limiter, named: bool) -> Result<Option<Self>, Error> {
        match input.i8()? {
            0 => Ok(None),
            id if id == TagKind::Compound as i8 => {
                if named {
                    let length = input.u16()?;
                    input.take(usize::from(length))?;
                }
                Self::read(input, limiter, 0).map(Some)
            }
            id => Err(Error::UnknownTag(id)),
        }
    }

    /// Writes the id, an empty name if `named`, and the entries
    pub fn write_root(&self, output: &mut Vec<u8>, named: bool) -> Result<(), Error> {
        output.push(TagKind::Compound as u8);
        if named {
            output.extend([0, 0]);
        }
        self.write(output)
    }

    fn read(input: &mut Reader<'_>, limiter: &mut Limiter, level: u32) -> Result<Self, Error> {
        limiter.check_level(level)?;
        let mut compound = Self::new();
        let mut places = HashMap::new();
        loop {
            limiter.count_bytes(1)?;
            let id = input.i8()?;
            if id == 0 {
                return Ok(compound);
            }
            let name = Text::read_modified(input)?;
            limiter.count_bytes(2 * name.utf16_len() as i64)?;
            let tag = Tag::read_payload(id, input, limiter, level + 1)?;
            compound.put_with(&mut places, name, tag);
        }
    }

    /// As [Compound::put], for one entry after another. Otherwise a compound with 200,000 names would need 20 billion comparisons.
    fn put_with(&mut self, places: &mut HashMap<Text, usize>, name: Text, tag: Tag) {
        let count = self.entries.len();
        if count < Self::MANY {
            self.put(name, tag);
            return;
        }
        if places.is_empty() {
            places.extend(self.entries.iter().enumerate().map(|(place, (name, _))| (name.clone(), place)));
        }
        let place = *places.entry(name.clone()).or_insert(count);
        match self.entries.get_mut(place) {
            Some((_, old)) => *old = tag,
            None => self.entries.push((name, tag)),
        }
    }

    fn write(&self, output: &mut Vec<u8>) -> Result<(), Error> {
        for (name, tag) in &self.entries {
            output.push(tag.kind() as u8);
            name.write_modified(output)?;
            tag.write_payload(output)?;
        }
        output.push(0);
        Ok(())
    }
}

/// As in Java the order doesn't matter
impl PartialEq for Compound {
    fn eq(&self, other: &Self) -> bool {
        if self.len() != other.len() {
            return false;
        }
        if self.len() < Self::MANY {
            return self.entries.iter().all(|(name, tag)| other.entries.iter().any(|(it, value)| it == name && value == tag));
        }
        let others: HashMap<_, _> = other.iter().collect();
        self.iter().all(|(name, tag)| others.get(name) == Some(&tag))
    }
}

impl<N: Into<Text>> FromIterator<(N, Tag)> for Compound {
    fn from_iter<T: IntoIterator<Item = (N, Tag)>>(entries: T) -> Self {
        let mut compound = Self::new();
        let mut places = HashMap::new();
        for (name, tag) in entries {
            compound.put_with(&mut places, name.into(), tag);
        }
        compound
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(data: &[u8]) -> Result<Option<Tag>, Error> {
        Tag::read(&mut Reader::new(data), &mut Limiter::default())
    }

    fn write(tag: &Tag) -> Vec<u8> {
        let mut output = Vec::new();
        tag.write(&mut output).unwrap();
        output
    }

    #[test]
    fn sizes_are_small() {
        assert_eq!(size_of::<Text>(), 16);
        assert_eq!(size_of::<Tag>(), 32);
    }

    #[test]
    fn a_repeated_name_keeps_its_place() {
        for others in [1, 100] {
            let mut data = vec![10];
            let entry = |name: u16, value| [1, 0, 2, 0xC0 | (name >> 6) as u8, 0x80 | (name & 0x3F) as u8, value];
            for name in 0..=others {
                data.extend(entry(0x80 + name, 1));
            }
            data.extend(entry(0x80, 9));
            data.push(0);
            let Some(Tag::Compound(compound)) = read(&data).unwrap() else { panic!() };
            assert_eq!(compound.len(), usize::from(others) + 1);
            assert_eq!(compound.iter().next(), Some((&"\u{80}".into(), &Tag::Byte(9))));
        }
    }

    #[test]
    fn mixed_lists() {
        // [{a: 1b}, {"": 2b}, {"": {b: 3b}}]
        let data = [9, 10, 0, 0, 0, 3, 1, 0, 1, b'a', 1, 0, 1, 0, 0, 2, 0, 10, 0, 0, 1, 0, 1, b'b', 3, 0, 0];
        let tag = read(&data).unwrap().unwrap();
        let list = tag.as_list().unwrap();
        assert!(list.is_mixed());
        assert_eq!(list.tags()[1], Tag::Byte(2));
        // As in Java the last one is a compound of its own now, so it loses the one around it
        assert_eq!(write(&tag), [9, 10, 0, 0, 0, 3, 1, 0, 1, b'a', 1, 0, 1, 0, 0, 2, 0, 1, 0, 1, b'b', 3, 0]);
    }

    #[test]
    fn empty_lists_lose_their_kind() {
        assert_eq!(write(&read(&[9, 8, 0, 0, 0, 0]).unwrap().unwrap()), [9, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn hostile_input() {
        let nested = |depth: usize| {
            let mut data = vec![9];
            data.extend([9, 0, 0, 0, 1].repeat(depth - 1));
            data.extend([0; 5]);
            data
        };
        assert!(read(&nested(512)).is_ok());
        assert_eq!(read(&nested(513)), Err(Error::Limit));
        assert_eq!(read(&[9, 0, 0, 0, 0, 1]), Err(Error::UnknownTag(0)));
        assert_eq!(read(&[9, 1, 0xFF, 0xFF, 0xFF, 0xFF]), Err(Error::NegativeLength));
        assert_eq!(read(&[12, 0x7F, 0xFF, 0xFF, 0xFF]), Err(Error::Limit));
        assert_eq!(read(&[12, 0, 0, 0xFF, 0xFF]), Err(Error::End));
        assert_eq!(read(&[13]), Err(Error::UnknownTag(13)));
        assert_eq!(read(&[]), Err(Error::End));
    }
}
