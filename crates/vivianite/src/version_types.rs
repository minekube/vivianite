//! How the values are written that change from version to version

use crate::chunk::ChunkFormat;
use crate::entity_data::EntityDataType;
use crate::item::{Component, Components, Item, ItemFormat, ItemType, LazyComponents, OptionalItemType};
use crate::particle::{LazyReaders, ParticleType};
use crate::types::{Array, Named, PackedTag, Type};
use crate::{Error, ErrorKind, Input};
use std::sync::LazyLock;

pub(crate) use crate::generated::versions::*;

// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/version/Types1_20_5.java
// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/version/Types26_1.java
#[allow(dead_code)] // Steps that aren't generated yet ask for the rest
pub(crate) struct VersionTypes {
    pub(crate) components: &'static LazyComponents,
    /// Those that Java has for each version anew. A step takes them away and adds them at the end.
    pub(crate) keys: &'static [&'static Component],
    pub(crate) item: Named<ItemType>,
    pub(crate) items: Named<Array<ItemType>>,
    pub(crate) length_prefixed: Named<ItemType>,
    /// The same as `item` before 26.1
    pub(crate) template: Named<ItemType>,
    pub(crate) templates: Named<Array<ItemType>>,
    /// Only since 26.1. Until then an item can be empty itself.
    pub(crate) optional_template: Named<OptionalItemType>,
    /// Only in 1.21
    pub(crate) optional_item: Named<OptionalItemType>,
    pub(crate) cost: Named<ItemType>,
    pub(crate) optional_cost: Named<OptionalItemType>,
    pub(crate) particle: Named<ParticleType>,
    pub(crate) particles: Named<Array<ParticleType>>,
    pub(crate) entity_data: Named<EntityDataType>,
    pub(crate) chunk: ChunkFormat,
}

impl std::fmt::Debug for VersionTypes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("VersionTypes")
    }
}

static NO_COMPONENTS: LazyComponents = LazyLock::new(Components::default);

impl VersionTypes {
    /// A version whose items have a tag, up to 1.20.3. Those of particles can have the format of an older one.
    pub(crate) const fn tagged(
        version: &'static Self,
        item: ItemFormat,
        of_particles: ItemFormat,
        particles: &'static LazyReaders,
        entity_data: &'static [crate::entity_data::Kind],
        chunk: ChunkFormat,
    ) -> Self {
        Self::of(version, [item, of_particles], &NO_COMPONENTS, &[], particles, entity_data, chunk)
    }

    /// Data of entities had another form then
    pub(crate) const fn before_1_9(mut self) -> Self {
        self.entity_data.inner_mut().is_in_one_byte = true;
        self
    }

    /// A list of them couldn't be empty
    pub(crate) const fn before_1_8(mut self) -> Self {
        self.entity_data.inner_mut().is_never_empty = true;
        self.before_1_9()
    }

    pub(crate) const fn new(
        version: &'static Self,
        template: ItemFormat,
        components: &'static LazyComponents,
        keys: &'static [&'static Component],
        particles: &'static LazyReaders,
        entity_data: &'static [crate::entity_data::Kind],
        chunk: ChunkFormat,
    ) -> Self {
        Self::of(version, [ItemFormat::Full, template], components, keys, particles, entity_data, chunk)
    }

    /// With the formats of an item and of one in a particle
    const fn of(
        version: &'static Self,
        [item, template]: [ItemFormat; 2],
        components: &'static LazyComponents,
        keys: &'static [&'static Component],
        particles: &'static LazyReaders,
        entity_data: &'static [crate::entity_data::Kind],
        chunk: ChunkFormat,
    ) -> Self {
        let item = ItemType(item, components);
        let template = ItemType(template, components);
        let particle = ParticleType { item: template, readers: particles };
        Self {
            components,
            keys,
            item: Named::new("item", item),
            items: Named::new("items", Array(item)),
            length_prefixed: Named::new("item with lengths", ItemType(ItemFormat::LengthPrefixed, components)),
            template: Named::new("item template", template),
            templates: Named::new("item templates", Array(template)),
            optional_template: Named::new("optional item template", OptionalItemType(ItemFormat::OptionalTemplate, components)),
            optional_item: Named::new("optional item", OptionalItemType(ItemFormat::OptionalFull, components)),
            cost: Named::new("price", ItemType(ItemFormat::Cost, components)),
            optional_cost: Named::new("optional price", OptionalItemType(ItemFormat::OptionalCost, components)),
            particle: Named::new("particle", particle),
            particles: Named::new("particles", Array(particle)),
            entity_data: Named::new(
                "data of an entity",
                EntityDataType { item, particle, kinds: entity_data, version, is_in_one_byte: false, is_never_empty: false },
            ),
            chunk,
        }
    }
}

