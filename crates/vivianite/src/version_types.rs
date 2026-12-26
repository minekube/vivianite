//! How the values are written that change from version to version

use crate::chunk::{CHUNK_26_1, CHUNK_26_4, ChunkFormat};
use crate::data::tables;
use crate::entity_data::{DATA_26_3, EntityDataType};
use crate::item::components::{KEYS_26_3, V26_3, V26_4};
use crate::item::{Component, ItemFormat, ItemType, LazyComponents, OptionalItemType};
use crate::particle::{LazyReaders, PARTICLES_26_2, PARTICLES_26_4, ParticleType, readers};
use crate::types::{Array, Named};
use std::sync::LazyLock;

// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/version/Types1_20_5.java
// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/version/Types26_1.java
pub(crate) struct VersionTypes {
    pub(crate) components: &'static LazyComponents,
    /// Those that Java has for each version anew. A step takes them away and adds them at the end.
    pub(crate) keys: &'static [&'static Component],
    pub(crate) item: Named<ItemType>,
    pub(crate) items: Named<Array<ItemType>>,
    pub(crate) length_prefixed: Named<ItemType>,
    pub(crate) template: Named<ItemType>,
    pub(crate) cost: Named<ItemType>,
    pub(crate) optional_cost: Named<OptionalItemType>,
    pub(crate) particle: Named<ParticleType>,
    pub(crate) entity_data: Named<EntityDataType>,
    pub(crate) chunk: ChunkFormat,
}

impl VersionTypes {
    const fn new(
        components: &'static LazyComponents,
        keys: &'static [&'static Component],
        particles: &'static LazyReaders,
        entity_data: &'static [crate::entity_data::Kind],
        chunk: ChunkFormat,
    ) -> Self {
        let item = ItemType(ItemFormat::Full, components);
        let particle = ParticleType { item: ItemType(ItemFormat::Template, components), readers: particles };
        Self {
            components,
            keys,
            item: Named::new("item", item),
            items: Named::new("items", Array(item)),
            length_prefixed: Named::new("item with lengths", ItemType(ItemFormat::LengthPrefixed, components)),
            template: Named::new("item template", ItemType(ItemFormat::Template, components)),
            cost: Named::new("price", ItemType(ItemFormat::Cost, components)),
            optional_cost: Named::new("optional price", OptionalItemType(ItemFormat::OptionalCost, components)),
            particle: Named::new("particle", particle),
            entity_data: Named::new("data of an entity", EntityDataType { item, particle, kinds: entity_data }),
            chunk,
        }
    }
}

static READERS_26_3: LazyReaders = LazyLock::new(|| readers(&tables::PARTICLES_26_3, &[PARTICLES_26_2]));
static READERS_26_4: LazyReaders = LazyLock::new(|| readers(&tables::PARTICLES_26_4, &[PARTICLES_26_2, PARTICLES_26_4]));

pub(crate) static TYPES_26_3: VersionTypes = VersionTypes::new(&V26_3, KEYS_26_3, &READERS_26_3, DATA_26_3, CHUNK_26_1);
pub(crate) static TYPES_26_4: VersionTypes = VersionTypes::new(&V26_4, KEYS_26_3, &READERS_26_4, DATA_26_3, CHUNK_26_4);
