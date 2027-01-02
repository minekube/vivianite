//! Items with components, as they are since 1.20.5

pub(crate) mod adventure;
pub(crate) mod components;
pub(crate) mod hash;
pub(crate) mod hash_map;
pub(crate) mod hashed;
pub(crate) mod rewrite;
pub(crate) mod shape;

use crate::data::{Mapped, Names};
use crate::types::{CompoundTag, Named, PackedTag, Type, VarInt};
use crate::value::{Stored, boxed};
use crate::{Error, ErrorKind, Input, Value};
use shape::{Copying, Shape};
use std::any::TypeId;
use std::sync::LazyLock;
use vivianite_nbt::{Compound, Limiter};

/// What Java calls a `StructuredDataKey`: a component in the format of some versions. Each is a static and is compared by its
/// address.
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/data/StructuredDataKey.java
pub(crate) struct Component {
    pub(crate) name: &'static str,
    pub(crate) content: Content,
    /// Whether a step can change something in it, which are the `Rewritable` ones
    pub(crate) is_rewritable: bool,
    pub(crate) is_hashable: bool,
}

pub(crate) enum Content {
    Value(&'static Shape),
    Items(Items),
}

/// How the items inside of a component are written
pub(crate) enum Items {
    One(ItemFormat),
    List {
        of: ItemFormat,
        max: usize,
    },
    /// A container. Its empty slots aren't part of the hash.
    Slots {
        of: ItemFormat,
        max: usize,
    },
    /// One for each of these names
    Sides(&'static [&'static str]),
}

/// How one item is written
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ItemFormat {
    /// The amount first, and 0 for no item
    Full,
    /// A boolean says whether it is there. It still can be empty.
    OptionalFull,
    /// [ItemFormat::Full] with the length in front of each component
    LengthPrefixed,
    /// The id first. There is no empty one.
    Template,
    OptionalTemplate,
    /// A price, whose components can't be removed ones
    Cost,
    OptionalCost,
    /// Before 1.20.5: a boolean, the id, the amount in one byte, and a tag instead of components. [`Item::hole`] is the one that isn't there.
    Tagged,
    /// The same before 1.20.2, when tags had a name
    NamedTagged,
    /// The same before 1.13.2, when there was no boolean: the id is two bytes, and a negative one stands for no item
    Numbered,
    /// [`ItemFormat::Numbered`] with two more bytes before the tag: until 1.12.2 the variant of a block or the damage
    WithData,
    /// [`ItemFormat::WithData`] with a packed tag, before 1.8
    // Ported from: ViaRewind/common/src/main/java/com/viaversion/viarewind/api/type/item/ItemType.java
    Packed,
}

/// The components of a version by their ids
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/item/StructuredDataType.java
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/item/StructuredDataTypeBase.java
#[derive(Default)]
pub(crate) struct Components(Vec<Option<&'static Component>>);

impl Components {
    /// A name that is there twice stands for the last one
    pub(crate) fn new(names: &Names, all: &[&'static Component]) -> Self {
        let find = |name| all.iter().rev().copied().find(|it| it.name == name);
        Self((0..names.len()).map(|id| names.get(id as i32).and_then(find)).collect())
    }

    pub(crate) fn get(&self, id: i32) -> Result<&'static Component, Error> {
        let component = usize::try_from(id).ok().and_then(|it| self.0.get(it)).copied().flatten();
        component.ok_or_else(|| ErrorKind::Malformed("the id of a component").into())
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = Option<&'static Component>> {
        self.0.iter().copied()
    }
}

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/StructuredItem.java
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/StructuredItemTemplate.java
#[derive(Debug, Clone, Default)]
pub(crate) struct Item {
    pub(crate) id: i32,
    pub(crate) amount: i32,
    /// Such an item always has an id
    pub(crate) is_template: bool,
    pub(crate) components: Entries,
    /// Until 1.20.3 everything else about it
    pub(crate) tag: Option<Compound>,
    /// The variant of a block or the damage, until 1.12.2
    pub(crate) data: i16,
    pub(crate) read_texts: Option<Box<crate::rewriter::tagged_item::ReadTexts>>,
}

/// The components of an item, in the order in which they came
// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/data/StructuredDataContainer.java
#[derive(Debug, Clone, Default)]
pub(crate) struct Entries(Vec<Entry>, Lookup);

#[derive(Clone)]
pub(crate) struct Entry {
    pub(crate) kind: &'static Component,
    pub(crate) id: i32,
    pub(crate) data: Data,
}

impl std::fmt::Debug for Entry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {} {:?}", self.id, self.kind.name, self.data)
    }
}

