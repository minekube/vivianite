//! The mappings between versions, as tables that are read where they are

pub mod connections;
pub mod tables;

/// What stands for no id in a table
const NONE: u16 = u16::MAX;

fn u16_at(bytes: &[u8], index: usize) -> Option<u16> {
    bytes.get(index * 2..)?.first_chunk().map(|it| u16::from_le_bytes(*it))
}

fn u32_at(bytes: &[u8], index: usize) -> Option<u32> {
    bytes.get(index * 4..)?.first_chunk().map(|it| u32::from_le_bytes(*it))
}

/// The number of entries at the beginning for which `is_before` is true
fn partition(length: usize, is_before: impl Fn(usize) -> bool) -> usize {
    let (mut low, mut high) = (0, length);
    while low < high {
        let middle = low + (high - low) / 2;
        if is_before(middle) { low = middle + 1 } else { high = middle }
    }
    low
}

/// Which id something has after a step
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/data/Mappings.java
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/data/IdentityMappings.java
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/data/IntArrayMappings.java
#[derive(Debug)]
pub struct IdMap {
    pub size: u32,
    pub mapped_size: u32,
    pub kind: Kind,
}

/// The smallest of these is taken for each mapping
#[derive(Debug)]
pub enum Kind {
    Identity,
    /// `u16` pairs: the first id of a run and its new id, the others follow it. A run without new ids has [NONE].
    Runs(&'static [u8]),
    /// The new id of each id as `u16`
    Direct(&'static [u8]),
    /// `u32` pairs of an id and its new id
    Sparse(&'static [u8]),
}

impl IdMap {
    /// `getNewId`, `None` is -1 in Java
    pub fn get(&self, id: i32) -> Option<i32> {
        let id = u32::try_from(id).ok().filter(|&it| it < self.size)?;
        let new = match self.kind {
            Kind::Identity => (id < self.mapped_size).then_some(id)?,
            Kind::Runs(runs) => {
                let index = partition(runs.len() / 4, |it| u16_at(runs, it * 2).is_some_and(|start| u32::from(start) <= id));
                let run = index.checked_sub(1)?;
                let start = u16_at(runs, run * 2)?;
                let new = u16_at(runs, run * 2 + 1).filter(|&it| it != NONE)?;
                u32::from(new) + (id - u32::from(start))
            }
            Kind::Direct(ids) => u16_at(ids, id as usize).filter(|&it| it != NONE)?.into(),
            Kind::Sparse(pairs) => {
                let index = partition(pairs.len() / 8, |it| u32_at(pairs, it * 2).is_some_and(|key| key < id));
                u32_at(pairs, index * 2).filter(|&key| key == id)?;
                u32_at(pairs, index * 2 + 1)?
            }
        };
        i32::try_from(new).ok()
    }

    pub fn is_identity(&self) -> bool {
        matches!(self.kind, Kind::Identity)
    }
}

/// A registry in a step
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/data/BiMappings.java
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/data/BiMappingsBase.java
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/api/data/ItemMappings.java
#[derive(Debug)]
pub struct Mapped {
    pub ids: IdMap,
    /// The way back, if Java asks for it anywhere
    pub back: Option<IdMap>,
    /// Before and after the step. Only full mappings have names.
    pub names: Option<(&'static Names, &'static Names)>,
    pub same_names: bool,
}

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/data/FullMappings.java
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/data/FullMappingsBase.java
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/data/FullIdentityMappings.java
impl Mapped {
    /// `isFullIdentity`: neither ids nor names change
    pub fn is_full_identity(&self) -> bool {
        self.ids.is_identity() && (self.names.is_none() || self.same_names)
    }

    /// The id before the step
    pub fn id(&self, name: &str) -> Option<i32> {
        self.names?.0.id(name)
    }

    pub fn mapped_id(&self, name: &str) -> Option<i32> {
        self.names?.1.id(name)
    }

    pub fn name(&self, id: i32) -> Option<&'static str> {
        self.names?.0.get(id)
    }

    pub fn mapped_name(&self, mapped_id: i32) -> Option<&'static str> {
        self.names?.1.get(mapped_id)
    }

    /// `mappedIdentifier(String)`: the name after the step of what has this name before it
    pub fn new_name(&self, name: &str) -> Option<&'static str> {
        self.mapped_name(self.ids.get(self.id(name)?)?)
    }

    /// `identifier(String)`, the other way round
    pub fn old_name(&self, mapped_name: &str) -> Option<&'static str> {
        self.name(self.back.as_ref()?.get(self.mapped_id(mapped_name)?)?)
    }
}