/// What the argument of a particle can have in newer versions, too
pub(crate) static ITEM1_13_2: Named<ItemType> = Named::new("ITEM1_13_2", ItemType(ItemFormat::NamedTagged, &NO_COMPONENTS));

pub(crate) static ITEM1_13: Named<ItemType> = Named::new("ITEM1_13", ItemType(ItemFormat::Numbered, &NO_COMPONENTS));

pub(crate) static OPTIONAL_ITEM1_8: Named<OptionalItemType> = Named::new("ITEM1_8", OptionalItemType(ItemFormat::WithData, &NO_COMPONENTS));

/// One of both
pub(crate) fn old_item(format: ItemFormat) -> &'static Named<ItemType> {
    if format == ItemFormat::Numbered { &ITEM1_13 } else { &ITEM1_13_2 }
}

/// Where Java can tell that it isn't there
pub(crate) static OPTIONAL_ITEM1_13_2: Named<OptionalItemType> =
    Named::new("ITEM1_13_2", OptionalItemType(ItemFormat::NamedTagged, &NO_COMPONENTS));
pub(crate) static OPTIONAL_ITEM1_13: Named<OptionalItemType> =
    Named::new("ITEM1_13", OptionalItemType(ItemFormat::Numbered, &NO_COMPONENTS));
pub(crate) static OPTIONAL_ITEM1_20_2: Named<OptionalItemType> =
    Named::new("ITEM1_20_2", OptionalItemType(ItemFormat::Tagged, &NO_COMPONENTS));

/// Items with their number in two bytes, as in a container until 1.17
pub(crate) static ITEM1_13_2_SHORT_ARRAY: Named<ShortItems> =
    Named::new("ITEM1_13_2_SHORT_ARRAY", ShortItems(ItemType(ItemFormat::NamedTagged, &NO_COMPONENTS)));
pub(crate) static ITEM1_13_SHORT_ARRAY: Named<ShortItems> =
    Named::new("ITEM1_13_SHORT_ARRAY", ShortItems(ItemType(ItemFormat::Numbered, &NO_COMPONENTS)));

pub(crate) static ITEM1_8_SHORT_ARRAY: Named<ShortItems> =
    Named::new("ITEM1_8_SHORT_ARRAY", ShortItems(ItemType(ItemFormat::WithData, &NO_COMPONENTS)));

/// What `RewindTypes` has for clients before 1.8
pub(crate) static COMPRESSED_NBT: Named<PackedTag> = Named::new("COMPRESSED_NBT", PackedTag);
pub(crate) static COMPRESSED_NBT_ITEM: Named<OptionalItemType> =
    Named::new("COMPRESSED_NBT_ITEM", OptionalItemType(ItemFormat::Packed, &NO_COMPONENTS));
pub(crate) static COMPRESSED_NBT_ITEM_ARRAY: Named<ShortItems> =
    Named::new("COMPRESSED_NBT_ITEM_ARRAY", ShortItems(ItemType(ItemFormat::Packed, &NO_COMPONENTS)));

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/item/ItemShortArrayType.java
// Ported from: ViaRewind/common/src/main/java/com/viaversion/viarewind/api/type/item/ItemArrayType.java
pub(crate) struct ShortItems(ItemType);

impl Type for ShortItems {
    type Value = Vec<Item>;

    fn read(&self, input: &mut Input<'_>) -> Result<Vec<Item>, Error> {
        let length = usize::try_from(input.i16()?).map_err(|_| ErrorKind::Malformed("the number of items"))?;
        (0..length).map(|_| self.0.read(input)).collect()
    }

    fn write(&self, output: &mut Vec<u8>, value: &Vec<Item>) -> Result<(), Error> {
        output.extend_from_slice(&(value.len() as i16).to_be_bytes());
        value.iter().try_for_each(|it| self.0.write(output, it))
    }
}