/// The value of a component with the id that it has at the moment
pub(crate) struct Valued<V> {
    pub(crate) value: V,
    pub(crate) id: i32,
}

#[derive(Debug, Clone)]
pub(crate) enum Data {
    /// The item doesn't have what it would have without it
    Removed,
    /// There with a value that is `null`, as a text without what belongs in it can leave it. Whoever needs the value fails.
    Null,
    /// As Java writes it
    Bytes(Vec<u8>),
    /// The same as a tag, since somebody has asked for it
    Compound(Compound),
    Items(Vec<Option<Item>>),
    /// A note of one part of a step for another one, never written
    Places(Vec<i32>),
}

/// The ids of components while an item is changed, `StructuredDataContainer.setIdLookup`
#[derive(Clone, Copy, Default)]
pub(crate) struct Lookup {
    pub(crate) components: Option<&'static Mapped>,
    pub(crate) is_after: bool,
}

impl std::fmt::Debug for Lookup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.is_after { "after" } else { "before" })
    }
}

impl Lookup {
    fn id(self, kind: &Component) -> Option<i32> {
        let components = self.components?;
        if self.is_after { components.mapped_id(kind.name) } else { components.id(kind.name) }
    }
}

#[allow(dead_code)] // Steps that aren't generated yet ask for the rest
impl Entries {
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &Entry> {
        self.0.iter()
    }

    pub(crate) fn iter_mut(&mut self) -> impl Iterator<Item = &mut Entry> {
        self.0.iter_mut()
    }

    fn position(&self, kind: &'static Component) -> Option<usize> {
        self.0.iter().position(|it| std::ptr::eq(it.kind, kind))
    }

    pub(crate) fn has(&self, kind: &'static Component) -> bool {
        self.position(kind).is_some()
    }

    /// `hasEmpty`
    pub(crate) fn is_removed(&self, kind: &'static Component) -> bool {
        self.0.iter().any(|it| std::ptr::eq(it.kind, kind) && matches!(it.data, Data::Removed))
    }

    /// `setEmpty`, even if the version has no such component
    pub(crate) fn set_removed(&mut self, kind: &'static Component) {
        self.put(Entry { kind, id: self.1.id(kind).unwrap_or(-1), data: Data::Removed });
    }

    /// `StructuredDataContainer.set` with `null`
    pub(crate) fn put_null(&mut self, kind: &'static Component) {
        self.set(kind, Data::Null, self.1);
    }

    /// The value, if it isn't removed
    pub(crate) fn get(&self, kind: &'static Component) -> Option<&Data> {
        let data = self.0.iter().find(|it| std::ptr::eq(it.kind, kind)).map(|it| &it.data);
        data.filter(|it| !matches!(it, Data::Removed | Data::Null))
    }

    pub(crate) fn get_mut(&mut self, kind: &'static Component) -> Option<&mut Data> {
        let data = self.0.iter_mut().find(|it| std::ptr::eq(it.kind, kind)).map(|it| &mut it.data);
        data.filter(|it| !matches!(it, Data::Removed | Data::Null))
    }

    /// The bytes of a component that nobody has asked for as something else
    pub(crate) fn bytes(&self, kind: &'static Component) -> Option<&[u8]> {
        if let Data::Bytes(bytes) = self.get(kind)? { Some(bytes) } else { None }
    }