/// Texts one after another
#[derive(Debug)]
pub struct Texts {
    pub text: &'static [u8],
    /// `u32`
    pub ends: &'static [u8],
}

impl Texts {
    pub fn len(&self) -> usize {
        self.ends.len() / 4
    }

    pub fn is_empty(&self) -> bool {
        self.ends.is_empty()
    }

    fn bytes(&self, index: usize) -> Option<&'static [u8]> {
        let end = u32_at(self.ends, index)?;
        let start = if index == 0 { 0 } else { u32_at(self.ends, index - 1)? };
        self.text.get(start as usize..end as usize)
    }

    pub fn get(&self, index: usize) -> Option<&'static str> {
        std::str::from_utf8(self.bytes(index)?).ok()
    }

    /// Where a text is, if they are sorted
    pub fn find(&self, text: &str) -> Option<usize> {
        let index = partition(self.len(), |it| self.bytes(it).is_some_and(|it| it < text.as_bytes()));
        (self.bytes(index)? == text.as_bytes()).then_some(index)
    }

    pub fn iter(&self) -> impl Iterator<Item = &'static str> {
        (0..self.len()).filter_map(|it| self.get(it))
    }
}

/// The names of a registry in one version
#[derive(Debug)]
pub struct Names {
    /// Those of all versions, sorted
    pub all: &'static Texts,
    /// Where the name of each id is in `all`, as `u16`
    pub ids: &'static [u8],
    /// The ids in the order of their names
    pub sorted: &'static [u8],
}

impl Names {
    pub fn len(&self) -> usize {
        self.ids.len() / 2
    }

    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    /// Without the namespace, if it is the one of Minecraft
    pub fn get(&self, id: i32) -> Option<&'static str> {
        self.all.get(u16_at(self.ids, usize::try_from(id).ok()?)?.into())
    }

    pub fn id(&self, name: &str) -> Option<i32> {
        let place = self.all.find(crate::key::strip_minecraft_namespace(name))?;
        let place_of = |index| u16_at(self.ids, u16_at(self.sorted, index)?.into()).map(usize::from);
        // The last one of equal names, as in a map that is filled from the first to the last
        let after = partition(self.sorted.len() / 2, |it| place_of(it).is_some_and(|it| it <= place));
        let index = after.checked_sub(1).filter(|&it| place_of(it) == Some(place))?;
        u16_at(self.sorted, index).map(i32::from)
    }
}

/// Sorted ids as `u16`
#[derive(Debug, Clone, Copy)]
pub struct IdSet(pub &'static [u8]);

impl IdSet {
    pub fn position(&self, id: i32) -> Option<usize> {
        let id = u16::try_from(id).ok()?;
        let index = partition(self.0.len() / 2, |it| u16_at(self.0, it).is_some_and(|it| it < id));
        (u16_at(self.0, index)? == id).then_some(index)
    }

    pub fn contains(&self, id: i32) -> bool {
        self.position(id).is_some()
    }

    pub fn iter(&self) -> impl Iterator<Item = i32> {
        (0..self.0.len() / 2).filter_map(|it| u16_at(self.0, it).map(i32::from))
    }
}

/// Texts by texts
#[derive(Debug)]
pub struct TextMap(pub Texts);

impl TextMap {
    pub fn get(&self, key: &str) -> Option<&'static str> {
        let texts = &self.0;
        let index = partition(texts.len() / 2, |it| texts.bytes(it * 2).is_some_and(|it| it < key.as_bytes()));
        (texts.bytes(index * 2)? == key.as_bytes()).then(|| texts.get(index * 2 + 1))?
    }
}

/// The texts of 1.12 in English
#[derive(Debug)]
pub struct Language(pub Texts);

impl Language {
    fn index(&self, key: &str) -> Option<usize> {
        let index = partition(self.0.len() / 3, |it| self.0.bytes(it * 3).is_some_and(|it| it < key.as_bytes()));
        (self.0.bytes(index * 3)? == key.as_bytes()).then_some(index * 3)
    }

    /// `getMojangTranslation`
    pub fn text(&self, key: &str) -> Option<&'static str> {
        self.0.get(self.index(key)? + 1)
    }

    /// What it is called since 1.13, or the text itself if the client doesn't have it anymore
    pub fn new_name<'a>(&self, key: &'a str) -> Option<&'a str> {
        let index = self.index(key)?;
        match self.0.get(index + 2)? {
            "=" => Some(key),
            "" => self.0.get(index + 1),
            new => Some(new),
        }
    }
}

/// The ids of a few names
#[derive(Debug)]
pub struct IdsByName {
    /// Sorted
    pub names: Texts,
    /// `u16`
    pub ids: &'static [u8],
}

impl IdsByName {
    pub fn get(&self, name: &str) -> Option<i32> {
        let index = partition(self.names.len(), |it| self.names.bytes(it).is_some_and(|it| it < name.as_bytes()));
        (self.names.bytes(index)? == name.as_bytes()).then(|| u16_at(self.ids, index).map(i32::from))?
    }
}

/// Tags that are new in a version, with the ids after the step
#[derive(Debug)]
pub struct TagTable {
    pub names: Texts,
    pub ends: &'static [u8],
    pub ids: &'static [u8],
}

impl TagTable {
    pub fn iter(&self) -> impl Iterator<Item = (&'static str, impl Iterator<Item = i32>)> {
        self.names.iter().enumerate().map(|(index, name)| {
            let end = |it| u16_at(self.ends, it).map_or(0, usize::from);
            let start = index.checked_sub(1).map_or(0, end);
            (name, (start..end(index)).filter_map(|it| u16_at(self.ids, it).map(i32::from)))
        })
    }
}

#[derive(Debug)]
pub struct Tags {
    pub items: Option<TagTable>,
    pub blocks: Option<TagTable>,
    pub entities: Option<TagTable>,
    pub fluids: Option<TagTable>,
    pub enchantments: Option<TagTable>,
}

/// A kind of entity in one version, or a family of them
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntityType(u16);

impl EntityType {
    pub(crate) const fn index(self) -> u16 {
        self.0
    }

    pub(crate) const fn from_index(index: u16) -> Self {
        Self(index)
    }
}

/// The enums `EntityTypes1_8` to `EntityTypes26_4` of Java
// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/util/EntityTypeUtil.java
#[derive(Debug)]
pub struct EntityTypes {
    /// As the constants are called in Java
    pub names: Texts,
    pub parents: &'static [u8],
    pub by_id: &'static [u8],
    /// Whether the ids are those of a registry, as since 1.14
    pub has_registry: bool,
}

impl EntityTypes {
    /// For steps that have no entities of their own
    pub const NONE: Self = Self { names: Texts { text: &[], ends: &[] }, parents: &[], by_id: &[], has_registry: false };

    /// The same as [Self::named] while this is compiled
    // Nothing outside of an array gets past a compiler
    #[allow(clippy::indexing_slicing)]
    pub const fn constant(&self, name: &str) -> Option<EntityType> {
        let (text, ends, name) = (self.names.text, self.names.ends, name.as_bytes());
        let (mut index, mut start) = (0, 0);
        while index * 4 < ends.len() {
            let at = index * 4;
            let end = u32::from_le_bytes([ends[at], ends[at + 1], ends[at + 2], ends[at + 3]]) as usize;
            let mut same = 0;
            if end - start == name.len() {
                while same < name.len() && text[start + same] == name[same] {
                    same += 1;
                }
                if same == name.len() {
                    return Some(EntityType(index as u16));
                }
            }
            (index, start) = (index + 1, end);
        }
        None
    }

    pub fn named(&self, name: &str) -> Option<EntityType> {
        self.names.iter().position(|it| it == name).and_then(|it| u16::try_from(it).ok()).map(EntityType)
    }

    /// Java takes a pig for what it doesn't know, before 1.14 nothing
    pub fn by_id(&self, id: i32) -> Option<EntityType> {
        let known = usize::try_from(id).ok().and_then(|it| u16_at(self.by_id, it)).filter(|&it| it != NONE).map(EntityType);
        known.or_else(|| self.named("PIG").filter(|_| self.has_registry))
    }

    /// The id of an entity, or -1 of a family
    pub fn id(&self, of: EntityType) -> i32 {
        (0..self.by_id.len() / 2).find(|&it| u16_at(self.by_id, it) == Some(of.0)).and_then(|it| i32::try_from(it).ok()).unwrap_or(-1)
    }

    pub fn is_or_has_parent(&self, mut of: EntityType, parent: EntityType) -> bool {
        // A family has far fewer generations
        for _ in 0..16 {
            if of == parent {
                return true;
            }
            match self.parent(of) {
                Some(next) => of = next,
                None => return false,
            }
        }
        false
    }

    fn parent(&self, of: EntityType) -> Option<EntityType> {
        u16_at(self.parents, of.0.into()).filter(|&it| it != NONE).map(EntityType)
    }