    /// The tag of a component, which can be changed in place
    pub(crate) fn compound(&mut self, kind: &'static Component) -> Result<Option<&mut Compound>, Error> {
        let Some(entry) = self.0.iter_mut().find(|it| std::ptr::eq(it.kind, kind)) else { return Ok(None) };
        if let Data::Bytes(bytes) = &entry.data {
            let mut input = Input::new(bytes, Input::CLIENTBOUND_DEPTH);
            let Some(tag) = Compound::read_root(&mut input, &mut Limiter::default(), false)? else { return Ok(None) };
            entry.data = Data::Compound(tag);
        }
        Ok(if let Data::Compound(it) = &mut entry.data { Some(it) } else { None })
    }

    /// The tag of a component, which is empty if there was none
    pub(crate) fn compound_or_new(&mut self, kind: &'static Component) -> Result<&mut Compound, Error> {
        if self.compound(kind)?.is_none() {
            self.put_compound(kind, Compound::new());
        }
        self.compound(kind)?.ok_or(ErrorKind::Malformed("the tag of a component").into())
    }

    /// Replaces a component where it is, or adds it at the end
    pub(crate) fn put(&mut self, entry: Entry) {
        match self.position(entry.kind).and_then(|it| self.0.get_mut(it)) {
            Some(old) => *old = entry,
            None => self.0.push(entry),
        }
    }

    /// Does nothing if the version has no such component
    pub(crate) fn set(&mut self, kind: &'static Component, data: Data, ids: Lookup) {
        if let Some(id) = ids.id(kind) {
            self.put(Entry { kind, id, data });
        }
    }

    pub(crate) fn remove(&mut self, kind: &'static Component) -> Option<Data> {
        self.position(kind).map(|it| self.0.remove(it).data)
    }

    pub(crate) fn retain(&mut self, keep: impl FnMut(&Entry) -> bool) {
        self.0.retain(keep);
    }

    /// `StructuredDataContainer.removeUnmappedData`: the client, or the server, can't read those
    pub(crate) fn remove_unmapped(&mut self) {
        self.0.retain(|it| it.id != -1);
    }

    pub(crate) fn clear(&mut self) {
        self.0.clear();
    }

    pub(crate) fn lookup(&self) -> Lookup {
        self.1
    }

    /// From here on what is added gets these ids
    pub(crate) fn set_lookup(&mut self, ids: Lookup) {
        self.1 = ids;
    }

    /// `StructuredDataContainer.get`: `None` too if it is removed
    pub(crate) fn value<T: Type>(&self, kind: &'static Component, of_type: &'static Named<T>) -> Result<Option<T::Value>, Error> {
        let mut bytes = Vec::new();
        let bytes = match self.get(kind) {
            None => return Ok(None),
            Some(Data::Bytes(it)) => it,
            Some(Data::Compound(it)) => {
                it.write_root(&mut bytes, false)?;
                &bytes
            }
            Some(_) => return Err(ErrorKind::Malformed("a component").into()),
        };
        of_type.read(&mut Input::new(bytes, Input::CLIENTBOUND_DEPTH)).map(Some)
    }

    /// `StructuredDataContainer.getNonEmptyData`
    pub(crate) fn valued<T: Type>(&self, kind: &'static Component, of_type: &'static Named<T>) -> Result<Option<Valued<T::Value>>, Error> {
        let Some(entry) = self.0.iter().find(|it| std::ptr::eq(it.kind, kind)) else { return Ok(None) };
        Ok(self.value(kind, of_type)?.map(|value| Valued { value, id: entry.id }))
    }

    /// `StructuredDataContainer.set`
    pub(crate) fn put_value<T: Type>(
        &mut self,
        kind: &'static Component,
        of_type: &'static Named<T>,
        value: &T::Value,
    ) -> Result<(), Error> {
        let mut bytes = Vec::new();
        of_type.write(&mut bytes, value)?;
        self.set(kind, Data::Bytes(bytes), self.1);
        Ok(())
    }

    /// What an object of Java is after somebody has changed it, if it is still a part of the item
    pub(crate) fn change_value<T: Type>(
        &mut self,
        kind: &'static Component,
        of_type: &'static Named<T>,
        value: &T::Value,
    ) -> Result<(), Error> {
        if let Some(Data::Bytes(bytes)) = self.get_mut(kind) {
            bytes.clear();
            of_type.write(bytes, value)?;
        }
        Ok(())
    }