    fn name(&self, of: EntityType) -> Option<&str> {
        self.names.get(of.0.into())
    }
}

/// What isn't a mob, as it was known before 1.14
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ObjectType {
    id: u16,
    data: u16,
    kind: u16,
}

impl ObjectType {
    pub const fn id(self) -> i32 {
        self.id as i32
    }

    pub fn data(self) -> i32 {
        self.data.into()
    }

    pub fn kind(self) -> EntityType {
        EntityType(self.kind)
    }
}

/// The enums `ObjectType` inside of `EntityTypes1_8` to `EntityTypes1_13` of Java
#[derive(Debug)]
pub struct ObjectTypes {
    /// As the constants are called in Java
    pub names: Texts,
    /// The id, the data and the kind of entity of each, `u16`
    pub all: &'static [u8],
}

impl ObjectTypes {
    /// For macros, while this is compiled
    // Nothing outside of an array gets past a compiler
    #[allow(clippy::indexing_slicing)]
    pub const fn constant(&self, name: &str) -> Option<ObjectType> {
        let names = EntityTypes { names: Texts { text: self.names.text, ends: self.names.ends }, ..EntityTypes::NONE };
        let Some(EntityType(index)) = names.constant(name) else { return None };
        let (at, all) = (index as usize * 6, self.all);
        Some(ObjectType {
            id: u16::from_le_bytes([all[at], all[at + 1]]),
            data: u16::from_le_bytes([all[at + 2], all[at + 3]]),
            kind: u16::from_le_bytes([all[at + 4], all[at + 5]]),
        })
    }

    pub fn iter(&self) -> impl Iterator<Item = ObjectType> {
        (0..self.all.len() / 6).filter_map(|it| {
            Some(ObjectType { id: u16_at(self.all, it * 3)?, data: u16_at(self.all, it * 3 + 1)?, kind: u16_at(self.all, it * 3 + 2)? })
        })
    }

    /// The one with these data, or else the one without any
    pub fn by_id(&self, id: i32, data: i32) -> Option<ObjectType> {
        let with = |data: i32| self.iter().find(|it| it.id() == id && it.data() == data);
        with(data).or_else(|| with(0))
    }
}

/// What stands for a block or an item that a client before 1.12.2 doesn't know
#[derive(Debug)]
pub struct LegacyItem {
    /// The id in the upper half and the data in the lower one, which are 0xFFFF for all
    pub key: u32,
    pub id: i32,
    /// Or -1 to keep it
    pub data: i16,
    pub name: Option<&'static str>,
}

/// Both sorted by their keys
#[derive(Debug)]
pub struct LegacyItems {
    pub items: &'static [LegacyItem],
    pub blocks: &'static [LegacyItem],
}

impl LegacyItems {
    /// The one with these data, or else the one for all
    pub fn get(all: &'static [LegacyItem], id: i32, data: i32) -> Option<&'static LegacyItem> {
        // `compress`: what is too large is cut off
        let with = |data: i32| {
            let key = (id << 16 | data & 0xFFFF) as u32;
            all.binary_search_by_key(&key, |it| it.key).ok().and_then(|it| all.get(it))
        };
        with(data).or_else(|| with(-1))
    }
}

/// What one thing of the data of an entity was in 1.8, and what it is in 1.9, or the same for 1.7 and 1.8
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_8to1_9/data/EntityDataIndex1_9.java
// Ported from: ViaRewind/common/src/main/java/com/viaversion/viarewind/protocol/v1_8to1_7_6_10/data/EntityDataIndex1_7_6_10.java
#[derive(Debug, PartialEq, Eq)]
pub struct DataIndex {
    /// As it is called in Java
    pub name: &'static str,
    /// The entity or family that has it
    pub of: &'static str,
    /// -1 if there was none
    pub old: i32,
    pub old_kind: Option<i32>,
    pub new: i32,
    pub new_kind: Option<i32>,
}

#[derive(Debug)]
pub struct DataIndexes(pub &'static [DataIndex]);

impl DataIndexes {
    /// `searchIndex`, of the entity or else of its families
    fn search(&self, types: &EntityTypes, of: EntityType, is: impl Fn(&DataIndex) -> bool) -> Option<&'static DataIndex> {
        let mut family = Some(of);
        // A family has far fewer generations
        for _ in 0..16 {
            let name = types.name(family?)?;
            // The last one of two that are the same is what a map has
            if let Some(found) = self.0.iter().rfind(|it| it.of == name && is(it)) {
                return Some(found);
            }
            family = types.parent(family?);
        }
        None
    }

    /// What has this index in 1.8
    pub fn of_old(&self, types: &EntityTypes, of: EntityType, index: i32) -> Option<&'static DataIndex> {
        self.search(types, of, |it| it.old == index)
    }