    /// The tag of a component of an item that nobody needs any more
    pub(crate) fn take_compound(&mut self, kind: &'static Component) -> Result<Option<Compound>, Error> {
        Ok(self.compound(kind)?.map(std::mem::take))
    }

    /// The items in a component
    pub(crate) fn items(&self, kind: &'static Component) -> Option<Vec<Item>> {
        let Data::Items(items) = self.get(kind)? else { return None };
        Some(items.iter().map(|it| it.clone().unwrap_or_else(Item::hole)).collect())
    }

    pub(crate) fn put_items(&mut self, kind: &'static Component, items: Vec<Item>) {
        self.set(kind, Data::Items(items.into_iter().map(|it| (!it.is_hole()).then_some(it)).collect()), self.1);
    }

    pub(crate) fn put_compound(&mut self, kind: &'static Component, value: Compound) {
        self.set(kind, Data::Compound(value), self.1);
    }

    /// `StructuredDataContainer.replaceKey`
    pub(crate) fn replace_key(&mut self, kind: &'static Component, with: &'static Component) -> Result<(), Error> {
        self.replace(kind, with, self.1, Ok)
    }

    /// `StructuredDataContainer.replace`, where the component is gone if there's nothing for its place
    pub(crate) fn replace_value<A: Type, B: Type>(
        &mut self,
        (kind, before): (&'static Component, &'static Named<A>),
        (with, after): (&'static Component, &'static Named<B>),
        change: impl FnOnce(A::Value) -> Result<Option<B::Value>, Error>,
    ) -> Result<(), Error> {
        let Some(old) = self.value(kind, before)? else { return self.replace_key(kind, with) };
        self.remove(kind);
        match change(old)? {
            Some(new) => self.put_value(with, after, &new),
            None => Ok(()),
        }
    }

    /// The same with a component that knows by itself that there's nothing
    pub(crate) fn replace_optional<A: Type, V, B: Type<Value = Option<V>>>(
        &mut self,
        from: (&'static Component, &'static Named<A>),
        to: (&'static Component, &'static Named<B>),
        change: impl FnOnce(A::Value) -> Result<Option<V>, Error>,
    ) -> Result<(), Error> {
        self.replace_value(from, to, |it| Ok(change(it)?.map(Some)))
    }

    /// Takes it away and adds it at the end as another component
    pub(crate) fn replace(
        &mut self,
        kind: &'static Component,
        with: &'static Component,
        ids: Lookup,
        change: impl FnOnce(Data) -> Result<Data, Error>,
    ) -> Result<(), Error> {
        match self.remove(kind) {
            None => {}
            Some(Data::Removed) => self.put(Entry { kind: with, id: ids.id(with).unwrap_or(-1), data: Data::Removed }),
            Some(data) => self.set(with, change(data)?, ids),
        }
        Ok(())
    }
}

impl Entry {
    pub(crate) fn write(&self, output: &mut Vec<u8>, components: &Components) -> Result<(), Error> {
        match (&self.data, &self.kind.content) {
            (Data::Bytes(it), _) => output.extend_from_slice(it),
            (Data::Compound(it), _) => it.write_root(output, false)?,
            (Data::Items(it), Content::Items(items)) => items.write(output, it, components)?,
            _ => return Err(ErrorKind::Malformed("a component").into()),
        }
        Ok(())
    }
}

impl Item {
    /// `new StructuredItemTemplate`
    pub(crate) fn new(id: i32, amount: i32) -> Self {
        Self { id, amount, ..Self::default() }
    }

    pub(crate) fn template(id: i32, amount: i32) -> Self {
        Self { id, amount, is_template: true, ..Self::default() }
    }

    // Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/ItemBase.java
    pub(crate) fn is_empty(&self) -> bool {
        self.id == 0 || self.amount <= 0
    }

    /// A null: how an empty item is until 1.20.3, and what Java can have in a list of items since then, which nobody can write.
    /// It is empty for who asks.
    pub(crate) fn hole() -> Self {
        Self { amount: i32::MIN, ..Self::default() }
    }

    /// The step before may have written [`ItemType`] where this one wants [`OptionalItemType`], or the other way round
    pub(crate) fn convert(value: Value, wanted: TypeId) -> Value {
        if wanted == TypeId::of::<Option<Item>>() && Item::as_ref(&value).is_some() {
            Item::from_value(value).and_then(Item::or_nothing).into_value()
        } else if wanted == TypeId::of::<Item>() && <Option<Item> as Stored>::as_ref(&value).is_some() {
            <Option<Item>>::from_value(value).flatten().unwrap_or_else(Item::hole).into_value()
        } else {
            value
        }
    }

    pub(crate) fn is_hole(&self) -> bool {
        self.id == 0 && self.amount == i32::MIN
    }

    /// As Java has it before 1.20.5
    pub(crate) fn or_nothing(self) -> Option<Self> {
        (!self.is_hole()).then_some(self)
    }

    pub(crate) fn set_id(&mut self, id: i32) -> Result<(), Error> {
        if self.is_template && id <= 0 {
            return Err(ErrorKind::Malformed("an item without a new id").into());
        }
        self.id = id;
        Ok(())
    }

    pub(crate) fn read_entry(input: &mut Input<'_>, components: &Components, has_length: bool) -> Result<Entry, Error> {
        let id = VarInt::get(input)?;
        let kind = components.get(id)?;
        let read = |input: &mut Input<'_>| {
            input.nested(|input| {
                Ok(match &kind.content {
                    Content::Items(items) => Data::Items(items.read(input, components)?),
                    Content::Value(shape) => {
                        let mut bytes = Vec::new();
                        shape.copy(input, &mut bytes, &Copying { components, rewriting: None, texts: None, context: None })?;
                        Data::Bytes(bytes)
                    }
                })
            })
        };
        let data = if has_length {
            let length = VarInt::get_length(input)?;
            // Java doesn't care whether something is left over
            input.part(length, read)?
        } else {
            read(input)?
        };
        Ok(Entry { kind, id, data })
    }

    pub(crate) fn write_entry(entry: &Entry, output: &mut Vec<u8>, components: &Components, has_length: bool) -> Result<(), Error> {
        VarInt::put(output, entry.id);
        if !has_length {
            return entry.write(output, components);
        }
        let mut bytes = Vec::new();
        entry.write(&mut bytes, components)?;
        VarInt::put_length(output, bytes.len())?;
        output.extend_from_slice(&bytes);
        Ok(())
    }
}

/// Reads and writes items of a version
// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/item/ItemType1_20_5.java
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/item/ItemTemplateType26_1.java
// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/item/ItemCostType1_20_5.java
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/item/LengthPrefixedStructuredDataType.java
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/item/ItemType1_20_2.java
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/item/ItemType1_13_2.java
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/item/ItemType1_13.java
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/item/ItemType1_8.java
impl ItemFormat {
    fn is_optional(self) -> bool {
        matches!(self, ItemFormat::OptionalFull | ItemFormat::OptionalTemplate | ItemFormat::OptionalCost)
    }

    fn has_amount_first(self) -> bool {
        matches!(self, ItemFormat::Full | ItemFormat::OptionalFull | ItemFormat::LengthPrefixed)
    }

    /// Its id is two bytes
    fn is_numbered(self) -> bool {
        matches!(self, ItemFormat::Numbered | ItemFormat::WithData | ItemFormat::Packed)
    }

    fn has_data(self) -> bool {
        matches!(self, ItemFormat::WithData | ItemFormat::Packed)
    }

    /// How its tag is written, if it has one
    pub(crate) fn tag(self) -> Option<CompoundTag> {
        match self {
            ItemFormat::Tagged => Some(CompoundTag { is_trusted: false, has_name: false }),
            ItemFormat::NamedTagged | ItemFormat::Numbered | ItemFormat::WithData | ItemFormat::Packed => {
                Some(CompoundTag { is_trusted: false, has_name: true })
            }
            _ => None,
        }
    }