    /// `EntityDataIndex1_8.searchIndex`: what has this index in 1.9
    // Ported from: ViaRewind/common/src/main/java/com/viaversion/viarewind/protocol/v1_9to1_8/data/EntityDataIndex1_8.java
    pub fn of_new(&self, types: &EntityTypes, of: EntityType, index: i32) -> Option<&'static DataIndex> {
        self.search(types, of, |it| it.new == index)
    }
}

/// A sound that a server of 1.8 names
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_8to1_9/data/SoundEffectMappings1_9.java
#[derive(Debug)]
pub struct OldSound {
    pub name: &'static str,
    pub new: &'static str,
    // Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/protocols/v1_8to1_9/data/SoundCategories1_8.java
    pub category: i32,
    /// Since 1.9 the client makes this sound itself when it breaks a block
    pub is_of_breaking: bool,
}

/// Sorted by their names
#[derive(Debug)]
pub struct OldSounds(pub &'static [OldSound]);

impl OldSounds {
    pub fn get(&self, name: &str) -> Option<&'static OldSound> {
        self.0.binary_search_by_key(&name, |it| it.name).ok().and_then(|it| self.0.get(it))
    }
}

// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_13to1_12_2/data/BackwardsItemMappings.java
/// Which model of a resource pack stands for an item that the client doesn't have
#[derive(Debug)]
pub struct CustomModels {
    pub ids: IdSet,
    /// `u32`
    pub models: &'static [u8],
    /// `BackwardsItemMappings`: what they are called, where the version has no list of all its items
    pub names: Option<Texts>,
}

impl CustomModels {
    pub fn get(&self, id: i32) -> Option<i32> {
        u32_at(self.models, self.ids.position(id)?).map(|it| it as i32)
    }

    fn name(&self, id: i32) -> Option<&'static str> {
        self.names.as_ref()?.get(self.ids.position(id)?)
    }
}

/// What things are called that the client doesn't have
#[derive(Debug)]
pub struct NamesById {
    pub ids: IdSet,
    pub names: Texts,
}

impl NamesById {
    pub fn get(&self, id: i32) -> Option<&'static str> {
        self.names.get(self.ids.position(id)?)
    }
}

impl StepData {
    /// What an item is called that the client of the step doesn't have
    pub(crate) fn item_name(&self, id: i32) -> Option<&'static str> {
        self.custom_models.as_ref().and_then(|it| it.name(id)).or_else(|| self.items.as_ref()?.name(id))
    }
}

/// Everything that a step knows about ids and names
// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/data/MappingDataBase.java
#[derive(Debug)]
pub struct StepData {
    pub block_states: Option<Mapped>,
    pub blocks: Option<Mapped>,
    pub items: Option<Mapped>,
    pub sounds: Option<Mapped>,
    pub entities: Option<Mapped>,
    pub particles: Option<Mapped>,
    pub argument_types: Option<Mapped>,
    pub slot_displays: Option<Mapped>,
    pub recipe_serializers: Option<Mapped>,
    pub data_components: Option<Mapped>,
    pub attributes: Option<Mapped>,
    pub block_entities: Option<Mapped>,
    pub statistics: Option<Mapped>,
    pub menus: Option<Mapped>,
    pub enchantments: Option<Mapped>,
    pub paintings: Option<Mapped>,
    pub fluids: Option<Mapped>,
    pub mob_effects: Option<Mapped>,
    pub potions: Option<Mapped>,
    pub tags: Tags,
    pub changed_blocks: Option<IdSet>,
    pub changed_environment_attributes: Option<Texts>,
    pub custom_models: Option<CustomModels>,
    /// `mappedEnchantmentName`
    pub enchantment_names: Option<NamesById>,
}

pub const EMPTY: StepData = StepData {
    block_states: None,
    blocks: None,
    items: None,
    sounds: None,
    entities: None,
    particles: None,
    argument_types: None,
    slot_displays: None,
    recipe_serializers: None,
    data_components: None,
    attributes: None,
    block_entities: None,
    statistics: None,
    menus: None,
    enchantments: None,
    paintings: None,
    fluids: None,
    mob_effects: None,
    potions: None,
    tags: Tags { items: None, blocks: None, entities: None, fluids: None, enchantments: None },
    changed_blocks: None,
    changed_environment_attributes: None,
    custom_models: None,
    enchantment_names: None,
};