    /// `None` only for the optional ones
    pub(crate) fn read(self, input: &mut Input<'_>, components: &Components) -> Result<Option<Item>, Error> {
        if let Some(tag) = self.tag() {
            let id = if self.is_numbered() {
                Some(i32::from(input.i16()?)).filter(|it| *it >= 0)
            } else {
                (input.i8()? != 0).then(|| VarInt::get(input)).transpose()?
            };
            let Some(id) = id else { return Ok(Some(Item::hole())) };
            let amount = input.i8()?.into();
            let data = if self.has_data() { input.i16()? } else { 0 };
            let tag = if self == ItemFormat::Packed { PackedTag.read(input)? } else { tag.read(input)? };
            return Ok(Some(Item { id, amount, data, tag, ..Item::default() }));
        }
        if self.is_optional() && input.i8()? == 0 {
            return Ok(None);
        }
        let first = VarInt::get(input)?;
        let has_amount_first = self.has_amount_first();
        if has_amount_first && first <= 0 {
            return Ok(Some(Item::default()));
        }
        let second = VarInt::get(input)?;
        let (id, amount) = if has_amount_first { (second, first) } else { (first, second) };
        let (count, removed) = if matches!(self, ItemFormat::Cost | ItemFormat::OptionalCost) {
            (VarInt::get_length(input)?, 0)
        } else {
            // Java makes a map for both together, and does nothing for a negative number
            let (count, removed) = (VarInt::get(input)?, VarInt::get(input)?);
            if count.wrapping_add(removed) < 0 {
                return Err(ErrorKind::Malformed("a length").into());
            }
            (usize::try_from(count).unwrap_or(0), usize::try_from(removed).unwrap_or(0))
        };
        let mut entries = Entries::default();
        for _ in 0..count {
            entries.put(Item::read_entry(input, components, self == ItemFormat::LengthPrefixed)?);
        }
        for _ in 0..removed {
            let id = VarInt::get(input)?;
            entries.put(Entry { kind: components.get(id)?, id, data: Data::Removed });
        }
        let is_template = matches!(self, ItemFormat::Template | ItemFormat::OptionalTemplate);
        Ok(Some(Item { id, amount, is_template, components: entries, ..Item::default() }))
    }

    pub(crate) fn write(self, output: &mut Vec<u8>, item: Option<&Item>, components: &Components) -> Result<(), Error> {
        if let Some(tag) = self.tag() {
            let item = item.filter(|it| !it.is_hole());
            if self.is_numbered() {
                output.extend_from_slice(&item.map_or(-1, |it| it.id as i16).to_be_bytes());
            } else {
                output.push(item.is_some().into());
            }
            if let Some(item) = item {
                if !self.is_numbered() {
                    VarInt::put(output, item.id);
                }
                output.push(item.amount as u8);
                if self.has_data() {
                    output.extend_from_slice(&item.data.to_be_bytes());
                }
                if self == ItemFormat::Packed {
                    PackedTag.write(output, &item.tag)?;
                } else {
                    tag.write(output, &item.tag)?;
                }
            }
            return Ok(());
        }
        let is_optional = self.is_optional();
        if is_optional {
            output.push(item.is_some().into());
        }
        let Some(item) = item else {
            return if is_optional { Ok(()) } else { Err(ErrorKind::Malformed("an item that is not there").into()) };
        };
        if self.has_amount_first() {
            if item.is_empty() {
                output.push(0);
                return Ok(());
            }
            VarInt::put(output, item.amount);
            VarInt::put(output, item.id);
        } else {
            VarInt::put(output, item.id);
            VarInt::put(output, item.amount);
        }
        let is_removed = |it: &&Entry| matches!(it.data, Data::Removed);
        let removed = item.components.iter().filter(is_removed).count();
        VarInt::put_length(output, item.components.0.len() - removed)?;
        let is_cost = matches!(self, ItemFormat::Cost | ItemFormat::OptionalCost);
        if !is_cost {
            VarInt::put_length(output, removed)?;
        }
        for entry in item.components.iter().filter(|it| !is_removed(it)) {
            Item::write_entry(entry, output, components, self == ItemFormat::LengthPrefixed)?;
        }
        if !is_cost {
            item.components.iter().filter(is_removed).for_each(|it| VarInt::put(output, it.id));
        }
        Ok(())
    }
}

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/ContainterContents.java
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/PotDecorations26_3.java
impl Items {
    fn format(&self) -> ItemFormat {
        match self {
            Items::One(of) | Items::List { of, .. } | Items::Slots { of, .. } => *of,
            Items::Sides(_) => ItemFormat::OptionalTemplate,
        }
    }

    fn has_templates(&self) -> bool {
        matches!(self.format(), ItemFormat::Template | ItemFormat::OptionalTemplate)
    }

    pub(crate) fn read(&self, input: &mut Input<'_>, components: &Components) -> Result<Vec<Option<Item>>, Error> {
        let length = match self {
            Items::One(_) => 1,
            Items::Sides(names) => names.len(),
            Items::List { max, .. } | Items::Slots { max, .. } => shape::read_length(input, *max)?,
        };
        (0..length).map(|_| self.format().read(input, components)).collect()
    }

    pub(crate) fn write(&self, output: &mut Vec<u8>, items: &[Option<Item>], components: &Components) -> Result<(), Error> {
        if matches!(self, Items::List { .. } | Items::Slots { .. }) {
            VarInt::put_length(output, items.len())?;
        }
        items.iter().try_for_each(|it| self.format().write(output, it.as_ref(), components))
    }
}

boxed!(Item, Vec<Item>, Option<Item>);

/// The components of a version, made when it is needed for the first time
pub(crate) type LazyComponents = LazyLock<Components>;

/// An item that is always there, although it may be empty
#[derive(Clone, Copy)]
pub(crate) struct ItemType(pub(crate) ItemFormat, pub(crate) &'static LazyComponents);

impl Type for ItemType {
    type Value = Item;

    fn read(&self, input: &mut Input<'_>) -> Result<Item, Error> {
        self.0.read(input, self.1)?.ok_or_else(|| ErrorKind::Malformed("an item that is not there").into())
    }

    fn write(&self, output: &mut Vec<u8>, value: &Item) -> Result<(), Error> {
        self.0.write(output, Some(value), self.1)
    }
}

/// Something that is also a part of components
#[derive(Clone, Copy)]
pub(crate) struct ShapeType(pub(crate) &'static Shape, pub(crate) &'static LazyComponents);

impl Type for ShapeType {
    type Value = Vec<u8>;

    fn read(&self, input: &mut Input<'_>) -> Result<Vec<u8>, Error> {
        let mut bytes = Vec::new();
        input
            .nested(|input| self.0.copy(input, &mut bytes, &Copying { components: self.1, rewriting: None, texts: None, context: None }))?;
        Ok(bytes)
    }

    fn write(&self, output: &mut Vec<u8>, value: &Vec<u8>) -> Result<(), Error> {
        output.extend_from_slice(value);
        Ok(())
    }
}

/// An item of one of the optional formats
#[derive(Clone, Copy)]
pub(crate) struct OptionalItemType(pub(crate) ItemFormat, pub(crate) &'static LazyComponents);

impl Type for OptionalItemType {
    type Value = Option<Item>;

    /// Before 1.20.5 Java has one type for both
    fn base(&self) -> TypeId {
        if self.0.tag().is_some() { TypeId::of::<ItemType>() } else { TypeId::of::<Self>() }
    }

    fn read(&self, input: &mut Input<'_>) -> Result<Option<Item>, Error> {
        let item = self.0.read(input, self.1)?;
        Ok(if self.0.tag().is_some() { item.and_then(Item::or_nothing) } else { item })
    }

    fn write(&self, output: &mut Vec<u8>, value: &Option<Item>) -> Result<(), Error> {
        self.0.write(output, value.as_ref(), self.1)
    }
}
